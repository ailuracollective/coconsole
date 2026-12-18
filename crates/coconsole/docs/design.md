# coconsole design notes

Detailed documentation for the `coconsole` facade; the [README](../README.md)
is the entry point. Requirements are in the
[normative specification](../../../docs/specifications/README.md).

## What the crate owns

The declarative public surface and the wiring behind it: composition, parsing
through Clap, dispatch, the single output pipeline, console streams, hooks and
the optional runtime integrations.

## Module map

| Module | Responsibility |
| --- | --- |
| `application` | Composition (`Application`, `RootApplication`, `CommandApplication`) and process entry points |
| `capability` | Optional capability classes and availability boundaries |
| `commands` | Command registration, typed invokers (`Command`, `Invoker`, `ExecutionMode`), the validated `CommandSet` and generated descriptors |
| `compose` | Declarative composition helpers (`Composable`, `compose_registry`) |
| `console` | Injectable streams, styling, terminal capabilities, diagnostics |
| `core_contracts` | Private intermediary for contract imports; the only facade file naming `coconsole_core::` |
| `dispatch` | Leaf invocation: phase ordering, hooks, cancellation gates (sync and async) |
| `execution` | Parse-result folding, the invocation context, root/tree execution (sync, caller-polled async, optional Tokio) |
| `exit_policy` | Exit-code mapping and custom-code validation |
| `hooks` | Lifecycle hook registration (`Hooks`, `HookSet`) and hook contracts (`Hook`, `HookInvoker`) |
| `input` | Secret handling, signals bridge, flag rules |
| `machine_error` | The versioned machine error document |
| `output` | The single output pipeline: rendering, machine mode ironing, secondary reporting |
| `parser` | Projection of declared inputs onto Clap and invocation normalization |

## Execution model

- Sync and async paths are separate. Sync execution needs no runtime and
  rejects async handlers or dependencies (including transitive ones) instead
  of inserting a hidden `block_on`.
- Async execution is caller-polled: `run_async` returns an unpolled future.
- The `tokio` feature adds `run_tokio`, which owns a `current_thread` runtime
  for the call; `tokio-multithread` adds the declarative multi-thread opt-in.
- Help and version render display text without initializing services or
  starting a runtime.

## Features

| Feature | Effect |
| --- | --- |
| `json` | Machine rendering and the reserved `--json` global flag (serde-backed) |
| `tokio` | `run_tokio` current-thread runtime entry points |
| `tokio-multithread` | Opt-in multi-thread Tokio flavor (implies `tokio`) |
| `signals` | Translates supported process signals into cancellation-token requests |
| `color` | Styled help and parse errors on terminals (clap `color`) |

The default feature set is empty: text-only, no Tokio.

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
```
