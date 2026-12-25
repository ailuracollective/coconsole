/// Arguments accepted by `greet`.
#[derive(Args)]
pub struct GreetArgs {
    /// Name to greet.
    #[positional(help = "Name to greet")]
    pub name: String,
}

/// Greets someone by name.
#[command]
pub fn greet(#[args] args: GreetArgs) -> String {
    format!("Hello, {}!", args.name)
}
