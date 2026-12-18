//! Resolution attempts: one chain is one attempt, sharing a node
//! identity with the slots it owns.

use std::sync::Arc;

use super::shared::Shared;

/// One live resolution chain. Dropping it removes any edge still attributed
/// to it (for example after an unwinding constructor).
pub struct Attempt {
    pub(super) id: u64,
    pub(super) shared: Shared,
}

impl Attempt {
    /// The shareable node identity recorded by slots this chain owns.
    pub fn identity(&self) -> AttemptIdentity {
        AttemptIdentity {
            id: self.id,
            shared: self.shared.clone(),
        }
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        let stale: Vec<u64> = state
            .edges
            .iter()
            .filter(|(_, (from, to, _, _))| *from == self.id || *to == self.id)
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            state.edges.remove(&id);
            state.inactive_edges.remove(&id);
        }
    }
}

/// Cheap copy of an attempt's node identity, stored by owned singleton slots.
#[derive(Clone)]
pub struct AttemptIdentity {
    pub(super) id: u64,
    pub(super) shared: Shared,
}

impl AttemptIdentity {
    /// Whether both identities name the same attempt node in the same graph.
    pub fn is_same(&self, other: &Self) -> bool {
        self.id == other.id && Arc::ptr_eq(&self.shared.state, &other.shared.state)
    }
}
