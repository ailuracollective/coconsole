//! `tasklane` — a full dogfooding console app built only on the public,
//! declarative `coconsole` facade. Isolated experiment: not production code.
//!
//! Responsibilities: `task` (record + TSV encoding), `store` (persistence),
//! `format` (rendering), `hooks` (lifecycle), `commands` (handlers), and
//! this module (composition + process entry point).

mod commands;
mod format;
mod hooks;
mod store;
mod task;

use std::{error::Error, process::ExitCode};

use coconsole::{Application, CommandApplication, Commands, Hooks, Services};

use commands::{add, done, list, remove, summary, tick};
use format::formatter;
use hooks::{ensure_file, quiet};

fn main() -> ExitCode {
    let built = (|| -> Result<CommandApplication, Box<dyn Error>> {
        let mut services = Services::new();
        services.register(store::store::SERVICE)?;
        services.register(formatter::SERVICE)?;

        let hooks = Hooks::compose(|hooks| {
            hooks.register(ensure_file::HOOK);
            hooks.register(quiet::HOOK);
        })?;

        let commands = Commands::compose(|commands| {
            commands.register(tick::COMMAND);
            commands.group("tasks", |commands| {
                commands.register(add::COMMAND);
                commands.register(list::COMMAND);
                commands.register(done::COMMAND);
                commands.register(remove::COMMAND);
            });
            commands.group("report", |commands| {
                commands.register(summary::COMMAND);
            });
        })?;

        Application::new("tasklane")
            .version("0.1.0")
            .signals()
            .services(services.freeze())
            .hooks(hooks)
            .commands(commands)
            .map_err(Into::into)
    })();

    match built {
        Ok(app) => app.run_tokio(),
        Err(error) => {
            eprintln!("tasklane: {error}");
            ExitCode::FAILURE
        }
    }
}
