//! Projected dependency graph container and node indexing.

use crate::registry::NameIndex;

use super::node::DependencyNode;

/// A parser-neutral projection of the frozen declared dependency graph.
#[derive(Clone, Debug)]
pub struct DependencyGraph {
    /// Projected nodes in declaration order.
    nodes: Vec<DependencyNode>,
}

impl DependencyGraph {
    /// Projected nodes in declaration order.
    pub fn nodes(&self) -> &[DependencyNode] {
        &self.nodes
    }

    pub(crate) fn from_nodes(nodes: Vec<DependencyNode>) -> Self {
        Self { nodes }
    }
}

impl std::ops::Deref for DependencyGraph {
    type Target = [DependencyNode];

    fn deref(&self) -> &Self::Target {
        &self.nodes
    }
}

/// Builds the shared first-wins name index over projected nodes.
pub(crate) fn build_node_index(nodes: &[DependencyNode]) -> NameIndex {
    NameIndex::from_entries(
        nodes
            .iter()
            .enumerate()
            .map(|(position, node)| (node.name, position)),
    )
}
