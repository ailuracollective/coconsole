//! Facade-owned cooperative cancellation contract and its production
//! token implementation.
//!
//! Clones share one state: cancelling through any clone is observable
//! through every clone, and [`cancelled`](Self::cancelled) futures wake
//! then. Cancellation never forcibly interrupts blocking work, and
//! panics are not converted into cancellation outcomes.

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};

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

    /// A short diagnostic label naming this source implementation.
    fn debug_label(&self) -> &'static str;
}

/// Cooperative cancellation request and observation for one invocation.
#[derive(Clone)]
pub struct CancellationToken {
    /// Owned shared state, or a delegation to another source.
    inner: TokenInner,
}

/// State behind a token: freshly owned, or delegated to a source
/// supplied by a runtime composition that already owns the state.
#[derive(Clone)]
enum TokenInner {
    /// This token owns its cancellation state.
    Owned(Arc<CancellationInner>),
    /// This token delegates to another source's state.
    Delegated(Arc<dyn CancellationSource>),
}

/// Shared inner state behind every clone of an owned token.
struct CancellationInner {
    /// Mutex-guarded cancellation state shared by all token clones and
    /// their waiter registrations.
    state: Mutex<CancellationState>,
    /// Monotonic counter handing out unique per-future registration ids.
    next_registration: AtomicU64,
}

/// Mutex-guarded cancellation flag and pending waiter registrations.
struct CancellationState {
    /// Whether cancellation has been requested; once true it stays true.
    cancelled: bool,
    // Registrations are keyed by a unique per-future id, never by waker
    // identity: futures of one task share an equivalent waker, so removing
    // by `will_wake` would deregister a still-pending sibling.
    wakers: Vec<(u64, Waker)>,
}

impl CancellationInner {
    /// Locks the shared state, recovering from poisoning instead of wedging
    /// cancellation: a poisoned lock only means a previous holder panicked,
    /// and the guarded flag/waker state remains readable either way.
    fn lock_state(&self) -> MutexGuard<'_, CancellationState> {
        crate::sync::lock(&self.state)
    }
}

/// Requests cancellation on an owned state and wakes every waiter.
fn cancel_owned(inner: &CancellationInner) {
    let wakers = {
        let mut state = inner.lock_state();
        if state.cancelled {
            Vec::new()
        } else {
            state.cancelled = true;
            std::mem::take(&mut state.wakers)
        }
    };
    for (_registration, waker) in wakers {
        waker.wake();
    }
}

impl CancellationToken {
    /// Creates a token that starts uncancelled.
    pub fn new() -> Self {
        Self {
            inner: TokenInner::Owned(Arc::new(CancellationInner {
                state: Mutex::new(CancellationState {
                    cancelled: false,
                    wakers: Vec::new(),
                }),
                next_registration: AtomicU64::new(1),
            })),
        }
    }

    /// Wraps an existing cancellation source so generated adapters can
    /// hand handlers and middleware the concrete facade token type while
    /// the invocation's shared state stays in the supplied source. Hooks
    /// receive the read-only observer instead.
    #[doc(hidden)]
    pub fn from_source(source: Arc<dyn CancellationSource>) -> Self {
        Self {
            inner: TokenInner::Delegated(source),
        }
    }

    /// Requests cancellation. Idempotent: later requests have no effect.
    pub fn cancel(&self) {
        CancellationSource::cancel(self)
    }

    /// Whether cancellation has been requested through any clone.
    pub fn is_cancelled(&self) -> bool {
        CancellationSource::is_cancelled(self)
    }

    /// Resolves once cancellation has been requested through any clone.
    ///
    /// If the token is already cancelled, the future is immediately ready.
    /// Dropping the future before cancellation deregisters its waker, so
    /// abandoned waiters do not accumulate in the token state.
    pub fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        CancellationSource::cancelled(self)
    }
}

