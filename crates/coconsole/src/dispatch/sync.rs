//! Synchronous leaf invocation.

use crate::core_contracts::{
    error::CommandError,
    lifecycle::{HookKind, LifecyclePhase},
};
use crate::execution::SyncOutcome;

use super::hooks::{run_before_hooks_sync, run_secondary_hooks_sync};
use super::lifecycle::{
    advance_phase, advance_secondary, check_not_cancelled, machine_feature_rejection,
};
use super::{DispatchOutcome, SyncDispatch};

pub(crate) fn invoke(dispatch: SyncDispatch<'_>) -> DispatchOutcome {
    // Secondary failures.
    let SyncDispatch {
        context,
        cancellation,
        input,
        globals,
        services,
        hooks,
        command_hooks,
        sync_adapter,
        mode_rejection,
        output_mode,
    } = dispatch;
    // The primary outcome covers every exit from dispatch entry, including
    // the early failures before the handler can run; finally hooks below
    // close all of them. After hooks run only where a handler outcome
    // exists, inside this computation, and their failures are captured
    // here in execution order.
    // Dispatcher-owned phase state: the context carries no phase.
    let mut phase = LifecyclePhase::Before;
    let (primary, mut secondary) = (|| {
        // Machine mode without the json feature fails before any
        // hook or handler; finally hooks below still finalize.
        if let Some(error) = machine_feature_rejection(output_mode) {
            return (Err(error), Vec::new());
        }
        // Global binding runs before the mode check, exactly as on
        // the asynchronous path: a binding failure is the
        // primary outcome even when the selected leaf has no
        // synchronous adapter.
        let bound = match globals.map(|group| (group.bind)(input)).transpose() {
            Ok(bound) => bound,
            Err(error) => return (Err(error), Vec::new()),
        };
        let adapter = match sync_adapter {
            Some(adapter) => adapter,
            None => {
                return (
                    Err(CommandError::general(mode_rejection.unwrap_or_else(|| {
                        // One named diagnostic everywhere; the
                        // precomputed tree-path message adds "(async handler)".
                        let leaf = context
                            .command_path()
                            .last()
                            .map(String::as_str)
                            .unwrap_or_else(|| context.identity().name());
                        super::sync_rejection(leaf, false)
                    }))),
                    Vec::new(),
                );
            }
        };
        // Cooperative cancellation is observed before any participating
        // work runs: an already-cancelled invocation runs no before hooks
        // or handler, and the cancellation is the primary failure.
        if let Err(error) = check_not_cancelled(&*cancellation) {
            return (Err(error), Vec::new());
        }
        // Before hooks run after parsing and global binding, before the
        // handler; any failure is the primary failure and the handler
        // never runs.
        if let Err(error) =
            run_before_hooks_sync(hooks, command_hooks, services, &cancellation, context)
        {
            return (Err(error), Vec::new());
        }
        // Cancellation requested externally while before hooks ran (for
        // example by a signal) still skips the handler exactly like at
        // dispatch entry; hooks cannot request it themselves.
        if let Err(error) = check_not_cancelled(&*cancellation) {
            return (Err(error), Vec::new());
        }
        // No handler outcome exists yet, so a failed advance stops
        // dispatch as the primary failure, exactly like a before-hook
        // failure above: the handler and the after hooks never run, and
        // the finally hooks below still close the invocation.
        if let Err(error) = advance_phase(&mut phase, LifecyclePhase::Handler) {
            return (Err(error), Vec::new());
        }
        let returned = adapter(
            input,
            bound,
            services,
            cancellation.clone(),
            context,
            output_mode,
        );
        // The handler outcome now exists, which is the `After` boundary:
        // after hooks observe it in reverse registration order here. The
        // primary outcome is returned verbatim below; after failures are
        // secondary and never replace it. A failed advance here is
        // likewise secondary — recorded first, in execution order — and
        // the handler outcome is preserved verbatim.
        let mut after_failures = Vec::new();
        advance_secondary(&mut phase, LifecyclePhase::After, &mut after_failures);
        after_failures.extend(run_secondary_hooks_sync(
            hooks,
            command_hooks,
            services,
            &cancellation,
            context,
            HookKind::After,
            LifecyclePhase::After,
        ));
        (returned.map(SyncOutcome::Returned), after_failures)
    })();
    // Deterministic secondary order: after failures (execution order),
    // then finally failures (execution order). Neither replaces the
    // primary outcome computed above. A failed advance to `Finally` is
    // recorded before the finally hooks it precedes, and the finally
    // hooks still run.
    advance_secondary(&mut phase, LifecyclePhase::Finally, &mut secondary);
    secondary.extend(run_secondary_hooks_sync(
        hooks,
        command_hooks,
        services,
        &cancellation,
        context,
        HookKind::Finally,
        LifecyclePhase::Finally,
    ));
    (primary, secondary)
}
