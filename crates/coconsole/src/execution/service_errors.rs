//! Service-resolution helpers for generated adapters: missing-registry
//! reporting, sync/async graph validation, and error mapping.

use crate::core_contracts::error::CommandError;
use coconsole_container::{DependencyGraphError, Registry, ResolveError};

/// Failure for a required injected parameter when no registry was supplied.
#[doc(hidden)]
pub fn missing_service_registry(service: &'static str) -> CommandError {
    CommandError::general(format!(
        "command requires service '{service}' but the application supplied no frozen service registry"
    ))
}

/// Rejects a synchronous handler whose injected dependencies reach an
/// async-only service, before any service in the invocation is constructed.
///
/// Without a frozen registry there is nothing to validate; the generated
/// resolution keeps reporting the missing registry as before.
#[doc(hidden)]
pub fn validate_sync_handler(
    services: Option<&Registry>,
    handler: &'static str,
    roots: &[&'static str],
) -> Result<(), CommandError> {
    let Some(services) = services else {
        return Ok(());
    };
    services.validate_sync_roots(roots).map_err(|error| {
        let error = match error {
            DependencyGraphError::SyncAsyncIncompatibility { mut path } => {
                let mut handler_path = Vec::with_capacity(path.len() + 1);
                handler_path.push(handler);
                handler_path.append(&mut path);
                DependencyGraphError::SyncAsyncIncompatibility { path: handler_path }
            }
            other => other,
        };
        CommandError::general(format!("invalid declared dependency graph: {error}"))
            .with_source(error)
    })
}

/// Maps a service resolution failure to a general command failure.
///
/// The rendered message is unchanged, and the resolution failure itself
/// becomes the command error's source, so a constructor failure (and its
/// own source chain, where the error type supports preserving it)
/// remains inspectable at the command boundary.
#[doc(hidden)]
pub fn resolve_service_error<E: std::error::Error + Send + Sync + 'static>(
    error: ResolveError<E>,
) -> CommandError {
    CommandError::general(format!("{error}")).with_source(error)
}
