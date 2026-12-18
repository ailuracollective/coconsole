//! Service descriptors: inspection-only manual descriptors and generated
//! descriptors accepted by the service registry.
//!
//! A manual [`ServiceDescriptor`] can be inspected but never registered.
//! Macro-emitted declarations produce a [`GeneratedServiceDescriptor`],
//! which carries the invocation contract and erased invokers needed by the
//! frozen registry. [`ErasedDescriptor`] is the concrete, non-polymorphic
//! metadata stored in frozen entries; its invokers are a closed enum rather
//! than a trait object.

use std::any::TypeId;

use crate::binding::generated::GeneratedBinding;
use crate::invocation::{ErasedAsyncServiceInvoker, ErasedServiceInvoker, Invocation};
use crate::{DependencyRequest, ServiceIdentity};

/// Lifetime of a declared service.
///
/// Transient services are consumed as owned `T`; singleton services are
/// shared as `Arc<T>`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ServiceLifetime {
    /// A new owned instance is constructed for each resolution.
    Transient,
    /// One shared instance is constructed lazily and reused after success.
    Singleton,
}

/// Construction mode declared by a service constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ConstructorMode {
    /// The constructor runs synchronously.
    Sync,
    /// The constructor is asynchronous. Polling/execution is external.
    Async,
}

/// Whether a dependency must be present for resolution to succeed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum DependencyKind {
    /// Resolution fails when the dependency is absent.
    Required,
    /// Resolution returns `None` only when the dependency is absent.
    Optional,
}

/// Inspection-only descriptor for a declared service.
///
/// Built by [`ServiceDescriptor::new`] for inspection; it cannot be passed
/// to [`crate::Services::register`], which accepts only generated
/// descriptors. The descriptor is inspectable without executing constructor
/// code; the invocation contract is opaque and type-checked at the
/// declaration site.
pub struct ServiceDescriptor<T: ?Sized, I> {
    /// Declared service identity.
    pub(crate) identity: ServiceIdentity<T>,
    /// Declared lifetime (transient or singleton).
    pub(crate) lifetime: ServiceLifetime,
    /// Declared constructor mode (sync or async).
    pub(crate) constructor_mode: ConstructorMode,
    /// Ordered dependency requests as declared.
    pub(crate) dependencies: &'static [DependencyRequest],
    /// Opaque invocation contract (not executable through this type).
    pub(crate) invocation: Invocation<I>,
}

impl<T: ?Sized, I: core::fmt::Debug> core::fmt::Debug for ServiceDescriptor<T, I> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("ServiceDescriptor")
            .field("identity", &self.identity)
            .field("lifetime", &self.lifetime)
            .field("constructor_mode", &self.constructor_mode)
            .field("dependencies", &self.dependencies)
            .field("invocation", &self.invocation)
            .finish()
    }
}

impl<T: ?Sized, I: Copy> Copy for ServiceDescriptor<T, I> {}

impl<T: ?Sized, I: Clone> Clone for ServiceDescriptor<T, I> {
    fn clone(&self) -> Self {
        Self {
            identity: self.identity,
            lifetime: self.lifetime,
            constructor_mode: self.constructor_mode,
            dependencies: self.dependencies,
            invocation: self.invocation.clone(),
        }
    }
}

impl<T: ?Sized, I> ServiceDescriptor<T, I> {
    /// Creates an inspection-only manual descriptor.
    ///
    /// A manual descriptor is not accepted by registration; generated
    /// descriptors are the only registrable type:
    ///
    /// ```compile_fail,E0308
    /// use coconsole_container::{ConstructorMode, ServiceDescriptor, ServiceIdentity, ServiceLifetime, Services};
    ///
    /// struct App;
    /// fn build() -> App { App }
    ///
    /// let manual = ServiceDescriptor::new(
    ///     ServiceIdentity::<App>::new("app"),
    ///     ServiceLifetime::Transient,
    ///     ConstructorMode::Sync,
    ///     &[],
    ///     build as fn() -> App,
    /// );
    /// let mut services = Services::new();
    /// services.register(manual).unwrap();
    /// ```
    pub const fn new(
        identity: ServiceIdentity<T>,
        lifetime: ServiceLifetime,
        constructor_mode: ConstructorMode,
        dependencies: &'static [DependencyRequest],
        invocation: I,
    ) -> Self {
        Self {
            identity,
            lifetime,
            constructor_mode,
            dependencies,
            invocation: Invocation::new(invocation),
        }
    }