/// Read-only observation of one invocation's cooperative cancellation.
///
/// Lifecycle hooks receive this handle through `#[cancellation]`: they can
/// observe whether cancellation was requested by the consumer, a signal, or
/// the handler, but expose no method to request cancellation themselves.
///
/// ```compile_fail,E0599
/// use coconsole::CancellationObserver;
///
/// fn try_to_cancel(observer: CancellationObserver) {
///     observer.cancel();
/// }
/// ```
#[derive(Clone)]
pub struct CancellationObserver {
    /// The invocation's shared cancellation source.
    source: Arc<dyn CancellationSource>,
}

impl CancellationObserver {
    /// Wraps the invocation's cancellation source for a read-only hook view.
    #[doc(hidden)]
    pub fn from_source(source: Arc<dyn CancellationSource>) -> Self {
        Self { source }
    }

    /// Whether cancellation has been requested through the invocation.
    pub fn is_cancelled(&self) -> bool {
        self.source.is_cancelled()
    }

    /// Resolves once cancellation has been requested for the invocation.
    ///
    /// If cancellation was already requested, the future is immediately ready.
    pub fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.source.cancelled()
    }
}

impl fmt::Debug for CancellationObserver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CancellationObserver")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

/// Creates the invocation's cooperative cancellation handle.
///
/// One per invocation, created alongside the invocation context. When
/// the application opted into signal bridging, the installed handler
/// cancels this invocation's token; a signal that arrived before
/// registration pre-cancels it here. No-op otherwise.
#[doc(hidden)]
pub fn generated_invocation_cancellation() -> Arc<dyn CancellationSource> {
    let token = CancellationToken::new();
    #[cfg(feature = "signals")]
    crate::input::signals::register(&token);
    Arc::new(token)
}

impl CancellationSource for CancellationToken {
    fn is_cancelled(&self) -> bool {
        match &self.inner {
            TokenInner::Owned(inner) => inner.lock_state().cancelled,
            TokenInner::Delegated(source) => source.is_cancelled(),
        }
    }

    fn cancel(&self) {
        match &self.inner {
            TokenInner::Owned(inner) => cancel_owned(inner),
            TokenInner::Delegated(source) => source.cancel(),
        }
    }

    fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        match &self.inner {
            TokenInner::Owned(inner) => Box::pin(Cancelled {
                token: self,
                registration: inner.next_registration.fetch_add(1, Ordering::SeqCst),
            }),
            TokenInner::Delegated(source) => source.cancelled(),
        }
    }

    fn debug_label(&self) -> &'static str {
        "facade-cancellation-token"
    }
}

/// Future returned by [`CancellationToken::cancelled`] for owned tokens.
///
/// Registers the polling waker under this future's own registration id on
/// each pending poll (replacing only its previous entry) and removes that
/// id on drop, so a dropped waiter neither wakes later nor deregisters a
/// sibling that happens to share the same task waker.
struct Cancelled<'a> {
    /// The token whose cancellation this future waits for.
    token: &'a CancellationToken,
    /// Registration id used to deregister on drop.
    registration: u64,
}

impl Future for Cancelled<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        let TokenInner::Owned(inner) = &this.token.inner else {
            unreachable!("delegated tokens delegate cancelled() to their source");
        };
        let mut state = inner.lock_state();
        if state.cancelled {
            return Poll::Ready(());
        }
        // Re-checking under the same lock that `cancel` sets the flag
        // under closes the register-or-miss race: a cancellation either
        // lands before this registration (observed above) or drains
        // this waker after it.
        state.wakers.retain(|entry| entry.0 != this.registration);
        state
            .wakers
            .push((this.registration, context.waker().clone()));
        Poll::Pending
    }
}

