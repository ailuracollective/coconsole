//! Execution through generated command descriptors: the synchronous path,
//! the caller-polled asynchronous path, and — behind the `tokio` feature —
//! the framework-owned runtime entry (`current_thread` by default,
//! `multi_thread` only through the declarative opt-in before running).

mod abi;
mod cancellation;
mod context;
mod fold;
mod leaf;
mod mode;
mod nested;
mod service_errors;
mod tree;

#[cfg(feature = "tokio")]
pub use abi::TokioFlavor;
pub use abi::{AsyncAdapter, SyncAdapter, SyncOutcome};
pub use cancellation::{
    CancellationObserver, CancellationSource, CancellationToken, generated_invocation_cancellation,
};
pub use context::{CommandPath, ExecutionContext, generated_invocation_context};
pub(crate) use fold::{ExecOutcome, execute_full, execute_full_async, parse, plain_result};
pub(crate) use leaf::{dispatch_leaf_async, dispatch_leaf_sync};
pub(crate) use mode::resolve_output_mode;
#[cfg(feature = "tokio")]
pub use nested::execute_nested_tokio;
pub use nested::{execute_nested, execute_nested_async};
pub use service_errors::{missing_service_registry, resolve_service_error, validate_sync_handler};
pub(crate) use tree::TreeExec;

mod globals;
mod planned;

pub use globals::{GlobalFlags, generated_globals, take_globals};
#[doc(hidden)]
pub use planned::run_planned;
pub use planned::{
    Authorization, Confirmer, ExecutablePlan, Plan, PlannedDecision, PlannedOutcome,
    ProtectionBlocked, run_plan,
};

mod root;

#[cfg(feature = "tokio")]
pub use crate::application::execute_root_tokio;
pub use crate::application::{execute_root, execute_root_async};
#[cfg(feature = "tokio")]
pub(crate) use root::execute_tokio_full_with;

#[cfg(test)]
mod tests;
