//! Macro-emitted service descriptors: the registration-facing type that
//! carries the invocation contract, generated bindings, and erased invokers
//! accepted by [`crate::Services`].

use std::any::TypeId;

use crate::binding::GeneratedBinding;
use crate::descriptor::{ConstructorMode, ErasedDescriptor, ServiceDescriptor, ServiceLifetime};
use crate::identity::ServiceIdentity;
use crate::invocation::Invocation;
use crate::registry::frozen::{ErasedAsyncServiceInvoker, ErasedInvokers, ErasedServiceInvoker};
use crate::request::DependencyRequest;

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
    /// metadata projection, erased invokers, and typed invocation contract.
    pub(crate) fn into_parts(self) -> (ErasedDescriptor, ErasedInvokers, Invocation<I>)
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
            },
            self.invokers,
            invocation,
        )
    }
}
