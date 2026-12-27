# coconsole how-to

Short recipes for one task each. The [tutorial](tutorial.md) builds a whole
application; the [reference](reference.md) describes every item.

## Import the everyday surface

```rust
use coconsole::prelude::*;
```

The prelude re-exports the common facade items, and the recipes below import
it unless they need something outside it. Dependency-injection internals live
under `coconsole::services`, not at the crate root.

Recipes that use `Commands`, `Hooks`, `Services` or `Console` constructors
directly show the assembly layer; prefer the annotations (`app!`,
`#[commands]`, `#[services]`, `#[hooks]`) unless the composition is dynamic.
The API surface conventions
record the canonical form for each capability.

## Declare arguments and options

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct GreetArgs {
    #[positional] name: String,
    #[option(short = 's', help = "Uppercase the greeting")] shout: bool,
}

#[command]
fn greet(#[args] args: GreetArgs) -> String {
    if args.shout {
        format!("HELLO, {}", args.name.to_uppercase())
    } else {
        format!("hello, {}", args.name)
    }
}
```

`#[args]` binds one derived struct per command. Inside it, `#[positional]` is
a positional and `#[option]` a named option (a boolean switch when the field
is `bool`); `#[option]` accepts `short`, `aliases`, `default`, `conflicts`,
`requires`, `help` and `repeatable` through the option's value mode.
`#[globals]`
and `#[cancellation]` stay separate parameters, and injected services are
ordinary ones.

## Restrict option combinations

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct PublishArgs {
    #[option(conflicts = ["format"])] publish: bool,
    #[option] format: String,
    #[option(requires = ["download"])] refresh: bool,
    #[option] download: bool,
}

#[command]
fn publish(#[args] args: PublishArgs) -> String {
    format!(
        "publish={} format={} refresh={} download={}",
        args.publish, args.format, args.refresh, args.download
    )
}
```

A conflicting pair or a missing required option is a usage error (exit status 2)
reported before the handler runs.

## Validate arguments

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct ServeArgs {
    #[validate(int(min = 1, max = 65535))]
    #[positional]
    port: u16,
}

#[command]
fn serve(#[args] args: ServeArgs) -> Result<String, CommandError> {
    Ok(format!("listening on {}", args.port))
}
```

`#[validate(...)]` on a struct field or command parameter runs before the
handler and turns a failure into `CommandError::invalid_usage` (exit status
2). Enable the facade's `validation` feature to get the rules and the
`Validator` contract; the attribute composes with `#[secret]` and marker
options. The rule grammar is in the
[macros reference](../../coconsole-macros/docs/reference.md#validate-grammar)
and the complete validation guide in
[coconsole-validation's how-to](../../coconsole-validation/docs/how-to.md).

## Name a command and its aliases

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct ShipArgs {
    #[positional] target: String,
}

#[command(name = "ship", aliases = ["send", "s"])]
fn ship(#[args] args: ShipArgs) -> String {
    format!("shipped {}", args.target)
}

// A leaf can refuse machine mode; `reuse` adds another spelling with its own options.
#[command(machine = false)]
fn guarded() -> String {
    "guarded".to_string()
}

#[command(reuse = guarded, name = "plain-off", machine = false)]
struct PlainOff;
```

Composition rejects duplicate or invalid spellings and aliases that collide
with a canonical name; the parser reserves `help` as a command spelling.
`machine = false` makes that leaf
render text even when machine mode is requested; `reuse` registers an existing
handler under a new name without changing its declaration.

## Render a custom output as JSON

```rust
use coconsole::prelude::*;

#[derive(CommandOutput, serde::Serialize)]
#[coconsole(json)]
struct Status { running: bool }

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "running: {}", self.running)
    }
}
```

Text comes from `Display`; `#[coconsole(json)]` needs the `json` feature and
serde `Serialize`. A bare derive stays text-only without either.

## Return a classified error

