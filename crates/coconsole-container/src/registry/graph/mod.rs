//! Static projection of frozen service descriptors.

use std::any::TypeId;

use crate::{ConstructorMode, DependencyRequest, EntryKind, ServiceLifetime};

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
    /// Whether the entry was produced by a service declaration macro.
    pub generated: bool,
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

    /// Number of projected nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the graph has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Iterator over projected nodes in declaration order.
    pub fn iter(&self) -> std::slice::Iter<'_, DependencyNode> {
        self.nodes.iter()
    }
}

impl std::ops::Deref for DependencyGraph {
    type Target = [DependencyNode];

    fn deref(&self) -> &Self::Target {
        &self.nodes
    }
}

impl<'a> IntoIterator for &'a DependencyGraph {
    type Item = &'a DependencyNode;
    type IntoIter = std::slice::Iter<'a, DependencyNode>;

    fn into_iter(self) -> Self::IntoIter {
        self.nodes.iter()
    }
}

/// Name-to-position index over projected nodes: entries sorted by
/// name with unique names (later duplicates win, matching the
/// collected-map behavior this index replaces). A sorted vector
/// keeps the `BTreeMap` instantiation out of the binary; lookups
/// binary-search the names.
#[derive(Clone, Debug)]
pub(crate) struct NodeIndex {
    entries: Vec<(&'static str, usize)>,
}

impl NodeIndex {
    pub(crate) fn get(&self, name: &str) -> Option<&usize> {
        self.entries
            .binary_search_by(|entry| entry.0.cmp(name))
            .ok()
            .map(|found| &self.entries[found].1)
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &&'static str> {
        self.entries.iter().map(|entry| &entry.0)
    }
}

pub(crate) fn build_node_index(nodes: &[DependencyNode]) -> NodeIndex {
    let mut entries: Vec<(&'static str, usize)> = Vec::with_capacity(nodes.len());
    for (position, node) in nodes.iter().enumerate() {
        match entries.binary_search_by(|entry| entry.0.cmp(node.name)) {
            Ok(found) => entries[found].1 = position,
            Err(slot) => entries.insert(slot, (node.name, position)),
        }
    }
    NodeIndex { entries }
}

/// One immutable graph projection retained with its name index, so
/// repeated validation reuses both instead of rebuilding them. Entries
/// cannot change after freeze, so a cached projection never invalidates;
/// no interior mutability beyond the `OnceLock` that builds it.
#[derive(Clone, Debug)]
pub(crate) struct GraphCache {
    pub(crate) graph: DependencyGraph,
    pub(crate) index: NodeIndex,
    /// Sync nodes that can reach an async node through sync-only
    /// edges, computed once with the index (see
    /// `validation::sync_async_reachable`).
    pub(crate) sync_reachable: Vec<bool>,
}

impl GraphCache {
    pub(crate) fn new(graph: DependencyGraph) -> Self {
        let index = build_node_index(graph.nodes());
        let sync_reachable = validation::sync_async_reachable(graph.nodes(), &index);
        Self {
            graph,
            index,
            sync_reachable,
        }
    }
}

/// Error returned when a declared dependency graph is invalid.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DependencyGraphError {
    /// A required dependency target is not registered.
    MissingRequired {
        /// Service declaring the dependency.
        service: &'static str,
        /// Missing dependency identity.
        dependency: &'static str,
    },
    /// A registered dependency target has an incompatible type identity.
    TypeMismatch {
        /// Service declaring the dependency.
        service: &'static str,
        /// Dependency identity.
        dependency: &'static str,
        /// Type identity expected by the request.
        expected: TypeId,
        /// Type identity provided by the registered target.
        found: TypeId,
    },
    /// A registered dependency target has an incompatible ownership/lifetime.
    OwnershipMismatch {
        /// Service declaring the dependency.
        service: &'static str,
        /// Dependency identity.
        dependency: &'static str,
        /// Ownership requested by the dependency.
        requested: crate::DependencyOwnership,
        /// Lifetime of the registered target.
        found: crate::ServiceLifetime,
    },
    /// A synchronous service transitively depends on an asynchronous service.
    SyncAsyncIncompatibility {
        /// Deterministic path from the synchronous root to the async target.
        path: Vec<&'static str>,
    },
    /// A declared dependency cycle.
    Cycle {
        /// Deterministic path around the cycle.
        path: Vec<&'static str>,
    },
}

impl core::fmt::Display for DependencyGraphError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingRequired {
                service,
                dependency,
            } => {
                write!(
                    formatter,
                    "service '{service}' requires missing dependency '{dependency}'"
                )
            }
            Self::TypeMismatch {
                service,
                dependency,
                expected,
                found,
            } => write!(
                formatter,
                "service '{service}' dependency '{dependency}' type mismatch: expected {expected:?}, found {found:?}"
            ),
            Self::OwnershipMismatch {
                service,
                dependency,
                requested,
                found,
            } => write!(
                formatter,
                "service '{service}' dependency '{dependency}' ownership mismatch: requested {requested:?}, target lifetime {found:?}"
            ),
            Self::SyncAsyncIncompatibility { path } => {
                write!(
                    formatter,
                    "synchronous dependency chain is incompatible with async: {}",
                    path.join(" -> ")
                )
            }
            Self::Cycle { path } => {
                write!(formatter, "dependency cycle: {}", path.join(" -> "))
            }
        }
    }
}

impl std::error::Error for DependencyGraphError {}

mod validation;

pub(crate) use validation::{validate_indexed, validate_sync_handler_indexed};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_node_eq_compares_every_field() {
        use crate::{DependencyOwnership, DependencyRequest};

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
            generated: true,
        };
        // Each variant differs from `base` in exactly one compared field.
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
        let mut v = base;
        v.generated = false;
        variants.push(v);
        for variant in variants {
            assert_ne!(base, variant);
        }
    }
}
