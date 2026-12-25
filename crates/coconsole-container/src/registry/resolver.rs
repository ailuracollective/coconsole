//! Borrowed resolution view over a frozen [`Registry`].
//!
//! Synchronous resolution lives here; asynchronous and trait-binding
//! resolution are implemented in sibling modules on the same `Resolver`.

use std::sync::Arc;

use crate::binding::TraitResolveError;
use crate::descriptor::{ConstructorMode, ErasedDescriptor, ServiceLifetime};
use crate::erased_error::ErasedConstructorError;
use crate::identity::ServiceIdentity;
use crate::invocation::ErasedInvokeError;
use crate::invocation::Invocation;
use crate::registry::entries::BindingEntry;
use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::frozen::{ErasedInvokers, Registry};
use crate::registry::singleton_slot::resolve_singleton_cached;
use crate::registry::traits::{AsyncTransientConstructor, SyncTransientConstructor};
use coconsole_runtime::wait_edges::ResolutionDepthGuard;

/// Resolution view borrowed from a frozen [`Registry`].
#[derive(Clone, Copy, Debug)]
pub struct Resolver<'a> {
    pub(crate) registry: &'a Registry,
}

impl<'a> Resolver<'a> {
    /// Borrows the underlying registry.
    pub const fn registry(&self) -> &Registry {
        self.registry
    }

    /// A published singleton instance, when one is already cached.
    pub(super) fn cached_instance<T: ?Sized + 'static>(
        &self,
        name: &'static str,
    ) -> Option<Arc<T>> {
        self.registry.instance::<T>(name)
    }

    /// The singleton slot for a declared concrete service.
    pub(super) fn expect_singleton_slot(
        &self,
        name: &'static str,
    ) -> &'a crate::registry::singleton_slot::SingletonSlot {
        self.registry
            .singleton_slot(name)
            .expect("every concrete service has a singleton slot")
    }

    /// Shared synchronous start: bound the resolution depth, validate the
    /// declared graph, and hand back the depth guard.
    pub(super) fn begin_resolution<E>(
        self,
        name: &'static str,
    ) -> Result<ResolutionDepthGuard, ResolveError<E>> {
        let guard = enter_resolution(name)?;
        self.registry.validate_graph()?;
        Ok(guard)
    }

    /// Shared shape validation for one concrete descriptor.
    fn check_shape(
        name: &'static str,
        descriptor: &ErasedDescriptor,
        lifetime: ServiceLifetime,
        require_sync: bool,
    ) -> Result<(), RegistryError> {
        if descriptor.lifetime != lifetime {
            return Err(RegistryError::LifetimeMismatch {
                name,
                found: descriptor.lifetime,
            });
        }
        if require_sync && descriptor.constructor_mode != ConstructorMode::Sync {
            return Err(RegistryError::ModeMismatch {
                name,
                found: descriptor.constructor_mode,
            });
        }
        Ok(())
    }

    /// Shared prepared lookup for typed resolution.
    pub(super) fn prepare_typed<T: 'static, I: 'static, E>(
        self,
        identity: ServiceIdentity<T>,
        lifetime: ServiceLifetime,
        require_sync: bool,
    ) -> Result<&'a Invocation<I>, ResolveError<E>> {
        let registry = self.registry;
        let name = identity.name();
        let (descriptor, invocation) = registry.service::<T>(name)?;
        let invocation = invocation
            .downcast_ref::<Invocation<I>>()
            .ok_or(RegistryError::TypeMismatch { name })?;
        Self::check_shape(name, descriptor, lifetime, require_sync)?;
        Ok(invocation)
    }

    /// Prepared typed singleton lookup plus its cache slot.
    pub(super) fn prepare_typed_singleton<T: 'static, I: 'static, E>(
        self,
        identity: ServiceIdentity<T>,
        require_sync: bool,
    ) -> Result<
        (
            &'a Invocation<I>,
            &'a crate::registry::singleton_slot::SingletonSlot,
        ),
        ResolveError<E>,
    > {
        let name = identity.name();
        let invocation =
            self.prepare_typed::<T, I, E>(identity, ServiceLifetime::Singleton, require_sync)?;
        Ok((invocation, self.expect_singleton_slot(name)))
    }

    /// Shared prepared lookup for erased resolution.
    pub(super) fn prepare_erased<T: 'static>(
        self,
        identity: ServiceIdentity<T>,
        lifetime: ServiceLifetime,
        asynchronous: bool,
    ) -> Result<ErasedInvokers, ResolveError<ErasedConstructorError>> {
        let registry = self.registry;
        let name = identity.name();
        let (descriptor, _) = registry.service::<T>(name)?;
        Self::check_shape(name, descriptor, lifetime, !asynchronous)?;
        let invokers = registry.invokers(name);
        let supported = if asynchronous {
            invokers.sync().is_some() || invokers.asynchronous().is_some()
        } else {
            invokers.sync().is_some()
        };
        if !supported {
            return Err(RegistryError::TypeMismatch { name }.into());
        }
        Ok(invokers)
    }

    /// Prepared erased singleton lookup plus its cache slot.
    pub(super) fn prepare_erased_singleton<T: 'static>(
        self,
        identity: ServiceIdentity<T>,
        asynchronous: bool,
    ) -> Result<
        (
            ErasedInvokers,
            &'a crate::registry::singleton_slot::SingletonSlot,
        ),
        ResolveError<ErasedConstructorError>,
    > {
        let name = identity.name();
        let invokers = self.prepare_erased(identity, ServiceLifetime::Singleton, asynchronous)?;
        Ok((invokers, self.expect_singleton_slot(name)))
    }

    /// Shared prepared lookup for one trait binding.
    pub(super) fn binding_entry(
        self,
        name: &'static str,
    ) -> Result<&'a BindingEntry, RegistryError> {
        self.registry.binding(name)
    }

    /// Resolves a synchronous transient service, constructing a new owned `T`.
    pub fn resolve_transient<T: 'static, I: SyncTransientConstructor<T> + 'static>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<T, ResolveError<I::Error>> {
        let _depth_guard = self.begin_resolution(identity.name())?;
        let invocation =
            self.prepare_typed::<T, I, I::Error>(identity, ServiceLifetime::Transient, true)?;
        invocation
            .as_inner()
            .call(self.registry)
            .map_err(I::into_resolve_error)
    }

    /// Resolves a sync singleton as shared `Arc<T>`; failures never cached.
    pub fn resolve_singleton<T: 'static + Send + Sync, I: SyncTransientConstructor<T> + 'static>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<Arc<T>, ResolveError<I::Error>> {
        let _depth_guard = self.begin_resolution(identity.name())?;
        let name = identity.name();
        if let Some(instance) = self.cached_instance(name) {
            return Ok(instance);
        }
        let (invocation, cache) = self.prepare_typed_singleton::<T, I, I::Error>(identity, true)?;
        // The outer guard already accounts for this resolution frame; the
        // erased and async variants construct under the same single guard.
        resolve_singleton_cached(self.registry.coordinator(), name, cache, || {
            invocation
                .as_inner()
                .call(self.registry)
                .map_err(I::into_resolve_error)
        })
    }

    /// Resolves a synchronous erased transient service, constructing a new
    /// owned `T`. See [`resolve_transient`](Self::resolve_transient).
    pub fn resolve_transient_erased<T: 'static>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<T, ResolveError<ErasedConstructorError>> {
        let _depth_guard = self.begin_resolution(identity.name())?;
        let invokers = self.prepare_erased(identity, ServiceLifetime::Transient, false)?;
        invoke_erased_value(invokers, self.registry, identity.name())
    }

    /// Resolves a synchronous erased singleton service as shared `Arc<T>`.
    /// See [`resolve_singleton`](Self::resolve_singleton).
    pub fn resolve_singleton_erased<T: 'static + Send + Sync>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<Arc<T>, ResolveError<ErasedConstructorError>> {
        let _depth_guard = self.begin_resolution(identity.name())?;
        let name = identity.name();
        if let Some(instance) = self.cached_instance(name) {
            return Ok(instance);
        }
        let (invokers, cache) = self.prepare_erased_singleton(identity, false)?;
        resolve_singleton_cached(self.registry.coordinator(), name, cache, || {
            invoke_erased_value(invokers, self.registry, name)
        })
    }
}