```rust
use coconsole::prelude::*;

fn check(title: &str) -> Result<(), CommandError> {
    if title.trim().is_empty() {
        return Err(CommandError::invalid_usage("title must not be empty"));
    }
    Ok(())
}
```

The kind decides process status: invalid usage 2, general failure 1,
confirmation required 64, confirmation declined 130, protection blocked 77;
`coconsole::custom_error` builds a validated custom code.

## Return a custom exit code

```rust
use coconsole::{custom_error, exit_code};

let error = custom_error(23, "policy rejected")
    .expect("23 is a valid custom code on this platform");
assert_eq!(exit_code(&error), 23);
```

Custom codes are Unix 3–127 and Windows 3–255, excluding the reserved
statuses (64, 77, and on Windows 130 and 141). An out-of-range code returns
`InvalidCustomCode` with `code()`, and the process path normalizes it to 1.

## Group subcommands

```rust
use coconsole::prelude::*;

let commands = Commands::compose(|commands| {
    commands.register(greet::COMMAND);
    commands.group("task", |commands| {
        commands.register(ship::COMMAND);
    });
})?;
```

The closure registers, the composition validates spellings and collisions,
and `?` returns the sealed `CommandSet`.

Use `Application::new(...).root(...)` for one standalone command: its
arguments are the invocation's own, with no subcommand prefix. Use
`.commands(...)` for a tree where each leaf is selected by its path. Both
terminals expose the same `run` and `capture`.

## Run in one call

```rust
use coconsole::prelude::*;
use coconsole::run;

#[command]
fn hello() -> String {
    "hi".to_string()
}

fn main() -> Run {
    run("tool", |commands| {
        commands.register(hello::COMMAND);
    })
}
```

`run` composes the tree, validates the application and returns the pending
`Run`. Returned from `main` it drives the synchronous path; awaited it drives
the asynchronous path. A composition failure is reported on stderr with exit
1 instead of panicking through `expect`.

## Compose declaratively with `app!`

```rust
use coconsole::prelude::*;

#[commands]
mod commands {
    use coconsole::prelude::*;

    #[command]
    pub fn greet() -> String {
        "hi".to_string()
    }
}

#[services]
mod service_declarations {
    use coconsole::prelude::*;

    #[service]
    pub fn label() -> String {
        "tool".to_string()
    }
}

#[hooks]
mod hooks {
    use coconsole::prelude::*;

    #[before]
    pub fn guard() -> Result<(), CommandError> {
        Ok(())
    }
}

app! {
    name: "tool",
    services: [crate::service_declarations],
    commands: [crate::commands],
    hooks: [crate::hooks],
    sync_hooks: derived
}

fn main() -> Run {
    app::run()
}
```

`app!` generates a module (`app` by default, renamed with `as: name`) with
`build`, `build_sync` (with `sync_hooks: derived`) and one `run()` returning
the dual `Run`. `flavor: multi_thread` still selects the Tokio flavor used by
captured in-process execution. The container attributes generate `register_all`
for their items, so the same pieces compose by hand:

```rust
use coconsole::prelude::*;

let services = compose_services!(service_declarations)?;
let hooks = compose_hooks!(hooks)?;
let commands = Commands::compose(|commands| commands::register_all(commands))?;
```

## Read global flags

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct Shared {
    #[option(short = 'v')]
    verbose: bool,
}

#[command]
fn show(#[globals] flags: Shared) -> String {
    flags.verbose.to_string()
}

#[cli(globals = Shared)]
fn register(commands: &mut Commands) {
    commands.register(show::COMMAND);
}

let commands = Commands::compose(register)?;
```

Globals are declared once with `#[cli(globals = ...)]`, accepted at any depth
of the command path, and must be flags only. A handler opts in with
`#[globals]` on a parameter of the declared group type; a mismatched type is a
runtime composition error.

## Run an async command without Tokio

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct FetchArgs {
    #[positional] url: String,
}

#[command]
async fn fetch(#[args] args: FetchArgs) -> String {
    args.url
}

