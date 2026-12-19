//! Thread-local resolution ancestry and poll-scoped installation.

use std::cell::RefCell;

use super::attempt::{Attempt, AttemptIdentity};
use super::coordinator::Coordinator;
use super::shared::LeaseKey;

thread_local! {
    /// Ambient ancestry of the resolution chain running on this thread:
    /// outermost first. Synchronous resolution uses a single entry (nested
    /// calls reuse it); asynchronous polls may push a second identity when a
    /// future created elsewhere is polled inside another chain, which is how
    /// a self-wait is told apart from a concurrent sibling branch.
    static CURRENT_ATTEMPT: RefCell<Vec<AttemptIdentity>> = const { RefCell::new(Vec::new()) };
}

/// Scope of the resolution chain running on this thread.
///
/// The outermost resolution creates the attempt; nested resolutions reuse it.
/// Dropping the outermost scope (normally or while unwinding) clears the
/// thread-local identity and releases the attempt's leftover edges.
pub struct AttemptScope {
    _attempt: Option<Attempt>,
}

impl AttemptScope {
    /// Enters the ambient attempt scope, reusing any ambient attempt.
    pub fn enter(coordinator: &Coordinator) -> Self {
        let attempt = CURRENT_ATTEMPT.with(|cell| {
            let mut cell = cell.borrow_mut();
            if !cell.is_empty() {
                None
            } else {
                let attempt = coordinator.attempt();
                cell.push(attempt.identity());
                Some(attempt)
            }
        });
        Self { _attempt: attempt }
    }
}

impl Drop for AttemptScope {
    fn drop(&mut self) {
        if self._attempt.is_some() {
            CURRENT_ATTEMPT.with(|cell| {
                let _ = cell.borrow_mut().pop();
            });
        }
    }
}

/// Resolution attempt identity held by a polled future across polls.
///
/// Creation reuses an ambient attempt when the future is created inside one;
/// otherwise it owns a fresh attempt whose drop removes leftover wait edges.
pub struct AttemptContext {
    identity: AttemptIdentity,
    _owned: Option<Attempt>,
}

impl Coordinator {
    /// Captures the ambient attempt or starts a fresh owned attempt for a
    /// future that may move between threads and polls.
    pub fn attempt_context(&self) -> AttemptContext {
        match current_attempt() {
            Some(identity) => AttemptContext {
                identity,
                _owned: None,
            },
            None => {
                let attempt = self.attempt();
                let identity = attempt.identity();
                AttemptContext {
                    identity,
                    _owned: Some(attempt),
                }
            }
        }
    }
}

impl AttemptContext {
    /// Identity installed into the ambient scope for each poll.
    pub fn identity(&self) -> &AttemptIdentity {
        &self.identity
    }

    /// Installs this attempt as ambient for the current poll; restores on drop.
    pub fn install(&self) -> InstalledAttempt {
        InstalledAttempt::install(&self.identity)
    }
}

/// Poll-scoped installation of one resolution chain's identity.
///
/// Asynchronous resolution futures may be polled on any thread and may move
/// between polls, so the chain identity lives in the future and is installed
/// into the thread-local scope for the duration of each poll. Nested polls
/// keep the enclosing identity (the chain-reuse rule); dropping the guard
/// restores whatever was there before, which is nothing at the outermost
/// poll of the chain.
pub struct InstalledAttempt {
    /// Whether this guard pushed the identity (restored on drop).
    installed: bool,
}

impl InstalledAttempt {
    /// Installs `identity` as ambient for this poll; restores on drop.
    pub fn install(identity: &AttemptIdentity) -> Self {
        let installed = CURRENT_ATTEMPT.with(|cell| {
            let mut cell = cell.borrow_mut();
            let top = cell.last();
            if top.is_some_and(|ambient| ambient.is_same(identity)) {
                false
            } else {
                cell.push(identity.clone());
                true
            }
        });
        Self { installed }
    }
}

impl Drop for InstalledAttempt {
    fn drop(&mut self) {
        if self.installed {
            CURRENT_ATTEMPT.with(|cell| {
                let _ = cell.borrow_mut().pop();
            });
        }
    }
}

