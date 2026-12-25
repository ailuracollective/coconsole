# coconsole-testing testing

How this crate's tests are organized and how to extend them.
Workspace-wide rules: Test organization
and the testing catalog.

## Layout

| Layer | Location | Covers |
| --- | --- | --- |
| Fixture primitives | `tests/fixtures.rs` | `TestFixture`, `TestConsole`, `TestDir`, `Recorder`, reusable app fixture and negative assertion controls |
| Tutorial examples | `tests/tutorial.rs` | Executable examples from the facade tutorial: commands, args, middleware, JSON output, errors, groups and `app!` |
| How-to examples | `tests/how_to.rs` | Executable recipes from the facade how-to: options, validation, globals, services, singletons, hooks, middleware, planned execution, secrets, async, signals, console and daemon |
| Macro diagnostics | `coconsole-macros/tests/fixtures/{testing,invalid-testing}.rs` | Accepted and rejected `#[coconsole::test]` forms through trybuild |
| Benches | `benches/*.rs` | Dev-only parser, machine-render, clap-parity and profiler measurements |

Shared helpers live in `tests/common/mod.rs`: a runtime-free `block_on`
used by caller-polled async example tests and the crate's own conventions.
The supported library tests use only the facade's public surface; no test
imports `coconsole::__internal`.

## Rules

- Example tests mirror the documentation recipe they cover and are updated
  with the docs when a recipe changes.
- Fixtures own their state: no process-global streams, environment mutation,
  recorders or temporary paths.
- Assertions must be shown able to fail; `fixtures.rs` keeps negative controls
  for assertion and recorder failures.
- Async examples drive the future explicitly; tests do not start a hidden
  runtime.
- Macro diagnostics stay pinned by trybuild snapshots in the macro crate.

## Commands

```sh
cargo test -p coconsole-testing --tests --locked
cargo test -p coconsole-macros --test ui --locked
cargo clippy -p coconsole-testing --all-targets --locked -- -D warnings
cargo bench -p coconsole-testing --no-run --locked
```