    /// The declared service identity.
    pub const fn identity(&self) -> ServiceIdentity<T> {
        self.identity
    }

    /// The declared lifetime.
    pub const fn lifetime(&self) -> ServiceLifetime {
        self.lifetime
    }

    /// The declared constructor mode.
    pub const fn constructor_mode(&self) -> ConstructorMode {
        self.constructor_mode
    }

    /// Ordered dependency requests as declared by the constructor.
    pub const fn dependencies(&self) -> &'static [DependencyRequest] {
        self.dependencies
    }

    /// The opaque invocation contract.
    pub const fn invocation(&self) -> &Invocation<I> {
        &self.invocation
    }
}

/// Macro-emitted descriptor accepted by service registration and replacement.
///
/// Producers are declaration macros through `generated(...)` plus the
/// `with_*` builder methods; manual construction through
/// [`ServiceDescriptor::new`] cannot reach this type.
pub struct GeneratedServiceDescriptor<T: ?Sized, I> {
    /// Core descriptor metadata and typed invocation contract.
    descriptor: ServiceDescriptor<T, I>,
    /// Generated trait bindings published by this entry.
    bindings: &'static [GeneratedBinding],
    /// Erased invokers attached by the declaration macro.
    invokers: ErasedInvokers,
}

impl<T: ?Sized, I: core::fmt::Debug> core::fmt::Debug for GeneratedServiceDescriptor<T, I> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("GeneratedServiceDescriptor")
            .field("identity", &self.descriptor.identity)
            .field("lifetime", &self.descriptor.lifetime)
            .field("constructor_mode", &self.descriptor.constructor_mode)
            .field("dependencies", &self.descriptor.dependencies)
            .field("invocation", &self.descriptor.invocation)
            .field("bindings", &self.bindings)
            .field("invokers", &self.invokers)
            .finish()
    }
}

impl<T: ?Sized, I: Copy> Copy for GeneratedServiceDescriptor<T, I> {}

impl<T: ?Sized, I: Clone> Clone for GeneratedServiceDescriptor<T, I> {
    fn clone(&self) -> Self {
        Self {
            descriptor: self.descriptor.clone(),
            bindings: self.bindings,
            invokers: self.invokers,
        }
    }
}

impl<T: ?Sized, I> GeneratedServiceDescriptor<T, I> {
    /// Creates a generated descriptor with no erased invokers or bindings.
    #[doc(hidden)]
    pub const fn generated(
        identity: ServiceIdentity<T>,
        lifetime: ServiceLifetime,
        constructor_mode: ConstructorMode,
        dependencies: &'static [DependencyRequest],
        invocation: I,
    ) -> Self {
        Self {
            descriptor: ServiceDescriptor::new(
                identity,
                lifetime,
                constructor_mode,
                dependencies,
                invocation,
            ),
            bindings: &[],
            invokers: ErasedInvokers::None,
        }
    }

    /// Attaches the erased synchronous invoker emitted by a declaration.
    #[doc(hidden)]
    pub const fn with_erased_invoker(mut self, invoker: ErasedServiceInvoker) -> Self {
        self.invokers = self.invokers.with_sync(invoker);
        self
    }

    /// Attaches the erased asynchronous invoker emitted by an async declaration.
    #[doc(hidden)]
    pub const fn with_erased_async_invoker(mut self, invoker: ErasedAsyncServiceInvoker) -> Self {
        self.invokers = self.invokers.with_async(invoker);
        self
    }

    /// Attaches only the trait views emitted by a singleton declaration.
    #[doc(hidden)]
    pub const fn with_generated_bindings(mut self, bindings: &'static [GeneratedBinding]) -> Self {
        self.bindings = bindings;
        self
    }

    /// The declared service identity.
    pub const fn identity(&self) -> ServiceIdentity<T> {
        self.descriptor.identity()
    }

    /// The declared lifetime.
    pub const fn lifetime(&self) -> ServiceLifetime {
        self.descriptor.lifetime()
    }

    /// The declared constructor mode.
    pub const fn constructor_mode(&self) -> ConstructorMode {
        self.descriptor.constructor_mode()
    }

