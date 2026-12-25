use ::renamed_facade::{Args, command};

struct Service;

#[command]
fn bare(#[secret] service: Service) {}

#[command]
fn repeated(
    #[secret]
    #[secret]
    #[positional]
    count: u16,
) {
}

#[command]
fn with_options(
    #[secret(enabled)]
    #[positional]
    count: u16,
) {
}

#[derive(Args)]
struct BadArgs {
    #[secret(enabled)]
    #[positional]
    count: u16,
    #[secret]
    #[secret]
    #[positional]
    other: u16,
}

fn main() {}
