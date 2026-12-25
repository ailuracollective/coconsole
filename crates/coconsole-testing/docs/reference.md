# coconsole-testing reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole-testing --open` renders item-level Rustdoc.

## Prelude

```rust
use coconsole_testing::prelude::*;
```

Re-exports `TestApp`, `TestInvocation`, `TestFixture`, `TestConsole`,
`TestConsoleBuilder`, `TestBuffer`, `TestDir`, `Recorder` and
`OutcomeAssertions`.

## Fixtures and invocation

| Item | Contract |
| --- | --- |
| `TestFixture<T>` | `const fn new(fn() -> T)` creates a globally nameable factory; `get()` returns a fresh `T` per call. |
| `TestApp` | `new(App)` wraps a composed application; `builder(name)` composes an isolated one; `app()` borrows it; `invoke(args)` returns a `TestInvocation`. Also implements `From<App>`. |
| `TestAppBuilder` | `services(register)`, `service(key, Arc<T>)`, `console(TestConsole)`, `commands(register)`, `hooks(HookSet)` and `build() -> Result<TestApp, TestAppError>`. Each build owns a fresh registry, so singletons never leak between tests. |
| `TestAppError` | `MissingCommands`, `Service`, `Composition`, `Registration`; non-exhaustive, with `Display`, `Error` and `From` conversions. |
| `TestInvocation` | `output_mode(OutputMode)`, `run() -> ProcessOutcome`, `run_async() -> ProcessOutcome` on the caller's executor. `#[must_use]`. |
| `TestConsole` | `builder() -> TestConsoleBuilder`, `console() -> Arc<Console>`, `stdout()`/`stderr() -> TestBuffer`. |
| `TestConsoleBuilder` | `stdin(bytes)`, `interactive(bool)` (false by default), `terminal(TerminalCapabilities)`, `color_choice(ColorChoice)`, `capabilities(Vec<CapabilityBoundary>)` and `build() -> TestConsole`. |
| `TestBuffer` | Clone-shared output buffer; `bytes()` and `text()`. |
| `TestConfig` | `from_toml(contents)` writes `config.toml` in a fresh `TestDir`; `path()`, `directory()` and `write(name, bytes)`. |
| `TestDir` | `new()` / `with_label(label)` creates a unique directory; `path()`, `write(name, bytes) -> PathBuf`; removes itself on drop. |
| `Recorder` | Clone-shared event log: `record`, `events`, `clear`, `assert_events`. |

## Assertions

`OutcomeAssertions` is a sealed trait implemented for
`coconsole::ProcessOutcome`. Every
method borrows and returns `&Self`, is `#[track_caller]`, and includes exit
status, stdout and stderr in its failure message.

| Method | Asserts |
| --- | --- |
| `assert_success()` | Exit status is success |
| `assert_exit(code)` | Exit status equals `code` |
| `assert_stdout(text)`, `assert_stderr(text)` | Exact captured stream |
| `assert_stdout_contains(text)`, `assert_stderr_contains(text)` | Substring in captured stream |
| `assert_stdout_empty()`, `assert_stderr_empty()` | Empty captured stream |

## `#[coconsole::test]`

Re-exported by the facade. It expands to an ordinary synchronous Rust
`#[test]` and preserves attributes such as `#[ignore]`, `#[should_panic]` and
`#[cfg]`.

- Without arguments the function runs as usual.
- `app = path::to::factory` builds a fresh `TestApp` (or any value) by calling
  the zero-argument factory. The body may take one parameter for it, optionally
  marked `#[app]`, or no parameter at all.
- Async functions, generics, `unsafe`, `const`, explicit ABIs, variadics,
  multiple parameters, unknown options and duplicate `app` options are compile
  errors.

```rust
use coconsole::prelude::*;
use coconsole_testing::prelude::*;

#[command]
fn hi() -> String {
    "hi".to_string()
}

fn app() -> TestApp {
    TestApp::new(Application::new("tool").root(hi::COMMAND).unwrap())
}

#[coconsole::test(app = app)]
fn hi_works(app: TestApp) {
    app.invoke(["tool"]).run().assert_success().assert_stdout("hi\n");
}
```

## Benches (dev-only, custom harness)

Benches set `harness = false`; `parser_cost`, `machine_render` and
`parity_clap` print mean nanoseconds per operation through `benches/common`'s
`measure`. `profiled` and `profile_build` print their own frame/path and
ns/op figures. They are local regression signals, not cross-machine claims.

| Bench | Measures |
| --- | --- |
| `parser_cost` | Parser build vs parse vs end-to-end invocation cost. |
| `machine_render` | Machine-output rendering through the facade's `json` feature. |
| `parity_clap` | The same argv surface through coconsole and clap. |
| `profiled` | Sampling-profiler runs (`pprof`, Unix only). |
| `profile_build` | Build-time profile of the same surface (`pprof`, Unix only). |

```sh
cargo bench -p coconsole-testing --bench parser_cost --locked
```

The `pprof` benches are `cfg(unix)`-gated through target-specific
dev-dependencies.

## Dependencies

- Normal: `coconsole` with default features off.
- Dev only: `coconsole` with the features exercised by the tutorial/how-to
  tests (`daemon`, `json`, `middleware`, `signals`, `validation`), `serde` for
  the custom-output example, `clap` pinned to the facade's exact version, and
  `pprof` on Unix.
