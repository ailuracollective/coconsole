//! Trait-binding resolution over the frozen registry: resolving a declared
//! trait key without naming the implementation or constructor.

use std::sync::Arc;

use crate::binding::failure::TraitResolveError;
use crate::binding::generated::{AsyncResolveBinding, ResolveBinding};

use crate::registry::errors::ResolveError;

use super::resolver::{Resolver, poll_depth_guarded};

impl Resolver<'_> {
    /// Resolves a declared trait key without naming the implementation or constructor.
    pub fn resolve_singleton_trait<T: ?Sized + 'static>(
        self,
        name: &'static str,
    ) -> Result<Arc<T>, TraitResolveError> {
        let _depth_guard = self.begin_resolution(name)?;
        let entry = self.binding_entry(name)?;
        let resolve =
            entry
                .resolve
                .downcast_ref::<ResolveBinding<T>>()
                .ok_or(ResolveError::from(crate::RegistryError::TypeMismatch {
                    name,
                }))?;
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
        poll_depth_guarded(name, async move {
            self.registry.validate_graph()?;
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
        })
        .await
    }
}
