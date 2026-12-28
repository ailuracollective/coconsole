//! Declarative composition macros build the same application as the
//! explicit builder: `app!` with container modules, and the granular
//! `register_all` / `compose_services!` / `compose_hooks!` forms.

use coconsole::{Application, Commands};

#[coconsole::commands]
mod commands {
    #[coconsole::command]
    pub fn greet() -> String {
        "hi".to_string()
    }
}

#[coconsole::services]
mod services {
    #[coconsole::service]
    pub fn label() -> String {
        "tool".to_string()
    }
}

#[coconsole::hooks]
mod hooks {
    use coconsole::CommandError;

    #[coconsole::before]
    pub fn guard() -> Result<(), CommandError> {
        Ok(())
    }
}

coconsole::app! {
    name: "tool",
    services: [crate::services],
    commands: [crate::commands],
    hooks: [crate::hooks],
    sync_hooks: derived
}

#[test]
fn app_macro_builds_a_runnable_application() {
    let app = app::build_sync().expect("declarative composition");
    let outcome = app.capture(["tool", "greet"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hi\n");
}

#[test]
fn granular_macros_compose_the_same_pieces() {
    let commands = Commands::compose(|commands| {
        let _ = commands::register_all(commands);
    })
    .unwrap();
    let app = Application::new("tool")
        .services(coconsole::compose_services!(services).unwrap())
        .hooks(coconsole::compose_hooks!(hooks).unwrap())
        .commands(commands)
        .unwrap();
    let outcome = app.capture(["tool", "greet"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hi\n");
}

mod globals_declaration {
    use coconsole::{Args, Commands, cli, command};

    #[derive(Args)]
    pub struct Shared {
        #[option]
        pub verbose: bool,
    }

    #[command]
    pub fn show(#[globals] flags: Shared) -> String {
        flags.verbose.to_string()
    }

    #[cli(globals = Shared)]
    pub fn register(commands: &mut Commands) {
        commands.register(show::COMMAND);
    }
}

#[test]
fn cli_declares_globals_for_every_scope() {
    let commands = Commands::compose(globals_declaration::register).unwrap();
    let app = Application::new("tool").commands(commands).unwrap();
    let outcome = app.capture(["tool", "show", "--verbose"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "true\n");
}
