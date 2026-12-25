//! Wait-for graph state shared by coordinators, attempts, and edges.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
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
    /// Next attempt id to hand out (ids start at 1). Attempt and edge ids
    /// share one owner so cloning either handle shares the whole graph
    /// identity, never half of it.
    pub(super) next_attempt: Arc<AtomicU64>,
}

impl Shared {
    /// Locks the graph state, recovering from a poisoned mutex.
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        crate::lock(&self.state)
    }

    /// Hands out the next attempt id.
    pub(super) fn next_attempt_id(&self) -> u64 {
        self.next_attempt.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Hands out the next wait-edge id.
    pub(super) fn next_edge_id(&self) -> u64 {
        self.next_edge.fetch_add(1, Ordering::Relaxed) + 1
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

impl State {
    /// Live edge ids matching `predicate`, collected before mutation.
    pub(super) fn matching_edges(
        &self,
        mut predicate: impl FnMut(&(u64, u64, &'static str, LeaseKey)) -> bool,
    ) -> Vec<u64> {
        self.edges
            .iter()
            .filter(|(_, edge)| predicate(edge))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Removes `ids` from the live map and the inactive set.
    pub(super) fn remove_edges(&mut self, ids: &[u64]) {
        for id in ids {
            self.edges.remove(id);
            self.inactive_edges.remove(id);
        }
    }

    /// Marks `ids` inactive, keeping them registered until dropped.
    pub(super) fn mark_inactive(&mut self, ids: &[u64]) {
        self.inactive_edges.extend(ids.iter().copied());
    }
}
