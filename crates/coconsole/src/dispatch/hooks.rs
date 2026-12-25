//! Before/secondary hook runners for both dispatch paths.

use crate::core_contracts::error::CommandError;
use std::sync::Arc;

use crate::core_contracts::lifecycle::{HookKind, LifecyclePhase};
use crate::core_contracts::outcome::SecondaryFailure;
use crate::execution::{CancellationObserver, CancellationSource, ExecutionContext};
use coconsole_container::Registry;

use crate::{HookEntry, HookSet};

/// Before hooks active for one invocation: application-wide hooks first,
/// then the selected command's hooks, each in registration order.
fn before_entries<'a>(
    hooks: Option<&'a HookSet>,
    command_hooks: Option<&'a HookSet>,
) -> impl Iterator<Item = &'a HookEntry> {
    hooks
        .into_iter()
        .flat_map(|set| set.for_kind(HookKind::Before))
        .chain(
            command_hooks
                .into_iter()
                .flat_map(|set| set.for_kind(HookKind::Before)),
        )
}

/// Builds the observer used by every hook runner.
fn cancellation_observer(cancellation: &Arc<dyn CancellationSource>) -> CancellationObserver {
    CancellationObserver::from_source(cancellation.clone())
}

/// Secondary hooks of one kind in reverse registration order: the selected
/// command's hooks first, then application-wide hooks (the reverse of the
/// combined global-then-command registration order).
fn reverse_entries<'a>(
    kind: HookKind,
    hooks: Option<&'a HookSet>,
    command_hooks: Option<&'a HookSet>,
) -> impl Iterator<Item = &'a HookEntry> {
    command_hooks
        .into_iter()
        .flat_map(|set| set.entries().iter().rev())
        .chain(hooks.into_iter().flat_map(|set| set.entries().iter().rev()))
        .filter(move |entry| entry.kind() == kind)
}

/// Runs registered before hooks in registration order on the synchronous
/// path, resolving their parameters from the frozen registry.
///
/// The first failure stops dispatch: later hooks never run and the caller
/// never invokes the handler. An asynchronous before hook cannot run here —
/// the synchronous path owns no executor and polling it would silently
/// switch modes — so it is rejected by name without being polled, exactly
/// like an asynchronous handler on this path.
pub(super) fn run_before_hooks_sync(
    hooks: Option<&HookSet>,
    command_hooks: Option<&HookSet>,
    services: Option<&Registry>,
    cancellation: &Arc<dyn CancellationSource>,
    context: &ExecutionContext,
) -> Result<(), CommandError> {
    let observer = cancellation_observer(cancellation);
    for entry in before_entries(hooks, command_hooks) {
        if let Some(adapter) = entry.sync_adapter() {
            adapter(services, observer.clone(), context)?;
        } else if entry.async_adapter().is_some() {
            return Err(CommandError::general(format!(
                "asynchronous before hook '{}' cannot run on the synchronous execution \
                 path; await run() instead",
                entry.declared_name()
            )));
        } else {
            return Err(CommandError::general(format!(
                "before hook '{}' has no synchronous adapter",
                entry.declared_name()
            )));
        }
    }
    Ok(())
}

/// Runs registered before hooks in registration order on the asynchronous
/// path: synchronous hooks run inline on the polling thread, asynchronous
/// hooks are awaited through the caller's executor. The first failure stops
/// dispatch exactly as on the synchronous path.
pub(super) async fn run_before_hooks_async(
    hooks: Option<&HookSet>,
    command_hooks: Option<&HookSet>,
    services: Option<&Registry>,
    cancellation: &Arc<dyn CancellationSource>,
    context: &ExecutionContext,
) -> Result<(), CommandError> {
    let observer = cancellation_observer(cancellation);
    for entry in before_entries(hooks, command_hooks) {
        if let Some(adapter) = entry.sync_adapter() {
            adapter(services, observer.clone(), context)?;
        } else if let Some(adapter) = entry.async_adapter() {
            adapter(services, observer.clone(), context).await?;
        } else {
            return Err(CommandError::general(format!(
                "before hook '{}' has no adapter for the asynchronous execution path",
                entry.declared_name()
            )));
        }
    }
    Ok(())
}

/// Run the registered hooks of one secondary kind (`After` or `Finally`)
/// in reverse registration order on the synchronous path, resolving their
/// parameters from the frozen registry.
///
/// Secondary hooks never replace the primary outcome: a failing hook
/// neither changes it nor skips the remaining hooks — its failure is
/// collected and returned as a secondary failure, in execution
/// order, tagged with `phase`. An asynchronous hook of this kind cannot
/// run here — the synchronous path owns no executor and polling it would
/// silently switch modes, while rejecting it would replace the primary
/// outcome — so it is skipped without being polled (it does not run, so
/// it reports no failure) and the remaining synchronous hooks still run.
/// Callers run the `Finally` kind last, after the primary outcome is
/// known, on success and on every failure path alike.
pub(super) fn run_secondary_hooks_sync(
    hooks: Option<&HookSet>,
    command_hooks: Option<&HookSet>,
    services: Option<&Registry>,
    cancellation: &Arc<dyn CancellationSource>,
    context: &ExecutionContext,
    kind: HookKind,
    phase: LifecyclePhase,
) -> Vec<SecondaryFailure> {
    let mut failures = Vec::new();
    let observer = cancellation_observer(cancellation);
    for entry in reverse_entries(kind, hooks, command_hooks) {
        if let Some(adapter) = entry.sync_adapter()
            && let Err(error) = adapter(services, observer.clone(), context)
        {
            failures.push(SecondaryFailure::new(phase, error));
        }
    }
    failures
}

/// Run the registered hooks of one secondary kind (`After` or `Finally`)
/// in reverse registration order on the asynchronous path: synchronous
/// hooks run inline on the polling thread, asynchronous hooks are awaited
/// through the caller's executor. The contract matches the synchronous
/// path exactly — every hook of the kind runs, and no failure replaces
/// the primary outcome: failures are collected in execution order as
/// secondary failures, tagged with `phase`.
pub(super) async fn run_secondary_hooks_async(
    hooks: Option<&HookSet>,
    command_hooks: Option<&HookSet>,
    services: Option<&Registry>,
    cancellation: &Arc<dyn CancellationSource>,
    context: &ExecutionContext,
    kind: HookKind,
    phase: LifecyclePhase,
) -> Vec<SecondaryFailure> {
    let mut failures = Vec::new();
    let observer = cancellation_observer(cancellation);
    for entry in reverse_entries(kind, hooks, command_hooks) {
        let outcome = if let Some(adapter) = entry.sync_adapter() {
            adapter(services, observer.clone(), context)
        } else if let Some(adapter) = entry.async_adapter() {
            adapter(services, observer.clone(), context).await
        } else {
            continue;
        };
        if let Err(error) = outcome {
            failures.push(SecondaryFailure::new(phase, error));
        }
    }
    failures
}
