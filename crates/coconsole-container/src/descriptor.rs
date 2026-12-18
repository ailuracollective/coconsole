//! Service descriptor metadata: inspection-only manual descriptors, the
//! concrete metadata stored in frozen entries, and its inspection view.
//! Generated descriptors and erased invokers live with registration.

use std::any::TypeId;

use crate::identity::ServiceIdentity;
use crate::invocation::Invocation;
use crate::request::DependencyRequest;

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
    use crate::binding::GeneratedBinding;
    use crate::identity::ServiceIdentityRef;
    use crate::registry::frozen::{
        ErasedAsyncServiceInvoker, ErasedInvokers, ErasedServiceInvoker, Registry,
    };
    use crate::registry::registration::GeneratedServiceDescriptor;
    use crate::request::{DependencyKind, DependencyOwnership, DependencyRequest};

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
        ServiceIdentityRef::new("db"),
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

    fn erase_one(_services: &Registry) -> Result<Box<dyn Any>, ErasedInvokeError> {
        Ok(Box::new(1u32))
    }

    fn erase_one_async<'a>(_services: &'a Registry) -> ErasedAsyncFuture<'a> {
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
        assert_eq!(deps[0].kind(), DependencyKind::Required);
        assert_eq!(deps[1].identity().name(), "feature-flag");
        assert_eq!(deps[1].kind(), DependencyKind::Optional);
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
        let plain_invokers = plain.into_parts().1;
        assert!(matches!(plain_invokers, ErasedInvokers::None));
        assert!(plain_invokers.sync().is_none());
        assert!(plain_invokers.asynchronous().is_none());

        let erased = plain.with_erased_invoker(erase_one);
        let erased_invokers = erased.into_parts().1;
        assert!(std::ptr::fn_addr_eq(
            erased_invokers.sync().expect("sync invoker"),
            erase_one as ErasedServiceInvoker,
        ));
        assert!(erased_invokers.asynchronous().is_none());
        let with_async = erased.with_erased_async_invoker(erase_one_async);
        let both = with_async.into_parts().1;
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
        let only_async = async_only.into_parts().1;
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
