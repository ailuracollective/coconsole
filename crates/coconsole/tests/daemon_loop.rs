//! Daemon loop helper: repeats one captured invocation and honours
//! shutdown.

#![cfg(feature = "daemon")]

mod common;

use std::process::ExitCode;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::common::support::complete;
use coconsole::prelude::*;

static CALLS: AtomicU32 = AtomicU32::new(0);

#[command]
fn work() -> Result<String, CommandError> {
    let call = CALLS.fetch_add(1, Ordering::SeqCst) + 1;
    if call == 2 {
        Err(CommandError::general("boom"))
    } else {
        Ok(format!("call {call}"))
    }
}

fn app() -> App {
    let commands = crate::common::commands_of(work::COMMAND);
    Application::new("tool").commands(commands).unwrap()
}

fn serialized() -> MutexGuard<'static, ()> {
    let guard = crate::common::lock_serial();
    CALLS.store(0, Ordering::SeqCst);
    guard
}

#[test]
fn run_stops_on_failure() {
    let _serial = serialized();
    let app = app();
    let daemon = app.daemon().args(["tool", "work"]);
    let code = complete(daemon.run());
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(CALLS.load(Ordering::SeqCst), 2);
}

#[test]
fn requested_shutdown_skips_invocations() {
    let _serial = serialized();
    let app = app();
    let daemon = app.daemon().args(["tool", "work"]);
    daemon.shutdown().request();
    let code = complete(daemon.run());
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
}

#[test]
fn decide_controls_each_iteration() {
    let _serial = serialized();
    let app = app();
    let daemon = app.daemon().args(["tool", "work"]);
    let code = complete(daemon.run_with(|_outcome| {
        if CALLS.load(Ordering::SeqCst) >= 1 {
            std::ops::ControlFlow::Break(ExitCode::SUCCESS)
        } else {
            std::ops::ControlFlow::Continue(())
        }
    }));
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
}

#[test]
fn max_iterations_ends_the_loop() {
    let _serial = serialized();
    let app = app();
    let daemon = app.daemon().args(["tool", "work"]).max_iterations(1);
    let code = complete(daemon.run());
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
}
