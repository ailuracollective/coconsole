//! Typed per-command middleware: composition order, services and
//! short-circuiting.

#![cfg(feature = "middleware")]

mod common;

use coconsole::prelude::*;

#[service]
fn label() -> String {
    "svc".to_string()
}

#[middleware]
fn outer<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    common::record(format!("path:{}", next.path().join("/")));
    common::record("outer before");
    let outcome = next.run();
    common::record("outer after");
    outcome
}

#[middleware]
fn with_service<T>(#[next] next: Next<'_, T>, label: String) -> Outcome<T> {
    common::record(format!("service:{label}"));
    next.run()
}

#[middleware]
fn refuse<T>(#[next] _next: Next<'_, T>) -> Outcome<T> {
    common::record("refused");
    Err(CommandError::invalid_usage("blocked"))
}

#[command(middleware = [outer, with_service])]
fn work() -> String {
    common::record("handler");
    "done".to_string()
}

#[command(middleware = [refuse])]
fn blocked() -> String {
    common::record("handler blocked");
    "never".to_string()
}

fn app() -> App {
    let services = crate::common::registry_with(|services| {
        services.register(label::SERVICE).unwrap();
    });
    let commands = Commands::compose(|commands| {
        commands.register(work::COMMAND);
        commands.register(blocked::COMMAND);
    })
    .unwrap();
    Application::new("tool")
        .services(services)
        .commands(commands)
        .unwrap()
}

#[test]
fn middleware_nests_in_declaration_order() {
    let _serial = common::lock_serial();
    let outcome = app().capture(["tool", "work"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "done\n");
    assert_eq!(
        common::take_calls(),
        [
            "path:work",
            "outer before",
            "service:svc",
            "handler",
            "outer after"
        ]
    );
}

#[test]
fn middleware_short_circuits_before_the_handler() {
    let _serial = common::lock_serial();
    let outcome = app().capture(["tool", "blocked"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(outcome.stderr.contains("blocked"), "{}", outcome.stderr);
    assert_eq!(common::take_calls(), ["refused"]);
}
