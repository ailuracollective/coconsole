//! Immutable storage for frozen service declarations.

use std::any::TypeId;

use crate::ServiceIdentity;
use crate::descriptor::DescriptorView;
use crate::registry::entries::{Entry, EntryPayload};
use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::graph::{DependencyGraph, DependencyGraphError, GraphAnalysis};
use crate::registry::index::NameIndex;
use crate::registry::singleton_slot::SingletonSlot;
use crate::registry::singleton_store::SingletonStore;

/// Immutable service registry produced by [`crate::Services::freeze`].
///
/// Storage, lookup, and declared-graph validation live here; resolution
/// lives on the borrowed [`crate::Resolver`] view returned by
/// [`Registry::resolver`].
///
/// ```compile_fail,E0599
/// use coconsole_container::{ConstructorMode, GeneratedServiceDescriptor, ServiceIdentity, ServiceLifetime, Services};
///
/// struct App;
/// fn build() -> App { App }
///
/// let mut services = Services::new();
/// services.register(GeneratedServiceDescriptor::generated(
///     ServiceIdentity::<App>::new("app"),
///     ServiceLifetime::Transient,
///     ConstructorMode::Sync,
///     &[],
///     build as fn() -> App,
/// )).unwrap();
/// let registry = services.freeze().unwrap();
/// let _ = registry.register(GeneratedServiceDescriptor::generated(
///     ServiceIdentity::<App>::new("other"),
///     ServiceLifetime::Transient,
///     ConstructorMode::Sync,
///     &[],
///     build as fn() -> App,
/// ));
/// ```
pub struct Registry {
    /// Registered entries in declaration order.
    pub(crate) entries: Vec<Entry>,
    /// First-declaration-wins name index into `entries`.
    pub(crate) by_name: NameIndex,
    /// Projected declared graph and memoized validation.
    graph: GraphAnalysis,
    /// Singleton cache slots and shared wait coordinator.
    singletons: SingletonStore,
}

/// Entry names for `Registry`'s `Debug` output, streamed without collecting.
struct NamesList<'a>(&'a [Entry]);

impl core::fmt::Debug for NamesList<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_list()
            .entries(self.0.iter().map(|entry| entry.name))
            .finish()
    }
}

impl core::fmt::Debug for Registry {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Registry")
            .field("names", &NamesList(&self.entries))
            .finish()
    }
}

impl Registry {
    /// Builds a frozen registry after validating its declared graph.
    pub(crate) fn new(entries: Vec<Entry>) -> Result<Self, DependencyGraphError> {
        let by_name = NameIndex::from_entries(
            entries
                .iter()
                .enumerate()
                .map(|(position, entry)| (entry.name, position)),
        );
        let graph = GraphAnalysis::from_entries(&entries);
        graph.validate().map_err(Clone::clone)?;
        let singletons = SingletonStore::from_entries(&entries);
        Ok(Self {
            entries,
            by_name,
            graph,
            singletons,
        })
    }

    /// Borrows the resolution view over this registry.
    pub const fn resolver(&self) -> crate::Resolver<'_> {
        crate::Resolver { registry: self }
    }

    /// Number of registered keys, including trait bindings.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no service keys are registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether the given service or trait key is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.by_name.get(name).is_some()
    }

    /// Returns the non-generic inspection view for `identity`.
    ///
    /// A missing key reports [`RegistryError::Missing`]; a trait-binding key
    /// or a service declared for another type reports
    /// [`RegistryError::TypeMismatch`].
    pub fn descriptor<T: ?Sized + 'static>(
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
    pub fn dependency_graph(&self) -> &DependencyGraph {
        self.graph.dependency_graph()
    }

    /// Validates the declared dependency graph, returning the memoized error
    /// borrow when invalid.
    pub fn validate(&self) -> Result<(), &DependencyGraphError> {
        self.graph.validate()
    }

    /// Maps validation failure to [`ResolveError::Graph`].
    pub(crate) fn validate_graph<E>(&self) -> Result<(), ResolveError<E>> {
        self.validate().map_err(|error| ResolveError::Graph {
            error: error.clone(),
        })
    }

    /// Validates the dependencies reachable from a synchronous handler.
    pub fn validate_sync_handler(
        &self,
        handler: &'static str,
        roots: &[&'static str],
    ) -> Result<(), DependencyGraphError> {
        self.graph.validate_sync_handler(handler, roots)
    }

    /// Shared wait coordinator for singleton resolutions.
    pub(crate) fn coordinator(&self) -> &crate::registry::wait_edges::Coordinator {
        self.singletons.coordinator()
    }

    /// Singleton cache slot for one concrete service name.
    pub(crate) fn singleton_slot(&self, name: &str) -> Option<&SingletonSlot> {
        self.singletons.slot(name)
    }
}
