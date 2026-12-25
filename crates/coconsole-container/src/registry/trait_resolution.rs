//! Trait-binding resolution over the frozen registry: resolving a declared
//! trait key without naming the implementation or constructor.

use std::any::Any;
use std::sync::Arc;

use crate::binding::TraitResolveError;
use crate::invocation::BoxFuture;

use crate::registry::errors::{RegistryError, ResolveError};
use crate::registry::frozen::Registry;

/// Erased synchronous trait-binding resolver stored by generated bindings.
pub(crate) type ResolveBinding<T> = fn(&Registry) -> Result<Arc<T>, TraitResolveError>;

/// Erased asynchronous trait-binding resolver stored by generated bindings.
pub(crate) type AsyncResolveBinding<T> =
    for<'a> fn(&'a Registry) -> BoxFuture<'a, Result<Arc<T>, TraitResolveError>>;

/// Stores the macro's typed resolver, not an instance of the service.
#[doc(hidden)]
pub fn erase_binding<T: ?Sized + 'static>(
    resolve: ResolveBinding<T>,
) -> Box<dyn Any + Send + Sync> {
    Box::new(resolve) as Box<dyn Any + Send + Sync>
}

/// Stores the macro's typed asynchronous resolver, not an instance.
#[doc(hidden)]
pub fn erase_binding_async<T: ?Sized + 'static>(
    resolve: AsyncResolveBinding<T>,
) -> Box<dyn Any + Send + Sync> {
    Box::new(resolve) as Box<dyn Any + Send + Sync>
}

use super::resolver::Resolver;
use coconsole_runtime::wait_edges::poll_depth_guarded;

impl Resolver<'_> {
    /// Resolves a declared trait key without naming the implementation or constructor.
    pub fn resolve_singleton_trait<T: ?Sized + 'static>(
        self,
        name: &'static str,
    ) -> Result<Arc<T>, TraitResolveError> {
        let _depth_guard = self.begin_resolution(name)?;
        if let Some(instance) = self.cached_instance(name) {
            return Ok(instance);
        }
        let entry = self.binding_entry(name)?;
        let resolve = entry
            .resolve
            .downcast_ref::<ResolveBinding<T>>()
            .ok_or(ResolveError::from(RegistryError::TypeMismatch { name }))?;
        resolve(self.registry)
    }

    /// Resolves a declared trait key asynchronously without naming the
    /// implementation or constructor.
    ///
    /// Dispatch follows the binding's registered resolver, not the
    /// trait object's written bounds: generated async bindings park
    /// waiters on a waker instead of blocking the polling thread. A
    /// binding without an async resolver runs its sync resolver inline
    /// on the polling thread (no async lease) and may block it.
    pub async fn resolve_singleton_trait_async<T: ?Sized + 'static>(
        self,
        name: &'static str,
    ) -> Result<Arc<T>, TraitResolveError> {
        poll_depth_guarded(
            async move {
                self.registry.validate_graph()?;
                if let Some(instance) = self.cached_instance(name) {
                    return Ok(instance);
                }
                let entry = self.binding_entry(name)?;
                if let Some(resolve_async) =
                    entry.resolve_async.downcast_ref::<AsyncResolveBinding<T>>()
                {
                    return resolve_async(self.registry).await;
                }
                let resolve =
                    entry
                        .resolve
                        .downcast_ref::<ResolveBinding<T>>()
                        .ok_or(ResolveError::from(crate::RegistryError::TypeMismatch {
                            name,
                        }))?;
                resolve(self.registry)
            },
            || TraitResolveError::Reentrant { name },
        )
        .await
    }
}