/// Enters one resolution step or reports reentrant resolution.
pub(crate) fn enter_resolution<E>(
    name: &'static str,
) -> Result<ResolutionDepthGuard, ResolveError<E>> {
    ResolutionDepthGuard::enter().ok_or(ResolveError::Reentrant { name })
}

/// Maps one erased invocation outcome to the typed resolution result.
pub(crate) fn erased_outcome<T: 'static>(
    result: Result<Box<dyn core::any::Any>, ErasedInvokeError>,
    name: &'static str,
) -> Result<T, ResolveError<ErasedConstructorError>> {
    match result {
        Ok(boxed) => boxed
            .downcast::<T>()
            .map(|value| *value)
            .map_err(|_| RegistryError::TypeMismatch { name }.into()),
        Err(ErasedInvokeError::Unsupported) => Err(RegistryError::TypeMismatch { name }.into()),
        Err(ErasedInvokeError::Dependency(payload)) => Err(ResolveError::Dependency(
            ErasedConstructorError::new(payload),
        )),
        Err(ErasedInvokeError::Constructor(payload)) => Err(ResolveError::Constructor(
            ErasedConstructorError::new(payload),
        )),
    }
}

/// Runs the registered erased invoker and downcasts the result to `T`.
pub(crate) fn invoke_erased_value<T: 'static>(
    invokers: ErasedInvokers,
    services: &Registry,
    name: &'static str,
) -> Result<T, ResolveError<ErasedConstructorError>> {
    match invokers.sync() {
        Some(invoker) => erased_outcome(invoker(services), name),
        None => Err(RegistryError::TypeMismatch { name }.into()),
    }
}

