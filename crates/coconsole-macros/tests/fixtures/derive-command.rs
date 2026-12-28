use coconsole_macros::Command;

#[derive(Command)]
#[command(name = "deploy", aliases = ["ship", "release"])]
struct Deploy {
    #[positional(help = "target")]
    target: String,
    #[option(short = 'v', help = "verbose")]
    verbose: bool,
    #[option(long = "count", default = "3")]
    count: u32,
}

fn main() {
    assert_eq!(Deploy::COMMAND_IDENTITY.declared_name().as_str(), "deploy");
    assert_eq!(Deploy::COMMAND_IDENTITY.effective_name().as_str(), "deploy");
    let aliases: Vec<&str> = Deploy::COMMAND_IDENTITY
        .aliases()
        .iter()
        .map(|alias| alias.as_str())
        .collect();
    assert_eq!(aliases, ["ship", "release"]);

    let names: Vec<&str> = Deploy::PUBLIC_INPUTS
        .iter()
        .map(|input| input.name().as_str())
        .collect();
    assert_eq!(names, ["target", "verbose", "count"]);
}
