use crate::core_contracts::lifecycle::ExecutionContext;
use coconsole_container::Registry;

use crate::{
    HookSet,
    execution::{AsyncAdapter, CancellationSource, GlobalFlags, SyncAdapter},
    output::OutputMode,
    parser::Invocation,
};
use std::sync::Arc;

/// Primary dispatch outcome with secondary failures in execution order:
/// after-hook failures first, then finally-hook failures. Secondaries
/// never replace the primary outcome.
pub(crate) type DispatchOutcome = (
    Result<crate::execution::SyncOutcome, crate::core_contracts::error::CommandError>,
    Vec<crate::core_contracts::outcome::SecondaryFailure>,
);

/// Inputs for invoking the selected leaf on the synchronous path.
///
/// Each execution path receives only the inputs it uses: the sync
/// inputs carry no async adapter, so supplying one to this path is
/// impossible by construction instead of being silently dropped. Grouping
/// the context, invocation, bound-input source, frozen registry, validated
/// hook set, and generated adapter into named fields keeps each dispatch
/// call site readable as lifecycle consumers join them. The context is
/// read-only invocation metadata: dispatch does not mutate it, and the
/// dispatcher owns phase state separately.
pub(crate) struct SyncDispatch<'a> {
    pub(crate) context: &'a mut ExecutionContext,
    /// The invocation's cooperative cancellation handle, created with the
    /// context and shared with adapters and hooks.
    pub(crate) cancellation: Arc<dyn CancellationSource>,
    pub(crate) input: &'a Invocation,
    pub(crate) globals: Option<&'a GlobalFlags>,
    pub(crate) services: Option<&'a Registry>,
    /// Application-wide hooks, active for every invocation.
    pub(crate) hooks: Option<&'a HookSet>,
    /// Hooks declared on the selected command (`#[command(hooks = [...])]`).
    pub(crate) command_hooks: Option<&'a HookSet>,
    pub(crate) sync_adapter: Option<SyncAdapter>,
    /// Precomputed named rejection used when the
    /// sync path has no adapter for the selected leaf (application tree
    /// path only; `None` keeps the generic dispatch message).
    pub(crate) mode_rejection: Option<String>,
    /// Resolved output mode for this invocation: computed by
    /// the executor from command/per-call/global layers before
    /// dispatch, never mutated here. The adapter guard and the
    /// feature-off rejection read it; rendering receives the same
    /// resolved value back from the executor.
    pub(crate) output_mode: OutputMode,
}

/// Inputs for invoking the selected leaf on the asynchronous path.
///
/// The async path may run either adapter kind — an async adapter is polled
/// through the caller's executor and a sync-only leaf runs inline — so both
/// adapters belong here. It carries no `mode_rejection`: that named sync
/// rejection is never consulted on this path, so it cannot be supplied —
/// and silently dropped — here.
pub(crate) struct AsyncDispatch<'a> {
    /// The invocation's cooperative cancellation handle, shared with
    /// adapters and hooks.
    pub(crate) cancellation: Arc<dyn CancellationSource>,
    /// The invocation context, handed to hooks that declare `#[context]`.
    pub(crate) context: ExecutionContext,
    pub(crate) input: &'a Invocation,
    pub(crate) globals: Option<&'a GlobalFlags>,
    pub(crate) services: Option<&'a Registry>,
    pub(crate) hooks: Option<&'a HookSet>,
    pub(crate) command_hooks: Option<&'a HookSet>,
    pub(crate) sync_adapter: Option<SyncAdapter>,
    pub(crate) async_adapter: Option<AsyncAdapter>,
    /// Resolved output mode for this invocation (see
    /// [`SyncDispatch::output_mode`]).
    pub(crate) output_mode: OutputMode,
}
