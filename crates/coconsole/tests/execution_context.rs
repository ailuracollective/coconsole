//! Invocation-scoped execution context: the facade builds one context per
//! invocation at dispatch, adapters can read its metadata and execution
//! mode (availability derives from the mode), and concurrent invocations
//! never share it.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::common::support::complete;
use crate::common::{
    Availability, ExecutionMode, Invocation, ParseOutcome, Parser, SyncOutcome, execute_nested,
    execute_nested_async, execute_root, execute_root_async, generated_invocation_cancellation,
    generated_invocation_context,
};
use coconsole::{Application, Commands, command};

/// Poll a future that is expected to complete without real I/O.
///
/// Bounded on purpose: a stalled future fails the test after the deadline
/// instead of spinning this thread forever. The futures exercised here
/// are ready immediately, so the sleep only guards a broken future.
mod common;

#[test]
fn generated_context_carries_dispatch_metadata_and_mode_availability() {
    let input = Invocation::default();

    let sync = generated_invocation_context("tool", &input, ExecutionMode::Sync);
    assert_eq!(sync.identity().name(), "tool");
    assert!(sync.command_path().is_empty());
    assert_eq!(sync.mode(), ExecutionMode::Sync);
    assert_eq!(sync.mode().async_availability(), Availability::Unavailable);

    let async_context = generated_invocation_context("tool", &input, ExecutionMode::Async);
    assert_eq!(async_context.mode(), ExecutionMode::Async);
    assert_eq!(
        async_context.mode().async_availability(),
        Availability::Available
    );

    // Invocation cancellation handles are independent: cancelling one
    // leaves the other untouched.
    let first = generated_invocation_cancellation();
    let second = generated_invocation_cancellation();
    first.cancel();
    assert!(first.is_cancelled());
    assert!(!second.is_cancelled());
}

#[test]
fn facade_invocations_keep_executing_with_a_context_per_invocation() {
    static SYNC_CALLS: AtomicUsize = AtomicUsize::new(0);
    static ASYNC_CALLS: AtomicUsize = AtomicUsize::new(0);

    #[command]
    fn sync_leaf(#[positional] label: String) -> String {
        SYNC_CALLS.fetch_add(1, Ordering::SeqCst);
        format!("sync:{label}")
    }

    #[command]
    async fn async_leaf(#[positional] label: String) -> String {
        ASYNC_CALLS.fetch_add(1, Ordering::SeqCst);
        format!("async:{label}")
    }

    let commands = Commands::compose(|commands| {
        commands.register(sync_leaf::COMMAND);
        commands.register(async_leaf::COMMAND);
    })
    .unwrap();

    let outcome = execute_nested(
        "tool",
        &commands,
        &[],
        None,
        None,
        None,
        ["tool", "sync-leaf", "a"],
    )
    .unwrap();
    assert_eq!(common::returned(outcome), "sync:a");

    let outcome = complete(execute_nested_async(
        "tool",
        &commands,
        &[],
        None,
        None,
        None,
        ["tool", "async-leaf", "b"],
    ))
    .unwrap();
    assert_eq!(common::returned(outcome), "async:b");
    assert_eq!(SYNC_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(ASYNC_CALLS.load(Ordering::SeqCst), 1);

    // Help on either path stays display-only and constructs no invocation.
    for outcome in [
        execute_nested("tool", &commands, &[], None, None, None, ["tool", "--help"]).unwrap(),
        complete(execute_nested_async(
            "tool",
            &commands,
            &[],
            None,
            None,
            None,
            ["tool", "--help"],
        ))
        .unwrap(),
    ] {
        assert!(matches!(outcome, SyncOutcome::Display(_)));
    }
    assert_eq!(SYNC_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(ASYNC_CALLS.load(Ordering::SeqCst), 1);
}

#[test]
fn root_invocations_execute_on_both_paths_with_their_own_context() {
    #[command]
    fn root_leaf() -> String {
        "root".to_owned()
    }

    let app = Application::new("tool").root(root_leaf::COMMAND).unwrap();

    let outcome = execute_root(&app, None, ["tool"]).unwrap();
    assert_eq!(common::returned(outcome), "root");

    let outcome = complete(execute_root_async(&app, None, ["tool"])).unwrap();
    assert_eq!(common::returned(outcome), "root");
}

#[test]
fn nested_context_keeps_parsed_command_path() {
    #[command]
    fn leaf(#[positional] label: String) -> String {
        label
    }

    let commands = crate::common::commands_of(leaf::COMMAND);

    let parsed = Parser::nested("tool", &commands, &[])
        .unwrap()
        .parse(["tool", "leaf", "value"])
        .unwrap();
    let ParseOutcome::Invoke(input) = parsed else {
        panic!("expected an invocation");
    };
    assert_eq!(input.path(), ["leaf"]);

    let context = generated_invocation_context("tool", &input, ExecutionMode::Async);
    assert_eq!(context.command_path(), ["leaf"]);
    assert_eq!(context.mode().async_availability(), Availability::Available);
}

#[test]
fn concurrent_invocations_do_not_share_context_state() {
    use std::sync::{Arc, Barrier};

    #[command]
    fn leaf(#[positional] label: String) -> String {
        format!("leaf:{label}")
    }

    let barrier = Arc::new(Barrier::new(4));
    let handles: Vec<_> = (0..4)
        .map(|index| {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                let commands = crate::common::commands_of(leaf::COMMAND);
                barrier.wait();
                let label = format!("t{index}");
                let outcome = execute_nested(
                    "tool",
                    &commands,
                    &[],
                    None,
                    None,
                    None,
                    ["tool", "leaf", label.as_str()],
                )
                .unwrap();
                common::returned(outcome)
            })
        })
        .collect();
    for (index, handle) in handles.into_iter().enumerate() {
        assert_eq!(handle.join().unwrap(), format!("leaf:t{index}"));
    }
}
