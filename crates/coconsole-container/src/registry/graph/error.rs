//! Declared dependency graph validation errors.

use std::any::TypeId;

use crate::descriptor::ServiceLifetime;
use crate::request::DependencyOwnership;

/// Error returned when a declared dependency graph is invalid.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum DependencyGraphError {
    /// A required dependency target is not registered.
    #[error("service '{service}' requires missing dependency '{dependency}'")]
    MissingRequired {
        /// Service declaring the dependency.
        service: &'static str,
        /// Missing dependency identity.
        dependency: &'static str,
    },
    /// A registered dependency target has an incompatible type identity.
    #[error(
        "service '{service}' dependency '{dependency}' type mismatch: expected {expected:?}, found {found:?}"
    )]
    TypeMismatch {
        /// Service declaring the dependency.
        service: &'static str,
        /// Dependency identity.
        dependency: &'static str,
        /// Type identity expected by the request.
        expected: TypeId,
        /// Type identity provided by the registered target.
        found: TypeId,
    },
    /// A registered dependency target has an incompatible ownership/lifetime.
    #[error(
        "service '{service}' dependency '{dependency}' ownership mismatch: requested {requested:?}, target lifetime {found:?}"
    )]
    OwnershipMismatch {
        /// Service declaring the dependency.
        service: &'static str,
        /// Dependency identity.
        dependency: &'static str,
        /// Ownership requested by the dependency.
        requested: DependencyOwnership,
        /// Lifetime of the registered target.
        found: ServiceLifetime,
    },
    /// A synchronous service transitively depends on an asynchronous service.
    #[error("synchronous dependency chain is incompatible with async: {}", path.join(" -> "))]
    SyncAsyncIncompatibility {
        /// Deterministic path from the synchronous root to the async target.
        path: Vec<&'static str>,
    },
    /// A declared dependency cycle.
    #[error("dependency cycle: {}", path.join(" -> "))]
    Cycle {
        /// Deterministic path around the cycle.
        path: Vec<&'static str>,
    },
}