    /// Ordered dependency requests as declared by the constructor.
    pub const fn dependencies(&self) -> &'static [DependencyRequest] {
        self.descriptor.dependencies()
    }

    /// The opaque invocation contract.
    pub const fn invocation(&self) -> &Invocation<I> {
        self.descriptor.invocation()
    }

    /// Generated trait bindings published by this declaration.
    pub(crate) const fn bindings(&self) -> &'static [GeneratedBinding] {
        self.bindings
    }

    /// Erased invoker contract attached to this descriptor.
    pub(crate) const fn invokers(&self) -> ErasedInvokers {
        self.invokers
    }

    /// Consumes the generated descriptor into the registry's concrete
    /// metadata projection and typed invocation contract.
    pub(crate) fn into_parts(self) -> (ErasedDescriptor, Invocation<I>)
    where
        T: 'static,
    {
        let ServiceDescriptor {
            lifetime,
            constructor_mode,
            dependencies,
            invocation,
            ..
        } = self.descriptor;
        (
            ErasedDescriptor {
                type_id: TypeId::of::<T>(),
                lifetime,
                constructor_mode,
                dependencies,
                invokers: self.invokers,
            },
            invocation,
        )
    }
}

/// Closed set of erased invokers carried by a generated descriptor.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ErasedInvokers {
    /// No erased invoker attached.
    None,
    /// Synchronous erased invoker only.
    Sync(ErasedServiceInvoker),
    /// Asynchronous erased invoker only.
    Async(ErasedAsyncServiceInvoker),
    /// Both synchronous and asynchronous erased invokers.
    Both {
        /// Synchronous erased invoker.
        sync: ErasedServiceInvoker,
        /// Asynchronous erased invoker.
        asynchronous: ErasedAsyncServiceInvoker,
    },
}

impl ErasedInvokers {
    /// Adds or replaces the synchronous erased invoker.
    pub(crate) const fn with_sync(self, invoker: ErasedServiceInvoker) -> Self {
        match self {
            Self::Async(asynchronous) | Self::Both { asynchronous, .. } => Self::Both {
                sync: invoker,
                asynchronous,
            },
            Self::None | Self::Sync(_) => Self::Sync(invoker),
        }
    }

    /// Adds or replaces the asynchronous erased invoker.
    pub(crate) const fn with_async(self, invoker: ErasedAsyncServiceInvoker) -> Self {
        match self {
            Self::Sync(sync) | Self::Both { sync, .. } => Self::Both {
                sync,
                asynchronous: invoker,
            },
            Self::None | Self::Async(_) => Self::Async(invoker),
        }
    }

    /// The synchronous erased invoker, when attached.
    pub(crate) const fn sync(self) -> Option<ErasedServiceInvoker> {
        match self {
            Self::Sync(sync) | Self::Both { sync, .. } => Some(sync),
            Self::None | Self::Async(_) => None,
        }
    }

    /// The asynchronous erased invoker, when attached.
    pub(crate) const fn asynchronous(self) -> Option<ErasedAsyncServiceInvoker> {
        match self {
            Self::Async(asynchronous) | Self::Both { asynchronous, .. } => Some(asynchronous),
            Self::None | Self::Sync(_) => None,
        }
    }
}

/// Concrete metadata stored by a frozen service entry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ErasedDescriptor {
    /// Type identity of the declared service.
    pub(crate) type_id: TypeId,
    /// Declared lifetime.
    pub(crate) lifetime: ServiceLifetime,
    /// Declared constructor mode.
    pub(crate) constructor_mode: ConstructorMode,
    /// Ordered dependency requests as declared.
    pub(crate) dependencies: &'static [DependencyRequest],
    /// Erased invokers attached by the declaration macro.
    pub(crate) invokers: ErasedInvokers,
}

/// Public, non-generic inspection view of one registered service descriptor.
#[derive(Clone, Copy, Debug)]
pub struct DescriptorView<'a> {
    /// Stable declared service name.
    name: &'static str,
    /// Concrete frozen metadata backing the view.
    descriptor: &'a ErasedDescriptor,
}

impl<'a> DescriptorView<'a> {
    /// Creates a view over one frozen entry's metadata.
    pub(crate) const fn new(name: &'static str, descriptor: &'a ErasedDescriptor) -> Self {
        Self { name, descriptor }
    }

