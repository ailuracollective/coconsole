/// Task-scoped commands.
#[commands]
pub mod task {
    use coconsole::prelude::*;

    /// Arguments accepted by `task done`.
    #[derive(Args)]
    pub struct DoneArgs {
        /// Task number.
        #[positional(help = "Task number")]
        pub id: u32,
    }

    /// Marks a task as done.
    #[command]
    pub fn done(#[args] args: DoneArgs) -> String {
        format!("done: {}", args.id)
    }
}
