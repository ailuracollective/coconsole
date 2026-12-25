# coconsole-testing design notes

Detailed documentation for `coconsole-testing`; the [README](../README.md) is
the entry point.

## What the crate owns

The first consumer-facing testing slice: isolated in-process invocation of a
composed `App`, reusable fresh-value fixtures, captured console fixtures,
assertions over `ProcessOutcome`, a self-cleaning temporary directory and a
per-instance recorder. It sits downstream of the facade and uses only its
supported public surface.

The crate stays experimental and unpublished until the
freeze checklist passes: an external
consumer migration, an API review, full documentation and test coverage, the
feature matrix, negative controls, no hidden-ABI references, compiled guides
and a 0.1 release.

## Module map

| Path | Responsibility |
| --- | --- |
| `src/app.rs` | `TestApp` wrapper and `TestInvocation` (`output_mode`, `run`, `run_async`) |
| `src/assertions.rs` | `OutcomeAssertions` chained assertions over `ProcessOutcome` |
| `src/console.rs` | `TestConsole`, `TestConsoleBuilder`, `TestBuffer` |
| `src/config.rs` | `TestConfig` temporary configuration document |
| `src/dir.rs` | RAII `TestDir` temporary directory |
| `src/fixture.rs` | `TestFixture<T>` global fresh-value factory |
| `src/recorder.rs` | Instance-local `Recorder` |
| `src/prelude.rs` | Everyday test imports |
| `tests/` | Fixture tests and executable tutorial/how-to examples |

## Implemented surface

- `TestFixture<T>`: `const fn new(fn() -> T)` and `get() -> T`; usable from a
  `static` without sharing mutable state.
- `TestApp::new(app)` and `builder(name)` with `services`, `service`,
  `console`, `commands`, `hooks` and a fallible `build`; `invoke(args)` and
  `TestInvocation` delegate to the facade's public `capture` path. A builder
  installs a `TestConsole` as the `console` service and lets a test override
  any declared service or trait view with a shared instance.
- `OutcomeAssertions` for success, exit code, exact/contains/empty stdout and
  stderr; failures include exit status and both streams.
- `TestConsole` for scripted stdin, interactive flag, terminal snapshot,
  color choice, capability boundaries and captured in-memory streams;
  `TestConsole::console()` returns an `Arc<Console>`.
- `TestDir` created under the system temp directory and removed on drop.
- `Recorder` clone-shared event log with `assert_events`.
- `TestConfig` writes a TOML document into a self-cleaning `TestDir`.
- `#[test_service]`/`#[test_singleton]` (re-exported from the facade) declare a
  double and a checked `register(&mut Services)` replacement.
- `#[coconsole::test]` re-exported by the facade: expands to an ordinary
  synchronous Rust test, optionally with `app = path::to::factory` injecting
  one fresh `TestApp`.

## Pending surface

Typed service/command/hook keys, declaration-level replacements
(`#[test_service]`, `#[test_command]`, test hooks), instance mocks and
`mockall` integration, `TestEnvironment`/`TestConfig`, and async test
annotations are designed in ADR-69 and
remain staged. `TestApp::new(app)` still wraps an already composed `App`; a
handler resolving `Arc<Console>` receives the facade default console there.
`TestApp::builder` provides the isolated console and service overrides.
Environment and cwd are not mutated by the harness; environment fixtures
remain staged.

## Invariants

- Downstream only: it may depend on the facade and `coconsole-core`; framework
  crates never depend on it.
- Its supported testing API asserts on the facade's public API, never on
  `coconsole::__internal`; dev-only benches may reach that generated-code seam
  to drive execution for measurement.
- It is not the internal harness: in-repo tests use per-crate test support
  modules and per-crate `tests/common` modules, and the two crates share no
  helpers.
- Tests never mutate process-global state through the harness; fixtures own
  their streams, directories, recorders and clocks.

## Verification

```sh
cargo test -p coconsole-testing --tests --locked
cargo clippy -p coconsole-testing --all-targets --locked -- -D warnings
cargo bench -p coconsole-testing --no-run --locked
cargo fmt --all -- --check
```
