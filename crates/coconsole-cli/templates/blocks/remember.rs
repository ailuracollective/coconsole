/// Arguments accepted by `remember`.
#[derive(Args)]
pub struct RememberArgs {
    /// Note text.
    #[positional(help = "Note text")]
    pub text: String,
}

/// Stores a note for the rest of the process.
#[command]
pub fn remember(
    #[args] args: RememberArgs,
    store: std::sync::Arc<crate::services::services::Store>,
) -> String {
    store.add(args.text);
    format!("stored {} note(s)", store.count())
}
