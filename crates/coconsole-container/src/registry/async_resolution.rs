//! Asynchronous entry points of [`Resolver`].

use std::sync::Arc;

use crate::descriptor::{ConstructorMode, ServiceLifetime};
use crate::erased_error::ErasedConstructorError;
use crate::identity::ServiceIdentity;
use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::frozen::{ErasedInvokers, Registry};
use crate::registry::resolver::{Resolver, erased_outcome, invoke_erased_value};
use crate::registry::singleton_slot::resolve_singleton_async_cached;
use crate::registry::traits::AsyncTransientConstructor;
use coconsole_runtime::wait_edges::poll_depth_guarded;

impl Resolver<'_> {
    /// Resolves an asynchronous transient service, constructing a new owned `T`.
    pub async fn resolve_transient_async<T: 'static, I: AsyncTransientConstructor<T> + 'static>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<T, ResolveError<I::Error>> {
        let name = identity.name();
        poll_depth_guarded(
            async move {
                self.registry.validate_graph()?;
                let invocation = self.prepare_typed::<T, I, I::Error>(
                    identity,
                    ServiceLifetime::Transient,
                    false,
                )?;
                invocation
                    .as_inner()
                    .call(self.registry)
                    .await
                    .map_err(I::into_resolve_error)
            },
            || ResolveError::Reentrant { name },
        )
        .await
    }

    /// Resolves an asynchronous singleton, returning a shared `Arc<T>`.
    pub async fn resolve_singleton_async<
        T: 'static + Send + Sync,
        I: AsyncTransientConstructor<T> + 'static + Sync,
    >(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<Arc<T>, ResolveError<I::Error>> {
        let name = identity.name();
        poll_depth_guarded(
            async move {
                self.registry.validate_graph()?;
                let invocation = self.prepare_typed::<T, I, I::Error>(
                    identity,
                    ServiceLifetime::Singleton,
                    false,
                )?;
                let cache = self
                    .registry
                    .singleton_slot(name)
                    .expect("every concrete service has a singleton slot");
                let build = move || {
                    let invocation = invocation.as_inner().call(self.registry);
                    async move { invocation.await.map_err(I::into_resolve_error) }
                };
                resolve_singleton_async_cached(self.registry.coordinator(), name, cache, build)
                    .await
            },
            || ResolveError::Reentrant { name },
        )
        .await
    }

    /// Resolves an asynchronous erased transient service, constructing a new
    /// owned `T`. See [`resolve_transient_async`](Self::resolve_transient_async).
    pub async fn resolve_transient_erased_async<T: 'static>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<T, ResolveError<ErasedConstructorError>> {
        let name = identity.name();
        poll_depth_guarded(
            async move {
                self.registry.validate_graph()?;
                let invokers = self.prepare_erased(identity, ServiceLifetime::Transient, true)?;
                invoke_erased_async_value(invokers, self.registry, name).await
            },
            || ResolveError::Reentrant { name },
        )
        .await
    }

    /// Resolves an asynchronous erased singleton service, returning a shared
    /// `Arc<T>`. See [`resolve_singleton_async`](Self::resolve_singleton_async).
    pub async fn resolve_singleton_erased_async<T: 'static + Send + Sync>(
        self,
        identity: ServiceIdentity<T>,
    ) -> Result<Arc<T>, ResolveError<ErasedConstructorError>> {
        let name = identity.name();
        poll_depth_guarded(
            async move {
                self.registry.validate_graph()?;
                let invokers = self.prepare_erased(identity, ServiceLifetime::Singleton, true)?;
                let cache = self
                    .registry
                    .singleton_slot(name)
                    .expect("every concrete service has a singleton slot");
                let build = move || invoke_erased_async_value(invokers, self.registry, name);
                resolve_singleton_async_cached(self.registry.coordinator(), name, cache, build)
                    .await
            },
            || ResolveError::Reentrant { name },
        )
        .await
    }
}

/// Asynchronous counterpart of [`invoke_erased_value`]: async invoker
/// when present, else sync for sync declarations, else `ModeMismatch`.
async fn invoke_erased_async_value<T: 'static>(
    invokers: ErasedInvokers,
    services: &Registry,
    name: &'static str,
) -> Result<T, ResolveError<ErasedConstructorError>> {
    if let Some(invoker) = invokers.asynchronous() {
        erased_outcome(invoker(services).await, name)
    } else if invokers.sync().is_some() {
        invoke_erased_value(invokers, services, name)
    } else {
        // An async declaration with no async invoker must not silently run
        // through a synchronous invoker: report the mode mismatch instead.
        Err(RegistryError::ModeMismatch {
            name,
            found: ConstructorMode::Async,
        }
        .into())
    }
}
