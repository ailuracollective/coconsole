//! Helpers shared by this crate's integration tests.
//!
//! Each integration test file is its own crate, so shared helpers live
//! here and are pulled in with `mod common;`. The facade must not take a
//! dev-dependency on `coconsole-testing` (see
//! `docs/architecture/crate-boundaries.md`), so this module is the
//! in-crate sharing point.
use super::support::SharedBuffer;
/// Removes ANSI styling from raw parser display text, so usage
/// assertions read identically with and without the `color`
/// feature. Captured pipeline output is already plain.
pub use super::support::strip_ansi as plain;
/// Shared call recorder for the hook-dispatch tests.
pub use super::support::{record_call as record, take_calls};
pub use coconsole::__internal::{
    Availability, CommandDescriptor, CommandIdentity, CommandMetadata, CommandName, CommandOutcome,
    ConstructorMode, DescriptorView, ExecutionMode, FlagInput, FlagMode, FlagRules, FlagSpec,
    GeneratedServiceDescriptor, InputKind, Invocation, Invoker, LifecyclePhase, NativeReturn,
    NativeValue, ParseOutcome, Parser, PreservedNative, ProjectedOptions, PublicInput,
    RegistryError, RenderOutcome, SchemaVersion, ServiceIdentity, ServiceLifetime, ShortFlag,
    SyncOutcome, TypedServiceInvoker, ValidationRepresentability, bind_value_flag, execute_nested,
    execute_nested_async, execute_root, execute_root_async, flag_switch, generated_command,
    generated_invocation_cancellation, generated_invocation_context, invoke_native,
    invoke_native_async_erased, invoke_native_erased, invoke_native_with_mode,
    normalize_command_output, normalize_command_output_preserved, normalize_native_return,
    prepare_value_flag, preserve_erased_native_return, project_global_options, render_text,
    run_planned, validate_command_spellings, validate_flag_rules,
};
#[cfg(feature = "tokio")]
pub use coconsole::__internal::{TokioFlavor, execute_nested_tokio, execute_root_tokio};
/// The confined internal surface for integration tests: test files
/// name hidden items through this module only (TO-INT-01), never via
/// `coconsole::__internal` directly.
pub use coconsole::CommandError;
use coconsole::services::{Registry, Services};
use coconsole::{Application, Commands, HookSet, command, service};
/// One invocation context for hook adapter tests, in `mode`.
pub fn context(mode: ExecutionMode) -> coconsole::ExecutionContext {
    generated_invocation_context("tool", &Invocation::default(), mode)
}
/// A read-only cancellation observer over a fresh token.
pub fn observer() -> coconsole::CancellationObserver {
    coconsole::CancellationObserver::from_source(std::sync::Arc::new(
        coconsole::CancellationToken::new(),
    ))
}
use std::sync::{Barrier, Mutex, OnceLock};
/// Unwrap a synchronous outcome that returned a `String` handler value.
pub fn returned(outcome: SyncOutcome) -> String {
    let SyncOutcome::Returned(value) = outcome else {
        panic!("expected handler result")
    };
    *value.downcast::<String>().unwrap()
}
/// Unwrap a synchronous outcome that returned a `Result<String, CommandError>`.
pub fn returned_result(outcome: SyncOutcome) -> Result<String, CommandError> {
    let SyncOutcome::Returned(value) = outcome else {
        panic!("expected handler result")
    };
    *value.downcast::<Result<String, CommandError>>().unwrap()
}

