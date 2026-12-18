//! Declared-graph validation over projected nodes: cycle detection and
//! sync-handler mode checks. Projection from frozen entries and the
//! Frozen-registry validation entry points live with the registry
//! (`registry::frozen`); this module owns the graph algorithms.

use std::any::TypeId;

use crate::descriptor::{ConstructorMode, ServiceLifetime};
use crate::registry::index::NameIndex;
use crate::request::{DependencyKind, DependencyOwnership, UnknownDependency};

use super::error::DependencyGraphError;
use super::node::{DependencyGraph, DependencyNode, build_node_index};

/// Node registered under `name`, if any. First duplicate names win through
/// the shared `NameIndex` policy.
fn node_at<'a>(
    nodes: &'a [DependencyNode],
    index: &NameIndex,
    name: &str,
) -> Option<&'a DependencyNode> {
    index.get(name).map(|position| &nodes[position])
}

/// Index position of `name` (first registration wins, as in `node_at`).
/// Callers pass names drawn from the indexed nodes or their resolved
/// successors, so the position always exists.
fn position(index: &NameIndex, name: &str) -> usize {
    index
        .get(name)
        .expect("node names are indexed by NameIndex")
}

/// Registered successors of `node`, iterated without collecting them:
/// declared dependency targets in order, then the concrete binding
/// target, if any. Unregistered targets are skipped, as before.
fn successors<'a>(
    node: &'a DependencyNode,
    nodes: &'a [DependencyNode],
    index: &'a NameIndex,
) -> impl Iterator<Item = &'a DependencyNode> + 'a {
    node.dependencies
        .iter()
        .filter_map(move |dep| node_at(nodes, index, dep.identity().name()))
        .chain(
            node.binding_target
                .and_then(|name| node_at(nodes, index, name)),
        )
}

impl DependencyGraph {
    /// Validates the declared graph without constructing services.
    pub fn validate(&self) -> Result<(), DependencyGraphError> {
        let nodes = self.nodes();
        let index = build_node_index(nodes);
        let reachable = sync_async_reachable(nodes, &index);
        validate_indexed(nodes, &index, &reachable)
    }

