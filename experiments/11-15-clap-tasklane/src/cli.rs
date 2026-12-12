//! Command-line shape, declared with clap's derive API.

use clap::{ArgAction, Args, Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "tasklane",
    version = "0.1.0",
    disable_help_flag = true,
    disable_version_flag = true,
    arg_required_else_help = true
)]
pub(crate) struct Cli {
    #[arg(short = 'h', long = "help", action = ArgAction::Help, help = "Print help")]
    pub(crate) help: Option<bool>,

    #[arg(long, global = true, help = "Emit machine-readable (JSON) output")]
    pub(crate) json: bool,

    #[arg(
        short = 'V',
        long = "version",
        action = ArgAction::Version,
        help = "Print version"
    )]
    pub(crate) version: Option<bool>,

    #[command(subcommand)]
    pub(crate) command: Commands,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    Tick {
        label: String,
    },
    #[command(subcommand, arg_required_else_help = true)]
    Tasks(TasksCmd),

    #[command(subcommand, arg_required_else_help = true)]
    Report(ReportCmd),
}

#[derive(Subcommand)]
pub(crate) enum TasksCmd {
    Add(AddArgs),
    List(ListArgs),
    Done { id: u64 },
    Remove { id: u64 },
}

#[derive(Subcommand)]
pub(crate) enum ReportCmd {
    Summary,
}

#[derive(Args)]
pub(crate) struct AddArgs {
    pub(crate) title: String,

    #[arg(short = 't', long = "tag")]
    pub(crate) tag: Vec<String>,

    #[arg(long, default_value_t = 2)]
    pub(crate) priority: u32,
}

#[derive(Args)]
pub(crate) struct ListArgs {
    #[arg(long)]
    pub(crate) all: bool,

    #[arg(short = 't', long = "tag")]
    pub(crate) tag: Vec<String>,
}