/// Unwrap a synchronous outcome that returned a `Result<(), CommandError>`.
pub fn returned_unit_result(outcome: SyncOutcome) -> Result<(), CommandError> {
    let SyncOutcome::Returned(value) = outcome else {
        panic!("expected handler result")
    };
    *value.downcast::<Result<(), CommandError>>().unwrap()
}
#[service]
pub fn config() -> String {
    "ready".to_string()
}
/// Registry holding only the shared `config` service.
pub fn registry() -> Registry {
    registry_with(|services| {
        services.register(config::SERVICE).unwrap();
    })
}
/// Builds a frozen registry by running `register` over a fresh
/// composition (service/hook descriptor registration for a scenario).
pub fn registry_with(register: impl FnOnce(&mut Services)) -> Registry {
    let mut services = Services::new();
    register(&mut services);
    services.freeze().unwrap()
}
#[command]
pub fn sync_leaf() -> String {
    record("handler");
    "sync-result".to_string()
}
#[command]
pub async fn async_leaf() -> String {
    record("handler");
    "async-result".to_string()
}
#[command]
pub fn sync_failing_leaf() -> Result<String, CommandError> {
    record("handler");
    Err(CommandError::invalid_usage("handler failed"))
}
#[command]
pub async fn async_failing_leaf() -> Result<String, CommandError> {
    record("handler");
    Err(CommandError::general("async handler failed"))
}
#[command]
pub fn sync_injected_leaf(config: String) -> String {
    record("handler");
    config
}
/// Message-only build error fixture.
pub use super::support::{MessageError, OuterError, RootError};
#[cfg(feature = "tokio")]
pub fn flavor() -> &'static str {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::current().runtime_flavor() {
        RuntimeFlavor::CurrentThread => "current_thread",
        RuntimeFlavor::MultiThread => "multi_thread",
        _ => "other",
    }
}
#[cfg(feature = "tokio")]
pub fn outer_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
}
#[cfg(feature = "tokio")]
#[command]
pub async fn show() -> String {
    flavor().to_owned()
}
#[cfg(feature = "tokio")]
#[command(name = "plain")]
pub fn plain_leaf() -> String {
    "plain".to_owned()
}
#[cfg(feature = "tokio")]
#[command]
pub async fn greet(#[positional] name: String) -> String {
    format!("{name} on {}", flavor())
}
/// Drive `app` inside a caller-owned runtime and assert the framework
/// refuses to create a nested runtime or poll the handler.
#[cfg(feature = "tokio")]
pub fn assert_nested_runtime_rejected(app: &coconsole::App) {
    use coconsole::__internal::execute_root_tokio;
    outer_runtime().block_on(async {
        let outcome = execute_root_tokio(app, None, ["tool"]);
        let error = outcome.expect_err("nested runtime must be rejected, not silently created");
        assert!(
            error.message().contains("already inside a Tokio runtime"),
            "{error}"
        );
        assert!(error.message().contains("run()"), "{error}");
        assert_eq!(coconsole::exit_code(&error), 1);
    });
}
/// Drive `app` with `--help` inside a caller-owned runtime and assert the
/// display text returns without starting a runtime or polling a handler.
#[cfg(feature = "tokio")]
pub fn assert_help_inside_runtime(app: &coconsole::App) {
    use coconsole::__internal::{SyncOutcome, execute_root_tokio};
    outer_runtime().block_on(async {
        let outcome = execute_root_tokio(app, None, ["tool", "--help"]).unwrap();
        assert!(matches!(outcome, SyncOutcome::Display(text) if text.contains("tool")));
    });
}
/// Run a root leaf with the given hooks/services and return its outcome.
pub fn exec_root_sync<D: 'static + Send + Sync>(
    services: Option<Registry>,
    hooks: HookSet,
    descriptor: CommandDescriptor<D>,
) -> Result<SyncOutcome, CommandError> {
    let mut draft = Application::new("tool").hooks(hooks);
    if let Some(services) = services {
        draft = draft.services(services);
    }
    let app = draft.root(descriptor).unwrap();
    execute_root(&app, None, ["tool"])
}
/// Tokio counterpart of [`exec_root_sync`].
#[cfg(feature = "tokio")]
pub fn exec_root_tokio<D: 'static + Send + Sync>(
    services: Option<Registry>,
    hooks: HookSet,
    descriptor: CommandDescriptor<D>,
) -> Result<SyncOutcome, CommandError> {
    let mut draft = Application::new("tool").hooks(hooks);
    if let Some(services) = services {
        draft = draft.services(services);
    }
    let app = draft.root(descriptor).unwrap();
    coconsole::__internal::execute_root_tokio(&app, None, ["tool"])
}
/// Async counterpart of [`exec_root_sync`].
pub async fn exec_root_async<D: 'static + Send + Sync>(
    services: Option<Registry>,
    hooks: HookSet,
    descriptor: CommandDescriptor<D>,
) -> Result<SyncOutcome, CommandError> {
    let mut draft = Application::new("tool").hooks(hooks);
    if let Some(services) = services {
        draft = draft.services(services);
    }
    let app = draft.root(descriptor).unwrap();
    execute_root_async(&app, None, ["tool"]).await
}
/// Composes one command descriptor into a command set.
pub fn commands_of<D>(descriptor: CommandDescriptor<D>) -> coconsole::CommandSet {
    Commands::compose(|commands| commands.register(descriptor)).unwrap()
}

