//! Daemon control: a long-lived scope over repeated captured invocations.
//!
//! The consumer still owns the loop, the stop policy and supervision. This
//! module supplies the shared shutdown/reload tokens and one loop helper that
//! reuses the composed application per iteration.

use std::ffi::OsString;
use std::ops::ControlFlow;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

use crate::App;
use crate::CancellationToken;
use crate::ProcessOutcome;

impl App {
    /// Starts a daemon control scope over this application.
    ///
    /// Process signals still reach the in-flight invocation through the
    /// existing bridge when the application opted into `signals()`; the
    /// daemon tokens cover the loop itself and can be requested
    /// programmatically from any thread or service.
    pub fn daemon(&self) -> Daemon<'_> {
        Daemon {
            app: self,
            args: None,
            shutdown: CancellationToken::new(),
            reload: Arc::new(ReloadState::default()),
            stop_on_failure: true,
            max_iterations: None,
        }
    }
}

/// One daemon scope: shared tokens plus the application they drive.
pub struct Daemon<'a> {
    app: &'a App,
    args: Option<Vec<OsString>>,
    shutdown: CancellationToken,
    reload: Arc<ReloadState>,
    stop_on_failure: bool,
    max_iterations: Option<u64>,
}

impl<'a> Daemon<'a> {
    /// Sets the invocation arguments; the process arguments are used when
    /// unset.
    #[must_use]
    pub fn args<I, T>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        self.args = Some(args.into_iter().map(Into::into).collect());
        self
    }

    /// Whether a non-success status ends the loop (default `true`).
    #[must_use]
    pub fn stop_on_failure(mut self, stop: bool) -> Self {
        self.stop_on_failure = stop;
        self
    }

    /// Ends the loop after this many iterations.
    #[must_use]
    pub fn max_iterations(mut self, iterations: u64) -> Self {
        self.max_iterations = Some(iterations);
        self
    }

    /// The loop's shutdown handle, shared by every clone.
    pub fn shutdown(&self) -> Shutdown {
        Shutdown {
            token: self.shutdown.clone(),
        }
    }

    /// The loop's reload handle, shared by every clone.
    pub fn reload(&self) -> Reload {
        Reload {
            state: Arc::clone(&self.reload),
        }
    }

    fn effective_args(&self) -> Vec<OsString> {
        self.args
            .clone()
            .unwrap_or_else(|| std::env::args_os().collect())
    }

    /// One captured invocation on the synchronous path.
    pub fn invoke(&self) -> ProcessOutcome {
        self.app.capture(self.effective_args()).run()
    }

    /// One captured invocation on the asynchronous path.
    pub async fn invoke_async(&self) -> ProcessOutcome {
        self.app.capture(self.effective_args()).run_async().await
    }

    /// Runs the invocation repeatedly under this scope's policy.
    ///
    /// The loop ends on shutdown, on the first non-success status
    /// (`stop_on_failure`) or after [`max_iterations`](Self::max_iterations).
    /// A shutdown requested during an invocation reports success.
    pub async fn run(&self) -> ExitCode {
        self.run_with(|_outcome| ControlFlow::Continue(())).await
    }

    /// Runs the invocation repeatedly until `decide` breaks.
    ///
    /// `decide` is synchronous and receives the last outcome: the loop owns
    /// awaiting the invocation and any pacing you add to the command itself.
    /// Capture the [`Daemon`] from the surrounding scope when the decision
    /// needs its shutdown or reload handles. A shutdown requested
    /// before an iteration stops the loop with success.
    pub async fn run_with<F>(&self, mut decide: F) -> ExitCode
    where
        F: FnMut(&ProcessOutcome) -> ControlFlow<ExitCode>,
    {
        let mut iterations = 0_u64;
        loop {
            if self.shutdown.is_cancelled() {
                return ExitCode::SUCCESS;
            }
            let outcome = self.invoke_async().await;
            iterations += 1;
            if let ControlFlow::Break(code) = decide(&outcome) {
                return code;
            }
            if self.stop_on_failure && outcome.exit_code != ExitCode::SUCCESS {
                return if self.shutdown.is_cancelled() {
                    ExitCode::SUCCESS
                } else {
                    outcome.exit_code
                };
            }
            if self.max_iterations.is_some_and(|max| iterations >= max) {
                return outcome.exit_code;
            }
        }
    }
}

/// Shared shutdown request for a daemon loop.
#[derive(Clone)]
pub struct Shutdown {
    token: CancellationToken,
}

impl Shutdown {
    /// Whether shutdown was requested.
    pub fn requested(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Requests shutdown; idempotent and visible to every clone.
    pub fn request(&self) {
        self.token.cancel();
    }

    /// Resolves once shutdown is requested.
    pub async fn wait(&self) {
        self.token.cancelled().await;
    }
}

/// Reload requests for a daemon loop, with a monotonically increasing
/// generation so a consumer can tell reloads apart.
#[derive(Clone)]
pub struct Reload {
    state: Arc<ReloadState>,
}

impl Reload {
    /// The current reload generation.
    pub fn generation(&self) -> u64 {
        self.state.generation.load(Ordering::SeqCst)
    }

    /// Requests one reload; every waiter wakes.
    pub fn request(&self) {
        self.state.generation.fetch_add(1, Ordering::SeqCst);
        let wakers = std::mem::take(&mut *crate::sync::lock(&self.state.wakers));
        for waker in wakers {
            waker.wake();
        }
    }

    /// Resolves with the next generation after this call's generation.
    pub async fn wait(&self) -> u64 {
        let observed = self.generation();
        std::future::poll_fn(move |context| {
            let generation = self.generation();
            if generation != observed {
                return Poll::Ready(generation);
            }
            let mut wakers = crate::sync::lock(&self.state.wakers);
            // Re-check under the same lock `request` takes.
            let generation = self.generation();
            if generation != observed {
                return Poll::Ready(generation);
            }
            wakers.push(context.waker().clone());
            Poll::Pending
        })
        .await
    }
}

#[derive(Default)]
struct ReloadState {
    generation: AtomicU64,
    wakers: Mutex<Vec<Waker>>,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::test_support::complete;

    #[test]
    fn shutdown_request_is_shared_by_clones() {
        let token = CancellationToken::new();
        let shutdown = Shutdown {
            token: token.clone(),
        };
        let clone = shutdown.clone();
        assert!(!shutdown.requested());
        clone.request();
        assert!(shutdown.requested());
        complete(shutdown.wait());
    }

    #[test]
    fn reload_generation_advances_and_wakes_a_waiter() {
        let state = Arc::new(ReloadState::default());
        let reload = Reload {
            state: Arc::clone(&state),
        };
        assert_eq!(reload.generation(), 0);

        let waiter = reload.clone();
        let handle = std::thread::spawn(move || complete(waiter.wait()));
        std::thread::sleep(Duration::from_millis(10));
        reload.request();

        assert_eq!(handle.join().expect("waiter thread"), 1);
        assert_eq!(reload.generation(), 1);
    }
}
