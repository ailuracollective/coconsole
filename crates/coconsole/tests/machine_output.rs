//! Slice C machine output: mixed-mode activation and the success
//! truth table, plus the structured machine
//! error document: one versioned JSON document (`1.0.0`) as the whole
//! stderr payload in machine mode, no document on success, and
//! `error: null` when only secondary failures exist.
//!
//! Success payloads are terminated exactly once (added only if
//! missing) — the final framing ratified by the maintainer via the
//! stage coordinator on 2026-12-11; the error
//! document's framing is the P3 decision (one document, terminated
//! once by the pipeline). Handler `Console` diagnostics capture
//! per invocation in machine mode (suppressed on success, folded
//! on failure) is proven at the end of this file.
//!
//! This target compiles in both feature configurations: with `json`
//! the global `--json` layer exists; without it, machine mode is
//! unavailable and the feature-off rows assert that. The document
//! type and its rendering are feature-independent in both.

mod common;
#[cfg(feature = "json")]
use std::sync::{Arc, Barrier};
use std::{
    error::Error,
    fmt,
    process::ExitCode,
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(feature = "json")]
use coconsole::Console;
#[cfg(feature = "json")]
use coconsole::finally;
use coconsole::{
    Application as App, CommandError, CommandOutput, Commands as AppCommands, LifecyclePhase,
    MachineDiagnostic, MachineErrorDocument, MessageLevel, OutputMode, SecondaryFailure, Secret,
    command,
};
/// JSON-capable custom output: renders text always, JSON via the
/// preserved seam the generated adapter boxes.
struct JsonCount(u32);

impl CommandOutput for JsonCount {
    const JSON_CAPABLE: bool = true;

    fn render_text(&self) -> Option<String> {
        Some(format!("count: {}", self.0))
    }

    fn render_json(&self) -> Option<String> {
        Some(format!("{{\"count\":{}}}", self.0))
    }
}

/// Text-only custom output: no JSON capability.
struct Count(u32);

impl CommandOutput for Count {
    fn render_text(&self) -> Option<String> {
        Some(format!("count: {}", self.0))
    }
}

static TEXT_ONLY_RUNS: AtomicUsize = AtomicUsize::new(0);
static JSON_FLAG_VALUE: AtomicUsize = AtomicUsize::new(0);

#[command]
fn json_count_cmd() -> JsonCount {
    JsonCount(3)
}

#[command]
fn text_only_cmd() -> Count {
    TEXT_ONLY_RUNS.fetch_add(1, Ordering::SeqCst);
    Count(3)
}

#[command]
fn unit_cmd() {}

#[command]
fn empty_cmd() -> String {
    String::new()
}

#[command]
fn text_cmd() -> String {
    "hello".to_string()
}

#[command]
fn multiline_cmd() -> String {
    "a\n\nb".to_string()
}

#[command]
fn status_cmd() -> ExitCode {
    ExitCode::from(7)
}

#[command]
fn failing_cmd() -> Result<String, CommandError> {
    Err(CommandError::general("boom"))
}

#[command]
fn usage_cmd() -> Result<String, CommandError> {
    Err(CommandError::invalid_usage("bad input"))
}

#[command(machine = false)]
fn disabled_cmd() -> JsonCount {
    JsonCount(3)
}

#[command(machine = false)]
fn disabled_text_only_cmd() -> Count {
    Count(3)
}

#[command(reuse = json_count_cmd, name = "json-count-off", machine = false)]
struct JsonCountOff;

#[command]
fn positional_json_cmd(#[positional] json: String) -> String {
    json
}

/// Native String already carrying its terminator.
#[command]
fn terminated_text_cmd() -> String {
    "hello\n".to_string()
}

/// JSON-capable custom output whose serialized payload already ends
/// with the terminator.
struct TerminatedJsonCount(u32);

impl CommandOutput for TerminatedJsonCount {
    const JSON_CAPABLE: bool = true;

    fn render_text(&self) -> Option<String> {
        Some(format!("count: {}", self.0))
    }

    fn render_json(&self) -> Option<String> {
        Some(format!("{{\"count\":{}}}\n", self.0))
    }
}

const SECRET_VALUE: &str = "hunter2-secret-value";

/// The fixed secret-failure message: no secret bytes, ever.
const SECRET_FAILURE_MESSAGE: &str = "typed secret reached command output";

#[command]
fn secret_cmd() -> Secret<String> {
    Secret::new(SECRET_VALUE.to_string())
}

#[command]
fn secret_result_cmd() -> Result<Secret<String>, CommandError> {
    Ok(Secret::new(SECRET_VALUE.to_string()))
}

#[command]
fn secret_result_err_cmd() -> Result<Secret<String>, CommandError> {
    Err(CommandError::invalid_usage("--user is required"))
}

/// Custom output carrying a typed secret beside a public field: its
/// rendering (negligently) exposes the wrapped value, so only the
/// pipeline's typed detection can stop it.
struct SecretNote {
    public: String,
    secret: Secret<String>,
}

impl CommandOutput for SecretNote {
    const CONTAINS_SECRET: bool = true;
    const JSON_CAPABLE: bool = true;

    fn render_text(&self) -> Option<String> {
        Some(format!("{} {}", self.public, self.secret.expose()))
    }

    fn render_json(&self) -> Option<String> {
        Some(format!(
            "{{\"note\":\"{}\",\"secret\":\"{}\"}}",
            self.public,
            self.secret.expose()
        ))
    }
}

#[command]
fn terminated_json_cmd() -> TerminatedJsonCount {
    TerminatedJsonCount(3)
}