    /// Stable declared service name.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Type identity of the declared service.
    pub const fn type_id(&self) -> TypeId {
        self.descriptor.type_id
    }

    /// Declared lifetime.
    pub const fn lifetime(&self) -> ServiceLifetime {
        self.descriptor.lifetime
    }

    /// Declared constructor mode.
    pub const fn constructor_mode(&self) -> ConstructorMode {
        self.descriptor.constructor_mode
    }

    /// Ordered dependency requests as declared.
    pub const fn dependencies(&self) -> &'static [DependencyRequest] {
        self.descriptor.dependencies
    }
}

#[cfg(test)]
mod tests {
    use std::any::{Any, TypeId};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::__macro_support::{
        ErasedAsyncFuture, ErasedInvokeError, erase_binding_none, generated_binding,
    };
    use crate::DependencyRequest;
    use crate::binding::generated::GeneratedBinding;
    use crate::request::DependencyOwnership;

    use super::*;

    struct Database {
        _name: &'static str,
    }

    struct Cache {
        _db: Database,
    }

    static SYNC_CTOR_CALLS: AtomicUsize = AtomicUsize::new(0);
    static ASYNC_CTOR_CALLS: AtomicUsize = AtomicUsize::new(0);

    fn build_database() -> Database {
        SYNC_CTOR_CALLS.fetch_add(1, Ordering::Relaxed);
        Database { _name: "db" }
    }

    async fn build_cache(_db: Database) -> Arc<Cache> {
        ASYNC_CTOR_CALLS.fetch_add(1, Ordering::Relaxed);
        Arc::new(Cache {
            _db: Database { _name: "db" },
        })
    }

    const NO_DEPS: &[DependencyRequest] = &[];

    const ONE_DEP: &[DependencyRequest] = &[DependencyRequest::required_typed(
        crate::ServiceIdentityRef::new("db"),
        TypeId::of::<u32>(),
        DependencyOwnership::Owned,
    )];

    fn build_one() -> u32 {
        1
    }

    fn manual(
        name: &'static str,
        lifetime: ServiceLifetime,
        mode: ConstructorMode,
        deps: &'static [DependencyRequest],
        invocation: fn() -> u32,
    ) -> ServiceDescriptor<u32, fn() -> u32> {
        ServiceDescriptor::new(ServiceIdentity::new(name), lifetime, mode, deps, invocation)
    }

    fn generated(
        name: &'static str,
        lifetime: ServiceLifetime,
        mode: ConstructorMode,
        deps: &'static [DependencyRequest],
        invocation: fn() -> u32,
    ) -> GeneratedServiceDescriptor<u32, fn() -> u32> {
        GeneratedServiceDescriptor::generated(
            ServiceIdentity::new(name),
            lifetime,
            mode,
            deps,
            invocation,
        )
    }

    fn erase_one(_services: &crate::Registry) -> Result<Box<dyn Any>, ErasedInvokeError> {
        Ok(Box::new(1u32))
    }

