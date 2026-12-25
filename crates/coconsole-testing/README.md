# coconsole-testing

Consumer-facing testing support for Coconsole applications: isolated
in-process invocation, reusable fixtures, captured output assertions and a
declarative `#[coconsole::test]` attribute.
Status: experimental (first consumer slice; `publish = false`)
Freeze criteria: ADR-70.

## Quick start

```rust
use coconsole::prelude::*;
use coconsole_testing::prelude::*;

#[command]
fn greet() -> String {
    "hello".to_string()
}

fn app() -> TestApp {
    TestApp::new(Application::new("tool").root(greet::COMMAND).unwrap())
}

#[coconsole::test(app = app)]
fn greets(app: TestApp) {
    app.invoke(["tool"])
        .run()
        .assert_success()
        .assert_stdout("hello\n");
}
```

## Commands

```sh
cargo test -p coconsole-testing --tests --locked
cargo clippy -p coconsole-testing --all-targets --locked -- -D warnings
```

## Where to look

- [Crate design notes](docs/design.md) — current slice, module map and pending
  surface.
- [Crate reference](docs/reference.md) — every exported item and the
  `#[coconsole::test]` contract.
- [Crate testing](docs/testing.md) — test layout, doc-example suites and
  commands.
- Testing catalog — harness layers and support
  homes.
- Crate boundaries — allowed
  dependency graph.

## What this crate does not do

- **Not for framework crates**: it is downstream of the facade; framework
  crates never depend on it.
- **Not the internal harness**: in-repo tests use per-crate test support
  modules (`src/test_support.rs` and `tests/common/`).
- **No hidden-ABI assertions**: the supported testing API targets the
  facade's public API, never `coconsole::__internal` (dev-only benches may
  use that seam to drive execution for measurement).
- **No hidden runtime**: `run_async` is caller-polled and the `test` macro is
  synchronous; it does not insert Tokio or a hidden `block_on`.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
