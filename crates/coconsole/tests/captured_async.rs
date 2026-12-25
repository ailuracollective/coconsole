//! Captured asynchronous execution on the caller's executor.

mod common;

use crate::common::support::complete;
use coconsole::{Application, CommandError, OutputMode, command};

#[command]
async fn greet(#[positional] name: String) -> String {
    format!("hi {name}")
}

#[command]
async fn fail() -> Result<(), CommandError> {
    Err(CommandError::invalid_usage("nope"))
}

#[command]
async fn ping() -> String {
    "pong".to_string()
}

#[test]
fn captures_async_success_from_a_root() {
    let app = Application::new("tool").root(greet::COMMAND).unwrap();
    let outcome = complete(
        app.capture(["tool", "ada"])
            .output_mode(OutputMode::Text)
            .run_async(),
    );
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hi ada\n");
    assert_eq!(outcome.stderr, "");
}

#[test]
fn captures_async_failure_from_a_root() {
    let app = Application::new("tool").root(fail::COMMAND).unwrap();
    let outcome = complete(app.capture(["tool"]).run_async());
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(outcome.stderr.contains("nope"), "{}", outcome.stderr);
}

#[test]
fn captures_async_from_a_command_tree() {
    let commands = common::commands_of(ping::COMMAND);
    let app = Application::new("tool").commands(commands).unwrap();
    let outcome = complete(app.capture(["tool", "ping"]).run_async());
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "pong\n");
}
