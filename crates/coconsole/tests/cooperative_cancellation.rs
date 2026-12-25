//! Cooperative cancellation: macro handlers and hooks receive the
//! invocation token through `#[cancellation]`; a handler-initiated request
//! is visible to finally hooks, and an async handler observes one during
//! awaited work, releasing RAII guards on the way out. Entry and
//! pre-handler cancellation are pinned in `src/dispatch/tests.rs`.

use std::{
    future::Future,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, Waker},
};

use crate::common::{SyncOutcome, execute_nested, execute_nested_async};
use coconsole::{CancellationToken, CommandError, Hooks, command};

mod common;

mod observing_hooks {
    use coconsole::{CancellationObserver, CommandError, before, finally};

    pub use crate::common::{record, take_calls};

    #[before]
    pub fn observe_before(#[cancellation] token: CancellationObserver) -> Result<(), CommandError> {
        record(format!("before:{}", token.is_cancelled()));
        Ok(())
    }

    #[finally]
    pub fn observe_cancellation(
        #[cancellation] token: CancellationObserver,
    ) -> Result<(), CommandError> {
        record(format!("finally:{}", token.is_cancelled()));
        Ok(())
    }
}

#[test]
fn sync_handler_receives_the_invocation_token() {
    static CAPTURED: Mutex<Option<CancellationToken>> = Mutex::new(None);
    static GUARD_DROPPED: AtomicBool = AtomicBool::new(false);

    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            GUARD_DROPPED.store(true, Ordering::SeqCst);
        }
    }

    #[command]
    fn leaf(#[cancellation] token: CancellationToken) -> Result<(), CommandError> {
        let _guard = Guard;
        assert!(!token.is_cancelled());
        *CAPTURED.lock().unwrap() = Some(token);
        Ok(())
    }

    let commands = crate::common::commands_of(leaf::COMMAND);

    let outcome =
        execute_nested("tool", &commands, &[], None, None, None, ["tool", "leaf"]).unwrap();

    assert!(matches!(outcome, SyncOutcome::Returned(_)));
    assert!(GUARD_DROPPED.load(Ordering::SeqCst));
    let captured = CAPTURED
        .lock()
        .unwrap()
        .clone()
        .expect("handler received a token");
    assert!(!captured.is_cancelled());
    captured.cancel();
    assert!(captured.is_cancelled());
}

#[test]
fn handler_can_request_cancellation_and_hooks_observe_it() {
    #[command]
    fn leaf(#[cancellation] token: CancellationToken) -> Result<(), CommandError> {
        observing_hooks::record("handler");
        token.cancel();
        Err(CommandError::general("handler stopped"))
    }

    let commands = crate::common::commands_of(leaf::COMMAND);
    let hooks = Hooks::compose(|hooks| {
        hooks.register(observing_hooks::observe_before::HOOK);
        hooks.register(observing_hooks::observe_cancellation::HOOK);
    })
    .unwrap();
    observing_hooks::take_calls();

    let outcome = execute_nested(
        "tool",
        &commands,
        &[],
        None,
        Some(&hooks),
        None,
        ["tool", "leaf"],
    )
    .unwrap();
    let result = common::returned_unit_result(outcome);
    let error = result.unwrap_err();

    assert_eq!(error.message(), "handler stopped");
    assert_eq!(
        observing_hooks::take_calls(),
        ["before:false", "handler", "finally:true"]
    );
}

#[test]
fn async_handler_wakes_during_await_and_releases_its_guard() {
    static CAPTURED: Mutex<Option<CancellationToken>> = Mutex::new(None);
    static GUARD_DROPPED: AtomicBool = AtomicBool::new(false);

    #[command]
    async fn leaf(#[cancellation] token: CancellationToken) -> Result<(), CommandError> {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                GUARD_DROPPED.store(true, Ordering::SeqCst);
            }
        }
        *CAPTURED.lock().unwrap() = Some(token.clone());
        let _guard = Guard;
        token.cancelled().await;
        Err(CommandError::general("cancelled"))
    }

    let commands = crate::common::commands_of(leaf::COMMAND);

    let mut future = Box::pin(execute_nested_async(
        "tool",
        &commands,
        &[],
        None,
        None,
        None,
        ["tool", "leaf"],
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(future.as_mut().poll(&mut context), Poll::Pending));
    assert!(!GUARD_DROPPED.load(Ordering::SeqCst));

    let source = CAPTURED
        .lock()
        .unwrap()
        .clone()
        .expect("handler captured its token before awaiting");
    assert!(!source.is_cancelled());
    source.cancel();

    let outcome = match future.as_mut().poll(&mut context) {
        Poll::Ready(outcome) => outcome,
        Poll::Pending => panic!("handler stayed pending after cancellation"),
    };
    // A handler returning `Err` surfaces at this layer as a returned
    // `Result<_, CommandError>` value; the output layer renders it as the error.
    let result = common::returned_unit_result(outcome.expect("executor outcome"));
    let error = result.unwrap_err();
    assert_eq!(error.message(), "cancelled");
    assert!(GUARD_DROPPED.load(Ordering::SeqCst));
}