let app = Application::new("tool").root(fetch::COMMAND)?;
app.run().await;
```

`run()` returns a pending value: returned from `main` it drives the
synchronous path, awaited it drives the asynchronous path on the executor the
caller already owns. Dropping the future cancels cooperatively. Sync execution
rejects async handlers instead of inserting a hidden `block_on`.

## Run on Tokio

```rust
// Declare Tokio in your own dependencies, like any Rust binary.
#[tokio::main]
async fn main() -> std::process::ExitCode {
    app.run().await
}
```

The application declares its runtime: `#[tokio::main]` uses Tokio's default
flavor (`multi_thread` when `rt-multi-thread` is enabled), and
`#[tokio::main(flavor = "current_thread")]` selects the current-thread one.
The facade's `tokio` feature is only needed for the captured
path and its `tokio_multithread` opt-in; it is not needed
to await `run()`.

## Handle process signals

```rust
use coconsole::prelude::*;

// Requires the `signals` feature.
let app = Application::new("tool")
    .signals()
    .root(wait::COMMAND)?;
```

`signals()` bridges supported process signals into the invocation's
cancellation token; it does not interrupt anything by force. Declare the token
to observe it:

```rust
use coconsole::prelude::*;

#[command]
async fn wait(
    #[cancellation] token: CancellationToken,
) -> Result<(), CommandError> {
    token.cancelled().await;
    Err(CommandError::general("cancelled"))
}
```

`#[cancellation]` works on handlers and hooks with different capabilities.
A handler receives `CancellationToken` and can request cancellation with
`token.cancel()` or observe it with `token.is_cancelled()` and
`token.cancelled().await`. A hook receives the read-only
`CancellationObserver`, which only observes (`is_cancelled()`,
`cancelled().await`), so hooks cannot cancel the invocation.

## Inject a service

```rust
use coconsole::prelude::*;

pub struct Label(pub &'static str);

#[service]
fn label() -> Label {
    Label("from-registry")
}

#[command]
fn show(label: Label) -> String {
    label.0.to_string()
}

let mut services = Services::new();
services.register(label::SERVICE)?;
let app = Application::new("tool")
    .services(services.freeze()?)
    .root(show::COMMAND)?;
```

`#[singleton]` declares a shared instance instead; `#[inject(key = "...")]`
on a constructor parameter selects a named trait binding.

## Share a singleton and bind a trait

```rust
use std::sync::Arc;

use coconsole::prelude::*;

#[singleton]
fn settings() -> Settings {
    Settings::load()
}

#[singleton(bind(view = dyn View + Send + Sync))]
fn report() -> Report {
    Report::new()
}

#[command]
fn show(
    settings: Arc<Settings>,
    view: Arc<dyn View + Send + Sync>,
) -> String {
    format!("{} {}", settings.verbose, view)
}
```

`Settings`, `View` and `Report` are your own types. A singleton is built
lazily on first successful resolution and then shared; a `bind(key = dyn
Trait)` entry resolves through the trait object, and a failed constructor is
never cached.

## Middleware around a command

Requires the `middleware` feature.

```rust
use coconsole::prelude::*;

#[middleware]
fn logging<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    eprintln!("-> {}", next.path().join(" "));
    let outcome = next.run();
    eprintln!("<- ok={}", outcome.is_ok());
    outcome
}

#[command(middleware = [logging])]
fn greet(#[args] args: GreetArgs) -> String {
    format!("hello, {}", args.name)
}
```

`#[middleware]` declares a typed wrapper: `T` is the handler output, `Next`
is the rest of the chain, and `next.path()`/`next.positionals()` read the
normalized invocation. The
list in `#[command(middleware = [...])]` composes at compile time, outermost
first. Injected services resolve from the registry and `#[cancellation]`
receives the invocation token. Middleware is synchronous today: async
middleware and middleware on async handlers are rejected.

## Add lifecycle hooks

