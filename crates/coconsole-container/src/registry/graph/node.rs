//! Dependency graph node model.

use std::any::TypeId;

use crate::descriptor::{ConstructorMode, ServiceLifetime};
use crate::registry::entries::EntryKind;
use crate::registry::index::NameIndex;
use crate::request::DependencyRequest;

/// A node in the statically projected dependency graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DependencyNode {
    /// Stable service or binding identity.
    pub name: &'static str,
    /// Type identity of the declared service or trait view.
    pub type_id: TypeId,
    /// Whether this entry is a concrete service or a generated view.
    pub kind: EntryKind,
    /// Declared lifetime.
    pub lifetime: ServiceLifetime,
    /// Declared constructor mode.
    pub constructor_mode: ConstructorMode,
    /// Ordered dependency requests as declared.
    pub dependencies: &'static [DependencyRequest],
    /// Concrete service targeted by a generated binding.
    pub binding_target: Option<&'static str>,
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_node_eq_compares_every_field() {
        use crate::request::{DependencyOwnership, DependencyRequest};

        const ONE_DEP: &[DependencyRequest] = &[DependencyRequest::required_typed(
            crate::ServiceIdentityRef::new("db"),
            std::any::TypeId::of::<u32>(),
            DependencyOwnership::Owned,
        )];
        let base = DependencyNode {
            name: "svc",
            type_id: std::any::TypeId::of::<u32>(),
            kind: EntryKind::Service,
            lifetime: ServiceLifetime::Transient,
            constructor_mode: ConstructorMode::Sync,
            dependencies: &[],
            binding_target: None,
        };
        let mut variants = Vec::new();
        let mut v = base;
        v.name = "other";
        variants.push(v);
        let mut v = base;
        v.type_id = std::any::TypeId::of::<u64>();
        variants.push(v);
        let mut v = base;
        v.kind = EntryKind::Binding;
        variants.push(v);
        let mut v = base;
        v.lifetime = ServiceLifetime::Singleton;
        variants.push(v);
        let mut v = base;
        v.constructor_mode = ConstructorMode::Async;
        variants.push(v);
        let mut v = base;
        v.dependencies = ONE_DEP;
        variants.push(v);
        let mut v = base;
        v.binding_target = Some("target");
        variants.push(v);
        for variant in variants {
            assert_ne!(base, variant);
        }
    }
}
