use ::renamed_facade::prelude::*;

#[middleware]
fn logging<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
fn guarded<T>(#[next] next: Next<'_, T>, #[cancellation] token: CancellationToken) -> Outcome<T> {
    if token.is_cancelled() {
        return Err(CommandError::general("cancelled"));
    }
    next.run()
}

#[middleware]
fn with_service<T>(#[next] next: Next<'_, T>, label: String) -> Outcome<T> {
    let _ = label;
    next.run()
}

#[command(middleware = [logging, guarded, with_service])]
fn run() -> String {
    "ok".to_string()
}

fn main() {}
