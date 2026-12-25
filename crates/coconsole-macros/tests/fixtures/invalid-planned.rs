use ::renamed_facade::{Authorization, command};

struct Service;

#[command]
fn valid(#[planned] authorization: Authorization) -> String {
    authorization.dry_run().to_string()
}

#[command]
fn wrong_type(#[planned] service: Service) {}

#[command]
fn with_options(#[planned(dry_run)] authorization: Authorization) {}

#[command]
fn repeated(#[planned] first: Authorization, #[planned] second: Authorization) {}

fn main() {}
