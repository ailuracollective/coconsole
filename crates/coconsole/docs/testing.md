# coconsole testing

How this crate's tests are organized and how to extend them.
Workspace-wide rules: Test organization
and the testing catalog.

## Layers

| Layer | Location | Covers |
| --- | --- | --- |
| Unit | `#[cfg(test)]` modules in `src/**` | Parser projection, dispatch phases, output pipeline, console, commands, application internals |
| Integration | `tests/*.rs` (57 files) | Public behavior per capability: parsing, command output, hooks, lifecycle, cancellation, machine output, console streams, Tokio entries |
| Fixtures | `tests/fixtures/`: Cargo-project fixtures (`ordering-probe`, `signal-probe`) and `#[path]` modules (`hierarchy`, `registration`) | Downstream-shaped applications: commit order, live signals, command hierarchy and explicit registration |
| ABI pinning | `tests/internal_contract.rs` | Names `__internal` symbols directly so renames or signature changes fail focused tests |

Shared helpers live in `tests/common/mod.rs` and `tests/common/helpers.rs`:
the confined `__internal` surface, registry builders, sample commands,
`returned`, buffers and the serial lock.

## Concurrency and cancellation suites

`cooperative_cancellation`, `graceful_shutdown`, `signal_cancellation`,
`persistent_application`, `async_execution`, `async_execution_regressions`,
`tokio_runtime`, `tokio_runtime_ownership`, `tokio_multithread`,
`hook_dispatch_tokio`, `lifecycle_integration`, `commit_ordering`,
`machine_output`, `noninteractive`, `console_streams`.

These use injected streams, real threads and bounded waits. Never sleep to
synchronize; a stuck case must fail, not hang.

## Rules

- A new behavior goes into the existing file for its capability; create a
  new integration file only for a new capability area.
- Name `__internal` items only through `tests/common`; `internal_contract.rs`
  is the one seeded exception.
- A regression test names the defect it pins.
- Fixture applications are real consumers: they may use only what a
  downstream crate could name.
- Process-global state (env, cwd, streams, signals) is serialized or injected;
  no test mutates env or cwd.

## Commands

```sh
cargo test -p coconsole --locked
cargo test -p coconsole --all-features --locked
cargo test -p coconsole --features signals,tokio --locked
cargo clippy -p coconsole --all-targets --features json --locked -- -D warnings
cargo check -p coconsole --no-default-features --locked
```
