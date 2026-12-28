//! Service registry, resolution and graph types.
//!
//! These are the dependency-injection internals the facade is built on,
//! grouped here instead of at the crate root. Most applications declare
//! services with the attributes and only name [`Services`] to register
//! them; import the rest from this module when inspecting a registry or
//! handling its errors.

pub use coconsole_container::{
    ConstructorFailure, ConstructorMode, DependencyGraph, DependencyGraphError, DependencyKind,
    DependencyOwnership, DependencyRequest, DescriptorView, RegistrationFailure, Registry,
    RegistryError, ResolveError, Resolver, ServiceCompositionError, ServiceIdentityRef, ServiceKey,
    ServiceLifetime, Services, SyncTransientConstructor, TraitResolveError, TypedInvokeError,
};

impl<T: ?Sized + 'static, I: 'static + Send + Sync>
    crate::compose::RegisterDescriptor<coconsole_container::GeneratedServiceDescriptor<T, I>>
    for Services
{
    type Error = RegistrationFailure;

    fn register_descriptor(
        &mut self,
        descriptor: coconsole_container::GeneratedServiceDescriptor<T, I>,
    ) -> Result<(), RegistrationFailure> {
        self.register(descriptor)
    }
}
