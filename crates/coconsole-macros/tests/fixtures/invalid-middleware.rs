use ::renamed_facade::prelude::*;

// A valid middleware, so the command-option cases below have a real module.
#[middleware]
fn composed<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[command(middleware = [composed])]
fn uses_composed() -> String {
    "ok".to_string()
}

// Attribute options.
#[middleware(options)]
fn with_options<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

// Non-function item.
#[middleware]
struct NotAFunction;

// Head shapes.
#[middleware]
unsafe fn unsafety<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
const fn constness<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
extern "C" fn abi<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
extern "C" fn variadic<T>(#[next] next: Next<'_, T>, _: ...) -> Outcome<T> {
    next.run()
}

#[middleware]
fn where_clause<T>(#[next] next: Next<'_, T>) -> Outcome<T>
where
    T: Clone,
{
    next.run()
}

// Type parameter contract.
#[middleware]
fn no_type_parameter<'a>(#[next] next: Next<'_, u32>) -> Outcome<u32> {
    let _ = next;
    Ok(0)
}

#[middleware]
fn lifetime_first<'a, T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
fn two_parameters<T, U>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
fn bounded<T: Clone>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
fn wrong_return<T>(#[next] next: Next<'_, T>) -> String {
    String::new()
}

#[middleware]
fn missing_return<T>(#[next] next: Next<'_, T>) {}

#[middleware]
fn wrong_outcome<T>(#[next] next: Next<'_, T>) -> Outcome<u32> {
    Ok(1)
}

// #[next] contract.
#[middleware]
fn two_next<T>(#[next] first: Next<'_, T>, #[next] second: Next<'_, T>) -> Outcome<T> {
    first.run()
}

#[middleware]
fn next_options<T>(#[next(other)] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
fn next_not_next<T>(#[next] next: u32) -> Outcome<T> {
    let _ = next;
    loop {}
}

#[middleware]
fn next_wrong_output<T>(#[next] next: Next<'_, u32>) -> Outcome<T> {
    let _ = next;
    loop {}
}

// #[cancellation] contract.
#[middleware]
fn cancellation_options<T>(
    #[next] next: Next<'_, T>,
    #[cancellation(token)] token: CancellationToken,
) -> Outcome<T> {
    let _ = token;
    next.run()
}

#[middleware]
fn two_cancellations<T>(
    #[next] next: Next<'_, T>,
    #[cancellation] first: CancellationToken,
    #[cancellation] second: CancellationToken,
) -> Outcome<T> {
    let _ = (first, second);
    next.run()
}

#[middleware]
fn cancellation_not_token<T>(
    #[next] next: Next<'_, T>,
    #[cancellation] value: String,
) -> Outcome<T> {
    let _ = value;
    next.run()
}

#[middleware]
fn context_marker<T>(
    #[next] next: Next<'_, T>,
    #[context] context: ExecutionContext,
) -> Outcome<T> {
    let _ = context;
    next.run()
}

#[middleware]
fn input_marker<T>(#[next] next: Next<'_, T>, #[positional] value: String) -> Outcome<T> {
    let _ = value;
    next.run()
}

// Cancellation observer is read-only: cancel() is not available.
#[middleware]
fn observer_cancels<T>(#[next] next: Next<'_, T>, #[cancellation] obs: CancellationObserver) -> Outcome<T> {
    obs.cancel();
    next.run()
}

// Parameter tail shared with hooks.
#[middleware]
fn mentions_output<T>(#[next] next: Next<'_, T>, state: Vec<T>) -> Outcome<T> {
    let _ = state;
    next.run()
}

#[middleware]
fn opaque<T>(#[next] next: Next<'_, T>, value: impl std::fmt::Display) -> Outcome<T> {
    let _ = value;
    next.run()
}

#[middleware]
fn borrowed<T>(#[next] next: Next<'_, T>, value: &'static str) -> Outcome<T> {
    let _ = value;
    next.run()
}

#[middleware]
fn conditional<T>(#[next] next: Next<'_, T>, #[cfg(feature = "x")] value: u32) -> Outcome<T> {
    let _ = value;
    next.run()
}

// Parameter shapes.
#[middleware]
fn receiver<T>(self, #[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

#[middleware]
fn destructured<T>((first, second): (u32, u32), #[next] next: Next<'_, T>) -> Outcome<T> {
    let _ = (first, second);
    next.run()
}

#[middleware]
fn by_ref<T>(ref value: u32, #[next] next: Next<'_, T>) -> Outcome<T> {
    let _ = value;
    next.run()
}

#[middleware]
#[command]
fn combined<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    next.run()
}

// Command-level middleware options.
#[command(middleware = [composed], middleware = [composed])]
fn duplicate_option() -> String {
    String::new()
}

#[command(middleware = composed)]
fn not_an_array() -> String {
    String::new()
}

#[command(middleware = ["composed"])]
fn not_a_path() -> String {
    String::new()
}

#[command(middleware = [composed])]
async fn asynchronous_handler() -> String {
    String::new()
}

fn main() {}
