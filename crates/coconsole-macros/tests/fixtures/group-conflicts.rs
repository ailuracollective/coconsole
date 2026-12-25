use ::renamed_facade::{Args, command};

// This group contributes --jobs and -j to its enclosing command scope.
#[derive(Args)]
struct Options {
    #[option(short = 'j')]
    jobs: u16,
}

// A tuple struct cannot provide the named fields required by Args.
#[derive(Args)]
struct Tuple(#[positional] u16);

// An unmarked field must not become a CLI input or injected service implicitly.
#[derive(Args)]
struct Unmarked {
    value: u16,
}

// Group prefixes are rejected instead of silently changing effective CLI spellings.
#[command]
fn input(#[args(prefix)] value: bool) {}

fn main() {}
