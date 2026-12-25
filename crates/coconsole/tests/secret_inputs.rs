//! `#[secret]` classifies command inputs, hides their defaults from
//! help and redacts their values from parser diagnostics.

mod common;

use coconsole::{Application, Args, Commands, command};

#[derive(Args)]
struct SecretArgs {
    #[secret]
    #[positional]
    token: u16,
    #[secret]
    #[option(default = "hidden-default")]
    password: String,
    #[option(default = "visible-default")]
    plain: String,
}

#[command]
fn secret(#[args] args: SecretArgs) -> String {
    format!(
        "{} {} {}",
        args.plain,
        args.password == "hidden-default",
        args.token > 0
    )
}

#[derive(Args)]
struct PlainArgs {
    #[positional]
    count: u16,
}

#[command]
fn plain(#[args] args: PlainArgs) -> String {
    args.count.to_string()
}

#[cfg(feature = "validation")]
#[derive(Args)]
struct BoundedArgs {
    #[secret]
    #[validate(int(min = 1, max = 10))]
    #[option]
    bounded: u16,
}

#[cfg(feature = "validation")]
#[command]
fn bounded(#[args] args: BoundedArgs) -> String {
    (args.bounded > 0).to_string()
}

fn app() -> coconsole::App {
    let commands = Commands::compose(|commands| {
        commands.register(secret::COMMAND);
        commands.register(plain::COMMAND);
        #[cfg(feature = "validation")]
        commands.register(bounded::COMMAND);
    })
    .unwrap();
    Application::new("tool").commands(commands).unwrap()
}

#[test]
fn metadata_records_secret_classification() {
    let metadata = *secret::COMMAND.__typed().meta();
    let [group] = metadata.inputs() else {
        panic!("one grouped input");
    };
    let crate::common::InputKind::Group { members, .. } = group.kind() else {
        panic!("grouped input");
    };
    let classified: Vec<bool> = members.iter().map(|input| input.is_secret()).collect();
    assert_eq!(classified, [true, true, false]);
}

#[test]
fn parse_error_redacts_a_secret_value() {
    let outcome = app().capture(["tool", "secret", "not-a-number"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(outcome.stderr.contains("<redacted>"), "{}", outcome.stderr);
    assert!(
        !outcome.stderr.contains("not-a-number"),
        "{}",
        outcome.stderr
    );
}

#[test]
fn parse_error_keeps_a_non_secret_value() {
    let outcome = app().capture(["tool", "plain", "not-a-number"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(
        outcome.stderr.contains("not-a-number"),
        "{}",
        outcome.stderr
    );
}

#[test]
fn help_hides_a_secret_default_only() {
    let outcome = app().capture(["tool", "secret", "--help"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert!(
        !outcome.stdout.contains("hidden-default"),
        "{}",
        outcome.stdout
    );
    assert!(
        outcome.stdout.contains("visible-default"),
        "{}",
        outcome.stdout
    );
}

#[test]
fn binding_keeps_a_secret_default() {
    let outcome = app().capture(["tool", "secret", "7"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "visible-default true true\n");
}

#[cfg(feature = "validation")]
#[test]
fn validation_error_redacts_a_secret_value() {
    let outcome = app()
        .capture(["tool", "bounded", "--bounded", "4242"])
        .run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(!outcome.stderr.contains("4242"), "{}", outcome.stderr);
    assert!(
        outcome.stderr.contains("greater than"),
        "{}",
        outcome.stderr
    );
}

#[cfg(all(feature = "validation", feature = "json"))]
#[test]
fn machine_validation_error_redacts_a_secret_value() {
    let outcome = app()
        .capture(["tool", "--json", "bounded", "--bounded", "4242"])
        .run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(!outcome.stderr.contains("4242"), "{}", outcome.stderr);
    assert!(
        outcome.stderr.contains("\"kind\":\"invalid_usage\""),
        "{}",
        outcome.stderr
    );
}
