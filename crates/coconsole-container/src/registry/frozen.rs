//! Frozen service registry: storage plus resolution state (singleton cache
//! slots and per-service erased invokers). Erased invoker contracts live
//! beside the registry they receive, keeping storage a leaf.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::descriptor::{DescriptorView, ErasedDescriptor};
use crate::identity::ServiceIdentity;
use crate::invocation::{ErasedAsyncFuture, ErasedInvokeError};
use crate::registry::entries::{BindingEntry, Entry};
use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::graph::{DependencyGraph, DependencyGraphError};
use crate::registry::singleton_slot::SingletonSlot;
use crate::registry::storage::Storage;
use coconsole_runtime::wait_edges::Coordinator;

/// Erased synchronous invocation emitted by a service declaration.
///
/// Boxes the constructed value; failures carry the source where the error
/// type supports it (see [`crate::ErasedConstructorError`]).
#[doc(hidden)]
pub type ErasedServiceInvoker = fn(&Registry) -> Result<Box<dyn Any>, ErasedInvokeError>;

/// Erased asynchronous invocation emitted by an async declaration.
#[doc(hidden)]
pub type ErasedAsyncServiceInvoker = for<'a> fn(&'a Registry) -> ErasedAsyncFuture<'a>;

/// Erased invokers carried by one registered service.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ErasedInvokers {
    sync: Option<ErasedServiceInvoker>,
    asynchronous: Option<ErasedAsyncServiceInvoker>,
}

impl ErasedInvokers {
    /// An empty set of erased invokers, constructible in const contexts.
    pub(crate) const fn empty() -> Self {
        Self {
            sync: None,
            asynchronous: None,
        }
    }

    /// Adds or replaces the synchronous erased invoker.
    pub(crate) const fn with_sync(mut self, invoker: ErasedServiceInvoker) -> Self {
        self.sync = Some(invoker);
        self
    }

    /// Adds or replaces the asynchronous erased invoker.
    pub(crate) const fn with_async(mut self, invoker: ErasedAsyncServiceInvoker) -> Self {
        self.asynchronous = Some(invoker);
        self
    }

    /// The synchronous erased invoker, when attached.
    pub(crate) const fn sync(self) -> Option<ErasedServiceInvoker> {
        self.sync
    }

    /// The asynchronous erased invoker, when attached.
    pub(crate) const fn asynchronous(self) -> Option<ErasedAsyncServiceInvoker> {
        self.asynchronous
    }
}

/// Immutable service registry produced by [`crate::Services::freeze`].
///
/// Storage, lookup, and declared-graph validation live in `Storage`;
/// resolution state (singleton slots and erased invokers) lives here.
/// Resolution itself runs on the borrowed [`crate::Resolver`] view returned
/// by [`Registry::resolver`].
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
    /// Immutable declared-service storage.
    storage: Storage,
    /// Singleton cache slots and shared wait coordinator.
    singletons: SingletonStore,
    /// Per-service erased invokers keyed by the concrete service name.
    invokers: BTreeMap<&'static str, ErasedInvokers>,
    /// Pre-built instance overrides keyed by service or binding name.
    instances: BTreeMap<&'static str, Box<dyn Any + Send + Sync>>,
}

/// Singleton cache slots for every concrete service in one frozen registry.
struct SingletonStore {
    coordinator: Coordinator,
    slots: BTreeMap<&'static str, Box<SingletonSlot>>,
}

impl SingletonStore {
    /// Creates slots for every concrete service entry.
    fn from_entries(entries: &[Entry]) -> Self {
        let coordinator = Coordinator::new();
        let slots = entries
            .iter()
            .filter(|entry| !entry.payload.is_binding())
            .map(|entry| {
                (
                    entry.name,
                    Box::new(SingletonSlot::new_with_coordinator(coordinator.clone())),
                )
            })
            .collect();
        Self { coordinator, slots }
    }

