//! `Arc<Console>` resolves by default, and a registered console wins.

mod common;

use std::sync::Arc;

use coconsole::{Application, Console, command};

#[command]
fn show(console: Arc<Console>) -> String {
    console.interactive().to_string()
}

mod declarations {
    use coconsole::singleton;

    #[singleton]
    pub fn console() -> coconsole::Console {
        coconsole::Console::builder().interactive(false).build()
    }
}

#[test]
fn console_is_available_without_a_registry() {
    let app = Application::new("tool").root(show::COMMAND).unwrap();
    let outcome = app.capture(["tool"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "true\n");
}

#[test]
fn a_registered_console_wins() {
    let services = crate::common::registry_with(|services| {
        services.register(declarations::console::SERVICE).unwrap();
    });
    let app = Application::new("tool")
        .services(services)
        .root(show::COMMAND)
        .unwrap();
    let outcome = app.capture(["tool"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "false\n");
}
