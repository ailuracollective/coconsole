//! Static graph projection and memoized validation.
//!
//! Projection is the only place that builds the graph's name index and
//! reachability map; the graph then owns them and validation consumes them
//! without recomputing.

use std::sync::OnceLock;

use crate::descriptor::ServiceLifetime;
use crate::registry::entries::{Entry, EntryKind, EntryPayload};

use super::error::DependencyGraphError;
use super::node::{DependencyGraph, DependencyNode};

/// Immutable declared-graph projection and memoized validation.
pub(crate) struct GraphAnalysis {
    graph: DependencyGraph,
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
        // One node per entry in declaration order: the graph's positions
        // are the frozen entry positions, which `Storage` lookups rely on.
        debug_assert_eq!(nodes.len(), entries.len());
        debug_assert!(
            nodes
                .iter()
                .zip(entries)
                .all(|(node, entry)| node.name == entry.name)
        );
        let index = super::node::build_node_index(&nodes);
        let sync_reachable = super::validation::sync_async_reachable(&nodes, &index);
        Self {
            graph: DependencyGraph::from_parts(nodes, index, sync_reachable),
            validation: OnceLock::new(),
        }
    }

    /// Projects the declared dependency graph.
    pub(crate) fn dependency_graph(&self) -> &DependencyGraph {
        &self.graph
    }

    /// Position of `name` in declaration order, if registered. The graph
    /// projects one node per frozen entry in order, so this is also the
    /// entry position; first declaration wins.
    pub(crate) fn position(&self, name: &str) -> Option<usize> {
        self.graph.position(name)
    }

    /// Validates the declared graph, memoizing the result.
    pub(crate) fn validate(&self) -> Result<(), &DependencyGraphError> {
        match self.validation.get_or_init(|| self.graph.validate()) {
            Ok(()) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Validates that the dependencies reachable from synchronous roots are
    /// all synchronous.
    pub(crate) fn validate_sync_roots(
        &self,
        roots: &[&'static str],
    ) -> Result<(), DependencyGraphError> {
        self.graph.validate_sync_roots(roots)
    }
}
