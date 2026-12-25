/// Arguments accepted by `add`.
#[derive(Args)]
pub struct AddArgs {
    /// Task title.
    #[positional(help = "Task title")]
    pub title: String,
}

/// Records a task.
#[command]
pub fn add(#[args] args: AddArgs, formatter: crate::services::services::Formatter) -> String {
    formatter.task(&args.title)
}
