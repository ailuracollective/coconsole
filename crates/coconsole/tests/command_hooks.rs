//! Command-scoped hooks declared on `#[command(hooks = [...])]`: they run
//! only for the command that names them and compose with application hooks.

mod common;

use crate::common::support::complete;
use coconsole::prelude::*;
use coconsole::{HookKind, HookRegistrationError, HookSet, RegistrationError};

#[service]
fn label() -> String {
    "svc".to_string()
}

#[before]
fn global_before() -> Result<(), CommandError> {
    common::record("global before");
    Ok(())
}

#[after]
fn global_after() -> Result<(), CommandError> {
    common::record("global after");
    Ok(())
}

#[finally]
fn global_finally() -> Result<(), CommandError> {
    common::record("global finally");
    Ok(())
}

#[before]
fn scoped_before(label: String, #[context] context: ExecutionContext) -> Result<(), CommandError> {
    common::record(format!(
        "scoped before {label}:{}",
        context.command_path().join("/")
    ));
    Ok(())
}

#[after]
fn scoped_after() -> Result<(), CommandError> {
    common::record("scoped after");
    Ok(())
}

#[finally]
fn scoped_finally() -> Result<(), CommandError> {
    common::record("scoped finally");
    Ok(())
}

#[before]
fn reject() -> Result<(), CommandError> {
    common::record("reject");
    Err(CommandError::general("blocked by command hook"))
}

#[finally]
fn reject_finally() -> Result<(), CommandError> {
    common::record("reject finally");
    Ok(())
}

#[command(hooks = [scoped_before, scoped_after, scoped_finally])]
fn work() -> String {
    common::record("handler");
    "done".to_string()
}

#[command(hooks = [scoped_before, scoped_after, scoped_finally])]
async fn async_work() -> String {
    common::record("async handler");
    "async done".to_string()
}

#[command]
fn other() -> String {
    common::record("other handler");
    "other".to_string()
}

#[command(hooks = [reject, reject_finally])]
fn blocked() -> String {
    common::record("blocked handler");
    "never".to_string()
}

#[command(hooks = [scoped_before, scoped_before])]
fn duplicate() {}

fn global_hooks() -> HookSet {
    Hooks::compose(|hooks| {
        hooks.register(global_before::HOOK);
        hooks.register(global_after::HOOK);
        hooks.register(global_finally::HOOK);
    })
    .unwrap()
}

fn app() -> App {
    let services = crate::common::registry_with(|services| {
        services.register(label::SERVICE).unwrap();
    });
    let commands = Commands::compose(|commands| {
        commands.group("task", |commands| {
            commands.register(work::COMMAND);
            commands.register(async_work::COMMAND);
        });
        commands.register(other::COMMAND);
        commands.register(blocked::COMMAND);
    })
    .unwrap();
    Application::new("tool")
        .services(services)
        .hooks(global_hooks())
        .commands(commands)
        .unwrap()
}

#[test]
fn scoped_hooks_run_only_for_their_command_and_nest_inside_global_hooks() {
    let _serial = common::lock_serial();
    let outcome = app().capture(["tool", "task", "work"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "done\n");
    assert_eq!(
        common::take_calls(),
        [
            "global before",
            "scoped before svc:task/work",
            "handler",
            "scoped after",
            "global after",
            "scoped finally",
            "global finally",
        ]
    );

    let outcome = app().capture(["tool", "other"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "other\n");
    assert_eq!(
        common::take_calls(),
        [
            "global before",
            "other handler",
            "global after",
            "global finally"
        ]
    );
}

#[test]
fn scoped_hooks_also_run_on_the_async_dispatch_path() {
    let _serial = common::lock_serial();
    let outcome = complete(app().capture(["tool", "task", "async-work"]).run_async());
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "async done\n");
    assert_eq!(
        common::take_calls(),
        [
            "global before",
            "scoped before svc:task/async-work",
            "async handler",
            "scoped after",
            "global after",
            "scoped finally",
            "global finally",
        ]
    );
}

#[test]
fn failing_scoped_before_skips_the_handler_and_still_finalizes() {
    let _serial = common::lock_serial();
    let outcome = app().capture(["tool", "blocked"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::FAILURE);
    assert!(outcome.stderr.contains("blocked by command hook"));
    assert_eq!(
        common::take_calls(),
        [
            "global before",
            "reject",
            "reject finally",
            "global finally",
        ]
    );
}

#[test]
fn standalone_root_runs_its_declared_hooks() {
    let _serial = common::lock_serial();
    let registry = crate::common::registry_with(|services| {
        services.register(label::SERVICE).unwrap();
    });
    let app = Application::new("tool")
        .services(registry)
        .hooks(global_hooks())
        .root(work::COMMAND)
        .unwrap();
    let outcome = app.capture(["tool"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "done\n");
    assert_eq!(
        common::take_calls(),
        [
            "global before",
            "scoped before svc:",
            "handler",
            "scoped after",
            "global after",
            "scoped finally",
            "global finally",
        ]
    );
}

#[test]
fn command_hooks_run_without_an_application_wide_set() {
    let _serial = common::lock_serial();
    let registry = crate::common::registry_with(|services| {
        services.register(label::SERVICE).unwrap();
    });
    let app = Application::new("tool")
        .services(registry)
        .root(work::COMMAND)
        .unwrap();
    let outcome = app.capture(["tool"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "done\n");
    assert_eq!(
        common::take_calls(),
        [
            "scoped before svc:",
            "handler",
            "scoped after",
            "scoped finally",
        ]
    );

    let outcome = app.capture(["tool", "--help"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert!(common::take_calls().is_empty());
}

#[test]
fn duplicate_scoped_hooks_are_rejected_at_composition() {
    let error = Commands::compose(|commands| commands.register(duplicate::COMMAND)).unwrap_err();
    assert_eq!(
        error,
        RegistrationError::InvalidHooks {
            command: "duplicate",
            source: HookRegistrationError::DuplicateRegistration {
                kind: HookKind::Before,
                name: "scoped_before",
            },
        }
    );
    assert!(
        error
            .to_string()
            .contains("command 'duplicate' has invalid lifecycle hooks")
    );

    let error = Application::new("tool")
        .root(duplicate::COMMAND)
        .err()
        .expect("duplicate root hooks must be rejected");
    assert!(matches!(
        error,
        RegistrationError::InvalidHooks {
            command: "duplicate",
            source: HookRegistrationError::DuplicateRegistration {
                kind: HookKind::Before,
                name: "scoped_before",
            },
        }
    ));
}
