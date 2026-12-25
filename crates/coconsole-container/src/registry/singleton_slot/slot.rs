//! Individual singleton slot: mutex-guarded state, condvar, and coordinator.

use std::sync::{Mutex, MutexGuard};
use std::task::Waker;

use coconsole_runtime::wait_edges::{Coordinator, LeaseKey};

use super::state::{BuildingAttempt, SingletonState, SlotState};

/// One service's singleton cache slot and its coordination state.
pub(crate) struct SingletonSlot {
    /// Mutex-guarded slot state.
    pub(crate) state: Mutex<SingletonState>,
    /// Synchronous waiters park here until publication or lease release.
    pub(crate) condvar: std::sync::Condvar,
    /// Wait-graph coordinator this slot's leases belong to, used to retire
    /// wait edges when a lease publishes or ends. Shared with every other
    /// slot of the same frozen registry.
    pub(crate) coordinator: Coordinator,
}

impl SingletonSlot {
    /// Creates an idle slot with its own coordinator.
    ///
    /// Registry composition uses [`new_with_coordinator`](Self::new_with_coordinator)
    /// so every slot of one registry shares the registry's coordinator
    /// from the start; standalone slots (tests) keep a private one.
    #[cfg(test)]
    pub(crate) fn new() -> Self {
        Self::new_with_coordinator(Coordinator::new())
    }

    /// Creates an idle slot sharing the given registry coordinator.
    pub(crate) fn new_with_coordinator(coordinator: Coordinator) -> Self {
        Self {
            state: Mutex::new(SingletonState {
                slot: SlotState::Idle,
                next_owner_token: 0,
                waiters: std::collections::HashMap::new(),
                cancelled_waiter_tokens: std::collections::HashSet::new(),
                next_waiter_token: 0,
            }),
            condvar: std::sync::Condvar::new(),
            coordinator,
        }
    }

    /// Opaque lease key for one active lease token on this slot.
    pub(super) fn lease_key_for_token(&self, token: u64) -> LeaseKey {
        LeaseKey::new(std::ptr::from_ref(self) as usize, token)
    }

    /// Retires wait edges awaiting this slot's lease `token`.
    pub(super) fn invalidate_edges(&self, token: u64) {
        self.coordinator
            .invalidate_edges_for_lease(self.lease_key_for_token(token));
    }

    /// The lease key edges waiting on this attempt's slot carry.
    pub(super) fn lease_key(&self, attempt: &BuildingAttempt) -> LeaseKey {
        self.lease_key_for_token(attempt.token)
    }

    /// Locks the slot state, recovering from a poisoned mutex: a panicked
    /// constructor must not wedge the slot for later attempts.
    pub(crate) fn lock_state(&self) -> MutexGuard<'_, SingletonState> {
        coconsole_runtime::lock(&self.state)
    }

    /// Waits for slot publication or lease release, recovering a poisoned
    /// mutex like [`Self::lock_state`].
    pub(crate) fn wait<'a>(
        &self,
        guard: MutexGuard<'a, SingletonState>,
    ) -> MutexGuard<'a, SingletonState> {
        coconsole_runtime::recover(self.condvar.wait(guard))
    }

    /// Publishes a constructed singleton value and clears the attempt state.
    ///
    /// The caller must hold the state lock and the constructing lease.
    /// Returns async waiters' wakers for waking after lock release.
    pub(crate) fn publish(
        &self,
        state: &mut SingletonState,
        value: Box<dyn core::any::Any + Send + Sync>,
    ) -> Vec<Waker> {
        let wakers = self.clear_owner(state);
        state.slot = SlotState::Ready(value);
        wakers
    }

    /// Clears the owner fields and retires its wait edges, returning the
    /// wakers of asynchronous waiters for the caller to wake after
    /// releasing the lock.
    pub(crate) fn clear_owner(&self, state: &mut SingletonState) -> Vec<Waker> {
        if let SlotState::Building(attempt) = &state.slot {
            self.invalidate_edges(attempt.token);
        }
        state.slot = SlotState::Idle;
        state
            .waiters
            .iter_mut()
            .filter_map(|(_, waker)| waker.take())
            .collect()
    }

    /// Notifies synchronous waiters and wakes asynchronous ones.
    pub(crate) fn wake_all(&self, wakers: Vec<Waker>) {
        self.condvar.notify_all();
        for waker in wakers {
            waker.wake();
        }
    }
}