```rust
use coconsole::prelude::*;

#[before]
fn prepare() -> Result<(), CommandError> {
    Ok(())
}

#[after]
fn summarize() -> Result<(), CommandError> {
    Ok(())
}

#[finally]
fn cleanup() -> Result<(), CommandError> {
    Ok(())
}

let hooks = Hooks::compose(|hooks| {
    hooks.register(prepare::HOOK);
    hooks.register(summarize::HOOK);
    hooks.register(cleanup::HOOK);
})?;
let app = Application::new("tool")
    .hooks(hooks)
    .root(guarded::COMMAND)?;
```

Before hooks run in registration order; after and finally hooks run in reverse
order. A failing after or finally hook is reported as a secondary failure and
never replaces the handler outcome. Hook parameters accept injected services,
the read-only `#[cancellation] cancellation: CancellationObserver`, and
`#[context] context: ExecutionContext` for per-command logic (the path is empty
for a standalone root). Hooks receive no command inputs and cannot modify
them or request cancellation.

Attach hooks to one command instead of the whole application with the same
hook modules, listed on the command:

```rust
#[before]
fn check() -> Result<(), CommandError> {
    Ok(())
}

#[finally]
fn cleanup() -> Result<(), CommandError> {
    Ok(())
}

#[command(hooks = [check, cleanup])]
fn guarded() -> String {
    "ok".to_string()
}
```

`#[command(hooks = [...])]` runs those hooks only for that command. They
compose with the application-wide set: application-wide before hooks run
first, then the command's before hooks in listed order; after and finally
hooks run in reverse (command hooks first, then application-wide). Duplicate
hooks within one command are rejected when the commands compose.

## Plan a destructive command

```rust
use std::sync::Arc;

use coconsole::prelude::*;
use coconsole::{Authorization, ExecutablePlan, Plan, ProtectionBlocked, run_plan};

struct Apply {
    target: String,
    protected: bool,
}

impl Plan for Apply {
    fn requires_confirmation(&self) -> bool {
        true
    }

    fn protection_error(&self) -> Option<ProtectionBlocked> {
        self.protected
            .then(|| ProtectionBlocked::new("target is protected"))
    }
}

impl ExecutablePlan for Apply {
    type Applied = String;
    type Simulated = String;

    fn simulate(&self) -> Result<String, CommandError> {
        Ok(format!("would-sync:{}", self.target))
    }

    fn apply(self, authorization: Authorization) -> Result<String, CommandError> {
        Ok(format!("synced:{}:force={}", self.target, authorization.force()))
    }
}

#[derive(Args)]
struct SyncArgs {
    #[positional] target: String,
    #[planned] authorization: Authorization,
}

#[command]
fn sync(#[args] args: SyncArgs, console: Arc<Console>) -> Result<String, CommandError> {
    let authorization = args.authorization.with_interactive(console.interactive());
    let mut confirm = console.confirmer("Apply these changes?");
    let outcome = run_plan(
        authorization,
        Apply {
            target: args.target,
            protected: false,
        },
        Some(&mut confirm),
    )?;
    Ok(outcome.fold(
        |applied| format!("applied:{applied}"),
        |simulated| format!("simulated:{simulated}"),
    ))
}
```

`#[planned]` declares `--dry-run`, `--yes` and `--force` and binds
`Authorization` (the parameter type must be `Authorization`). `ExecutablePlan`
adds the simulation and apply steps to a `Plan`, and `run_plan` is the one
runner. `PlannedOutcome::fold` maps either side, and `Console::confirmer`
calls `Console::confirm` through the configured prompter; `--yes` skips it.

The pipeline simulates first (dry run never applies), then blocks on the plan's
protection error even under force, then asks for confirmation, then applies.
An unconfirmed non-interactive invocation fails closed with status 64; a
protection error exits 77.

## Plan a destructive command behind middleware

Requires the `middleware` feature. Keep the planned pipeline in the handler
and let the middleware wrap the handler call:

