//! Wait-for graph state shared by coordinators, attempts, and edges.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

/// Opaque identity of the lease a wait edge awaits: a caller-supplied
/// resource identifier plus the token of the active lease on that resource.
/// Edges are retired per lease, not per attempt, so publishing one lease
/// cannot deactivate a live wait on another lease owned by the same attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LeaseKey {
    /// Caller-supplied resource identifier for the waited-on lease.
    resource: usize,
    /// Token identifying the active lease on that resource.
    token: u64,
}

impl LeaseKey {
    /// Creates a lease key from a caller-supplied resource identifier and
    /// lease token.
    pub const fn new(resource: usize, token: u64) -> Self {
        Self { resource, token }
    }
}

#[derive(Clone)]
/// Graph state shared by every attempt/edge of one coordinator.
pub(super) struct Shared {
    /// Edges map and inactive-edge set behind a mutex.
    pub(super) state: Arc<Mutex<State>>,
    /// Next edge id to hand out (ids start at 1).
    pub(super) next_edge: Arc<AtomicU64>,
}

impl Shared {
    /// Locks the graph state, recovering from a poisoned mutex.
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

/// Live wait edges by id: `(from, to, waited service, lease key)`.
pub(super) struct State {
    pub(super) edges: HashMap<u64, (u64, u64, &'static str, LeaseKey)>,
    /// Edges whose waited-on lease has ended (published or released). They
    /// stay registered until their waiter drops them, but cycle detection
    /// must skip them: the wait they described is already satisfied.
    pub(super) inactive_edges: HashSet<u64>,
}