/// Composes one hook descriptor into a hook set.
pub fn hooks_of<D>(descriptor: coconsole::__internal::HookDescriptor<D>) -> HookSet {
    coconsole::Hooks::compose(|hooks| hooks.register(descriptor)).unwrap()
}

/// Run a nested leaf with the given hooks/services and return its outcome.
pub fn exec_nested_sync<D>(
    services: Option<Registry>,
    hooks: HookSet,
    descriptor: CommandDescriptor<D>,
    args: &[&str],
) -> Result<SyncOutcome, CommandError> {
    let commands = commands_of(descriptor);
    execute_nested(
        "tool",
        &commands,
        &[],
        services.as_ref(),
        Some(&hooks),
        None,
        args.iter().copied(),
    )
}
/// Async counterpart of [`exec_nested_sync`].
pub async fn exec_nested_async<D>(
    services: Option<Registry>,
    hooks: HookSet,
    descriptor: CommandDescriptor<D>,
    args: &[&str],
) -> Result<SyncOutcome, CommandError> {
    let commands = commands_of(descriptor);
    execute_nested_async(
        "tool",
        &commands,
        &[],
        services.as_ref(),
        Some(&hooks),
        None,
        args.iter().copied(),
    )
    .await
}
/// Serializes tests that share process-wide counters/statics in this
/// binary (one instance per linked test binary; poison-tolerant).
pub use super::support::lock_serial;
/// Per-binary holder for console pointer captures
/// (console_handler_injection cases).
pub static CONSOLE_PTRS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// Per-binary hook call log (lifecycle_hooks record cases).
pub static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Shared capture barrier for concurrent machine-output cases.
pub static CAPTURE_BARRIER: OnceLock<Barrier> = OnceLock::new();
/// Shared stdout buffer for stream-injection cases (one per test binary).
pub fn stdout_buffer() -> SharedBuffer {
    static BUFFER: OnceLock<SharedBuffer> = OnceLock::new();
    BUFFER.get_or_init(SharedBuffer::new).clone()
}
/// Shared stderr buffer for stream-injection cases (one per test binary).
pub fn stderr_buffer() -> SharedBuffer {
    static BUFFER: OnceLock<SharedBuffer> = OnceLock::new();
    BUFFER.get_or_init(SharedBuffer::new).clone()
}
/// Builds a typed-config `Value::Table` from ordered key/value pairs.
#[allow(dead_code)]
pub fn table(entries: &[(&str, coconsole_config::Value)]) -> coconsole_config::Value {
    coconsole_config::Value::Table(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

/// Finds `T` anywhere in an error's source chain.
#[allow(dead_code)]
pub fn find_in_chain<'a, T: std::error::Error + 'static>(
    error: &'a (dyn std::error::Error + 'static),
) -> Option<&'a T> {
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(cause) = current {
        if let Some(found) = cause.downcast_ref::<T>() {
            return Some(found);
        }
        current = cause.source();
    }
    None
}
/// Builds a downstream probe fixture and returns its debug binary path.
///
/// The fixture's own `target` directory keeps probe builds out of the
/// workspace target; callers cache the result per test binary.
#[allow(dead_code)]
pub fn build_probe(fixture: &str, binary: &str, features: &[&str]) -> std::path::PathBuf {
    use std::path::PathBuf;
    use std::process::Command;

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let target_dir = fixture.join("target");
    let mut build = Command::new(env!("CARGO"));
    build
        .args(["build", "--manifest-path"])
        .arg(fixture.join("Cargo.toml"))
        .args(["--target-dir"])
        .arg(&target_dir);
    if !features.is_empty() {
        build.arg("--features").arg(features.join(","));
    }
    let status = build.status().expect("build probe fixture");
    assert!(status.success(), "probe fixture build failed");
    let mut path = target_dir.join("debug").join(binary);
    if cfg!(windows) {
        path.set_extension("exe");
    }
    path
}
