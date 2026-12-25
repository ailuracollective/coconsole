//! Frozen registry storage: entries and the projected declared graph.
//! The graph carries the shared first-wins name index; it projects one
//! node per entry in declaration order, so node positions are entry
//! positions. Lookup and inspection only; resolution state lives on
//! [`crate::registry::frozen::Registry`].

use std::any::{Any, TypeId};

use crate::descriptor::{DescriptorView, ErasedDescriptor};
use crate::identity::ServiceIdentity;
use crate::registry::entries::{BindingEntry, Entry, EntryPayload};
use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::graph::{DependencyGraph, DependencyGraphError, GraphAnalysis};

/// Immutable declared-service storage produced by freezing composition.
pub(crate) struct Storage {
    /// Registered entries in declaration order.
    entries: Vec<Entry>,
    /// Projected declared graph, memoized validation, and the shared
    /// first-wins name index into `entries`.
    graph: GraphAnalysis,
}

impl Storage {
    /// Builds storage after validating the declared graph.
    pub(crate) fn new(entries: Vec<Entry>) -> Result<Self, DependencyGraphError> {
        let graph = GraphAnalysis::from_entries(&entries);
        graph.validate().map_err(Clone::clone)?;
        Ok(Self { entries, graph })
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
        self.graph.position(name).is_some()
    }

    /// Returns the non-generic inspection view for `identity`.
    pub(crate) fn descriptor<T: ?Sized + 'static>(
        &self,
        identity: ServiceIdentity<T>,
    ) -> Result<DescriptorView<'_>, RegistryError> {
        let name = identity.name();
        let (descriptor, _) = self.service::<T>(name)?;
        Ok(DescriptorView::new(name, descriptor))
    }

    /// Concrete-service payload for `name`, requiring the registered
    /// descriptor to have type `T`.
    pub(crate) fn service<T: ?Sized + 'static>(
        &self,
        name: &'static str,
    ) -> Result<(&ErasedDescriptor, &dyn Any), RegistryError> {
        let EntryPayload::Service {
            descriptor,
            invocation,
        } = self.lookup(name)?
        else {
            return Err(RegistryError::TypeMismatch { name });
        };
        if descriptor.type_id != TypeId::of::<T>() {
            return Err(RegistryError::TypeMismatch { name });
        }
        Ok((descriptor, invocation.as_ref()))
    }

    /// Trait-binding payload for `name`.
    pub(crate) fn binding(&self, name: &'static str) -> Result<&BindingEntry, RegistryError> {
        let EntryPayload::Binding(entry) = self.lookup(name)? else {
            return Err(RegistryError::TypeMismatch { name });
        };
        Ok(entry)
    }

    /// Entry payload by name.
    pub(crate) fn lookup(&self, name: &'static str) -> Result<&EntryPayload, RegistryError> {
        self.graph
            .position(name)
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

    /// Validates that the dependencies reachable from synchronous roots are
    /// all synchronous.
    pub(crate) fn validate_sync_roots(
        &self,
        roots: &[&'static str],
    ) -> Result<(), DependencyGraphError> {
        self.graph.validate_sync_roots(roots)
    }
}