/// Explicit non-zero status returning command (framing proof:
/// an `ExitCode` primary is not a failure, so a failing finally owns
/// the document and the status).
#[command]
fn failing_status_cmd() -> ExitCode {
    ExitCode::from(7)
}

#[command]
fn secret_note_cmd() -> SecretNote {
    SecretNote {
        public: "hello".to_string(),
        secret: Secret::new(SECRET_VALUE.to_string()),
    }
}

/// Adjacent non-secret custom output: passes unchanged.
struct PublicNote(String);

impl CommandOutput for PublicNote {
    const JSON_CAPABLE: bool = true;

    fn render_text(&self) -> Option<String> {
        Some(self.0.clone())
    }

    fn render_json(&self) -> Option<String> {
        Some(format!("{{\"note\":\"{}\"}}", self.0))
    }
}

#[command]
fn public_note_cmd() -> PublicNote {
    PublicNote("hello".to_string())
}

/// Derived text-only custom output: the derive alone makes it
/// a handler return — no hand-written preservation glue.
#[derive(CommandOutput)]
struct DerivedWords(u32);

impl fmt::Display for DerivedWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "derived: {}", self.0)
    }
}

static DERIVED_TEXT_ONLY_RUNS: AtomicUsize = AtomicUsize::new(0);

#[command]
fn derived_text_cmd() -> DerivedWords {
    DERIVED_TEXT_ONLY_RUNS.fetch_add(1, Ordering::SeqCst);
    DerivedWords(3)
}

#[command]
fn secret_source_cmd() -> Result<String, CommandError> {
    Err(CommandError::general("auth failed").with_source(Secret::new(SECRET_VALUE.to_string())))
}

#[command]
fn reserved_json_cmd(#[option] json: bool) -> String {
    JSON_FLAG_VALUE.store(usize::from(json), Ordering::SeqCst);
    "declared".to_string()
}

fn app() -> coconsole::App {
    let commands = AppCommands::compose(|commands| {
        commands.register(json_count_cmd::COMMAND);
        commands.register(text_only_cmd::COMMAND);
        commands.register(unit_cmd::COMMAND);
        commands.register(empty_cmd::COMMAND);
        commands.register(text_cmd::COMMAND);
        commands.register(multiline_cmd::COMMAND);
        commands.register(status_cmd::COMMAND);
        commands.register(failing_cmd::COMMAND);
        commands.register(usage_cmd::COMMAND);
        commands.register(disabled_cmd::COMMAND);
        commands.register(disabled_text_only_cmd::COMMAND);
        commands.register(JsonCountOff::COMMAND);
        commands.register(positional_json_cmd::COMMAND);
        commands.register(terminated_text_cmd::COMMAND);
        commands.register(terminated_json_cmd::COMMAND);
        commands.register(failing_status_cmd::COMMAND);
        commands.register(secret_cmd::COMMAND);
        commands.register(secret_result_cmd::COMMAND);
        commands.register(secret_result_err_cmd::COMMAND);
        commands.register(secret_note_cmd::COMMAND);
        commands.register(public_note_cmd::COMMAND);
        commands.register(derived_text_cmd::COMMAND);
        commands.register(secret_source_cmd::COMMAND);
    })
    .unwrap();
    App::new("tool").commands(commands).unwrap()
}

#[cfg(feature = "json")]
#[finally]
fn failing_finally() -> Result<(), CommandError> {
    Err(CommandError::general("cleanup failed"))
}

/// Composition-root Console for the diagnostic-capture cases
///: the facade handlers receive over injected streams, so
/// anything written through instead of captured is observable in
/// the buffers and never reaches the captured outcome streams.
#[cfg(feature = "json")]
mod console_declarations {
    use std::io::Cursor;

    use coconsole::{Console, Streams, singleton};

    #[singleton]
    pub fn console() -> Console {
        Console::builder()
            .streams(Streams::new(
                Cursor::new(Vec::new()),
                crate::common::stdout_buffer(),
                crate::common::stderr_buffer(),
            ))
            .build()
    }
}

#[cfg(feature = "json")]
#[command]
fn warn_ok_cmd(console: Arc<Console>, #[positional] label: String) -> String {
    console.message(MessageLevel::Warning, &label).unwrap();
    "done".to_string()
}

#[cfg(feature = "json")]
#[command]
fn warn_fail_cmd(
    console: Arc<Console>,
    #[positional] label: String,
) -> Result<String, CommandError> {
    console.message(MessageLevel::Warning, &label).unwrap();
    Err(CommandError::general("boom"))
}

/// Warning issued only after both concurrent invocations are inside
/// their handlers, so any cross-invocation mixing is observable.
#[cfg(feature = "json")]
#[command]
fn warn_fail_sync_cmd(
    console: Arc<Console>,
    #[positional] label: String,
) -> Result<String, CommandError> {
    crate::common::CAPTURE_BARRIER
        .get_or_init(|| Barrier::new(2))
        .wait();
    console.message(MessageLevel::Warning, &label).unwrap();
    Err(CommandError::general("boom"))
}

/// Handler that warns (plain text) and then returns a typed
/// secret (fusion interaction case): the secret
/// failure replacement must win, the plain diagnostic folds, and
/// no secret bytes appear anywhere.
#[cfg(feature = "json")]
#[command]
fn warn_secret_cmd(console: Arc<Console>, #[positional] label: String) -> Secret<String> {
    console.message(MessageLevel::Warning, &label).unwrap();
    Secret::new(SECRET_VALUE.to_string())
}

