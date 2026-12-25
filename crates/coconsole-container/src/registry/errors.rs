//! Resolution, registration, and composition failures.

use thiserror::Error;

use crate::descriptor::{ConstructorMode, ServiceLifetime};
use crate::registry::graph::error::DependencyGraphError;

/// Structural lookup/shape failure against a concrete registry entry.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum RegistryError {
    /// No declaration with this name is registered.
    #[error("service '{name}' is not registered")]
    Missing { name: &'static str },
    /// The stored descriptor does not match the requested service/invocation.
    #[error("service '{name}' does not match the requested type")]
    TypeMismatch { name: &'static str },
    /// The service lifetime does not match the requested resolution.
    #[error(
        "service '{name}' has lifetime {found:?}, which does not match the requested resolution"
    )]
    LifetimeMismatch {
        /// Service whose lifetime mismatched.
        name: &'static str,
        /// Lifetime found on the registered descriptor.
        found: ServiceLifetime,
    },
    /// The service constructor mode does not match the requested invocation.
    #[error(
        "service '{name}' has constructor mode {found:?}, which does not match the requested invocation"
    )]
    ModeMismatch {
        /// Service whose constructor mode mismatched.
        name: &'static str,
        /// Constructor mode found on the registered descriptor.
        found: ConstructorMode,
    },
}

/// Error returned when a service cannot be resolved through the frozen registry.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ResolveError<E> {
    /// Structural lookup or descriptor-shape failure.
    #[error("{0}")]
    Structural(RegistryError),
    /// The declared dependency graph is invalid.
    #[error("invalid declared dependency graph: {error}")]
    Graph {
        /// The declared-graph validation failure.
        error: DependencyGraphError,
    },
    /// A dependency of the requested service failed to resolve.
    #[error("{0}")]
    Dependency(#[source] E),
    /// The constructor ran and returned an error; no fallback instance exists.
    #[error("service constructor failed: {0}")]
    Constructor(#[source] E),
    /// A caller waiting on an in-progress singleton attempt was cancelled.
    #[error("service '{name}' resolution was cancelled while waiting for initialization")]
    Cancelled { name: &'static str },
    /// Resolution re-entered itself directly or exceeded the depth budget.
    #[error("reentrant resolution of service '{name}' is not permitted")]
    Reentrant { name: &'static str },
    /// Resolution waits closed a runtime wait-for cycle across tasks.
    #[error("resolution wait cycle: {}", path.join(" -> "))]
    WaitCycle { path: Vec<&'static str> },
}

impl<E> From<RegistryError> for ResolveError<E> {
    fn from(error: RegistryError) -> Self {
        Self::Structural(error)
    }
}

impl<E> ResolveError<E> {
    /// Maps only the constructor/dependency payload, leaving structural and
    /// resolution metadata unchanged.
    #[doc(hidden)]
    pub fn map_constructor<F>(self, map: impl FnOnce(E) -> F) -> ResolveError<F> {
        match self {
            Self::Structural(error) => ResolveError::Structural(error),
            Self::Graph { error } => ResolveError::Graph { error },
            Self::Dependency(error) => ResolveError::Dependency(map(error)),
            Self::Constructor(error) => ResolveError::Constructor(map(error)),
            Self::Cancelled { name } => ResolveError::Cancelled { name },
            Self::Reentrant { name } => ResolveError::Reentrant { name },
            Self::WaitCycle { path } => ResolveError::WaitCycle { path },
        }
    }
}

/// Error returned when a service descriptor cannot be registered.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum RegistrationFailure {
    /// A declaration with the same key is already registered.
    #[error("service '{name}' is already registered")]
    Duplicate {
        /// Already-registered declaration name.
        name: &'static str,
    },
    /// An explicit replacement targeted a key that is not registered.
    #[error("service '{name}' is not registered")]
    Missing {
        /// Unregistered replacement target name.
        name: &'static str,
    },
    /// An explicit replacement targeted a generated trait binding rather
    /// than the concrete service that owns it.
    #[error("service '{name}' is a generated trait binding, not a concrete service")]
    Binding {
        /// Binding key that was targeted instead of its concrete service.
        name: &'static str,
    },
    /// An instance override does not match the registered service type.
    #[error("service '{name}' instance does not match the registered type")]
    TypeMismatch {
        /// Service whose override type mismatched.
        name: &'static str,
    },
    /// The erased invoker contract conflicts with the declared constructor mode.
    #[error("service '{name}' has an invalid erased invoker contract for its constructor mode")]
    InvalidInvokerContract {
        /// Rejected declaration name.
        name: &'static str,
    },
}

impl RegistrationFailure {
    /// Name of the rejected service declaration.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Duplicate { name }
            | Self::Missing { name }
            | Self::Binding { name }
            | Self::InvalidInvokerContract { name }
            | Self::TypeMismatch { name } => name,
        }
    }
}

/// Error returned when composing a service registry.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ServiceCompositionError {
    /// Registration failed while a declaration was being registered.
    #[error(transparent)]
    Registration(#[from] RegistrationFailure),
    /// The completed composition failed declared-graph validation.
    #[error(transparent)]
    Graph(#[from] DependencyGraphError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_display_names_the_service_and_has_no_source() {
        use std::error::Error as _;

        let waiter: ResolveError<crate::erased_error::ErasedConstructorError> =
            ResolveError::Cancelled { name: "cache" };
        assert_eq!(
            format!("{waiter}"),
            "service 'cache' resolution was cancelled while waiting for initialization"
        );
        assert!(waiter.source().is_none());
    }

    #[test]
    fn reentrant_display_names_the_service_and_has_no_source() {
        use std::error::Error as _;

        let error = ResolveError::<crate::erased_error::ErasedConstructorError>::Reentrant {
            name: "cache",
        };
        assert_eq!(
            format!("{error}"),
            "reentrant resolution of service 'cache' is not permitted"
        );
        assert!(error.source().is_none());
    }

    #[test]
    fn wait_cycle_display_joins_the_runtime_path() {
        let error = ResolveError::<crate::erased_error::ErasedConstructorError>::WaitCycle {
            path: vec!["a", "b", "a"],
        };
        assert_eq!(format!("{error}"), "resolution wait cycle: a -> b -> a");
    }
}
