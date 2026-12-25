//! Parser-neutral fixture: the executable has one handler and no console.rs.

mod common;
use coconsole::{Application, ProcessOutcome, command};

#[command]
fn sum_values(#[positional] left: i32, #[positional] right: i32) -> String {
    (i64::from(left) + i64::from(right)).to_string()
}

fn fixture(argv: &[&str]) -> ProcessOutcome {
    let app = Application::new("sum").root(sum_values::COMMAND).unwrap();
    let mut args = vec!["sum"];
    args.extend_from_slice(argv);
    app.capture(args).run()
}

#[test]
fn binds_typed_arguments_at_the_root() {
    // The first token is data, not a subcommand or a prefix naming the handler.
    let outcome = fixture(&["2", "40"]);
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "42\n");
    let outcome = fixture(&["--", "-5", "3"]);
    assert_eq!(outcome.stdout, "-2\n");
    assert_eq!(sum_values(2, 40), "42");
}

#[test]
fn renders_root_help_without_requiring_data() {
    // The invocation path uses the executable identity and generated input names.
    let outcome = fixture(&["--help"]);
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert!(
        outcome.stdout.contains("Usage: sum") && outcome.stdout.contains("<LEFT> <RIGHT>"),
        "{}",
        outcome.stdout
    );
}

#[test]
fn reports_invalid_root_input_with_usage() {
    // Omitted input reports the required argument with usage.
    let outcome = fixture(&["2"]);
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(2));
    assert!(
        outcome.stderr.contains("Usage: sum") && outcome.stderr.contains("<LEFT> <RIGHT>"),
        "{}",
        outcome.stderr
    );

    // Malformed, excess, and synthetic-subcommand tokens are not valid either.
    for argv in [
        &["2", "bad"][..],
        &["2", "40", "1"][..],
        &["sum-values", "2", "40"][..],
    ] {
        let outcome = fixture(argv);
        assert_eq!(
            outcome.exit_code,
            std::process::ExitCode::from(2),
            "{argv:?}"
        );
        assert!(!outcome.stderr.is_empty(), "{argv:?}");
    }
}