    fn erase_one_async<'a>(_services: &'a crate::Registry) -> ErasedAsyncFuture<'a> {
        Box::pin(async move { Ok(Box::new(1u32) as Box<dyn Any>) })
    }

    #[test]
    fn manual_and_generated_descriptors_are_inspectable_without_constructing() {
        let database = ServiceDescriptor::new(
            ServiceIdentity::<Database>::new("database"),
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_database as fn() -> Database,
        );
        assert_eq!(database.identity().name(), "database");
        assert_eq!(database.lifetime(), ServiceLifetime::Transient);
        assert_eq!(database.constructor_mode(), ConstructorMode::Sync);
        assert!(database.dependencies().is_empty());
        assert_eq!(SYNC_CTOR_CALLS.load(Ordering::Relaxed), 0);
        let _invocation = database.invocation();
        assert_eq!(SYNC_CTOR_CALLS.load(Ordering::Relaxed), 0);

        const CACHE_ID: ServiceIdentity<Arc<Cache>> = ServiceIdentity::new("cache");
        const CACHE_DEPS: &[DependencyRequest] = &[
            DependencyRequest::required_typed(
                ServiceIdentity::<Database>::new("db").as_ref(),
                TypeId::of::<Database>(),
                DependencyOwnership::Owned,
            ),
            DependencyRequest::optional_typed(
                ServiceIdentity::<String>::new("feature-flag").as_ref(),
                TypeId::of::<String>(),
                DependencyOwnership::Owned,
            ),
        ];
        let generated = GeneratedServiceDescriptor::generated(
            CACHE_ID,
            ServiceLifetime::Singleton,
            ConstructorMode::Async,
            CACHE_DEPS,
            |db| std::future::ready(Arc::new(Cache { _db: db })),
        );
        assert_eq!(generated.identity().name(), "cache");
        assert_eq!(generated.lifetime(), ServiceLifetime::Singleton);
        assert_eq!(generated.constructor_mode(), ConstructorMode::Async);
        let deps = generated.dependencies();
        assert_eq!(deps.len(), 2);
        assert_eq!(deps[0].identity().name(), "db");
        assert_eq!(deps[0].kind(), crate::DependencyKind::Required);
        assert_eq!(deps[1].identity().name(), "feature-flag");
        assert_eq!(deps[1].kind(), crate::DependencyKind::Optional);
        let _invocation = generated.invocation();
        assert_eq!(ASYNC_CTOR_CALLS.load(Ordering::Relaxed), 0);
        let _ = build_cache;
    }

    #[test]
    fn descriptor_debug_names_type_and_fields() {
        let generated = generated(
            "svc",
            ServiceLifetime::Singleton,
            ConstructorMode::Sync,
            ONE_DEP,
            build_one,
        );
        let debug = format!("{generated:?}");
        assert!(debug.contains("GeneratedServiceDescriptor"), "{debug}");
        assert!(debug.contains("svc"), "{debug}");

        let manual = manual(
            "svc",
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one,
        );
        let debug = format!("{manual:?}");
        assert!(debug.contains("ServiceDescriptor"), "{debug}");
        assert!(debug.contains("Transient"), "{debug}");
    }

    #[test]
    fn erased_invokers_close_over_sync_and_async_attachment() {
        let plain = generated(
            "svc",
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one,
        );
        let plain_invokers = plain.into_parts().0.invokers;
        assert!(matches!(plain_invokers, ErasedInvokers::None));
        assert!(plain_invokers.sync().is_none());
        assert!(plain_invokers.asynchronous().is_none());

        let erased = plain.with_erased_invoker(erase_one);
        let erased_invokers = erased.into_parts().0.invokers;
        assert!(std::ptr::fn_addr_eq(
            erased_invokers.sync().expect("sync invoker"),
            erase_one as ErasedServiceInvoker,
        ));
        assert!(erased_invokers.asynchronous().is_none());
        let with_async = erased.with_erased_async_invoker(erase_one_async);
        let both = with_async.into_parts().0.invokers;
        assert!(std::ptr::fn_addr_eq(
            both.sync().expect("sync invoker"),
            erase_one as ErasedServiceInvoker,
        ));
        assert!(std::ptr::fn_addr_eq(
            both.asynchronous().expect("async invoker"),
            erase_one_async as ErasedAsyncServiceInvoker,
        ));
        let async_only = generated(
            "svc",
            ServiceLifetime::Singleton,
            ConstructorMode::Async,
            NO_DEPS,
            build_one,
        )
        .with_erased_async_invoker(erase_one_async);
        let only_async = async_only.into_parts().0.invokers;
        assert!(only_async.sync().is_none());
        assert!(std::ptr::fn_addr_eq(
            only_async.asynchronous().expect("async invoker"),
            erase_one_async as ErasedAsyncServiceInvoker,
        ));
    }

    #[test]
    fn generated_bindings_are_carried_by_the_generated_descriptor() {
        let binding = generated_binding("reader", "svc", TypeId::of::<u32>(), erase_binding_none);
        let bindings: &'static [GeneratedBinding] = Box::leak(Box::new([binding]));
        let descriptor = generated(
            "svc",
            ServiceLifetime::Singleton,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one,
        )
        .with_generated_bindings(bindings);
        assert_eq!(descriptor.bindings().len(), 1);
        assert_eq!(descriptor.bindings()[0].name(), "reader");
    }

    #[test]
    fn build_manual_descriptor_is_copy_when_invocation_is() {
        let original = manual(
            "svc",
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one,
        );
        let copied = original;
        assert_eq!(copied.identity().name(), original.identity().name());
    }
}
