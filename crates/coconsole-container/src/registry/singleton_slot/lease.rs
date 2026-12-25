//! The building lease: one attempt owns construction until it publishes,
//! fails, or unwinds; a stale lease never clears a newer attempt's state.

use std::task::Waker;

use coconsole_runtime::wait_edges::current_attempt;

use super::{BuildingAttempt, SingletonSlot, SingletonState, SlotState};

/// Outcome of the atomic waiter-to-owner handoff.
pub(crate) enum SingletonLeaseHandoff<'a> {
    /// The caller is now the constructing owner; its waiter registration
    /// ended in the same lock hold that granted the lease.
    Acquired(SingletonLease<'a>),
    /// Cancellation was recorded before the handoff: no lease was granted,
    /// so the caller returns its cancellation error without constructing.
    Cancelled,
    /// Another attempt owns (or has published into) the slot; the caller
    /// keeps its waiter registration and retries the resolution loop.
    Busy,
}

impl SingletonSlot {
    /// Marks the slot building under a fresh owner token. The caller must
    /// hold the state lock and have already observed the slot idle.
    pub(crate) fn grant_building_lease(state: &mut SingletonState) -> u64 {
        state.next_owner_token += 1;
        let token = state.next_owner_token;
        state.slot = SlotState::Building(BuildingAttempt {
            owner: std::thread::current().id(),
            attempt: current_attempt(),
            token,
        });
        token
    }

    /// Takes the building lease for a new attempt on this slot, atomically
    /// with observing the slot idle: returns `None` when the slot already
    /// has an owner or a published value, so two racing callers can never
    /// both become owners.
    pub(crate) fn try_begin_lease(&self) -> Option<SingletonLease<'_>> {
        let mut guard = self.lock_state();
        if !guard.is_idle() {
            return None;
        }
        let token = Self::grant_building_lease(&mut guard);
        Some(SingletonLease {
            slot: self,
            token,
            armed: true,
        })
    }

    /// Atomically hands the building lease to a registered waiter.
    ///
    /// One lock hold observes any cancellation marker, ends the waiter
    /// registration and grants the lease, so `cancel_waiter` cannot
    /// interleave: cancellation recorded before the hold returns
    /// [`SingletonLeaseHandoff::Cancelled`] without constructing, and
    /// cancellation after the hold finds no token and is a no-op. A busy or
    /// published slot returns [`SingletonLeaseHandoff::Busy`] and keeps the
    /// waiter registered.
    pub(crate) fn try_begin_lease_for_waiter(
        &self,
        waiter_token: u64,
    ) -> SingletonLeaseHandoff<'_> {
        // Linearization point: no lock release until the handoff is decided.
        let mut guard = self.lock_state();
        match handoff_decision(&guard, waiter_token) {
            HandoffDecision::Busy => SingletonLeaseHandoff::Busy,
            HandoffDecision::Cancelled => {
                guard.waiters.remove(&waiter_token);
                guard.cancelled_waiter_tokens.remove(&waiter_token);
                SingletonLeaseHandoff::Cancelled
            }
            HandoffDecision::Acquire => {
                guard.waiters.remove(&waiter_token);
                let token = Self::grant_building_lease(&mut guard);
                SingletonLeaseHandoff::Acquired(SingletonLease {
                    slot: self,
                    token,
                    armed: true,
                })
            }
        }
    }
}

/// Ownership-aware building lease for one singleton attempt.
///
/// Dropping an armed lease — on failure, cooperative cancellation, panic
/// unwinding, or any other exit from the owning attempt — releases the slot
/// and wakes its waiters, but only while the slot still carries this lease's
/// token: a stale lease dropped after a newer attempt took over, or after a
/// value was published, changes nothing.
pub(crate) struct SingletonLease<'a> {
    /// Slot this lease owns.
    pub(crate) slot: &'a SingletonSlot,
    /// Owner token granted at lease acquisition.
    pub(crate) token: u64,
    /// Whether dropping must still release the slot.
    pub(crate) armed: bool,
}

/// Pure handoff decision over one locked slot state: busy (owner or
/// published value) decides nothing, a recorded cancellation for this
/// token wins over acquisition, otherwise the waiter acquires.
#[derive(Debug, PartialEq, Eq)]
enum HandoffDecision {
    Acquire,
    Cancelled,
    Busy,
}

fn handoff_decision(state: &SingletonState, waiter_token: u64) -> HandoffDecision {
    if !state.is_idle() {
        HandoffDecision::Busy
    } else if state.cancelled_waiter_tokens.contains(&waiter_token) {
        HandoffDecision::Cancelled
    } else {
        HandoffDecision::Acquire
    }
}