/// Handler that warns (plain text) and then fails with a typed
/// secret in the error's source chain (fusion interaction case):
/// the whole failure is replaced before the document is built.
#[cfg(feature = "json")]
#[command]
fn warn_secret_source_cmd(
    console: Arc<Console>,
    #[positional] label: String,
) -> Result<String, CommandError> {
    console.message(MessageLevel::Warning, &label).unwrap();
    Err(CommandError::general("auth failed").with_source(Secret::new(SECRET_VALUE.to_string())))
}

#[cfg(feature = "json")]
fn app_with_console() -> coconsole::App {
    let commands = AppCommands::compose(|commands| {
        commands.register(warn_ok_cmd::COMMAND);
        commands.register(warn_fail_cmd::COMMAND);
        commands.register(warn_fail_sync_cmd::COMMAND);
        commands.register(warn_secret_cmd::COMMAND);
        commands.register(warn_secret_source_cmd::COMMAND);
    })
    .unwrap();
    let services = crate::common::registry_with(|services| {
        services
            .register(console_declarations::console::SERVICE)
            .unwrap();
    });
    App::new("tool")
        .services(services)
        .commands(commands)
        .unwrap()
}

#[cfg(all(feature = "json", feature = "tokio-multithread"))]
#[command]
async fn warn_fail_async_cmd(
    console: Arc<Console>,
    #[positional] label: String,
) -> Result<String, CommandError> {
    console.message(MessageLevel::Warning, &label).unwrap();
    Err(CommandError::general("boom"))
}

/// Warning issued from work the handler spawns on the runtime:
/// spawned tasks execute outside the invocation's poll segments,
/// so the warning is outside the capture flow (see the
/// spawned-work boundary test).
#[cfg(all(feature = "json", feature = "tokio-multithread"))]
#[command]
async fn warn_fail_spawn_async_cmd(
    console: Arc<Console>,
    #[positional] label: String,
) -> Result<String, CommandError> {
    let spawned_console = console.clone();
    tokio::spawn(async move {
        spawned_console
            .message(MessageLevel::Warning, &label)
            .unwrap();
    })
    .await
    .unwrap();
    Err(CommandError::general("boom"))
}

#[cfg(all(feature = "json", feature = "tokio-multithread"))]
fn app_with_console_async() -> coconsole::App {
    let commands = AppCommands::compose(|commands| {
        commands.register(warn_fail_async_cmd::COMMAND);
        commands.register(warn_fail_spawn_async_cmd::COMMAND);
    })
    .unwrap();
    let services = crate::common::registry_with(|services| {
        services
            .register(console_declarations::console::SERVICE)
            .unwrap();
    });
    App::new("tool")
        .services(services)
        .tokio_multithread()
        .commands(commands)
        .unwrap()
}

#[cfg(feature = "json")]
fn app_with_failing_finally() -> coconsole::App {
    let commands = AppCommands::compose(|commands| {
        commands.register(text_cmd::COMMAND);
        commands.register(failing_cmd::COMMAND);
        commands.register(failing_status_cmd::COMMAND);
    })
    .unwrap();
    let hooks = crate::common::hooks_of(failing_finally::HOOK);
    App::new("tool").hooks(hooks).commands(commands).unwrap()
}

#[derive(Debug)]
struct Underlying;

impl fmt::Display for Underlying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("underlying cause")
    }
}

impl Error for Underlying {}

#[test]
fn version_is_the_decided_semver_string() {
    assert_eq!(MachineErrorDocument::VERSION, "1.0.0");

    let document = MachineErrorDocument::new(Some(&CommandError::general("boom")), &[], &[]);

    assert_eq!(document.version(), "1.0.0");
    assert!(
        document
            .render_json()
            .starts_with("{\"version\":\"1.0.0\",")
    );
}

#[test]
fn primary_general_failure_maps_kind_message_and_exit_code() {
    let document =
        MachineErrorDocument::new(Some(&CommandError::general("handler failed")), &[], &[]);

    assert_eq!(
        document.render_json(),
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"handler failed\",\"exit_code\":1},\
         \"secondary_failures\":[],\"diagnostics\":[]}"
    );
}

#[test]
fn invalid_usage_maps_to_its_kind_and_exit_code_2() {
    let document =
        MachineErrorDocument::new(Some(&CommandError::invalid_usage("bad flag")), &[], &[]);

    assert_eq!(
        document.render_json(),
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"invalid_usage\",\
         \"message\":\"bad flag\",\"exit_code\":2},\
         \"secondary_failures\":[],\"diagnostics\":[]}"
    );
}

#[test]
fn custom_kind_keeps_its_exit_code_without_a_new_taxonomy_value() {
    let document = MachineErrorDocument::new(
        Some(&coconsole::custom_error(7, "policy rejected").unwrap()),
        &[],
        &[],
    );

    assert_eq!(
        document.render_json(),
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"custom\",\
         \"message\":\"policy rejected\",\"exit_code\":7},\
         \"secondary_failures\":[],\"diagnostics\":[]}"
    );
}

#[test]
fn source_is_included_only_when_the_error_carries_one() {
    let with_source = MachineErrorDocument::new(
        Some(&CommandError::general("failed").with_source(Underlying)),
        &[],
        &[],
    );
    let without_source =
        MachineErrorDocument::new(Some(&CommandError::general("failed")), &[], &[]);

    assert_eq!(
        with_source.render_json(),
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"failed\",\"exit_code\":1,\"source\":\"underlying cause\"},\
         \"secondary_failures\":[],\"diagnostics\":[]}"
    );
    assert!(!without_source.render_json().contains("\"source\""));
}