    /// Validates the dependencies reachable from a synchronous handler
    /// without constructing services.
    ///
    /// Each root is one injected handler dependency identity, examined in
    /// declaration order. A root whose registered constructor is async, or
    /// a sync dependency chain from a root to an async service (following
    /// binding targets), is rejected with the handler name prepended to
    /// the dependency path. Roots with no registered node are left to
    /// resolution, which reports the missing registration.
    pub fn validate_sync_handler(
        &self,
        handler: &'static str,
        roots: &[&'static str],
    ) -> Result<(), DependencyGraphError> {
        let nodes = self.nodes();
        let index = build_node_index(nodes);
        let reachable = sync_async_reachable(nodes, &index);
        validate_sync_handler_indexed(handler, roots, nodes, &index, &reachable)
    }
}

/// Graph validation over an explicit name index, so a caller retaining
/// one immutable graph builds the index only once.
pub(crate) fn validate_indexed(
    nodes: &[DependencyNode],
    index: &NameIndex,
    reachable: &[bool],
) -> Result<(), DependencyGraphError> {
    for node in nodes {
        for dep in node.dependencies {
            let target_name = dep.identity().name();
            let Some(target) = node_at(nodes, index, target_name) else {
                if dep.kind() == DependencyKind::Required {
                    return Err(DependencyGraphError::MissingRequired {
                        service: node.name,
                        dependency: target_name,
                    });
                }
                continue;
            };

            let legacy_unknown = dep.ownership() == DependencyOwnership::Unknown
                && dep.type_id() == TypeId::of::<UnknownDependency>();
            if !legacy_unknown && dep.type_id() != target.type_id {
                return Err(DependencyGraphError::TypeMismatch {
                    service: node.name,
                    dependency: target_name,
                    expected: dep.type_id(),
                    found: target.type_id,
                });
            }

            let expected = match dep.ownership() {
                DependencyOwnership::Shared => Some(ServiceLifetime::Singleton),
                DependencyOwnership::Owned => Some(ServiceLifetime::Transient),
                DependencyOwnership::Unknown => None,
            };
            if let Some(expected) = expected
                && target.lifetime != expected
            {
                return Err(DependencyGraphError::OwnershipMismatch {
                    service: node.name,
                    dependency: target_name,
                    requested: dep.ownership(),
                    found: target.lifetime,
                });
            }
        }
    }

    for (root_pos, root) in nodes.iter().enumerate() {
        if root.constructor_mode != ConstructorMode::Sync || !reachable[root_pos] {
            continue;
        }
        if let Some(path) = sync_async_path(root, root_pos, nodes, index, reachable) {
            return Err(DependencyGraphError::SyncAsyncIncompatibility { path });
        }
    }

    if let Some(path) = declared_cycle_path(nodes, index) {
        return Err(DependencyGraphError::Cycle { path });
    }

    Ok(())
}

pub(crate) fn validate_sync_handler_indexed(
    handler: &'static str,
    roots: &[&'static str],
    nodes: &[DependencyNode],
    index: &NameIndex,
    reachable: &[bool],
) -> Result<(), DependencyGraphError> {
    for root_name in roots {
        let Some(root) = node_at(nodes, index, root_name) else {
            continue;
        };
        if root.constructor_mode == ConstructorMode::Async {
            return Err(DependencyGraphError::SyncAsyncIncompatibility {
                path: vec![handler, root.name],
            });
        }
        let root_pos = position(index, root.name);
        if !reachable[root_pos] {
            continue;
        }
        if let Some(mut path) = sync_async_path(root, root_pos, nodes, index, reachable) {
            let mut handler_path = Vec::with_capacity(path.len() + 1);
            handler_path.push(handler);
            handler_path.append(&mut path);
            return Err(DependencyGraphError::SyncAsyncIncompatibility { path: handler_path });
        }
    }

    Ok(())
}

/// Positions of sync nodes that can reach an async node through
/// sync-only edges — exactly the paths `sync_async_path` searches.
/// Computed once per validation by reverse propagation from async
/// edges, so a clean graph costs one O(V+E) pass instead of a fresh
/// DFS allocation set per root.
pub(super) fn sync_async_reachable(nodes: &[DependencyNode], index: &NameIndex) -> Vec<bool> {
    let mut reachable = vec![false; nodes.len()];
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut queue: Vec<usize> = Vec::new();
    for (pos, node) in nodes.iter().enumerate() {
        for target in successors(node, nodes, index) {
            let target_pos = position(index, target.name);
            predecessors[target_pos].push(pos);
            if node.constructor_mode == ConstructorMode::Sync
                && target.constructor_mode == ConstructorMode::Async
                && !reachable[pos]
            {
                reachable[pos] = true;
                queue.push(pos);
            }
        }
    }
    while let Some(pos) = queue.pop() {
        for &pred in &predecessors[pos] {
            if nodes[pred].constructor_mode == ConstructorMode::Sync && !reachable[pred] {
                reachable[pred] = true;
                queue.push(pred);
            }
        }
    }
    reachable
}

/// First declared path from `root` to a non-sync node, if any.
/// `reachable` (see `sync_async_reachable`) prunes sync subtrees that
/// cannot reach an async node; pruning cannot change the first hit,
/// because dead subtrees contain no async node by definition. The
/// visited set is keyed by index position, which is in bijection
/// with node names, matching the name-keyed set it replaces.
fn sync_async_path(
    root: &DependencyNode,
    root_pos: usize,
    nodes: &[DependencyNode],
    index: &NameIndex,
    reachable: &[bool],
) -> Option<Vec<&'static str>> {
    if !reachable[root_pos] {
        return None;
    }
    fn dfs(
        current: &DependencyNode,
        nodes: &[DependencyNode],
        index: &NameIndex,
        reachable: &[bool],
        visited: &mut [bool],
        path: &mut Vec<&'static str>,
    ) -> bool {
        let mark = position(index, current.name);
        if visited[mark] {
            return false;
        }
        visited[mark] = true;
        for target in successors(current, nodes, index) {
            if target.constructor_mode == ConstructorMode::Async {
                path.push(target.name);
                return true;
            }
            if target.constructor_mode == ConstructorMode::Sync
                && reachable[position(index, target.name)]
            {
                path.push(target.name);
                if dfs(target, nodes, index, reachable, visited, path) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }

    let mut visited = vec![false; nodes.len()];
    let mut path = vec![root.name];
    if dfs(root, nodes, index, reachable, &mut visited, &mut path) {
        Some(path)
    } else {
        None
    }
}

/// First declared cycle through the node edges, as a name path, if any.
fn declared_cycle_path(nodes: &[DependencyNode], index: &NameIndex) -> Option<Vec<&'static str>> {
    // 0 = unvisited, 1 = visiting, 2 = done, by index position.
    let mut color: Vec<u8> = vec![0; nodes.len()];
    let mut stack: Vec<&'static str> = Vec::new();

    fn dfs(
        current: &'static str,
        nodes: &[DependencyNode],
        index: &NameIndex,
        color: &mut [u8],
        stack: &mut Vec<&'static str>,
    ) -> Option<Vec<&'static str>> {
        color[position(index, current)] = 1;
        stack.push(current);
        if let Some(node) = node_at(nodes, index, current) {
            for target_node in successors(node, nodes, index) {
                let target = target_node.name;
                match color[position(index, target)] {
                    0 => {
                        if let Some(cycle) = dfs(target, nodes, index, color, stack) {
                            return Some(cycle);
                        }
                    }
                    1 => {
                        // Invariant: color 1 is set only on DFS entry,
                        // where the node is pushed onto the stack.
                        let idx = stack
                            .iter()
                            .position(|&n| n == target)
                            .expect("a visiting node is on the DFS stack");
                        let mut cycle = stack[idx..].to_vec();
                        cycle.push(target);
                        return Some(cycle);
                    }
                    _ => {}
                }
            }
        }
        stack.pop();
        color[position(index, current)] = 2;
        None
    }

    for key in index.keys() {
        if color[position(index, key)] == 0
            && let Some(cycle) = dfs(key, nodes, index, &mut color, &mut stack)
        {
            return Some(cycle);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::entries::EntryKind;
    use crate::request::DependencyRequest;

    fn node(
        name: &'static str,
        dependencies: &'static [DependencyRequest],
        binding_target: Option<&'static str>,
    ) -> DependencyNode {
        DependencyNode {
            name,
            type_id: TypeId::of::<u32>(),
            kind: EntryKind::Binding,
            lifetime: ServiceLifetime::Singleton,
            constructor_mode: ConstructorMode::Sync,
            dependencies,
            binding_target,
        }
    }

    #[test]
    fn declared_cycles_through_both_edge_kinds_are_reported() {
        // Binding edges.
        let binding_cycle = [node("a", &[], Some("b")), node("b", &[], Some("a"))];
        assert_eq!(
            declared_cycle_path(&binding_cycle, &build_node_index(&binding_cycle)),
            Some(vec!["a", "b", "a"])
        );

        // Declared dependency edges.
        const A_DEPS: &[DependencyRequest] = &[DependencyRequest::required_typed(
            crate::ServiceIdentityRef::new("b"),
            TypeId::of::<u32>(),
            crate::DependencyOwnership::Shared,
        )];
        const B_DEPS: &[DependencyRequest] = &[DependencyRequest::required_typed(
            crate::ServiceIdentityRef::new("a"),
            TypeId::of::<u32>(),
            crate::DependencyOwnership::Shared,
        )];
        let declared_cycle = [node("a", A_DEPS, None), node("b", B_DEPS, None)];
        assert_eq!(
            declared_cycle_path(&declared_cycle, &build_node_index(&declared_cycle)),
            Some(vec!["a", "b", "a"])
        );
    }
}