/// Identity of the resolution chain running on this thread, if any: the
/// innermost ambient identity (the top of the ancestry stack).
pub fn current_attempt() -> Option<AttemptIdentity> {
    CURRENT_ATTEMPT.with(|cell| cell.borrow().last().cloned())
}

thread_local! {
    /// Leases currently executing as active work frames on this thread. A
    /// sibling poll runs after the first child's frame popped, so only a
    /// resolution nested inside the owner's own active frame sees it: that
    /// distinguishes a recursive self-wait (cycle) from a sibling branch
    /// (wait).
    static ACTIVE_LEASE_FRAMES: RefCell<Vec<LeaseKey>> = const { RefCell::new(Vec::new()) };
}

/// Frame marking one lease as actively executing on this thread; popped on
/// drop, including during unwinding.
pub struct LeaseFrame;

/// Marks `lease` as actively executing until the returned frame drops.
pub fn enter_lease_frame(lease: LeaseKey) -> LeaseFrame {
    ACTIVE_LEASE_FRAMES.with(|cell| cell.borrow_mut().push(lease));
    LeaseFrame
}

impl Drop for LeaseFrame {
    fn drop(&mut self) {
        ACTIVE_LEASE_FRAMES.with(|cell| {
            let _ = cell.borrow_mut().pop();
        });
    }
}

/// Whether `lease` is currently active on this thread.
pub fn lease_frame_active(lease: LeaseKey) -> bool {
    ACTIVE_LEASE_FRAMES.with(|cell| cell.borrow().contains(&lease))
}

#[cfg(test)]
mod tests {
    use super::{AttemptScope, current_attempt};
    use crate::wait_edges::Coordinator;

    #[test]
    fn attempt_scope_is_reused_by_nested_resolution_and_cleared_after() {
        let c = Coordinator::new();
        assert!(current_attempt().is_none());
        {
            let _outer = AttemptScope::enter(&c);
            let outer = current_attempt().expect("outer attempt");
            {
                let _inner = AttemptScope::enter(&c);
                let inner = current_attempt().expect("nested resolution reuses it");
                assert_eq!(inner.id, outer.id);
            }
            assert!(
                current_attempt().is_some(),
                "dropping a nested scope keeps the enclosing attempt"
            );
        }
        assert!(
            current_attempt().is_none(),
            "dropping the outermost scope clears the thread identity"
        );
    }

    #[test]
    fn attempt_context_reuses_ambient_attempt_and_owns_fresh_identity_otherwise() {
        use super::{LeaseKey, enter_lease_frame, lease_frame_active};

        let coordinator = Coordinator::new();
        let fresh = coordinator.attempt_context();
        let fresh_id = fresh.identity().clone();
        assert!(current_attempt().is_none());
        {
            let _installed = fresh.install();
            assert!(
                current_attempt().is_some_and(|ambient| ambient.is_same(&fresh_id)),
                "installed context becomes the ambient identity"
            );
        }
        assert!(current_attempt().is_none());

        {
            let _scope = AttemptScope::enter(&coordinator);
            let ambient = current_attempt().expect("outer attempt");
            let reused = coordinator.attempt_context();
            assert!(
                reused.identity().is_same(&ambient),
                "ambient attempt is reused"
            );
        }

        let lease = LeaseKey::new(1, 7);
        let other = LeaseKey::new(1, 8);
        assert!(!lease_frame_active(lease));
        let frame = enter_lease_frame(lease);
        assert!(lease_frame_active(lease));
        assert!(!lease_frame_active(other));
        drop(frame);
        assert!(!lease_frame_active(lease));
    }

    #[test]
    fn attempt_scope_clears_the_thread_identity_while_unwinding() {
        let c = Coordinator::new();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _scope = AttemptScope::enter(&c);
            assert!(current_attempt().is_some());
            panic!("boom");
        }));
        assert!(result.is_err());
        assert!(current_attempt().is_none());
    }
}
