//! One registered wait-for edge between two leases; dropping it (owner
//! publication, waiter cancellation, or unwinding) retires the edge.

use super::shared::Shared;

/// One live wait-for edge; dropping it retires the edge.
pub struct WaitEdge {
    /// Coordinator-assigned edge id (unique per coordinator).
    pub(super) edge_id: u64,
    /// Graph state this edge is registered in.
    pub(super) shared: Shared,
}

impl Drop for WaitEdge {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        state.edges.remove(&self.edge_id);
        state.inactive_edges.remove(&self.edge_id);
    }
}

#[cfg(test)]
mod tests {
    use crate::wait_edges::{Coordinator, LeaseKey};

    #[test]
    fn drop_does_not_erase_wrong_edge() {
        let c = Coordinator::new();
        let a = c.attempt();
        let b = c.attempt();
        let c2 = c.attempt();
        let e1 = c
            .wait_for(
                &a.identity(),
                &b.identity(),
                "one",
                LeaseKey { slot: 0, token: 0 },
            )
            .unwrap();
        let e2 = c
            .wait_for(
                &b.identity(),
                &c2.identity(),
                "two",
                LeaseKey { slot: 0, token: 0 },
            )
            .unwrap();
        assert_eq!(c.wait_edge_count(), 2);
        drop(e1);
        assert_eq!(c.wait_edge_count(), 1);
        drop(e2);
        assert_eq!(c.wait_edge_count(), 0);
    }

    #[test]
    fn panic_unwind_cleans_edge() {
        let c = Coordinator::new();
        let a = std::sync::Arc::new(c.attempt());
        let b = std::sync::Arc::new(c.attempt());
        let c2 = c.clone();
        let a2 = std::sync::Arc::clone(&a);
        let b2 = std::sync::Arc::clone(&b);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _edge = c2
                .wait_for(
                    &a2.identity(),
                    &b2.identity(),
                    "svc",
                    LeaseKey { slot: 0, token: 0 },
                )
                .unwrap();
            panic!("boom");
        }));
        assert!(result.is_err());
        assert_eq!(c.wait_edge_count(), 0);
    }
}
