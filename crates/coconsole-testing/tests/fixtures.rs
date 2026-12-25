//! Fixture primitives: reusable factories, console, temporary directory,
//! recorder and assertion negative controls.

mod common;

use coconsole::prelude::*;
use coconsole::{Capability, CapabilityBoundary, ColorChoice, TerminalCapabilities};
use coconsole_testing::prelude::*;

fn fixture_value() -> String {
    "fresh".to_string()
}

static VALUE: TestFixture<String> = TestFixture::new(fixture_value);

#[coconsole::test]
fn test_fixture_returns_a_fresh_value_each_time() {
    assert_eq!(VALUE.get(), "fresh");
    assert_eq!(VALUE.get(), "fresh");
}

#[command]
fn value() -> String {
    VALUE.get()
}

static APP: TestFixture<TestApp> = TestFixture::new(|| {
    TestApp::new(
        Application::new("tool")
            .root(value::COMMAND)
            .expect("root composes"),
    )
});

fn app_fixture() -> TestApp {
    APP.get()
}

#[coconsole::test(app = app_fixture)]
fn reusable_app_fixture(app: TestApp) {
    app.invoke(["tool"])
        .run()
        .assert_success()
        .assert_stdout("fresh\n");
}

#[coconsole::test]
fn test_console_scripts_input_and_captures_output() {
    let console = TestConsole::builder()
        .stdin("yes\n")
        .interactive(true)
        .build();
    let mut line = String::new();
    let read = console
        .console()
        .read_line(&mut line)
        .expect("scripted read succeeds");
    assert_eq!(read, 4);
    assert_eq!(line, "yes\n");

    console
        .console()
        .write_stdout(b"out\n")
        .expect("write stdout");
    console
        .console()
        .write_stderr(b"err\n")
        .expect("write stderr");
    assert_eq!(console.stdout().text(), "out\n");
    assert_eq!(console.stderr().text(), "err\n");
}

#[coconsole::test]
fn test_directory_cleans_up() {
    let dir = TestDir::with_label("fixture-test");
    let file = dir.write("nested/config.toml", "[app]\nname = \"tool\"\n");
    assert!(file.exists());
    let path = dir.path().to_path_buf();
    drop(dir);
    assert!(!path.exists());
}

#[coconsole::test]
fn test_config_writes_a_temporary_document() {
    let config = TestConfig::from_toml("[server]\nport = 8080\n");
    assert!(config.path().exists());
    assert_eq!(
        std::fs::read_to_string(config.path()).expect("read config"),
        "[server]\nport = 8080\n"
    );
    let extra = config.write("extra.toml", "name = \"tool\"\n");
    assert!(extra.exists());
    let directory = config.directory().to_path_buf();
    drop(config);
    assert!(!directory.exists());
}

#[coconsole::test]
fn recorder_collects_events_without_global_state() {
    let recorder = Recorder::new();
    let clone = recorder.clone();
    clone.record("before");
    recorder.record("handler");
    recorder.assert_events(["before", "handler"]);
    let error = std::panic::catch_unwind(|| recorder.assert_events(["wrong"]));
    assert!(
        error.is_err(),
        "a mismatched recording must fail the assertion"
    );
}

#[command]
fn failing() -> Result<String, CommandError> {
    Err(CommandError::general("boom"))
}

#[coconsole::test]
fn assertions_report_the_outcome_when_they_fail() {
    let app = TestApp::new(
        Application::new("tool")
            .root(failing::COMMAND)
            .expect("root composes"),
    );
    let outcome = app.invoke(["tool"]).run();
    let failed = std::panic::catch_unwind(|| outcome.assert_success());
    assert!(
        failed.is_err(),
        "assert_success must fail on a failed command"
    );
    outcome.assert_exit(1).assert_stderr_contains("boom");
}

#[coconsole::test]
fn test_console_carries_terminal_color_and_capabilities() {
    let terminal =
        TerminalCapabilities::new(true, true, true, coconsole::TerminalEnvironment::default());
    let boundary = CapabilityBoundary::new(Capability::Json, coconsole::Availability::Available);
    let console = TestConsole::builder()
        .stdin("")
        .interactive(false)
        .terminal(terminal.clone())
        .color_choice(ColorChoice::Never)
        .capabilities(vec![boundary])
        .build();
    let handle = console.console();
    assert_eq!(handle.terminal_capabilities(), &terminal);
    assert_eq!(handle.color_choice(), ColorChoice::Never);
    assert_eq!(
        handle.capability(Capability::Json),
        Some(coconsole::Availability::Available)
    );
}
