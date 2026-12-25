//! Complex parity example — coconsole side.
//!
//! A moderately large CLI surface exercising the paths that matter
//! for performance: declared globals, nested groups with aliases,
//! repeatable and defaulted flags, flag rules (conflicts/requires),
//! a custom JSON-capable output, service injection, lifecycle hooks,
//! an async leaf, and a failing leaf. The clap equivalent is
//! `benches/common/complex_cli_clap.rs`; `benches/parity_clap.rs` measures
//! both through the same argv surface.
//!
//! Run: `cargo run --release --example complex_cli -- serve start --port 8080`

use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

/// The proc macros resolve the facade as this crate for in-package
/// examples, so generated `crate::__internal::...` paths land here.
pub use coconsole::__internal;
pub use coconsole::services::Registry;

use coconsole::__internal::{
    NativeValue, PreservedNative, declare_console_globals, normalize_command_output_preserved_for,
};
use coconsole::{
    Application, Args, CancellationObserver, CommandError, CommandOutput, CommandSet, Commands,
    HookSet, Hooks, RegistrationError, after, before, command, finally, service,
};

static REQUEST_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct RequestId(pub u64);

#[service]
pub fn request_id() -> RequestId {
    RequestId(REQUEST_SEQ.fetch_add(1, Ordering::SeqCst) + 1)
}

#[before]
pub fn trace_before() -> Result<(), CommandError> {
    Ok(())
}

#[after]
pub fn trace_after() -> Result<(), CommandError> {
    Ok(())
}

#[finally]
pub fn trace_finally(#[cancellation] token: CancellationObserver) -> Result<(), CommandError> {
    debug_assert!(!token.is_cancelled());
    Ok(())
}

fn hooks() -> HookSet {
    Hooks::compose(|hooks| {
        hooks.register(trace_before::HOOK);
        hooks.register(trace_after::HOOK);
        hooks.register(trace_finally::HOOK);
    })
    .expect("hooks compose")
}

/// Application-wide flags, declared once and projected to every leaf.
#[expect(
    dead_code,
    reason = "declared-only globals: exercised at parse level, no handler binds them in this example"
)]
#[derive(Args)]
struct GlobalInputs {
    #[option(short = 'v', help = "Verbose output")]
    verbose: bool,
    #[option(help = "Config file path")]
    config: Option<String>,
}

/// Flags shared by the build leaves.
#[derive(Args)]
struct BuildFlags {
    #[option(short = 'r', help = "Release mode")]
    release: bool,
    #[option(short = 'j', default = "4", help = "Parallel jobs")]
    jobs: u32,
    #[option(help = "Feature to enable, repeatable")]
    features: Vec<String>,
    #[option(conflicts = ["watch"], help = "Publish after building")]
    publish: bool,
    #[option(help = "Watch for changes")]
    watch: bool,
}

#[command]
fn compile(#[args] flags: BuildFlags, #[positional] target: String) -> String {
    format!(
        "compile target={target} release={} jobs={} features={} publish={} watch={}",
        flags.release,
        flags.jobs,
        flags.features.join(","),
        flags.publish,
        flags.watch
    )
}

#[command]
fn test(
    #[args] flags: BuildFlags,
    #[option(help = "Filter tests by substring")] filter: Option<String>,
    #[option(help = "Show captured output")] nocapture: bool,
) -> String {
    format!(
        "test release={} jobs={} features={} publish={} watch={} filter={} nocapture={nocapture}",
        flags.release,
        flags.jobs,
        flags.features.join(","),
        flags.publish,
        flags.watch,
        filter.as_deref().unwrap_or("-")
    )
}

#[command]
fn clean(#[option(help = "Remove everything")] all: bool) -> String {
    format!("clean all={all}")
}

