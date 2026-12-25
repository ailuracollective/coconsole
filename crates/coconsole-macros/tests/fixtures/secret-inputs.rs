use ::renamed_facade::{Args, command};

#[derive(Args)]
struct SecretArgs {
    #[secret]
    #[positional]
    token: u16,
    #[secret]
    #[option(default = "fallback")]
    password: String,
}

#[command]
fn grouped(#[args] args: SecretArgs) -> String {
    format!("{} {}", args.token, args.password)
}

#[command]
fn direct(
    #[secret]
    #[positional]
    pin: u16,
    #[secret]
    #[option]
    code: Option<u16>,
) -> String {
    format!("{pin} {code:?}")
}

fn main() {}
