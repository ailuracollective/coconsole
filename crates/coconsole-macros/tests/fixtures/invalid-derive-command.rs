use coconsole_macros::Command;

#[derive(Command)]
#[command(name = "deploy", name = "ship")]
struct DuplicateNameOption {
    #[positional]
    target: String,
}

#[derive(Command)]
struct DuplicateSpelling {
    #[option(long = "mode")]
    mode: String,
    #[option(long = "mode")]
    other: String,
}

#[derive(Command)]
struct MissingMarker {
    target: String,
}

fn main() {}
