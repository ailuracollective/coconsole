use ::renamed_facade::{Args, command};

// This group contributes --jobs and -j to its enclosing command scope.
#[derive(Args)]
struct Options {
    #[flag(short = 'j')]
    jobs: u16,
}

// A tuple struct cannot provide the named fields required by Args.
#[derive(Args)]
struct Tuple(#[arg] u16);

// An unmarked field must not become a CLI input or injected service implicitly.
#[derive(Args)]
struct Unmarked {
    value: u16,
}

// A group inside another group is rejected; only one explicit level is supported.
#[derive(Args)]
struct Nested {
    #[args]
    inner: Options,
}

// Group prefixes are rejected instead of silently changing effective CLI spellings.
#[command]
fn input(#[args(prefix)] value: bool) {}

fn main() {}