```rust
use std::sync::Arc;

use coconsole::prelude::*;
use coconsole::run_plan;

#[middleware]
fn guard<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    if next.positionals().any(|target| target == "protected") {
        return Err(CommandError::protection_blocked("target is protected"));
    }
    eprintln!("-> {}", next.path().join(" "));
    let outcome = next.run();
    eprintln!("<- middleware ok={}", outcome.is_ok());
    outcome
}

#[command(middleware = [guard])]
fn sync(#[args] args: SyncArgs, console: Arc<Console>) -> Result<String, CommandError> {
    let authorization = args.authorization.with_interactive(console.interactive());
    let mut confirm = console.confirmer("Apply these changes?");
    let outcome = run_plan(
        authorization,
        Apply {
            target: args.target,
            protected: false,
        },
        Some(&mut confirm),
    )?;
    Ok(outcome.fold(
        |applied| format!("applied:{applied}"),
        |simulated| format!("simulated:{simulated}"),
    ))
}
```

Middleware only receives injected services, `#[cancellation]` and a `Next`
with the path and positionals; it cannot declare command inputs such as
`#[planned]`, `#[args]` or options. In the example, `guard` short-circuits a
`protected` target with status 77 before the handler runs; otherwise the
handler keeps the authorization flags, plan preparation and confirmation
gate. The `Console::confirmer` lives there too: it borrows the console and is
consumed by `run_plan` against the prepared plan, and middleware cannot
receive `#[planned]` inputs or hand a callback to the handler. Because the
handler returns `Result<String, CommandError>`, the
middleware's `T` is that `Result`, so it sees
`Outcome<Result<String, CommandError>>`: a planned gate failure (status 64, 77
or 130) is the handler's inner `Err` inside the outer `Ok`, while a middleware
short-circuit is the outer `Err` and runs before `prepare`, simulate, confirm
or apply. The middleware list composes outside the planned pipeline
unchanged.

## Write through the console

```rust
use std::sync::Arc;

use coconsole::prelude::*;

#[command]
fn display(console: Arc<Console>) -> String {
    console.write_stdout(b"hello\n").unwrap();
    "done".to_string()
}
```

`Arc<Console>` is provided by default: the process console, cached once for
the process. Register a `Console` singleton only to replace its streams, for
example in tests:

```rust
#[singleton]
fn console() -> Console {
    Console::builder()
        .streams(Streams::new(
            std::io::Cursor::new(Vec::new()),
            std::io::stdout(),
            std::io::stderr(),
        ))
        .build()
}

let mut services = Services::new();
services.register(console::SERVICE)?;
let app = Application::new("tool")
    .services(services.freeze()?)
    .root(display::COMMAND)?;
```

A registered console wins over the default. Handlers and hooks share its
per-stream locks; injected streams make output capturable in tests without
touching process globals; in noninteractive mode, reads fail closed with
`Unsupported`.

## Ask for interactive input

```rust
// Requires the `prompter` feature (enabled by default).
use std::sync::Arc;

use coconsole::prelude::*;
use coconsole::{InputOptions, SelectOption};

#[command]
fn configure(console: Arc<Console>) -> Result<String, CommandError> {
    if !console.confirm("Write default settings?")? {
        return Ok("aborted".to_string());
    }
    let name = console.input(
        "Project name",
        &InputOptions::default().default_value("app"),
    )?;
    let formats = [
        SelectOption::new("json", "JSON").hint("machine-readable"),
        SelectOption::new("toml", "TOML"),
    ];
    let format = console.select("Settings format", &formats)?;
    let spinner = console.spinner();
    spinner.start("Writing settings");
    // Write the file here.
    spinner.stop("Settings written");
    Ok(format!("{name}.{format}"))
}
```

`Console` exposes `confirm`, `input`, `password`, `select`, `multiselect`,
`autocomplete`, `spinner` and `progress_bar` under the `prompter` feature
(enabled by default; `--no-default-features` removes them). Option and
handle types are re-exported at the crate root.

The facade checks interactivity before calling the backend: an unavailable
prompt fails with `confirmation_required` (64), cancellation with
`confirmation_declined` (130), and any other backend error with general
failure (1). `spinner()` and `progress_bar()` return no-op handles when
interaction is disallowed.

