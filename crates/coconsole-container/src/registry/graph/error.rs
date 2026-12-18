//! Declared dependency graph validation errors.

use std::any::TypeId;

use crate::descriptor::ServiceLifetime;
use crate::request::DependencyOwnership;

/// Error returned when a declared dependency graph is invalid.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DependencyGraphError {
    /// A required dependency target is not registered.
    MissingRequired {
        /// Service declaring the dependency.
        service: &'static str,
        /// Missing dependency identity.
        dependency: &'static str,
    },
    /// A registered dependency target has an incompatible type identity.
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
    SyncAsyncIncompatibility {
        /// Deterministic path from the synchronous root to the async target.
        path: Vec<&'static str>,
    },
    /// A declared dependency cycle.
    Cycle {
        /// Deterministic path around the cycle.
        path: Vec<&'static str>,
    },
}

impl core::fmt::Display for DependencyGraphError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingRequired {
                service,
                dependency,
            } => {
                write!(
                    formatter,
                    "service '{service}' requires missing dependency '{dependency}'"
                )
            }
            Self::TypeMismatch {
                service,
                dependency,
                expected,
                found,
            } => write!(
                formatter,
                "service '{service}' dependency '{dependency}' type mismatch: expected {expected:?}, found {found:?}"
            ),
            Self::OwnershipMismatch {
                service,
                dependency,
                requested,
                found,
            } => write!(
                formatter,
                "service '{service}' dependency '{dependency}' ownership mismatch: requested {requested:?}, target lifetime {found:?}"
            ),
            Self::SyncAsyncIncompatibility { path } => {
                write!(
                    formatter,
                    "synchronous dependency chain is incompatible with async: {}",
                    path.join(" -> ")
                )
            }
            Self::Cycle { path } => {
                write!(formatter, "dependency cycle: {}", path.join(" -> "))
            }
        }
    }
}

impl std::error::Error for DependencyGraphError {}