impl Drop for Cancelled<'_> {
    fn drop(&mut self) {
        if let TokenInner::Owned(inner) = &self.token.inner {
            inner
                .lock_state()
                .wakers
                .retain(|entry| entry.0 != self.registration);
        }
    }
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for CancellationToken {
    fn eq(&self, other: &Self) -> bool {
        match (&self.inner, &other.inner) {
            (TokenInner::Owned(left), TokenInner::Owned(right)) => Arc::ptr_eq(left, right),
            (TokenInner::Delegated(left), TokenInner::Delegated(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}

impl Eq for CancellationToken {}

impl fmt::Debug for CancellationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CancellationToken")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::CancellationToken;

    struct CountingWaker {
        wakes: std::sync::atomic::AtomicUsize,
        woken: std::sync::atomic::AtomicBool,
    }

    impl CountingWaker {
        fn new() -> std::sync::Arc<Self> {
            std::sync::Arc::new(Self {
                wakes: std::sync::atomic::AtomicUsize::new(0),
                woken: std::sync::atomic::AtomicBool::new(false),
            })
        }
    }

    impl std::task::Wake for CountingWaker {
        fn wake(self: std::sync::Arc<Self>) {
            self.wakes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.woken.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn token_clone_cancel_is_observed_by_every_clone() {
        let token = CancellationToken::new();
        let clone = token.clone();
        assert!(!token.is_cancelled());
        assert!(!clone.is_cancelled());

        clone.cancel();
        clone.cancel();

        assert!(token.is_cancelled());
        assert!(clone.is_cancelled());
    }

    #[test]
    fn cancelled_future_is_ready_once_cancelled_and_wakes_waiters() {
        use std::future::Future;
        use std::sync::atomic::Ordering;
        use std::task::{Context, Poll};

        let token = CancellationToken::new();
        let waker_state = CountingWaker::new();
        let waker = std::task::Waker::from(waker_state.clone());
        let mut waiter_context = Context::from_waker(&waker);
        let mut cancelled = Box::pin(token.cancelled());

        assert!(matches!(
            cancelled.as_mut().poll(&mut waiter_context),
            Poll::Pending
        ));
        assert_eq!(waker_state.wakes.load(Ordering::SeqCst), 0);

        token.cancel();

        assert_eq!(waker_state.wakes.load(Ordering::SeqCst), 1);
        assert!(matches!(
            cancelled.as_mut().poll(&mut waiter_context),
            Poll::Ready(())
        ));
    }

    #[test]
    fn dropped_waiter_future_deregisters_its_waker() {
        use std::future::Future;
        use std::sync::atomic::Ordering;
        use std::task::{Context, Poll};

        let token = CancellationToken::new();
        let dropped_state = CountingWaker::new();
        let live_state = CountingWaker::new();

        {
            let mut dropped = Box::pin(token.cancelled());
            let dropped_waker = std::task::Waker::from(dropped_state.clone());
            assert!(matches!(
                dropped
                    .as_mut()
                    .poll(&mut Context::from_waker(&dropped_waker)),
                Poll::Pending
            ));
        }

        let mut live = Box::pin(token.cancelled());
        let live_waker = std::task::Waker::from(live_state.clone());
        assert!(matches!(
            live.as_mut().poll(&mut Context::from_waker(&live_waker)),
            Poll::Pending
        ));

        token.cancel();

        assert_eq!(dropped_state.wakes.load(Ordering::SeqCst), 0);
        assert_eq!(live_state.wakes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn dropping_one_waiter_keeps_a_sibling_sharing_the_waker_registered() {
        use std::future::Future;
        use std::task::{Context, Poll};

        let token = CancellationToken::new();
        let shared_state = CountingWaker::new();
        let shared_waker = std::task::Waker::from(shared_state.clone());

        let mut first = Box::pin(token.cancelled());
        let mut second = Box::pin(token.cancelled());
        let mut context = Context::from_waker(&shared_waker);
        assert!(matches!(first.as_mut().poll(&mut context), Poll::Pending));
        assert!(matches!(second.as_mut().poll(&mut context), Poll::Pending));

        drop(first);
        token.cancel();

        // The surviving sibling was still registered under its own id, so
        // cancellation woke the shared task waker instead of nobody.
        assert!(shared_state.wakes.load(std::sync::atomic::Ordering::SeqCst) >= 1);
        assert!(matches!(
            second.as_mut().poll(&mut context),
            Poll::Ready(())
        ));
    }

    #[test]
    fn cancel_racing_waker_registration_never_loses_the_wakeup() {
        use std::future::Future;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::task::{Context, Poll, Waker};
        use std::time::{Duration, Instant};

        let deadline = Instant::now() + Duration::from_secs(30);
        for iteration in 0..512 {
            let token = CancellationToken::new();
            let start = Arc::new(AtomicBool::new(false));
            let cancelling = {
                let token = token.clone();
                let start = start.clone();
                std::thread::spawn(move || {
                    while !start.load(Ordering::SeqCst) {
                        std::hint::spin_loop();
                    }
                    token.cancel();
                })
            };
            let state = CountingWaker::new();
            let waker = Waker::from(state.clone());
            let mut waiter_context = Context::from_waker(&waker);
            let mut future = Box::pin(token.cancelled());
            start.store(true, Ordering::SeqCst);

            let mut registered = false;
            loop {
                match future.as_mut().poll(&mut waiter_context) {
                    Poll::Ready(()) => break,
                    Poll::Pending => {
                        registered = true;
                        while !state.woken.swap(false, Ordering::SeqCst) {
                            assert!(
                                Instant::now() < deadline,
                                "lost wakeup at iteration {iteration}"
                            );
                            std::hint::spin_loop();
                        }
                    }
                }
            }
            cancelling.join().unwrap();
            if registered {
                assert!(
                    state.wakes.load(Ordering::SeqCst) >= 1,
                    "iteration {iteration}: registered waker was never woken"
                );
            }
        }
    }

    #[test]
    fn cancel_wakes_every_registered_waiter_exactly_once() {
        use std::future::Future;
        use std::sync::atomic::Ordering;
        use std::task::{Context, Poll, Waker};

        let token = CancellationToken::new();
        let states: Vec<_> = (0..3).map(|_| CountingWaker::new()).collect();
        let wakers: Vec<Waker> = states
            .iter()
            .map(|state| Waker::from(state.clone()))
            .collect();
        let mut futures: Vec<_> = (0..3).map(|_| Box::pin(token.cancelled())).collect();

        for (future, waker) in futures.iter_mut().zip(&wakers) {
            let mut context = Context::from_waker(waker);
            assert!(matches!(future.as_mut().poll(&mut context), Poll::Pending));
        }
        token.cancel();
        for (index, (future, waker)) in futures.iter_mut().zip(&wakers).enumerate() {
            assert_eq!(
                states[index].wakes.load(Ordering::SeqCst),
                1,
                "waiter {index}"
            );
            let mut context = Context::from_waker(waker);
            assert!(matches!(
                future.as_mut().poll(&mut context),
                Poll::Ready(())
            ));
        }
    }

    #[test]
    fn cancel_after_waiter_drop_completes_without_deadlock() {
        use std::future::Future;
        use std::task::{Context, Poll, Waker};

        let token = CancellationToken::new();
        {
            let waker = Waker::from(CountingWaker::new());
            let mut context = Context::from_waker(&waker);
            let mut future = Box::pin(token.cancelled());
            assert!(matches!(future.as_mut().poll(&mut context), Poll::Pending));
        }
        token.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn observer_observes_cancellation_without_requesting_it() {
        use super::CancellationObserver;
        use std::sync::Arc;

        let source = Arc::new(CancellationToken::new());
        let observer = CancellationObserver::from_source(source.clone());
        assert!(!observer.is_cancelled());

        source.cancel();

        assert!(observer.is_cancelled());
    }

    #[test]
    fn delegated_token_observes_the_source_state() {
        use std::sync::Arc;

        let source = Arc::new(CancellationToken::new());
        let delegated = CancellationToken::from_source(source.clone());
        assert!(!delegated.is_cancelled());

        source.cancel();

        assert!(delegated.is_cancelled());
        assert_eq!(delegated, CancellationToken::from_source(source));
    }
}
