//! `#[context]` hook parameter: the invocation context reaches hooks.

mod common;

use std::process::ExitCode;

use coconsole::prelude::*;

#[before]
fn observe(#[context] context: ExecutionContext) -> Result<(), CommandError> {
    common::record(format!(
        "{}:{}",
        context.identity().name(),
        context.command_path().join("/")
    ));
    Ok(())
}

#[command]
fn work() -> String {
    "done".to_string()
}

#[after]
fn observe_after(#[context] context: ExecutionContext) -> Result<(), CommandError> {
    common::record(format!("after:{}", context.command_path().join("/")));
    Ok(())
}

#[finally]
fn observe_finally(#[context] context: ExecutionContext) -> Result<(), CommandError> {
    common::record(format!("finally:{}", context.command_path().join("/")));
    Ok(())
}

#[command]
async fn async_work() -> String {
    "done".to_string()
}

#[test]
fn before_hook_receives_the_grouped_command_path() {
    let _serial = common::lock_serial();
    let commands = Commands::compose(|commands| {
        commands.group("task", |commands| commands.register(work::COMMAND));
    })
    .unwrap();
    let app = Application::new("tool")
        .hooks(crate::common::hooks_of(observe::HOOK))
        .commands(commands)
        .unwrap();
    assert_eq!(
        app.capture(["tool", "task", "work"]).run().exit_code,
        ExitCode::SUCCESS
    );
    assert_eq!(common::take_calls(), ["tool:task/work".to_string()]);
}

#[test]
fn before_hook_receives_an_empty_path_for_a_standalone_root() {
    let _serial = common::lock_serial();
    let app = Application::new("tool")
        .hooks(crate::common::hooks_of(observe::HOOK))
        .root(work::COMMAND)
        .unwrap();
    assert_eq!(app.capture(["tool"]).run().exit_code, ExitCode::SUCCESS);
    assert_eq!(common::take_calls(), ["tool:".to_string()]);
}

#[test]
fn async_invocation_receives_the_context() {
    let _serial = common::lock_serial();
    let app = Application::new("tool")
        .hooks(crate::common::hooks_of(observe::HOOK))
        .root(async_work::COMMAND)
        .unwrap();
    let outcome = crate::common::support::complete(app.capture(["tool"]).run_async());
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(common::take_calls(), ["tool:".to_string()]);
}

#[test]
fn after_hook_receives_the_invocation_context() {
    let _serial = common::lock_serial();
    let commands = crate::common::commands_of(work::COMMAND);
    let app = Application::new("tool")
        .hooks(crate::common::hooks_of(observe_after::HOOK))
        .commands(commands)
        .unwrap();
    assert_eq!(
        app.capture(["tool", "work"]).run().exit_code,
        ExitCode::SUCCESS
    );
    assert_eq!(common::take_calls(), ["after:work".to_string()]);
}

#[test]
fn finally_hook_receives_the_invocation_context() {
    let _serial = common::lock_serial();
    let commands = crate::common::commands_of(work::COMMAND);
    let app = Application::new("tool")
        .hooks(crate::common::hooks_of(observe_finally::HOOK))
        .commands(commands)
        .unwrap();
    assert_eq!(
        app.capture(["tool", "work"]).run().exit_code,
        ExitCode::SUCCESS
    );
    assert_eq!(common::take_calls(), ["finally:work".to_string()]);
}
