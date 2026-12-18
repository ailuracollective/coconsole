//! Generated trait bindings: the macro-emitted alias declarations and the
//! erased resolvers they register.

use std::any::{Any, TypeId};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::failure::TraitResolveError;
use crate::registry::Registry;
use crate::registry::{BindingEntry, Entry, EntryPayload};

/// Erased synchronous trait-binding resolver stored by generated bindings.
pub(crate) type ResolveBinding<T> = fn(&Registry) -> Result<Arc<T>, TraitResolveError>;

/// Erased asynchronous trait-binding resolver stored by generated bindings.
pub(crate) type AsyncResolveBinding<T> =
    for<'a> fn(
        &'a Registry,
    ) -> Pin<Box<dyn Future<Output = Result<Arc<T>, TraitResolveError>> + Send + 'a>>;

/// Erased resolver placeholder for bindings without a resolver of this mode.
#[doc(hidden)]
pub fn erase_binding_none() -> Box<dyn Any + Send + Sync> {
    Box::new(()) as Box<dyn Any + Send + Sync>
}

/// Macro-emitted trait alias declaration carried by a descriptor.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct GeneratedBinding {
    /// Trait or alias key this binding answers to.
    pub(crate) name: &'static str,
    /// Concrete service the binding resolves to.
    pub(crate) target: &'static str,
    /// Type identity of the trait view.
    pub(crate) type_id: TypeId,
    /// Resolution mode of the targeted concrete service.
    mode: crate::ConstructorMode,
    /// Runs the stored sync resolver into a boxed payload.
    erase: fn() -> Box<dyn Any + Send + Sync>,
    /// Runs the stored async resolver into a boxed payload.
    erase_async: fn() -> Box<dyn Any + Send + Sync>,
}

impl GeneratedBinding {
    /// Trait or alias key this binding answers to.
    pub(crate) const fn name(&self) -> &'static str {
        self.name
    }

    /// Concrete service the binding resolves to.
    pub(crate) const fn target(&self) -> &'static str {
        self.target
    }

    /// Type identity of the trait view.
    pub(crate) const fn type_id(&self) -> TypeId {
        self.type_id
    }

    /// Resolution mode of the targeted concrete service.
    pub(crate) const fn constructor_mode(&self) -> crate::ConstructorMode {
        self.mode
    }

    /// Builds the frozen entry for this binding, running its erasures once.
    pub(crate) fn entry(binding: &'static Self) -> Entry {
        Entry {
            name: binding.name,
            payload: EntryPayload::Binding(Box::new(BindingEntry {
                binding,
                resolve: (binding.erase)(),
                resolve_async: (binding.erase_async)(),
            })),
        }
    }
}

/// ABI for generated registrations only; not a user-defined factory protocol.
#[doc(hidden)]
pub const fn generated_binding(
    name: &'static str,
    target: &'static str,
    type_id: TypeId,
    erase: fn() -> Box<dyn Any + Send + Sync>,
) -> GeneratedBinding {
    generated_binding_with_async(
        name,
        target,
        type_id,
        crate::ConstructorMode::Sync,
        erase,
        erase_binding_none,
    )
}

/// ABI for generated registrations carrying both resolution modes; not a
/// user-defined factory protocol.
#[doc(hidden)]
pub const fn generated_binding_with_async(
    name: &'static str,
    target: &'static str,
    type_id: TypeId,
    mode: crate::ConstructorMode,
    erase: fn() -> Box<dyn Any + Send + Sync>,
    erase_async: fn() -> Box<dyn Any + Send + Sync>,
) -> GeneratedBinding {
    GeneratedBinding {
        name,
        target,
        type_id,
        mode,
        erase,
        erase_async,
    }
}

/// Stores the macro's typed resolver, not an instance of the service.
#[doc(hidden)]
pub fn erase_binding<T: ?Sized + 'static>(
    resolve: ResolveBinding<T>,
) -> Box<dyn Any + Send + Sync> {
    Box::new(resolve) as Box<dyn core::any::Any + Send + Sync>
}

/// Stores the macro's typed asynchronous resolver, not an instance.
#[doc(hidden)]
pub fn erase_binding_async<T: ?Sized + 'static>(
    resolve: AsyncResolveBinding<T>,
) -> Box<dyn Any + Send + Sync> {
    Box::new(resolve) as Box<dyn core::any::Any + Send + Sync>
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_binding_exposes_metadata_fields() {
        let binding = generated_binding("reader", "svc", TypeId::of::<u32>(), erase_binding_none);
        assert_eq!(binding.name(), "reader");
        assert_eq!(binding.target(), "svc");
        assert_eq!(binding.type_id(), TypeId::of::<u32>());
        assert_eq!(binding.constructor_mode(), crate::ConstructorMode::Sync);
    }
}
