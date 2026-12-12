//! `tasklane` — the pure-Clap recreation of the coconsole dogfooding app
//! in `../11-15-full-console-app`, with identical observable behavior.
//! Isolated experiment: not production code.
//!
//! Responsibilities: `cli` (clap shape), `commands` (handlers), `store`
//! (persistence), `task` (record + TSV), `format` (rendering), `error`
//! (exit-status mapping), and this module (parse + dispatch).

mod cli;
mod commands;
mod error;
mod format;
mod store;
mod task;

use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Commands, ReportCmd, TasksCmd};
use error::AppError;
use store::Store;

fn run(cli: Cli) -> Result<String, AppError> {
    // Accepted for parity with the coconsole version: text payloads render
    // the same with or without the reserved global flag.
    let _accepted = (cli.help, cli.json, cli.version);

    let store = Store::new();
    store.ensure()?;

    match cli.command {
        Commands::Tick { label } => Ok(commands::tick(label)),
        Commands::Tasks(TasksCmd::Add(args)) => commands::add(&store, args),
        Commands::Tasks(TasksCmd::List(args)) => commands::list(&store, args),
        Commands::Tasks(TasksCmd::Done { id }) => commands::done(&store, id),
        Commands::Tasks(TasksCmd::Remove { id }) => commands::remove(&store, id),
        Commands::Report(ReportCmd::Summary) => commands::summary(&store),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            error.exit_code()
        }
    }
}
