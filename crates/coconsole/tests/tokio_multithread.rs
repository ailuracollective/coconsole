//! Declarative multithread Tokio opt-in: an application that opts in
//! on the composition draft runs on a `MultiThread` runtime, applications
//! that do not opt in stay on `current_thread`, and the nested-runtime
//! refusal and help fast path are unchanged.

#![cfg(feature = "tokio-multithread")]

mod common;
use crate::common::{
    assert_help_inside_runtime, assert_nested_runtime_rejected, flavor, greet, plain_leaf,
    returned, show,
};

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::common::{TokioFlavor, execute_nested_tokio, execute_root_tokio};
use coconsole::{Application, command};
use tokio::runtime::Handle;

#[test]
fn root_opt_in_creates_a_multi_thread_runtime() {
    let app = Application::new("tool")
        .tokio_multithread()
        .root(greet::COMMAND)
        .unwrap();
    assert!(Handle::try_current().is_err());

    let outcome = execute_root_tokio(&app, None, ["tool", "World"]).unwrap();
    assert_eq!(common::returned(outcome), "World on multi_thread");
    // The framework-owned runtime ended with the call; none leaks into the caller.
    assert!(Handle::try_current().is_err());
}

#[test]
fn root_without_opt_in_stays_on_current_thread() {
    let app = Application::new("tool").root(show::COMMAND).unwrap();
    let outcome = execute_root_tokio(&app, None, ["tool"]).unwrap();
    assert_eq!(returned(outcome), "current_thread");
}

#[test]
fn nested_opt_in_creates_a_multi_thread_runtime() {
    let commands = crate::common::commands_of(show::COMMAND);

    let outcome = execute_nested_tokio(
        "tool",
        &commands,
        &[],
        None,
        None,
        None,
        TokioFlavor::MultiThread,
        ["tool", "show"],
    )
    .unwrap();
    assert_eq!(returned(outcome), "multi_thread");
}

#[test]
fn nested_sync_leaf_keeps_the_synchronous_result_on_multi_thread() {
    let commands = crate::common::commands_of(plain_leaf::COMMAND);

    let outcome = execute_nested_tokio(
        "tool",
        &commands,
        &[],
        None,
        None,
        None,
        TokioFlavor::MultiThread,
        ["tool", "plain"],
    )
    .unwrap();
    assert_eq!(returned(outcome), "plain");
}

#[test]
fn multithread_entry_rejects_a_nested_runtime_without_polling() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);

    #[command]
    async fn greet() -> String {
        CALLS.fetch_add(1, Ordering::SeqCst);
        "polled".to_owned()
    }

    let app = Application::new("tool")
        .tokio_multithread()
        .root(greet::COMMAND)
        .unwrap();
    assert_nested_runtime_rejected(&app);
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
}

#[test]
fn help_with_opt_in_inside_a_runtime_starts_no_runtime() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);

    #[command]
    async fn greet() -> String {
        CALLS.fetch_add(1, Ordering::SeqCst);
        "polled".to_owned()
    }

    let app = Application::new("tool")
        .tokio_multithread()
        .root(greet::COMMAND)
        .unwrap();
    assert_help_inside_runtime(&app);
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
}

#[test]
fn owned_multi_thread_runtime_drives_timers() {
    #[command]
    async fn nap() -> String {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        format!("slept on {}", flavor())
    }

    let app = Application::new("tool")
        .tokio_multithread()
        .root(nap::COMMAND)
        .unwrap();
    assert_eq!(
        common::returned(execute_root_tokio(&app, None, ["tool"]).unwrap()),
        "slept on multi_thread"
    );
}

#[test]
fn draft_setter_before_commands_composition_still_selects_multi_thread() {
    #[command]
    async fn show() -> String {
        flavor().to_owned()
    }

    let commands = crate::common::commands_of(show::COMMAND);
    let app = Application::new("tool")
        .tokio_multithread()
        .commands(commands)
        .unwrap();
    assert_eq!(app.capture(["tool", "show"]).run().stdout, "multi_thread\n");
}
