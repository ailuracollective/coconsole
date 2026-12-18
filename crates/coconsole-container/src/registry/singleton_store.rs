//! Per-registry singleton cache store and its shared wait coordinator.

use std::collections::BTreeMap;

use crate::registry::entries::{Entry, EntryPayload};
use crate::registry::singleton_slot::SingletonSlot;
use crate::registry::wait_edges::Coordinator;

/// Singleton cache slots for every concrete service in one frozen registry.
pub(crate) struct SingletonStore {
    coordinator: Coordinator,
    slots: BTreeMap<&'static str, Box<SingletonSlot>>,
}

impl SingletonStore {
    /// Creates slots for every concrete service entry.
    pub(crate) fn from_entries(entries: &[Entry]) -> Self {
        let coordinator = Coordinator::new();
        let slots = entries
            .iter()
            .filter_map(|entry| match &entry.payload {
                EntryPayload::Service { .. } => Some((
                    entry.name,
                    Box::new(SingletonSlot::new_with_coordinator(coordinator.clone())),
                )),
                EntryPayload::Binding(_) => None,
            })
            .collect();
        Self { coordinator, slots }
    }

    /// Shared wait-for graph coordinator for this registry.
    pub(crate) fn coordinator(&self) -> &Coordinator {
        &self.coordinator
    }

    /// Singleton slot for one concrete service name.
    pub(crate) fn slot(&self, name: &str) -> Option<&SingletonSlot> {
        self.slots.get(name).map(Box::as_ref)
    }
}
