//! Parser-neutral service descriptor contracts and declarative composition.
//!
//! [`Services`] records generated declarations only. [`Services::freeze`]
//! consumes the composition into an immutable [`Registry`] whose sealed
//! lookups expose the same descriptors and whose borrowed [`Resolver`]
//! resolves services. No constructor runs during registration, freeze, or
//! declared-graph validation, and the mutable composition has no resolution
//! path.

mod binding;
mod descriptor;
mod erased_error;
mod identity;
mod invocation;
mod registry;
mod request;

pub use binding::failure::{ConstructorFailure, TraitResolveError};
pub use descriptor::{
    ConstructorMode, DependencyKind, DescriptorView, GeneratedServiceDescriptor, ServiceDescriptor,
    ServiceLifetime,
};
pub use erased_error::ErasedConstructorError;
pub use identity::{ServiceIdentity, ServiceIdentityRef};
pub use invocation::{Invocation, TypedInvokeError};
pub use registry::graph::{DependencyGraph, DependencyGraphError, DependencyNode};
pub use registry::{
    AsyncTransientConstructor, EntryKind, Registry, RegistryError, ResolveError, Resolver,
    ServiceCompositionError, ServiceRegistrationError, Services, SyncTransientConstructor,
};
pub use request::{DependencyOwnership, DependencyRequest, UnknownDependency};

/// Coordinated generated-code ABI; not a supported manual API.
///
/// Declaration macros name these items explicitly. They live in one sealed
/// module instead of being scattered as undocumented root exports.
#[doc(hidden)]
pub mod __macro_support {
    pub use crate::binding::failure::{CaptureConstructorFailure, ConstructorFailureValue};
    pub use crate::binding::generated::{
        GeneratedBinding, erase_binding, erase_binding_async, erase_binding_none,
        generated_binding, generated_binding_with_async,
    };
    pub use crate::descriptor::GeneratedServiceDescriptor;
    pub use crate::erased_error::{
        EraseErrorMessage, EraseErrorPayload, ErasedErrorValue, erase_dependency_error, erase_error,
    };
    pub use crate::invocation::{
        ErasedAsyncFuture, ErasedAsyncServiceInvoker, ErasedInvokeError, ErasedServiceInvoker,
        TypedAsyncServiceInvoker, TypedServiceInvoker, erase_trait_resolution_error,
    };
}
