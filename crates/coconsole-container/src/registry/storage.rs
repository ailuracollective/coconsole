//! Frozen registry storage: entries, first-wins name index, and the
//! projected declared graph. Lookup and inspection only; resolution state
//! lives on [`crate::registry::frozen::Registry`].

use std::any::TypeId;

use crate::descriptor::DescriptorView;
use crate::identity::ServiceIdentity;
use crate::registry::entries::{Entry, EntryPayload};
use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::graph::{DependencyGraph, DependencyGraphError, GraphAnalysis};
use crate::registry::index::NameIndex;

/// Immutable declared-service storage produced by freezing composition.
pub(crate) struct Storage {
    /// Registered entries in declaration order.
    entries: Vec<Entry>,
    /// First-declaration-wins name index into `entries`.
    by_name: NameIndex,
    /// Projected declared graph and memoized validation.
    graph: GraphAnalysis,
}

impl Storage {
    /// Builds storage after validating the declared graph.
    pub(crate) fn new(entries: Vec<Entry>) -> Result<Self, DependencyGraphError> {
        let by_name = NameIndex::from_entries(
            entries
                .iter()
                .enumerate()
                .map(|(position, entry)| (entry.name, position)),
        );
        let graph = GraphAnalysis::from_entries(&entries);
        graph.validate().map_err(Clone::clone)?;
        Ok(Self {
            entries,
            by_name,
            graph,
        })
    }

    /// Registered entries in declaration order.
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Number of registered keys, including trait bindings.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no service keys are registered.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether the given service or trait key is registered.
    pub(crate) fn contains(&self, name: &str) -> bool {
        self.by_name.get(name).is_some()
    }

    /// Returns the non-generic inspection view for `identity`.
    pub(crate) fn descriptor<T: ?Sized + 'static>(
        &self,
        identity: ServiceIdentity<T>,
    ) -> Result<DescriptorView<'_>, RegistryError> {
        let name = identity.name();
        let EntryPayload::Service { descriptor, .. } = self.lookup(name)? else {
            return Err(RegistryError::TypeMismatch { name });
        };
        if descriptor.type_id != TypeId::of::<T>() {
            return Err(RegistryError::TypeMismatch { name });
        }
        Ok(DescriptorView::new(name, descriptor))
    }

    /// Entry payload by name.
    pub(crate) fn lookup(&self, name: &'static str) -> Result<&EntryPayload, RegistryError> {
        self.by_name
            .get(name)
            .map(|position| &self.entries[position].payload)
            .ok_or(RegistryError::Missing { name })
    }

    /// Projects the frozen declared dependency graph.
    pub(crate) fn dependency_graph(&self) -> &DependencyGraph {
        self.graph.dependency_graph()
    }

    /// Validates the declared dependency graph, returning the memoized error
    /// borrow when invalid.
    pub(crate) fn validate(&self) -> Result<(), &DependencyGraphError> {
        self.graph.validate()
    }

    /// Maps validation failure to [`ResolveError::Graph`].
    pub(crate) fn validate_graph<E>(&self) -> Result<(), ResolveError<E>> {
        self.validate().map_err(|error| ResolveError::Graph {
            error: error.clone(),
        })
    }

    /// Validates the dependencies reachable from a synchronous handler.
    pub(crate) fn validate_sync_handler(
        &self,
        handler: &'static str,
        roots: &[&'static str],
    ) -> Result<(), DependencyGraphError> {
        self.graph.validate_sync_handler(handler, roots)
    }
}
