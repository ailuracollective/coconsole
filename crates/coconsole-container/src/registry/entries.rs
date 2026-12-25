//! Frozen registry entry payloads: concrete services and trait bindings.

use std::any::{Any, TypeId};

use crate::binding::GeneratedBinding;
use crate::descriptor::ErasedDescriptor;

/// Kind of a frozen registry entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum EntryKind {
    /// A concrete service declaration.
    Service,
    /// A generated trait or alias view onto a concrete service.
    Binding,
}

/// One frozen registry entry.
pub(crate) struct Entry {
    /// Declared service name.
    pub(crate) name: &'static str,
    /// Concrete-service or trait-binding payload.
    pub(crate) payload: EntryPayload,
}

impl Entry {
    /// Builds the frozen entry for one generated binding, running its
    /// erasures once.
    pub(crate) fn binding(binding: &'static GeneratedBinding) -> Self {
        Self {
            name: binding.name(),
            payload: EntryPayload::Binding(Box::new(BindingEntry {
                binding,
                resolve: (binding.erase)(),
                resolve_async: (binding.erase_async)(),
            })),
        }
    }
}

/// Frozen payload: a concrete service or a trait binding view onto one.
pub(crate) enum EntryPayload {
    /// Concrete generated service: concrete metadata plus the boxed typed
    /// invocation contract used only by typed resolution.
    Service {
        /// Concrete, non-polymorphic descriptor metadata.
        descriptor: ErasedDescriptor,
        /// Boxed `Invocation<I>` retained for typed invocation.
        invocation: Box<dyn Any + Send + Sync>,
    },
    /// Generated trait binding: boxed so the enum stays small.
    Binding(Box<BindingEntry>),
}

impl EntryPayload {
    /// Declared type identity of the concrete service or binding view.
    pub(crate) fn type_id(&self) -> TypeId {
        match self {
            Self::Service { descriptor, .. } => descriptor.type_id,
            Self::Binding(binding) => binding.binding.type_id(),
        }
    }

    /// Concrete service targeted by a binding, or `None` for services.
    pub(crate) fn binding_target(&self) -> Option<&'static str> {
        match self {
            Self::Service { .. } => None,
            Self::Binding(binding) => Some(binding.binding.target()),
        }
    }

    /// Whether this entry is a trait/alias binding.
    pub(crate) fn is_binding(&self) -> bool {
        matches!(self, Self::Binding(_))
    }
}

/// Boxed binding payload so the entry enum stays small.
pub(crate) struct BindingEntry {
    /// The generated binding declaration this entry came from.
    pub(crate) binding: &'static GeneratedBinding,
    /// Boxed sync resolver (`ResolveBinding<T>`).
    pub(crate) resolve: Box<dyn Any + Send + Sync>,
    /// Boxed async resolver (`AsyncResolveBinding<T>`), if generated.
    pub(crate) resolve_async: Box<dyn Any + Send + Sync>,
}

impl core::fmt::Debug for Entry {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Entry")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_kind_is_clone_copy_and_distinct() {
        assert_ne!(EntryKind::Service, EntryKind::Binding);
        let kind = EntryKind::Service;
        assert_eq!(kind, kind);
    }
}
