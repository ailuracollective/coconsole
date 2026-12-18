//! Static graph projection, indexing, and validation state.

use std::sync::OnceLock;

use crate::registry::NameIndex;
use crate::registry::entries::{Entry, EntryPayload};
use crate::{EntryKind, ServiceLifetime};

use super::error::DependencyGraphError;
use super::node::DependencyNode;
use super::projection::{DependencyGraph, build_node_index};
use super::validation::{sync_async_reachable, validate_indexed, validate_sync_handler_indexed};

/// Immutable declared-graph projection and memoized validation.
pub(crate) struct GraphAnalysis {
    graph: DependencyGraph,
    index: NameIndex,
    sync_reachable: Vec<bool>,
    validation: OnceLock<Result<(), DependencyGraphError>>,
}

impl GraphAnalysis {
    /// Projects the declared graph from frozen registry entries.
    pub(crate) fn from_entries(entries: &[Entry]) -> Self {
        let mut nodes = Vec::with_capacity(entries.len());
        for entry in entries {
            let node = match &entry.payload {
                EntryPayload::Service { descriptor, .. } => DependencyNode {
                    name: entry.name,
                    type_id: descriptor.type_id,
                    kind: EntryKind::Service,
                    lifetime: descriptor.lifetime,
                    constructor_mode: descriptor.constructor_mode,
                    dependencies: descriptor.dependencies,
                    binding_target: None,
                },
                EntryPayload::Binding(binding_entry) => {
                    let binding = binding_entry.binding;
                    DependencyNode {
                        name: entry.name,
                        type_id: binding.type_id(),
                        kind: EntryKind::Binding,
                        lifetime: ServiceLifetime::Singleton,
                        constructor_mode: binding.constructor_mode(),
                        dependencies: &[],
                        binding_target: Some(binding.target()),
                    }
                }
            };
            nodes.push(node);
        }
        let graph = DependencyGraph::from_nodes(nodes);
        let index = build_node_index(graph.nodes());
        let sync_reachable = sync_async_reachable(graph.nodes(), &index);
        Self {
            graph,
            index,
            sync_reachable,
            validation: OnceLock::new(),
        }
    }

    /// Projects the declared dependency graph.
    pub(crate) fn dependency_graph(&self) -> &DependencyGraph {
        &self.graph
    }

    /// Validates the declared graph, memoizing the result.
    pub(crate) fn validate(&self) -> Result<(), &DependencyGraphError> {
        match self
            .validation
            .get_or_init(|| validate_indexed(self.graph.nodes(), &self.index, &self.sync_reachable))
        {
            Ok(()) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Validates the dependencies reachable from a synchronous handler.
    pub(crate) fn validate_sync_handler(
        &self,
        handler: &'static str,
        roots: &[&'static str],
    ) -> Result<(), DependencyGraphError> {
        validate_sync_handler_indexed(
            handler,
            roots,
            self.graph.nodes(),
            &self.index,
            &self.sync_reachable,
        )
    }
}
