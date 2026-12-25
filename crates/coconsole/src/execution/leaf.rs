//! Shared leaf dispatch: the one wiring behind root and tree entry
//! points for diagnostic capture and primary/secondary outcome folding.

use super::{
    AsyncAdapter, ExecOutcome, ExecutionContext, GlobalFlags, SyncAdapter,
    generated_invocation_cancellation,
};
use crate::console::{DiagnosticCapture, DiagnosticCaptureFuture};
use crate::dispatch::{AsyncDispatch, SyncDispatch, invoke, invoke_async};
use crate::hooks::HookSet;
use crate::output::OutputMode;
use crate::parser::Invocation;
use coconsole_container::Registry;

/// Dispatches one synchronous leaf, entering diagnostic capture for the
/// whole dispatch when the mode is machine.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the SyncDispatch fields it wires"
)]
pub(crate) fn dispatch_leaf_sync(
    context: &mut ExecutionContext,
    input: &Invocation,
    globals: Option<&GlobalFlags>,
    services: Option<&Registry>,
    hooks: Option<&HookSet>,
    command_hooks: Option<&HookSet>,
    sync_adapter: Option<SyncAdapter>,
    mode_rejection: Option<String>,
    output_mode: OutputMode,
) -> ExecOutcome {
    let capture = DiagnosticCapture::for_mode(output_mode);
    let _capture_guard = capture.enter();
    let (result, secondary) = invoke(SyncDispatch {
        context,
        cancellation: generated_invocation_cancellation(),
        input,
        globals,
        services,
        hooks,
        command_hooks,
        sync_adapter,
        mode_rejection,
        output_mode,
    });
    (result, secondary, output_mode, capture.take())
}

/// Dispatches one asynchronous leaf; the wrapper future enters
/// diagnostic capture per poll segment when the mode is machine.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the AsyncDispatch fields it wires plus the invocation context"
)]
pub(crate) async fn dispatch_leaf_async(
    context: ExecutionContext,
    input: &Invocation,
    globals: Option<&GlobalFlags>,
    services: Option<&Registry>,
    hooks: Option<&HookSet>,
    command_hooks: Option<&HookSet>,
    sync_adapter: Option<SyncAdapter>,
    async_adapter: Option<AsyncAdapter>,
    output_mode: OutputMode,
) -> ExecOutcome {
    let capture = DiagnosticCapture::for_mode(output_mode);
    let (result, secondary) = DiagnosticCaptureFuture::new(
        capture.clone(),
        invoke_async(AsyncDispatch {
            cancellation: generated_invocation_cancellation(),
            context,
            input,
            globals,
            services,
            hooks,
            command_hooks,
            sync_adapter,
            async_adapter,
            output_mode,
        }),
    )
    .await;
    (result, secondary, output_mode, capture.take())
}
