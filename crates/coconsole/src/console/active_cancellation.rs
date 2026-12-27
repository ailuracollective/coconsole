//! Per-invocation (thread-local, per-poll for async) registration of
//! the current invocation's cancellation token, so components that do not
//! receive the token directly (such as the `Console` facade) can observe
//! cancellation.
//!
//! Mirrors [`DiagnosticCapture`]: a thread-local stack for synchronous
//! dispatch and a future wrapper that enters the token around every poll
//! for asynchronous dispatch. Guards remove their own entry by identity
//! (not by LIFO position), so nested or interleaved dispatch cannot
//! corrupt an outer invocation's observation. Outside of dispatch (tests,
//! direct `Console` use) no token is registered and [`is_cancelled`]
//! returns `false`.
//!
//! Reentrancy: [`CancellationSource::is_cancelled`] must not re-enter
//! [`is_cancelled`] (or otherwise touch this thread-local stack); doing so
//! panics on the `RefCell` borrow. The built-in `CancellationToken` is
//! safe. Cancellation is also per-thread/per-poll: a token registered on
//! the dispatch thread is not visible to spawned tasks or between async
//! poll segments.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use crate::CancellationSource;

thread_local! {
    static ACTIVE_STACK: RefCell<Vec<Arc<dyn CancellationSource>>> = RefCell::new(Vec::new());
}

/// A registered cancellation token for one invocation.
#[derive(Clone)]
pub(crate) struct ActiveCancellation {
    token: Option<Arc<dyn CancellationSource>>,
}

impl ActiveCancellation {
    /// Registers `token` for the duration of the invocation.
    pub(crate) fn for_token(token: Arc<dyn CancellationSource>) -> Self {
        Self { token: Some(token) }
    }

    /// Enters this token on the current thread until the guard drops.
    pub(crate) fn enter(&self) -> ActiveCancellationGuard {
        if let Some(token) = &self.token {
            ACTIVE_STACK.with(|stack| stack.borrow_mut().push(token.clone()));
        }
        ActiveCancellationGuard {
            token: self.token.clone(),
        }
    }
}

/// Guard removing the entered token from the current thread's stack on
/// drop (including unwinding), by identity rather than by LIFO position.
pub(crate) struct ActiveCancellationGuard {
    token: Option<Arc<dyn CancellationSource>>,
}

impl Drop for ActiveCancellationGuard {
    fn drop(&mut self) {
        if let Some(token) = &self.token {
            ACTIVE_STACK.with(|stack| {
                let mut stack = stack.borrow_mut();
                if let Some(position) = stack
                    .iter()
                    .rposition(|entered| Arc::ptr_eq(entered, token))
                {
                    stack.remove(position);
                }
            });
        }
    }
}

/// Future wrapper entering the token around every poll of the inner
/// future (per-invocation isolation for async dispatch).
pub(crate) struct ActiveCancellationFuture<F> {
    capture: ActiveCancellation,
    inner: Pin<Box<F>>,
}

impl<F> ActiveCancellationFuture<F> {
    pub(crate) fn new(capture: ActiveCancellation, future: F) -> Self {
        Self {
            capture,
            inner: Box::pin(future),
        }
    }
}

impl<F: Future> Future for ActiveCancellationFuture<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = self.get_mut();
        let _guard = this.capture.enter();
        this.inner.as_mut().poll(cx)
    }
}

/// Whether the currently registered invocation token (on this thread's
/// stack) has been cancelled. Returns `false` when none is registered.
pub(crate) fn is_cancelled() -> bool {
    ACTIVE_STACK.with(|stack| {
        stack
            .borrow()
            .last()
            .is_some_and(|token| token.is_cancelled())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CancellationToken;
    use std::sync::Arc;

    #[test]
    fn nested_guards_remove_by_identity() {
        let outer = CancellationToken::new();
        let inner = CancellationToken::new();
        let outer_guard = ActiveCancellation::for_token(Arc::new(outer.clone())).enter();
        let inner_guard = ActiveCancellation::for_token(Arc::new(inner.clone())).enter();
        // inner is on top
        assert!(!is_cancelled());
        inner.cancel();
        assert!(is_cancelled());
        // drop inner: outer should be observed again (not cancelled)
        drop(inner_guard);
        assert!(!is_cancelled());
        outer.cancel();
        assert!(is_cancelled());
        drop(outer_guard);
        assert!(!is_cancelled());
    }

    #[test]
    fn out_of_order_drop_keeps_correct_token() {
        let a = CancellationToken::new();
        let b = CancellationToken::new();
        let ga = ActiveCancellation::for_token(Arc::new(a.clone())).enter();
        let gb = ActiveCancellation::for_token(Arc::new(b.clone())).enter();
        // drop outer first
        drop(ga);
        // b still registered
        b.cancel();
        assert!(is_cancelled());
        drop(gb);
        assert!(!is_cancelled());
        let _ = a;
    }
}