/// Optional resolution: absence of the requested key is `Ok(None)`;
/// every other failure is preserved unchanged.
pub(crate) fn optional<T, E>(
    result: Result<T, ResolveError<E>>,
) -> Result<Option<T>, ResolveError<E>> {
    match result {
        Err(ResolveError::Structural(RegistryError::Missing { .. })) => Ok(None),
        other => other.map(Some),
    }
}

/// Declares an optional synchronous wrapper over a resolver method.
macro_rules! optional_sync {
    (
        $(#[$meta:meta])*
        $vis:vis fn $name:ident ($($params:tt)*) ($($args:tt)*)
            -> Result<$ok:ty, $err:ty> {
            $call:expr
        }
    ) => {
        $(#[$meta])*
        $vis fn $name<$($params)*>($($args)*) -> Result<Option<$ok>, $err> {
            optional($call)
        }
    };
}

/// Declares an optional asynchronous wrapper over a resolver method.
macro_rules! optional_async {
    (
        $(#[$meta:meta])*
        $vis:vis async fn $name:ident ($($params:tt)*) ($($args:tt)*)
            -> Result<$ok:ty, $err:ty> {
            $call:expr
        }
    ) => {
        $(#[$meta])*
        $vis async fn $name<$($params)*>($($args)*) -> Result<Option<$ok>, $err> {
            optional($call.await)
        }
    };
}

/// Optional resolution: absence of the requested key is `Ok(None)`;
/// every other failure is preserved unchanged.
impl Resolver<'_> {
    optional_sync! {
        /// Optional synchronous transient; `Ok(None)` only when unregistered.
        pub fn resolve_optional_transient
        (T: 'static, I: SyncTransientConstructor<T> + 'static)
        (self, identity: ServiceIdentity<T>)
        -> Result<T, ResolveError<I::Error>> {
            self.resolve_transient::<T, I>(identity)
        }
    }

    optional_sync! {
        /// Optional synchronous singleton; `Ok(None)` only when unregistered.
        pub fn resolve_optional_singleton
        (T: 'static + Send + Sync, I: SyncTransientConstructor<T> + 'static)
        (self, identity: ServiceIdentity<T>)
        -> Result<Arc<T>, ResolveError<I::Error>> {
            self.resolve_singleton::<T, I>(identity)
        }
    }

    optional_sync! {
        /// Optional erased synchronous transient; `Ok(None)` only when unregistered.
        pub fn resolve_optional_transient_erased
        (T: 'static)
        (self, identity: ServiceIdentity<T>)
        -> Result<T, ResolveError<ErasedConstructorError>> {
            self.resolve_transient_erased(identity)
        }
    }

    optional_sync! {
        /// Optional erased synchronous singleton; `Ok(None)` only when unregistered.
        pub fn resolve_optional_singleton_erased
        (T: 'static + Send + Sync)
        (self, identity: ServiceIdentity<T>)
        -> Result<Arc<T>, ResolveError<ErasedConstructorError>> {
            self.resolve_singleton_erased(identity)
        }
    }

    optional_sync! {
        /// Optional trait singleton; `Ok(None)` only when unregistered.
        pub fn resolve_optional_singleton_trait
        (T: ?Sized + 'static)
        (self, name: &'static str)
        -> Result<Arc<T>, TraitResolveError> {
            self.resolve_singleton_trait(name)
        }
    }

    optional_async! {
        /// Optional asynchronous transient; `Ok(None)` only when unregistered.
        pub async fn resolve_optional_transient_async
        (T: 'static, I: AsyncTransientConstructor<T> + 'static)
        (self, identity: ServiceIdentity<T>)
        -> Result<T, ResolveError<I::Error>> {
            self.resolve_transient_async::<T, I>(identity)
        }
    }

    optional_async! {
        /// Optional asynchronous singleton; `Ok(None)` only when unregistered.
        pub async fn resolve_optional_singleton_async
        (T: 'static + Send + Sync, I: AsyncTransientConstructor<T> + 'static + Sync)
        (self, identity: ServiceIdentity<T>)
        -> Result<Arc<T>, ResolveError<I::Error>> {
            self.resolve_singleton_async::<T, I>(identity)
        }
    }

    optional_async! {
        /// Optional erased asynchronous transient; `Ok(None)` only when unregistered.
        pub async fn resolve_optional_transient_erased_async
        (T: 'static)
        (self, identity: ServiceIdentity<T>)
        -> Result<T, ResolveError<ErasedConstructorError>> {
            self.resolve_transient_erased_async(identity)
        }
    }

    optional_async! {
        /// Optional erased asynchronous singleton; `Ok(None)` only when unregistered.
        pub async fn resolve_optional_singleton_erased_async
        (T: 'static + Send + Sync)
        (self, identity: ServiceIdentity<T>)
        -> Result<Arc<T>, ResolveError<ErasedConstructorError>> {
            self.resolve_singleton_erased_async(identity)
        }
    }

    optional_async! {
        /// Optional trait singleton asynchronously; `Ok(None)` only when unregistered.
        pub async fn resolve_optional_singleton_trait_async
        (T: ?Sized + 'static)
        (self, name: &'static str)
        -> Result<Arc<T>, TraitResolveError> {
            self.resolve_singleton_trait_async(name)
        }
    }
}
