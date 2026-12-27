# coconsole reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole --open` renders item-level Rustdoc.

## Declarative macros

Re-exported from `coconsole-macros`: `app!`, `#[cli]`, `#[command]`,
`#[commands]`, `#[service]`, `#[singleton]`, `#[middleware]`,
`#[coconsole::test]`, `#[test_service]`, `#[test_singleton]`, `#[services]`,
`#[before]`, `#[after]`, `#[finally]`, `#[hooks]`, `compose_hooks!`,
`compose_services!`, `#[derive(Args)]`, `#[derive(Config)]`,
`#[derive(CommandOutput)]`.

## Application and composition

| Item | Contract |
| --- | --- |
| `Application` | Composition draft: root declaration, command tree, services and hooks; `root`/`commands` select the terminal shape. |
| `run` | Composes a command tree from one registration closure, validates the application and returns the pending `Run`. |
| `App` | The one composed application (standalone root or command tree) with `run`, `capture(args).run()` and `metadata_json()` (the `json` feature). |
| `Run`, `Captured` | Pending process result (`Termination` or `IntoFuture`) and pending captured invocation (`output_mode` then `run` or `run_async`). |
| `Daemon`, `Shutdown`, `Reload` | Daemon scope from `App::daemon` (feature `daemon`): shared shutdown/reload handles, one captured invocation (`invoke`/`invoke_async`), and the policy-driven loop. |
| `Next`, `Outcome` | Middleware continuation and result (feature `middleware`): `Next::path`/`Next::positionals` read the normalized invocation, `Next::run` continues, `Outcome<T> = Result<T, CommandError>`. |
| `ProcessOutcome` | Captured in-process result: exit code, stdout, stderr; `new(exit_code, stdout, stderr)` constructs one, and the struct is `#[non_exhaustive]`. |
| `CompositionError` | Unifies registration, hook and service composition failures; renders to stderr and exits 1. |
| `CommandDescriptor<D>` | Opaque companion emitted by `#[command]`; its fields and constructors stay in the generated ABI. `Application::root` and `Commands::register` accept it. |

Composition validates before publishing: the application name must be one
non-option token, and the declaration and tree share one spelling/collision
rule set. Composition runs no handler and constructs no service.

Setter names follow the
API convention:
builders and drafts use bare setters (`Application::services`,
`Captured::output_mode`, `ConsoleBuilder::interactive`), already
constructed values use `with_*` (`Console::with_interactive`,
`Run::with_output_mode`, `Authorization::with_force`), and `_with_`
names add a second axis (`group_with_aliases`).

## Commands, globals and hooks

| Item | Contract |
| --- | --- |
| `Commands`, `CommandSet` | Public assembly layer for dynamic command trees: `new`, `register`, `group`/`group_with_aliases` and `compose` publish a validated `CommandSet`. `#[commands]`/`app!` remain canonical. |
| `Services` (`coconsole::services`) | Mutable service composition: `new`, `register`, `replace`, instance overrides with `instance(ServiceKey<T>, Arc<T>)`, and `freeze`. An instance override must name a registered service or trait view of exactly `T`. |
| `ExecutionMode` | Typed sync/async boundary of a declaration; `ExecutionContext::mode()` reports it. |
| `RegistrationError` | Rejected declarations: duplicate or invalid spellings, misplaced globals, inherited collisions, and invalid command-scoped hooks (`InvalidHooks`). |
| `Hooks`, `HookSet`, `HookEntry`, `HookRegistrationError` | Public assembly layer for hooks: `Hooks::default()`, `register` and `compose` publish a validated `HookSet`; `#[hooks]`/`app!` remain canonical. |
| `HookKind`, `LifecyclePhase` | Phase names from `coconsole-core`. Hooks are application-wide through `Application::hooks(HookSet)` (`#[hooks]`/`app!`) and command-scoped through `#[command(hooks = [...])]`; a command's hooks run only for that leaf and compose after the application-wide set (before order; reverse for after/finally). |

## Console