#[test]
fn failing_handler_plus_two_failing_finalizers_is_one_folded_document() {
    let primary = CommandError::general("handler failed");
    let secondary = [
        SecondaryFailure::new(
            LifecyclePhase::Finally,
            coconsole::custom_error(7, "cleanup a failed").unwrap(),
        ),
        SecondaryFailure::new(
            LifecyclePhase::Finally,
            CommandError::general("cleanup b failed"),
        ),
    ];

    let document = MachineErrorDocument::new(Some(&primary), &secondary, &[]);
    let rendered = document.render_json();

    // One parseable document: exactly one JSON object, no embedded
    // framing newline, holding the primary and both secondaries in order.
    assert_eq!(
        rendered,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"handler failed\",\"exit_code\":1},\
         \"secondary_failures\":[\
         {\"phase\":\"finally\",\"kind\":\"custom\",\"message\":\"cleanup a failed\",\"exit_code\":7},\
         {\"phase\":\"finally\",\"kind\":\"general_failure\",\"message\":\"cleanup b failed\",\"exit_code\":1}],\
         \"diagnostics\":[]}"
    );
    assert!(!rendered.contains('\n'));
}

#[test]
fn secondaries_without_a_primary_failure_emit_a_null_error() {
    let secondary = [SecondaryFailure::new(
        LifecyclePhase::After,
        coconsole::custom_error(3, "after failed").unwrap(),
    )];

    let document = MachineErrorDocument::new(None, &secondary, &[]);

    assert_eq!(
        document.render_json(),
        "{\"version\":\"1.0.0\",\"error\":null,\
         \"secondary_failures\":[\
         {\"phase\":\"after\",\"kind\":\"custom\",\"message\":\"after failed\",\"exit_code\":3}],\
         \"diagnostics\":[]}"
    );
}

#[test]
fn diagnostics_fold_into_the_document_with_level_and_message() {
    let diagnostics = [
        MachineDiagnostic::new(MessageLevel::Warning, "heads up"),
        MachineDiagnostic::new(MessageLevel::Error, "something else failed"),
    ];

    let document =
        MachineErrorDocument::new(Some(&CommandError::general("boom")), &[], &diagnostics);

    assert_eq!(
        document.render_json(),
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\"secondary_failures\":[],\
         \"diagnostics\":[{\"level\":\"warning\",\"message\":\"heads up\"},\
         {\"level\":\"error\",\"message\":\"something else failed\"}]}"
    );
}

#[test]
fn messages_are_json_escaped() {
    let document = MachineErrorDocument::new(
        Some(&CommandError::general(
            "say \"hi\" \\ path\nnext\ttab\u{1}caf\u{e9}",
        )),
        &[],
        &[],
    );

    assert_eq!(
        document.render_json(),
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"say \\\"hi\\\" \\\\ path\\nnext\\ttab\\u0001caf\u{e9}\",\
         \"exit_code\":1},\"secondary_failures\":[],\"diagnostics\":[]}"
    );
}

