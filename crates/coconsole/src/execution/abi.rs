//! Generated-code ABI surfaces: adapter shapes and the execution result
//! generated adapters produce.

use std::any::Any;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::cancellation::CancellationSource;
use crate::core_contracts::error::CommandError;
use crate::execution::context::ExecutionContext;
use crate::output::OutputMode;
use crate::parser::Invocation;
use coconsole_container::Registry;

/// Tokio runtime flavor selected declaratively before running.
///
/// `CurrentThread` is the default flavor of captured Tokio execution;
/// `MultiThread` is the explicit opt-in selected on the application
/// draft or through a composed setter before execution begins. The tag
/// is a plain value with no Tokio dependency of its
/// own; the draft field holding it exists only with the `tokio` feature,
/// so a synchronous build resolves no Tokio dependency because this
/// option exists.
#[cfg(feature = "tokio")]
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TokioFlavor {
    /// One-threaded runtime; the default.
    #[default]
    CurrentThread,
    /// Worker-pool runtime; requires the `tokio-multithread` feature.
    MultiThread,
}

/// Generated callback for a synchronous command.
///
/// The third argument is the application's frozen registry, present only when
/// the application supplied one; generated adapters resolve injected
/// parameters from it after CLI binding and before the handler runs. The
/// fourth argument is the invocation's cooperative cancellation token;
/// generated adapters hand it to handlers that declare `#[cancellation]`.
#[doc(hidden)]
pub type SyncAdapter = fn(
    &Invocation,
    Option<Box<dyn Any>>,
    Option<&Registry>,
    Arc<dyn CancellationSource>,
    &ExecutionContext,
    OutputMode,
) -> Result<Box<dyn Any>, CommandError>;

/// Generated callback for an asynchronous command.
///
/// The returned future borrows the invocation and the frozen registry for
/// the call's duration. Polling it is the caller's executor job: this
/// framework never polls it implicitly, starts no runtime, and calls no
/// `block_on`; synchronous handlers run inline and may block the polling
/// thread. Arguments mirror [`SyncAdapter`].
#[doc(hidden)]
pub type AsyncAdapter = for<'a> fn(
    &'a Invocation,
    Option<Box<dyn Any>>,
    Option<&'a Registry>,
    Arc<dyn CancellationSource>,
    &'a ExecutionContext,
    OutputMode,
) -> Pin<
    Box<dyn Future<Output = Result<Box<dyn Any>, CommandError>> + Send + 'a>,
>;

/// An execution result before applying the process output policy.
#[doc(hidden)]
#[derive(Debug)]
pub enum SyncOutcome {
    /// Help or version text; no handler was invoked.
    Display(String),
    /// The selected handler's return value, preserved for result normalization.
    Returned(Box<dyn Any>),
}