| Item | Contract |
| --- | --- |
| `Console` | Terminal facade over injected streams: `new()` for process streams, `builder()` for injected ones; `Arc<Console>` resolves by default in handlers and hooks, and `confirmer(prompt)` builds a planned-execution confirmation callback. |
| `ConsoleInput`, `Streams` | Input and per-role locked streams. |
| `MessageLevel`, `ColorChoice` | Message severity and styling choice. |
| `TerminalCapabilities`, `TerminalEnvironment` | Snapshot of terminal capability and the `NO_COLOR`, `TERM`, `CLICOLOR*`, `FORCE_COLOR` variables. |

Reads in noninteractive mode fail closed with `io::ErrorKind::Unsupported`
and the fixed message `input unavailable: noninteractive mode`; reads during
an active machine-mode invocation are refused the same way. Per-role locks
are held only synchronously, never across awaits.

With the `prompter` feature (enabled by default), `Console` also exposes
`confirm`, `input`, `password`, `select`, `multiselect`, `autocomplete`,
`spinner` and `progress_bar`, and `ConsoleBuilder::prompter` injects a custom
`Prompter`. Prompt methods check the invocation's cancellation token first and
return `confirmation_declined` (exit 130) with message `"invocation cancelled"`
when it is already cancelled; `Console::is_cancelled()` exposes the check and
`Console::cancelled_error()` returns the same error for callers reporting
cancellation directly. A cancellation reported by a backend as
`PromptError::Cancelled` maps to `confirmation_declined` (exit 130).

Cancellation is observed by `LinePrompter` before writing, after writing,
and during a blocking read: `Console::read_line` (which backs
`LinePrompter` when it runs on a `Console`) polls the invocation's
cancellation token while the read is in flight and returns `Interrupted`
(mapped to `Cancelled`) instead of waiting for EOF/input. Other
`PromptTerminal` implementations may still block until EOF/input.
`CliclackPrompter` cannot observe cancellation itself, so callers must
check `Console::is_cancelled()` before invoking it. Progress and spinner
handles are not cancelled automatically; callers stop them explicitly.

See the
[prompt how-to](how-to.md) and the
[`coconsole-prompter` reference](../../coconsole-prompter/docs/reference.md).

## Execution, cancellation and planning

| Item | Contract |
| --- | --- |
| `ExecutionContext`, `CommandPath` | Per-invocation, owned context (identity, canonical command path, execution mode); hooks may receive it with `#[context]`. It is not a service locator and has no global state. |
| `CancellationToken`, `CancellationObserver`, `CancellationSource` | Cooperative cancellation. Handlers receive `CancellationToken` via `#[cancellation]` and may call `cancel()`; hooks receive read-only `CancellationObserver` (observe only, never cancel). Hooks also receive no command inputs and cannot mutate them. Dispatch checks at entry and before the handler; an already-cancelled invocation runs no before hook or handler but still finalizes, failing with `invocation cancelled`. Nothing is forcibly interrupted. |
| `Authorization`, `Confirmer`, `Plan`, `ExecutablePlan`, `PlannedDecision`, `PlannedOutcome`, `ProtectionBlocked`, `run_plan` | Planned execution: dry-run simulates first, protection blocks next (force never bypasses it), then confirmation, then apply. |

## Capabilities

`Capability`, `Availability`, `CapabilityBoundary`: optional capability
contracts. A reserved capability is not proof of availability.
`Capability::Interactive` reports prompt availability (feature `prompter`
plus an interactive, non-machine invocation).

## Exit policy

`exit_code`, `custom_error`, `InvalidCustomCode`.

| Failure | Status |
| --- | --- |
| Invalid usage | 2 |
| General failure | 1 |
| Confirmation required | 64 |
| Confirmation declined | 130 |
| Protection blocked | 77 |
| Custom (Unix) | 3–127, excluding 64 and 77 |
| Custom (Windows) | 3–255, excluding 64, 77, 130 and 141 |

An invalid custom code is rejected by `custom_error` and normalizes to 1 on
the process path. An immediate stdout broken pipe yields 141; other stdout
failures yield 1; a stderr failure keeps the already-decided status and is
never retried. A primary failure keeps its code; otherwise the first
secondary failure fixes the status.

## Output, machine mode and secrets