#[test]
fn default_mode_is_text_without_any_layer() {
    let outcome = app().capture(["tool", "json-count-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn global_json_flag_position_selects_machine() {
    for args in [
        &["tool", "--json", "json-count-cmd"][..],
        &["tool", "json-count-cmd", "--json"][..],
    ] {
        let outcome = app().capture(args).run();
        assert_eq!(outcome.exit_code, ExitCode::SUCCESS, "{args:?}");
        assert_eq!(outcome.stdout, "{\"count\":3}\n", "{args:?}");
        assert_eq!(outcome.stderr, "", "{args:?}");
    }

    let root = App::new("tool").root(json_count_cmd::COMMAND).unwrap();
    let outcome = root.capture(["tool", "--json"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "{\"count\":3}\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn global_json_flag_repeats_only_across_scopes() {
    // Vanilla Clap boolean-global semantics — occurrences at
    // different levels still select machine mode.
    let outcome = app()
        .capture(["tool", "--json", "json-count-cmd", "--json"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "{\"count\":3}\n");
    assert_eq!(outcome.stderr, "");

    for args in [
        &["tool", "--json", "--json", "json-count-cmd"][..],
        &["tool", "json-count-cmd", "--json", "--json"][..],
    ] {
        let outcome = app().capture(args).run();
        assert_eq!(outcome.exit_code, ExitCode::from(2), "{args:?}");
        assert_eq!(outcome.stdout, "", "{args:?}");
        assert!(
            outcome.stderr.contains("cannot be used multiple times"),
            "{args:?}: {}",
            outcome.stderr
        );
    }
}

#[cfg(feature = "json")]
#[test]
fn per_call_machine_selects_machine_without_the_flag() {
    let outcome = app()
        .capture(["tool", "json-count-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "{\"count\":3}\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn per_call_text_beats_the_global_flag() {
    let outcome = app()
        .capture(["tool", "--json", "json-count-cmd"])
        .output_mode(OutputMode::Text)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn command_disable_beats_per_call_and_global() {
    // Command layer outranks both lower layers: text renders and the
    // handler runs normally under per-call Machine plus --json.
    let outcome = app()
        .capture(["tool", "--json", "disabled-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    assert_eq!(outcome.stderr, "");

    // A text-only type behind machine = false is not rejected: the
    // command layer resolves text before any capability check.
    let outcome = app()
        .capture(["tool", "disabled-text-only-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    assert_eq!(outcome.stderr, "");

    // The named-reuse registration applies its own disable to that
    // registration only; the original registration still answers in
    // machine mode.
    let outcome = app().capture(["tool", "--json", "json-count-off"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    let outcome = app().capture(["tool", "--json", "json-count-cmd"]).run();
    assert_eq!(outcome.stdout, "{\"count\":3}\n");
}

#[cfg(feature = "json")]
#[test]
fn machine_truth_table_native_shapes_emit_no_payload_or_verbatim_text() {
    let run = |args: &[&str]| app().capture(args.iter().copied()).run();

    // () and empty String emit no machine payload.
    for name in ["unit-cmd", "empty-cmd"] {
        let outcome = run(&["tool", "--json", name]);
        assert_eq!(outcome.exit_code, ExitCode::SUCCESS, "{name}");
        assert_eq!(outcome.stdout, "", "{name}");
        assert_eq!(outcome.stderr, "", "{name}");
    }

    // ExitCode emits no payload; its status reduces to binary
    // failure instead of carrying the explicit code.
    let outcome = run(&["tool", "--json", "status-cmd"]);
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, "");

    // Native String is verbatim (terminated exactly once).
    let outcome = run(&["tool", "--json", "text-cmd"]);
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hello\n");
    assert_eq!(outcome.stderr, "");

    let outcome = run(&["tool", "--json", "multiline-cmd"]);
    assert_eq!(outcome.stdout, "a\n\nb\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn text_only_custom_output_is_rejected_before_the_handler_in_machine_mode() {
    TEXT_ONLY_RUNS.store(0, Ordering::SeqCst);

    // Via the global flag.
    let outcome = app().capture(["tool", "--json", "text-only-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert!(
        outcome
            .stderr
            .contains("custom output has no JSON capability for machine mode"),
        "{}",
        outcome.stderr
    );
    assert_eq!(
        TEXT_ONLY_RUNS.load(Ordering::SeqCst),
        0,
        "handler must not run"
    );

    // Via per-call Machine.
    let outcome = app()
        .capture(["tool", "text-only-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        TEXT_ONLY_RUNS.load(Ordering::SeqCst),
        0,
        "handler must not run"
    );

    // Text mode still runs the same handler normally.
    let outcome = app().capture(["tool", "text-only-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    assert_eq!(TEXT_ONLY_RUNS.load(Ordering::SeqCst), 1);
}

#[cfg(feature = "json")]
#[test]
fn help_and_version_stay_display_text_on_stdout_in_machine_mode() {
    let commands = crate::common::commands_of(json_count_cmd::COMMAND);
    let versioned = App::new("tool")
        .version("1.2.3")
        .commands(commands)
        .unwrap();

    for args in [
        &["tool", "--json", "--help"][..],
        &["tool", "json-count-cmd", "--help"][..],
    ] {
        let outcome = versioned.capture(args).run();
        assert_eq!(outcome.exit_code, ExitCode::SUCCESS, "{args:?}");
        assert!(outcome.stdout.contains("Usage: tool"), "{}", outcome.stdout);
        assert_eq!(outcome.stderr, "", "{args:?}");
    }

    let outcome = versioned.capture(["tool", "--json", "--version"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout.trim(), "tool 1.2.3");
    assert_eq!(outcome.stderr, "");

    // Per-call Machine does not change display text either.
    let outcome = versioned
        .capture(["tool", "--help"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert!(outcome.stdout.contains("Usage: tool"), "{}", outcome.stdout);
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn application_json_declaration_collides_with_the_reserved_spelling() {
    let commands = crate::common::commands_of(reserved_json_cmd::COMMAND);
    let reserved = App::new("tool").commands(commands).unwrap();
    let outcome = reserved
        .capture(["tool", "reserved-json-cmd", "--json"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert!(
        outcome.stderr.contains("reserved option '--json'"),
        "{}",
        outcome.stderr
    );
}

#[cfg(feature = "json")]
#[test]
fn positional_named_json_coexists_with_the_reserved_flag() {
    // Only flag spellings are reserved; a positional named `json`
    // keeps its own argument id and still binds, while the reserved
    // flag selects machine mode around it.
    let outcome = app()
        .capture(["tool", "--json", "positional-json-cmd", "hello"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hello\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn parse_failure_with_a_json_token_stays_on_the_text_path() {
    // No argv pre-scan: an unknown subcommand with --json present is
    // the ordinary invalid-usage text path (exit 2), never a machine
    // document forged from a token.
    let outcome = app().capture(["tool", "--json", "no-such-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::from(2));
    assert_eq!(outcome.stdout, "");
    assert!(!outcome.stderr.is_empty());
    assert!(!outcome.stderr.trim_start().starts_with('{'));
}

#[cfg(feature = "json")]
#[test]
fn machine_failure_emits_one_versioned_document_on_stderr() {
    let outcome = app().capture(["tool", "--json", "failing-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\
         \"secondary_failures\":[],\"diagnostics\":[]}\n"
    );

    // Per-call Machine reaches the same document.
    let outcome = app()
        .capture(["tool", "failing-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert!(outcome.stderr.starts_with("{\"version\":\"1.0.0\","));
}

#[cfg(feature = "json")]
#[test]
fn machine_invalid_usage_maps_to_its_kind_in_the_document() {
    let outcome = app().capture(["tool", "--json", "usage-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::from(2));
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"invalid_usage\",\
         \"message\":\"bad input\",\"exit_code\":2},\
         \"secondary_failures\":[],\"diagnostics\":[]}\n"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_success_with_only_a_failing_finally_emits_a_null_error_document() {
    let outcome = app_with_failing_finally()
        .capture(["tool", "text-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "hello\n");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":null,\
         \"secondary_failures\":[{\"phase\":\"finally\",\"kind\":\"general_failure\",\
         \"message\":\"cleanup failed\",\"exit_code\":1}],\"diagnostics\":[]}\n"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_failure_plus_failing_finally_folds_into_one_document() {
    let outcome = app_with_failing_finally()
        .capture(["tool", "failing-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\
         \"secondary_failures\":[{\"phase\":\"finally\",\"kind\":\"general_failure\",\
         \"message\":\"cleanup failed\",\"exit_code\":1}],\"diagnostics\":[]}\n"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_payloads_are_terminated_exactly_once_when_already_terminated() {
    // Native String verbatim under the terminator rule: an
    // existing terminator is unchanged, never doubled (ratified
    // final framing).
    let outcome = app()
        .capture(["tool", "--json", "terminated-text-cmd"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hello\n");
    assert_eq!(outcome.stderr, "");

    // JSON-capable custom payload emitted once terminated: a payload
    // already carrying the terminator keeps exactly one.
    let outcome = app()
        .capture(["tool", "--json", "terminated-json-cmd"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "{\"count\":3}\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn machine_text_only_rejection_is_exactly_one_versioned_document() {
    // The pre-handler rejection is a primary failure like any other:
    // on stderr it is exactly the single document, terminated
    // once, with no plain-text line before or after it.
    let outcome = app().capture(["tool", "--json", "text-only-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"custom output has no JSON capability for machine mode\",\
         \"exit_code\":1},\"secondary_failures\":[],\"diagnostics\":[]}\n"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_exit_code_with_a_failing_finally_emits_a_null_error_document() {
    // An ExitCode primary emits no payload and is not a failure: the
    // failing finally folds into the document with error null and
    // the first secondary fixes the status.
    let outcome = app_with_failing_finally()
        .capture(["tool", "failing-status-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":null,\
         \"secondary_failures\":[{\"phase\":\"finally\",\"kind\":\"general_failure\",\
         \"message\":\"cleanup failed\",\"exit_code\":1}],\"diagnostics\":[]}\n"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_failure_folds_handler_console_diagnostics_into_the_document() {
    // diagnostic separation: a handler warning through the
    // injected Console facade folds into the one document
    // on failure and never reaches the facade's own stderr sink.
    let outcome = app_with_console()
        .capture(["tool", "--json", "warn-fail-cmd", "fold-me-a1"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\"secondary_failures\":[],\
         \"diagnostics\":[{\"level\":\"warning\",\"message\":\"fold-me-a1\"}]}\n"
    );
    assert!(
        !crate::common::stderr_buffer().text().contains("fold-me-a1"),
        "handler diagnostic must be captured, not written through"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_success_suppresses_handler_console_diagnostics() {
    // Routing table, machine-success cell: the warning is
    // suppressed (no document exists to fold into), the payload
    // still reaches stdout, and the facade sink stays untouched.
    let outcome = app_with_console()
        .capture(["tool", "--json", "warn-ok-cmd", "suppress-me-a2"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "done\n");
    assert_eq!(outcome.stderr, "");
    assert!(
        !crate::common::stderr_buffer()
            .text()
            .contains("suppress-me-a2"),
        "handler diagnostic must be suppressed, not written through"
    );
}

#[cfg(feature = "json")]
#[test]
fn text_mode_handler_console_diagnostics_still_write_through() {
    // Text mode is unchanged: the same warning lands on the facade
    // stderr sink, terminated once, exactly as before 06.13.
    let outcome = app_with_console()
        .capture(["tool", "warn-ok-cmd", "text-mode-a3"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "done\n");
    assert_eq!(outcome.stderr, "");
    assert!(
        crate::common::stderr_buffer()
            .text()
            .contains("text-mode-a3\n"),
        "text-mode warning must reach the console sink"
    );
}

#[cfg(feature = "json")]
#[test]
fn concurrent_machine_invocations_do_not_mix_handler_diagnostics() {
    // Per-invocation isolation: both
    // handlers are inside their invocations at the barrier when
    // they warn, on the shared Console singleton; each document
    // must carry only its own invocation's diagnostic.
    let app = app_with_console();
    let run = |label: &'static str| {
        app.capture(["tool", "--json", "warn-fail-sync-cmd", label])
            .run()
    };
    let (alpha, beta) = std::thread::scope(|scope| {
        let alpha = scope.spawn(|| run("invocation-alpha"));
        let beta = scope.spawn(|| run("invocation-beta"));
        (alpha.join().unwrap(), beta.join().unwrap())
    });
    for (outcome, own, other) in [
        (&alpha, "invocation-alpha", "invocation-beta"),
        (&beta, "invocation-beta", "invocation-alpha"),
    ] {
        assert_eq!(outcome.exit_code, ExitCode::FAILURE);
        assert_eq!(outcome.stdout, "");
        assert!(
            outcome.stderr.contains(&format!("\"message\":\"{own}\"")),
            "{own}: {}",
            outcome.stderr
        );
        assert!(
            !outcome.stderr.contains(other),
            "{own} must not carry the other invocation's diagnostic: {}",
            outcome.stderr
        );
    }
    let sink = crate::common::stderr_buffer().text();
    assert!(!sink.contains("invocation-alpha") && !sink.contains("invocation-beta"));
}

#[cfg(all(feature = "json", feature = "tokio-multithread"))]
#[test]
fn machine_failure_folds_async_handler_console_diagnostics() {
    // The asynchronous dispatch wraps its future in the same
    // per-poll capture: an async handler's warning folds
    // into the document and never reaches the facade sink, even
    // though polls may run on runtime worker threads.
    let outcome = app_with_console_async()
        .capture(["tool", "--json", "warn-fail-async-cmd", "async-fold-a4"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\"secondary_failures\":[],\
         \"diagnostics\":[{\"level\":\"warning\",\"message\":\"async-fold-a4\"}]}\n"
    );
    assert!(
        !crate::common::stderr_buffer()
            .text()
            .contains("async-fold-a4"),
        "async handler diagnostic must be captured, not written through"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_failure_folds_handler_diagnostics_without_their_terminator() {
    // The folded message is the handler's message text without
    // its stream terminator: exactly one trailing `\n` removed,
    // interior bytes unchanged (message content, not framing).
    let outcome = app_with_console()
        .capture(["tool", "--json", "warn-fail-cmd", "strip-me-b1\n"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\"secondary_failures\":[],\
         \"diagnostics\":[{\"level\":\"warning\",\"message\":\"strip-me-b1\"}]}\n"
    );
}

#[cfg(all(feature = "json", feature = "tokio-multithread"))]
#[test]
fn diagnostics_from_spawned_work_write_through_outside_the_capture_flow() {
    // Documented capture boundary: capture follows the
    // invocation's own poll segments; a warning issued by a task
    // the handler spawns itself executes outside those segments,
    // so it keeps the text-mode write-through to the facade sink
    // and does not fold. (Tokio task-locals do not propagate to
    // spawned tasks, and `std` offers no spawn propagation.)
    let outcome = app_with_console_async()
        .capture(["tool", "--json", "warn-fail-spawn-async-cmd", "spawned-b2"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
         \"message\":\"boom\",\"exit_code\":1},\"secondary_failures\":[],\
         \"diagnostics\":[]}\n"
    );
    assert!(
        crate::common::stderr_buffer()
            .text()
            .contains("spawned-b2\n"),
        "spawned-work diagnostic writes through, as documented"
    );
}

#[cfg(feature = "json")]
#[test]
fn machine_secret_failure_replaces_the_whole_failure_and_folds_plain_diagnostics() {
    // Fusion criterion: with capture active, a typed
    // secret return fails the whole invocation with the fixed
    // secret message; the handler's plain diagnostic folds into
    // the document and no secret bytes appear in stdout, stderr,
    // or the facade sink.
    for name in ["warn-secret-cmd", "warn-secret-source-cmd"] {
        let label = format!("plain-{name}-c1");
        let outcome = app_with_console()
            .capture(["tool", "--json", name, &label])
            .run();
        assert_eq!(outcome.exit_code, ExitCode::FAILURE, "{name}");
        assert_eq!(outcome.stdout, "", "{name}");
        let mut expected = String::from(
            "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
             \"message\":\"",
        );
        expected.push_str(SECRET_FAILURE_MESSAGE);
        expected.push_str(
            "\",\"exit_code\":1},\"secondary_failures\":[],\
             \"diagnostics\":[{\"level\":\"warning\",\"message\":\"",
        );
        expected.push_str(&label);
        expected.push_str("\"}]}\n");
        assert_eq!(outcome.stderr, expected, "{name}");
        assert!(
            !outcome.stderr.contains(SECRET_VALUE),
            "{name}: secret bytes must never reach the document"
        );
        assert!(
            !crate::common::stderr_buffer().text().contains(SECRET_VALUE),
            "{name}: secret bytes must never reach the sink"
        );
    }
}

#[cfg(not(feature = "json"))]
#[test]
fn per_call_machine_is_rejected_without_the_json_feature() {
    let outcome = app()
        .capture(["tool", "json-count-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert!(
        outcome.stderr.contains("json") && outcome.stderr.contains("feature"),
        "{}",
        outcome.stderr
    );
}

#[cfg(not(feature = "json"))]
#[test]
fn global_flag_is_an_ordinary_unknown_argument_without_the_feature() {
    let outcome = app().capture(["tool", "--json", "json-count-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::from(2));
    assert_eq!(outcome.stdout, "");
    assert!(!outcome.stderr.is_empty());
}

#[cfg(not(feature = "json"))]
#[test]
fn declared_json_flag_keeps_application_meaning_without_the_feature() {
    JSON_FLAG_VALUE.store(99, Ordering::SeqCst);
    let commands = crate::common::commands_of(reserved_json_cmd::COMMAND);
    let own = App::new("tool").commands(commands).unwrap();
    let outcome = own.capture(["tool", "reserved-json-cmd", "--json"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "declared\n");
    assert_eq!(outcome.stderr, "");
    assert_eq!(JSON_FLAG_VALUE.load(Ordering::SeqCst), 1);
}

#[cfg(not(feature = "json"))]
#[test]
fn command_disable_resolves_text_before_the_feature_gate() {
    // machine = false outranks per-call Machine even with the feature
    // off: the invocation runs normally as text.
    let outcome = app()
        .capture(["tool", "disabled-text-only-cmd"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "count: 3\n");
    assert_eq!(outcome.stderr, "");
}

// ---------------------------------------------------------------------
// Typed secret redaction at the pipeline boundary 06.16.
// ---------------------------------------------------------------------

fn assert_secret_absent(outcome: &coconsole::ProcessOutcome) {
    assert!(
        !outcome.stdout.contains(SECRET_VALUE),
        "stdout leaked the secret: {}",
        outcome.stdout
    );
    assert!(
        !outcome.stderr.contains(SECRET_VALUE),
        "stderr leaked the secret: {}",
        outcome.stderr
    );
}

#[test]
fn typed_secret_handler_result_fails_without_emitting_text_mode() {
    for name in ["secret-cmd", "secret-result-cmd"] {
        let outcome = app().capture(["tool", name]).run();
        assert_eq!(outcome.exit_code, ExitCode::FAILURE, "{name}");
        assert_eq!(outcome.stdout, "", "{name}");
        assert_eq!(
            outcome.stderr,
            format!("{SECRET_FAILURE_MESSAGE}\n"),
            "{name}"
        );
        assert_secret_absent(&outcome);
    }
}

#[cfg(feature = "json")]
#[test]
fn typed_secret_handler_result_fails_as_one_machine_document() {
    for name in ["secret-cmd", "secret-result-cmd"] {
        let outcome = app().capture(["tool", "--json", name]).run();
        assert_eq!(outcome.exit_code, ExitCode::FAILURE, "{name}");
        assert_eq!(outcome.stdout, "", "{name}");
        assert_eq!(
            outcome.stderr,
            format!(
                "{{\"version\":\"1.0.0\",\"error\":{{\"kind\":\"general_failure\",\
                 \"message\":\"{SECRET_FAILURE_MESSAGE}\",\"exit_code\":1}},\
                 \"secondary_failures\":[],\"diagnostics\":[]}}\n"
            ),
            "{name}"
        );
        assert_secret_absent(&outcome);
    }
}

#[test]
fn custom_output_carrying_a_secret_fails_without_rendering_it() {
    let outcome = app().capture(["tool", "secret-note-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, format!("{SECRET_FAILURE_MESSAGE}\n"));
    assert_secret_absent(&outcome);
}

#[cfg(feature = "json")]
#[test]
fn custom_output_carrying_a_secret_fails_in_machine_mode_too() {
    let outcome = app().capture(["tool", "--json", "secret-note-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        format!(
            "{{\"version\":\"1.0.0\",\"error\":{{\"kind\":\"general_failure\",\
             \"message\":\"{SECRET_FAILURE_MESSAGE}\",\"exit_code\":1}},\
             \"secondary_failures\":[],\"diagnostics\":[]}}\n"
        )
    );
    assert_secret_absent(&outcome);
}

#[test]
fn adjacent_non_secret_custom_output_passes_unchanged() {
    let outcome = app().capture(["tool", "public-note-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "hello\n");
    assert_eq!(outcome.stderr, "");
}

#[cfg(feature = "json")]
#[test]
fn adjacent_non_secret_custom_output_passes_unchanged_in_machine_mode() {
    let outcome = app().capture(["tool", "--json", "public-note-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "{\"note\":\"hello\"}\n");
    assert_eq!(outcome.stderr, "");
}

#[test]
fn secret_typed_error_source_fails_without_emitting_text_mode() {
    let outcome = app().capture(["tool", "secret-source-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, format!("{SECRET_FAILURE_MESSAGE}\n"));
    assert_secret_absent(&outcome);
}

#[cfg(feature = "json")]
#[test]
fn secret_typed_error_source_fails_as_one_machine_document_without_secret_bytes() {
    let outcome = app().capture(["tool", "--json", "secret-source-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::FAILURE);
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        format!(
            "{{\"version\":\"1.0.0\",\"error\":{{\"kind\":\"general_failure\",\
             \"message\":\"{SECRET_FAILURE_MESSAGE}\",\"exit_code\":1}},\
             \"secondary_failures\":[],\"diagnostics\":[]}}\n"
        )
    );
    assert_secret_absent(&outcome);
}

#[test]
fn secret_result_handler_error_keeps_its_kind_message_and_exit_code() {
    // A genuine Err from a Result<Secret<_>, CommandError> handler is
    // not a secret reaching output: it keeps invalid_usage/exit 2.
    let outcome = app().capture(["tool", "secret-result-err-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::from(2));
    assert_eq!(outcome.stdout, "");
    assert_eq!(outcome.stderr, "--user is required\n");
    assert_secret_absent(&outcome);
}

#[cfg(feature = "json")]
#[test]
fn secret_result_handler_error_keeps_its_machine_document() {
    let outcome = app()
        .capture(["tool", "--json", "secret-result-err-cmd"])
        .run();
    assert_eq!(outcome.exit_code, ExitCode::from(2));
    assert_eq!(outcome.stdout, "");
    assert_eq!(
        outcome.stderr,
        "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"invalid_usage\",\
         \"message\":\"--user is required\",\"exit_code\":2},\
         \"secondary_failures\":[],\"diagnostics\":[]}\n"
    );
    assert_secret_absent(&outcome);
}

// ---------------------------------------------------------------------
// Derived custom output as handler return: the derive
// alone supplies preservation; text runs, machine rejects pre-handler.
// ---------------------------------------------------------------------

// One test owns the shared run counter across both phases, in
// sequence, so parallel test execution cannot race the reset.
#[test]
fn derived_text_only_output_runs_in_text_and_is_rejected_in_machine_mode() {
    DERIVED_TEXT_ONLY_RUNS.store(0, Ordering::SeqCst);

    let outcome = app().capture(["tool", "derived-text-cmd"]).run();
    assert_eq!(outcome.exit_code, ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "derived: 3\n");
    assert_eq!(outcome.stderr, "");
    assert_eq!(DERIVED_TEXT_ONLY_RUNS.load(Ordering::SeqCst), 1);

    #[cfg(feature = "json")]
    {
        let outcome = app().capture(["tool", "--json", "derived-text-cmd"]).run();
        assert_eq!(outcome.exit_code, ExitCode::FAILURE);
        assert_eq!(outcome.stdout, "");
        assert!(
            outcome
                .stderr
                .contains("custom output has no JSON capability for machine mode"),
            "{}",
            outcome.stderr
        );
        assert_eq!(
            DERIVED_TEXT_ONLY_RUNS.load(Ordering::SeqCst),
            1,
            "handler must not run again"
        );
    }
}
