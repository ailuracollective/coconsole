//! Singleton slot state model: idle, building attempt, or published value.

use std::collections::{HashMap, HashSet};
use std::task::Waker;
use std::thread::ThreadId;

use coconsole_runtime::wait_edges::AttemptIdentity;

/// One in-progress construction attempt holding the slot's lease.
#[derive(Clone)]
pub(crate) struct BuildingAttempt {
    /// Thread currently constructing the instance.
    pub(crate) owner: ThreadId,
    /// Resolution attempt holding the lease; wait edges target it.
    pub(crate) attempt: Option<AttemptIdentity>,
    /// Lease token identifying this attempt.
    pub(crate) token: u64,
}

/// Exclusive state of one singleton slot.
pub(crate) enum SlotState {
    /// No instance and no active construction attempt.
    Idle,
    /// One attempt owns construction until it publishes or releases.
    Building(BuildingAttempt),
    /// A successfully constructed instance is published.
    Ready(Box<dyn core::any::Any + Send + Sync>),
}

/// Mutable slot state; accessed only under the state mutex.
pub(crate) struct SingletonState {
    /// Idle, building, or ready state in one closed enum.
    pub(crate) slot: SlotState,
    /// Next owner lease token to hand out.
    pub(crate) next_owner_token: u64,
    /// Callers registered as waiting on the in-progress attempt, keyed by
    /// waiter token. An asynchronous waiter stores its waker so publication,
    /// lease release, and cancellation can wake it; a synchronous waiter
    /// stores `None` and parks on the condition variable.
    pub(crate) waiters: HashMap<u64, Option<Waker>>,
    /// Registered waiter tokens cancelled before the attempt published.
    pub(crate) cancelled_waiter_tokens: HashSet<u64>,
    /// Next waiter registration token to hand out.
    pub(crate) next_waiter_token: u64,
}

impl SingletonState {
    /// Builds an idle state with optional cancellation markers for tests.
    #[cfg(test)]
    pub(crate) fn idle_for_test(cancelled: &[u64]) -> Self {
        Self {
            slot: SlotState::Idle,
            next_owner_token: 0,
            waiters: std::collections::HashMap::new(),
            cancelled_waiter_tokens: cancelled.iter().copied().collect(),
            next_waiter_token: 0,
        }
    }

    /// Whether the slot is idle.
    pub(crate) const fn is_idle(&self) -> bool {
        matches!(self.slot, SlotState::Idle)
    }

    /// The active construction attempt, when one owns the slot.
    pub(crate) const fn building(&self) -> Option<&BuildingAttempt> {
        match &self.slot {
            SlotState::Building(attempt) => Some(attempt),
            _ => None,
        }
    }

    /// The published instance, when one exists.
    pub(crate) fn ready(&self) -> Option<&(dyn core::any::Any + Send + Sync)> {
        match &self.slot {
            SlotState::Ready(value) => Some(value.as_ref()),
            _ => None,
        }
    }

    /// Clones the published instance when it is already the stored type `V`.
    pub(crate) fn ready_clone<V: 'static + Clone>(&self) -> Option<V> {
        self.ready().map(|existing| {
            existing
                .downcast_ref::<V>()
                .expect("singleton cache type matches descriptor")
                .clone()
        })
    }
}

#[cfg(test)]
impl SingletonState {
    /// Marks the slot idle for deterministic tests.
    pub(crate) fn set_idle(&mut self) {
        self.slot = SlotState::Idle;
    }

    /// Publishes a raw value for deterministic tests.
    pub(crate) fn set_ready(&mut self, value: Box<dyn core::any::Any + Send + Sync>) {
        self.slot = SlotState::Ready(value);
    }

    /// Installs a building state for deterministic tests.
    pub(crate) fn set_building(
        &mut self,
        owner: ThreadId,
        attempt: Option<AttemptIdentity>,
        token: u64,
    ) {
        self.slot = SlotState::Building(BuildingAttempt {
            owner,
            attempt,
            token,
        });
    }

    /// Registers a waiter token for deterministic tests.
    pub(crate) fn insert_waiter(&mut self, token: u64, waker: Option<Waker>) {
        self.waiters.insert(token, waker);
    }

    /// Number of registered waiters.
    pub(crate) fn waiter_count(&self) -> usize {
        self.waiters.len()
    }

    /// Whether a waiter token is registered.
    pub(crate) fn has_waiter(&self, token: u64) -> bool {
        self.waiters.contains_key(&token)
    }

    /// First registered waiter token, if any.
    pub(crate) fn first_waiter_token(&self) -> Option<u64> {
        self.waiters.keys().next().copied()
    }

    /// Whether the waiter map is empty.
    pub(crate) fn waiters_is_empty(&self) -> bool {
        self.waiters.is_empty()
    }

    /// Marks a waiter token as cancelled for deterministic tests.
    pub(crate) fn mark_cancelled(&mut self, token: u64) {
        self.cancelled_waiter_tokens.insert(token);
    }

    /// Whether a token is marked cancelled.
    pub(crate) fn is_cancelled(&self, token: u64) -> bool {
        self.cancelled_waiter_tokens.contains(&token)
    }

    /// Whether no cancellation markers are recorded.
    pub(crate) fn cancellations_is_empty(&self) -> bool {
        self.cancelled_waiter_tokens.is_empty()
    }

    /// Sets the next waiter registration token for deterministic tests.
    pub(crate) fn set_next_waiter_token(&mut self, token: u64) {
        self.next_waiter_token = token;
    }
}