Process-owned streams use `CliclackPrompter` (terminal UI) and injected
streams use `LinePrompter` (plain line prompts) by default. Override the
backend with `ConsoleBuilder::prompter`, for example to force line-based
prompts on a terminal:

```rust
#[singleton]
fn console() -> Console {
    Console::builder().prompter(LinePrompter).build()
}
```

Implement `Prompter` for another backend. The prompt contract, adapter
behavior and error mapping live in
[`coconsole-prompter` design notes](../../coconsole-prompter/docs/design.md)
and [reference](../../coconsole-prompter/docs/reference.md).

## Classify a secret input

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct ApiKeyArgs {
    #[secret]
    #[positional]
    api_key: String,
}

#[command]
fn audit(#[args] args: ApiKeyArgs) -> String {
    // The handler receives the ordinary type.
    format!("api key has {} bytes", args.api_key.len())
}
```

`#[secret]` accompanies `#[positional]` or `#[option]` on a struct field or
command parameter. It classifies the input in metadata: help hides its declared
default, and parser diagnostics render `<redacted>` instead of the value while
still naming the input. It changes neither the handler type nor the output
guard, so pair it with `Secret<T>` when the value can reach output. It composes
with `#[validate]` and marker options.

## Keep a secret out of output

```rust
use coconsole::prelude::*;

#[derive(Args)]
struct LoginArgs {
    #[positional] token: String,
}

#[command]
fn login(#[args] args: LoginArgs) -> Secret<String> {
    Secret::new(args.token)
}
```

A typed `Secret` that reaches command output fails with `typed secret reached
command output` (exit 1) without emitting the value; `Display` and `Debug`
print `<redacted>` and `Secret(<redacted>)`, and `expose()` reveals it by
design. Raw strings and exposed values are the caller's responsibility. This
guard is not `#[secret]`: that configuration attribute only classifies a field
in `FieldMetadata` and changes no value or rendering.

## Choose text or machine output

```rust
use coconsole::prelude::*;

// Captured execution keeps its sibling entry point.
let outcome = app.capture(["tool", "status"]).output_mode(OutputMode::Machine).run();

// The process entry point takes the mode on the pending run.
fn main() -> Run {
    app.run().with_output_mode(OutputMode::Machine)
}
```

Precedence is a leaf's `machine = false` > per-call mode > the `--json` global
flag (with the `json` feature) > text. Parse failures always stay on the text
path, and help/version are text fast paths even in machine mode. Without the
`json` feature, `OutputMode::Machine` fails before the handler with a text
diagnostic (exit 1), unless the leaf declares `machine = false`.

## Run a daemon loop

```rust
// Requires the `daemon` feature.
use std::ops::ControlFlow;
use std::process::ExitCode;

use coconsole::prelude::*;

let app = Application::new("daemon").commands(commands)?;

// Policy on the builder, one terminal call.
let code = app
    .daemon()
    .args(["daemon", "tick"])
    .max_iterations(10)
    .stop_on_failure(false)
    .run()
    .await;

// Escape hatch: a synchronous per-iteration decision.
let code = app
    .daemon()
    .args(["daemon", "tick"])
    .run_with(|outcome| {
        if outcome.exit_code == ExitCode::SUCCESS {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(outcome.exit_code)
        }
    })
    .await;
```

`App::daemon` starts a control scope: `daemon.shutdown()` is a shared token
(`request`, `requested`, `wait`) and `daemon.reload()` a generation counter.
The consumer still owns the loop, pacing and supervision; process signals keep
reaching the in-flight invocation through `signals()`.

## Capture output in tests

```rust
let outcome = app.capture(["tool", "greet", "world"]).run();
assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
assert_eq!(outcome.stdout, "hello, world\n");

// Async handlers run on your own executor:
let outcome = app.capture(["tool", "greet", "world"]).run_async().await;
```

`capture` borrows the application, so one composed app serves many
invocations, each with a fresh cancellation token and its own hooks and
service resolution. `output_mode(mode)` applies to both the sync and the
async form.
