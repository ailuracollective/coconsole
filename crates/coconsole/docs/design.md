# coconsole design notes

Detailed documentation for `coconsole`; the [README](../README.md)
is the entry point.

## What the crate owns

The declarative public surface and the wiring behind it: composition, parsing
through Clap, dispatch, the single output pipeline, console streams, hooks,
interactive prompts (via `coconsole-prompter`) and the optional runtime
integrations.

## Module map

| Module | Responsibility |
| --- | --- |
| `application` | Composition (`Application` draft, unified `App`) and process entry points |
| `capability` | Optional capability classes and availability boundaries, including the derived `Interactive` capability |
| `commands` | Command registration, typed invokers (`Command`, `Invoker`, `ExecutionMode`), the validated `CommandSet` and generated descriptors |
| `compose` | Declarative composition helpers (`Composable`, `compose_registry`) |
| `console` | Injectable streams, styling, terminal capabilities, diagnostics |
| `core_contracts` | Private intermediary for contract imports, re-exported at the crate root |
| `dispatch` | Leaf invocation: phase ordering, hooks, cancellation gates (sync and async) |
| `execution` | Parse-result folding, the invocation context, root/tree execution (sync, caller-polled async, optional Tokio) |
| `exit_policy` | Exit-code mapping and custom-code validation |
| `hooks` | Lifecycle hook registration (`Hooks`, `HookSet`) and hook contracts (`Hook`, `HookInvoker`) |
| `input` | Secret handling, signals bridge, flag rules |
| `machine_error` | The versioned machine error document |
| `middleware` | Typed per-command middleware (`Next`, `Outcome`) behind the `middleware` feature |
| `output` | The single output pipeline: rendering, machine mode ironing, secondary reporting |
| `parser` | Projection of declared inputs onto Clap and invocation normalization |
| `prelude` | The everyday surface re-exported for one-import use |
| `services` | The container's registry, resolution and graph types, grouped away from the root |

## Execution model

- Sync and async paths are separate. Sync execution needs no runtime and
  rejects async handlers or dependencies (including transitive ones) instead
  of inserting a hidden `block_on`.
- `run()` returns a dual pending value: as a `main` return it drives the sync
  path; awaited, it drives the async path on the executor the application
  already declared (`#[tokio::main]` or any other).
- The `tokio` feature provides the dependency and captured-runtime machinery;
  `tokio-multithread` is the declarative opt-in that selects a Tokio runtime
  for `capture`.
- Help and version render display text without initializing services or
  starting a runtime.

## Features

| Feature | Effect |
| --- | --- |
| `prompter` | Interactive prompts (`Console::confirm`/`input`/...) and re-exported `coconsole-prompter` types; default adapter is cliclack (default) |
| `json` | Machine rendering and the reserved `--json` global flag (serde-backed) |
| `tokio` | Enables Tokio dependency and captured-runtime machinery; no flavor change by itself |
| `tokio-multithread` | Opt-in multi-thread flavor for captured execution (implies `tokio`) |
| `signals` | Translates supported process signals into cancellation-token requests |
| `color` | Styled help and parse errors on terminals (clap `color`) |
| `validation` | Re-exports the `coconsole-validation` primitives used by `#[validate(...)]` |
| `middleware` | Typed per-command middleware (`Next`, `Outcome`) |
| `config` | Re-exports `coconsole-config` as `coconsole::config` |
| `schema` | JSON Schema for the metadata document (implies `json`) |
| `daemon` | Daemon control scope (`Daemon`, `Shutdown`, `Reload`) and loop helper |

## Cancellation observation

- `dispatch_leaf_sync`/`dispatch_leaf_async` register the invocation's
  `CancellationToken` on a thread-local stack for the duration of the
  dispatch, mirroring `DiagnosticCapture`. `Console::is_cancelled()` reads
  the top of that stack.
- Sync: the token stays registered for the whole synchronous dispatch.
- Async: the token is entered around every poll of the dispatch future
  (`ActiveCancellationFuture`), so it is observable only during a poll
  segment, exactly like diagnostic capture. Between polls (or on a thread
  that did not run the dispatch, such as a `tokio::spawn`ed task)
  `Console::is_cancelled()` returns `false`.
- Prompt methods check the token first and return
  `CommandError::confirmation_declined()` with message
  `"invocation cancelled"` (exit 130) when it is already cancelled
  before the backend is called.
- `Console::cancelled_error()` returns the same
  `confirmation_declined` + `"invocation cancelled"` error for callers
  that report cancellation directly.

The default feature set enables `prompter` (interactive prompts via
cliclack); Tokio remains opt-in.

## Invariants

- Hooks and services are declared through attributes; registration goes
  through generated companions, with no parallel manual API.
- The `__internal` module is a coordinated generated-code ABI, not a supported
  extension API.
- Output commits only after dispatch completes, finally hooks included.
- A sync-only application resolves no Tokio dependency.

## Verification

```sh
cargo test -p coconsole --locked
cargo check -p coconsole --no-default-features --locked
cargo clippy -p coconsole --all-targets --locked -- -D warnings
cargo clippy -p coconsole --all-targets --features json --locked -- -D warnings
```