/// Flags for `serve start`, with a requires rule and a conflicts rule.
#[derive(Args)]
struct ServeFlags {
    #[option(default = "8080", help = "Listen port")]
    port: u16,
    #[option(default = "127.0.0.1", help = "Listen host")]
    host: String,
    #[option(requires = ["cert"], help = "Enable TLS")]
    tls: bool,
    #[option(conflicts = ["tls"], help = "Allow plaintext")]
    insecure: bool,
    #[option(help = "TLS certificate path")]
    cert: Option<String>,
}

#[command]
fn start(#[args] flags: ServeFlags, request_id: RequestId) -> String {
    format!(
        "serve host={} port={} tls={} insecure={} cert={} request={}",
        flags.host,
        flags.port,
        flags.tls,
        flags.insecure,
        flags.cert.as_deref().unwrap_or("-"),
        request_id.0
    )
}

#[command]
fn stop(#[positional] name: String, request_id: RequestId) -> ExitCode {
    let _ = (name, request_id);
    ExitCode::SUCCESS
}

#[command]
fn get(#[positional] key: String) -> String {
    format!("get {key}")
}

#[command]
fn set(
    #[positional] key: String,
    #[positional] value: String,
    #[option(help = "Read the value from stdin")] from_stdin: bool,
) -> String {
    format!("set {key}={value} from_stdin={from_stdin}")
}

/// JSON-capable custom output, preserved without stringification.
pub struct Report {
    pub commands: u32,
    pub services: u32,
}

impl CommandOutput for Report {
    const JSON_CAPABLE: bool = true;

    fn render_text(&self) -> Option<String> {
        Some(format!(
            "commands={} services={}",
            self.commands, self.services
        ))
    }

    fn render_json(&self) -> Option<String> {
        Some(format!(
            "{{\"commands\":{},\"services\":{}}}",
            self.commands, self.services
        ))
    }
}

#[command]
fn list() -> Report {
    Report {
        commands: 9,
        services: 1,
    }
}

#[command]
fn report() -> Report {
    Report {
        commands: 9,
        services: 1,
    }
}

#[command]
fn up(#[option(short = 's', default = "1", help = "Migration steps")] steps: u32) -> String {
    format!("migrate up steps={steps}")
}

#[command]
fn down(#[option(short = 's', default = "1", help = "Migration steps")] steps: u32) -> String {
    format!("migrate down steps={steps}")
}

#[command]
async fn ping() -> String {
    "pong".to_string()
}

#[command]
fn boom() -> Result<String, CommandError> {
    Err(CommandError::invalid_usage("boom: invalid target"))
}

pub fn command_set() -> Result<CommandSet, RegistrationError> {
    Commands::compose(|commands| {
        declare_console_globals(commands, GlobalInputs::GLOBAL_FLAGS);
        commands.group_with_aliases("build", &["b"], |commands| {
            commands.register(compile::COMMAND);
            commands.register(test::COMMAND);
            commands.register(clean::COMMAND);
        });
        commands.group("serve", |commands| {
            commands.register(start::COMMAND);
            commands.register(stop::COMMAND);
        });
        commands.group_with_aliases("config", &["cfg"], |commands| {
            commands.register(get::COMMAND);
            commands.register(set::COMMAND);
            commands.register(list::COMMAND);
        });
        commands.group("db", |commands| {
            commands.group("migrate", |commands| {
                commands.register(up::COMMAND);
                commands.register(down::COMMAND);
            });
        });
        commands.register(report::COMMAND);
        commands.register(ping::COMMAND);
        commands.register(boom::COMMAND);
    })
}

pub fn build_app() -> Result<coconsole::App, RegistrationError> {
    let mut services = coconsole::services::Services::new();
    services
        .register(request_id::SERVICE)
        .expect("service registers");
    Application::new("tool")
        .version("1.2.3")
        .services(services.freeze().unwrap())
        .hooks(hooks())
        .commands(command_set()?)
}

fn main() -> coconsole::Run {
    build_app().expect("app composes").run()
}
