//! Cooperative cancellation contract for one invocation (see
//! `super::ExecutionContext`).
//!
//! Core carries only the contract: a runtime supplies the
//! implementation (the facade owns the production token) and the
//! context holds it behind this trait. Cancellation is cooperative —
//! it never forcibly interrupts blocking work, and panics are not
//! converted into cancellation outcomes.

use std::any::Any;
use std::future::Future;
use std::pin::Pin;

/// Source of cooperative cancellation requests for one invocation.
///
/// Clones of the owning handle share one state: cancelling through
/// any clone is observable through every clone, and
/// [`cancelled`](Self::cancelled) futures wake then.
pub trait CancellationSource: Any + Send + Sync {
    /// Whether cancellation has been requested through any clone.
    fn is_cancelled(&self) -> bool;

    /// Requests cancellation. Idempotent: later requests have no effect.
    fn cancel(&self);

    /// Resolves once cancellation has been requested through any clone.
    ///
    /// If cancellation was already requested, the future is
    /// immediately ready.
    fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// A cancellation source that never cancels.
///
/// The default held by a context built without a runtime-supplied
/// source; awaiting its [`cancelled`](CancellationSource::cancelled)
/// future never resolves.
#[derive(Debug, Default)]
pub struct NoopCancellationSource;

impl CancellationSource for NoopCancellationSource {
    fn is_cancelled(&self) -> bool {
        false
    }

    fn cancel(&self) {}

    fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::pending())
    }
}