    /// Shared wait-for graph coordinator for this registry.
    fn coordinator(&self) -> &Coordinator {
        &self.coordinator
    }

    /// Singleton slot for one concrete service name.
    fn slot(&self, name: &str) -> Option<&SingletonSlot> {
        self.slots.get(name).map(Box::as_ref)
    }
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
            .field("names", &NamesList(self.storage.entries()))
            .finish()
    }
}

impl Registry {
    /// Builds a frozen registry after validating its declared graph.
    pub(crate) fn new(
        entries: Vec<Entry>,
        invokers: BTreeMap<&'static str, ErasedInvokers>,
        instances: BTreeMap<&'static str, Box<dyn Any + Send + Sync>>,
    ) -> Result<Self, DependencyGraphError> {
        let storage = Storage::new(entries)?;
        let singletons = SingletonStore::from_entries(storage.entries());
        Ok(Self {
            storage,
            singletons,
            invokers,
            instances,
        })
    }

    /// The pre-built shared instance staged for `name`, when its type is `T`.
    pub(crate) fn instance<T: ?Sized + 'static>(&self, name: &'static str) -> Option<Arc<T>> {
        self.instances.get(name)?.downcast_ref::<Arc<T>>().cloned()
    }

    /// Borrows the resolution view over this registry.
    pub const fn resolver(&self) -> crate::registry::resolver::Resolver<'_> {
        crate::registry::resolver::Resolver { registry: self }
    }

    /// Number of registered keys, including trait bindings.
    pub fn len(&self) -> usize {
        self.storage.len()
    }

    /// Whether no service keys are registered.
    pub fn is_empty(&self) -> bool {
        self.storage.is_empty()
    }

    /// Whether the given service or trait key is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.storage.contains(name)
    }

    /// Returns the non-generic inspection view for `identity`.
    pub fn descriptor<T: ?Sized + 'static>(
        &self,
        identity: ServiceIdentity<T>,
    ) -> Result<DescriptorView<'_>, RegistryError> {
        self.storage.descriptor(identity)
    }

    /// Concrete-service payload for `name`, requiring type `T`.
    pub(crate) fn service<T: ?Sized + 'static>(
        &self,
        name: &'static str,
    ) -> Result<(&ErasedDescriptor, &dyn Any), RegistryError> {
        self.storage.service::<T>(name)
    }

    /// Trait-binding payload for `name`.
    pub(crate) fn binding(&self, name: &'static str) -> Result<&BindingEntry, RegistryError> {
        self.storage.binding(name)
    }

    /// Erased invoker contract registered for one concrete service.
    pub(crate) fn invokers(&self, name: &'static str) -> ErasedInvokers {
        self.invokers
            .get(name)
            .copied()
            .unwrap_or(ErasedInvokers::empty())
    }

    /// Projects the frozen declared dependency graph.
    pub fn dependency_graph(&self) -> &DependencyGraph {
        self.storage.dependency_graph()
    }

    /// Validates the declared dependency graph, returning the memoized error
    /// borrow when invalid.
    pub fn validate(&self) -> Result<(), &DependencyGraphError> {
        self.storage.validate()
    }

    /// Maps validation failure to [`ResolveError::Graph`].
    pub(crate) fn validate_graph<E>(&self) -> Result<(), ResolveError<E>> {
        self.storage.validate_graph()
    }

    /// Validates that the dependencies reachable from synchronous roots are
    /// all synchronous.
    pub fn validate_sync_roots(&self, roots: &[&'static str]) -> Result<(), DependencyGraphError> {
        self.storage.validate_sync_roots(roots)
    }

    /// Shared wait coordinator for singleton resolutions.
    pub(crate) fn coordinator(&self) -> &Coordinator {
        self.singletons.coordinator()
    }

    /// Singleton cache slot for one concrete service name.
    pub(crate) fn singleton_slot(&self, name: &str) -> Option<&SingletonSlot> {
        self.singletons.slot(name)
    }
}