| Item | Contract |
| --- | --- |
| `CommandOutput` | Output trait implemented by the derive or by hand: text rendering, optional JSON rendering and a typed-secret marker. The facade preserves any implementation for handler returns; no internal preservation trait is needed. |
| `OutputMode` | Text or machine selection. Precedence: a leaf's `machine = false` > per-call mode > `--json` > text. |
| `MachineError`, `MachineErrorDocument`, `MachineErrorKind`, `MachineDiagnostic`, `MachineSecondaryFailure` | The versioned (`1.0.0`) machine error document emitted as the whole stderr payload on failure. |
| `ValueKind`, `ValueShapeTag` | Neutral value kind and its validated core tag as used by input metadata. |
| `Secret` | Typed secret wrapper: reaching output fails with `typed secret reached command output` (exit 1) without emitting the value. Raw strings and `expose()`d values bypass it by design. |

Help and version are display fast paths: parsed first, then returned as text
on stdout with no handler, service construction or runtime start, even in
machine mode. With the `json` feature, `--json` is projected on every scope
but never bindable to a handler; parse failures always stay on the text path.

## Re-exports

- From `coconsole-core`: `CommandError`, `CommandErrorKind`,
  `ApplicationIdentity`, `InvalidApplicationName`, `HookKind`, `LifecyclePhase`,
  `SecondaryFailure`, `ValueShapeTag`.
- From `coconsole-container`, under `coconsole::services`:
  `ConstructorFailure`, `ConstructorMode`, `DependencyGraph`,
  `DependencyGraphError`, `DependencyKind`, `DependencyOwnership`,
  `DependencyRequest`, `DescriptorView`, `Registry`, `RegistryError`,
  `ResolveError`, `Resolver`, `ServiceCompositionError`, `ServiceIdentityRef`,
  `ServiceKey`, `ServiceLifetime`,
  `RegistrationFailure`, `Services`, `SyncTransientConstructor`,
  `TraitResolveError`, `TypedInvokeError`.
- From `coconsole-prompter` (feature `prompter`): `Prompter`,
  `PromptTerminal`, `PromptError`, `LinePrompter`, `CliclackPrompter`,
  `InputOptions`, `PasswordOptions`, `AutocompleteOptions`,
  `SelectOption`, `SpinnerHandle`, `ProgressHandle`.
- `coconsole::prelude` re-exports the everyday surface; it is a convenience,
  not a closed list.

## Features

| Feature | Effect |
| --- | --- |
| `prompter` | Interactive prompts (`Console::confirm`/`input`/...) and re-exported `coconsole-prompter` types; default adapter is cliclack (default) |
| `json` | Reserved `--json` global flag and machine rendering (serde-backed) |
| `tokio` | Enables the Tokio dependency and captured-runtime machinery; no flavor change by itself |
| `tokio-multithread` | Declarative multi-thread opt-in for captured execution (implies `tokio`) |
| `signals` | `Application::signals()` bridging process signals to cancellation |
| `color` | Styled help and parse errors on terminals |
| `validation` | Re-exports `ValidationError`, `Validator` and `types` from `coconsole-validation` for `#[validate(...)]` |
| `config` | Re-exports `coconsole-config` as `coconsole::config` for `#[derive(Config)]` and typed configuration |
| `schema` | JSON Schema for the metadata document (implies `json`) |
| `daemon` | Daemon control scope: shared shutdown/reload tokens and one loop helper |
| `middleware` | Typed per-command middleware (`Next`, `Outcome`) |

The default set enables `prompter` (interactive prompts via cliclack); Tokio
remains opt-in.

## Limits

- No parallel manual API: registration goes through generated companions.
  Promoted public types are opaque; generated constructors and hook adapter
  callbacks remain in `coconsole::__internal` and are not extension points.
- No hidden runtime: sync execution never inserts a `block_on`, and async
  execution is caller-polled through `run().await`; `tokio` only enables the
  dependency and runtime machinery, and `tokio-multithread` is the only opt-in
  that changes `capture` to a Tokio runtime. Captured Tokio execution refuses
  a nested runtime, never creates one.
- No `#[globals]` or `#[cancellation]` inside `Args` fields: they are command
  parameters; shared flags use a flag-only globals group.
- No framework-owned configuration loading: the `config` feature re-exports
  `coconsole-config` as `coconsole::config`, but the facade loads no
  configuration; consumers assemble their own layers.
- No framework-owned loop, scheduler or supervisor for persistent applications;
  the consumer owns them.
- `__internal` is a coordinated generated-code ABI, not a supported extension
  API.