impl SingletonLease<'_> {
    /// Marks the lease spent so dropping it does not release the slot.
    pub(crate) fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for SingletonLease<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let wakers: Vec<Waker> = {
            let mut guard = self.slot.lock_state();
            if guard
                .building()
                .is_some_and(|attempt| attempt.token == self.token)
            {
                self.slot.clear_owner(&mut guard)
            } else {
                Vec::new()
            }
        };
        self.slot.wake_all(wakers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_lease_drop_does_not_steal_the_active_lease() {
        let slot = SingletonSlot::new();
        let lease_a = slot.try_begin_lease().expect("idle slot grants a lease");
        let token_a = lease_a.token;
        drop(lease_a);
        assert!(
            slot.lock_state().is_idle(),
            "dropped lease releases its slot"
        );

        let lease_b = slot
            .try_begin_lease()
            .expect("released slot grants a lease");
        assert_ne!(lease_b.token, token_a);
        // A stale guard for the finished attempt must not clear the new
        // owner's lease when it is dropped late.
        drop(SingletonLease {
            slot: &slot,
            token: token_a,
            armed: true,
        });
        let guard = slot.lock_state();
        assert!(
            guard.building().is_some(),
            "active lease survives a stale lease drop"
        );
        assert_eq!(
            guard.building().map(|attempt| attempt.token),
            Some(lease_b.token)
        );
        drop(guard);

        drop(lease_b);
        let guard = slot.lock_state();
        assert!(guard.is_idle());
        assert_eq!(guard.building().map(|attempt| attempt.token), None);
    }

    #[test]
    fn stale_lease_drop_does_not_clear_a_published_value() {
        let slot = SingletonSlot::new();
        let mut lease = slot.try_begin_lease().expect("idle slot grants a lease");
        let token = lease.token;
        {
            let mut guard = slot.lock_state();
            guard.set_ready(Box::new(7_u32) as Box<dyn core::any::Any + Send + Sync>);
        }
        lease.disarm();
        drop(SingletonLease {
            slot: &slot,
            token,
            armed: true,
        });
        let guard = slot.lock_state();
        assert!(
            guard.ready().is_some(),
            "published value survives a stale drop"
        );
        assert!(guard.ready().is_some());
    }

    #[test]
    fn only_one_racing_attempt_can_take_the_lease() {
        let slot = SingletonSlot::new();
        let lease = slot.try_begin_lease().expect("idle slot grants a lease");
        assert!(
            slot.try_begin_lease().is_none(),
            "a second racing attempt must not become owner"
        );
        assert_eq!(
            slot.lock_state().building().map(|attempt| attempt.token),
            Some(lease.token),
            "the active lease is unchanged"
        );
        drop(lease);
        assert!(
            slot.try_begin_lease().is_some(),
            "the released slot grants the lease again"
        );
    }

    #[test]
    fn handoff_protection_after_transition() {
        // A stale lease dropped after the handoff must not clear the new owner.
        let slot = SingletonSlot::new();
        let stale = slot.try_begin_lease().expect("idle grants");
        let stale_token = stale.token;
        drop(stale);
        {
            let mut guard = slot.lock_state();
            guard.insert_waiter(7, None);
        }
        let SingletonLeaseHandoff::Acquired(lease) = slot.try_begin_lease_for_waiter(7) else {
            panic!("idle uncancelled waiter takes lease");
        };
        drop(SingletonLease {
            slot: &slot,
            token: stale_token,
            armed: true,
        });
        let guard = slot.lock_state();
        assert!(
            guard.building().is_some(),
            "stale lease must not clear handoff owner"
        );
        assert_eq!(
            guard.building().map(|attempt| attempt.token),
            Some(lease.token)
        );
        drop(guard);
        drop(lease);
        assert!(slot.lock_state().is_idle());

        // The other side of the linearization point: once the handoff grants
        // the lease, the registration is already gone in the same lock hold,
        // so a late cancellation finds nothing to record and cannot steal
        // or poison the new owner's lease (owner-token protection intact).
        let slot = SingletonSlot::new();
        {
            let mut guard = slot.lock_state();
            guard.insert_waiter(7, None);
        }
        let SingletonLeaseHandoff::Acquired(lease) = slot.try_begin_lease_for_waiter(7) else {
            panic!("idle, uncancelled waiter must take the lease");
        };
        {
            let guard = slot.lock_state();
            assert!(guard.building().is_some());
            assert_eq!(
                guard.building().map(|attempt| attempt.token),
                Some(lease.token)
            );
            assert!(
                guard.waiters_is_empty(),
                "registration ends in the same lock hold that grants the lease"
            );
            assert!(guard.cancellations_is_empty());
        }
        slot.cancel_waiter(7);
        let guard = slot.lock_state();
        assert!(
            guard.building().is_some(),
            "late cancellation cannot steal the new owner's lease"
        );
        assert_eq!(
            guard.building().map(|attempt| attempt.token),
            Some(lease.token)
        );
        assert!(
            guard.cancellations_is_empty(),
            "a late cancel records nothing"
        );
        drop(guard);

        drop(lease);
        assert!(
            slot.lock_state().is_idle(),
            "the owner lease releases normally"
        );
    }

    #[test]
    fn handoff_decision_table() {
        fn state(building: bool, published: bool, cancelled: &[u64]) -> SingletonState {
            let mut state = SingletonState::idle_for_test(cancelled);
            if building {
                state.set_building(std::thread::current().id(), None, 0);
            } else if published {
                state.set_ready(Box::new(1_u32));
            }
            state
        }

        // (building, published, cancelled tokens, waiter token, expected)
        let cases: &[(bool, bool, &[u64], u64, HandoffDecision)] = &[
            (false, false, &[], 7, HandoffDecision::Acquire),
            (false, false, &[7], 7, HandoffDecision::Cancelled),
            // Cancellation is token-scoped: another waiter's marker does not block.
            (false, false, &[8], 7, HandoffDecision::Acquire),
            // Busy decides nothing, even when this token was cancelled.
            (true, false, &[7], 7, HandoffDecision::Busy),
            (false, true, &[7], 7, HandoffDecision::Busy),
            (true, false, &[], 7, HandoffDecision::Busy),
        ];
        for &(building, published, cancelled, token, ref expected) in cases {
            assert_eq!(
                handoff_decision(&state(building, published, cancelled), token),
                *expected,
                "building={building} published={published} cancelled={cancelled:?} token={token}"
            );
        }
    }
}
