# coconsole-container testing

How this crate's tests are organized and how to extend them.
Workspace-wide rules: Test organization
and the testing catalog.

## Layout

| Layer | Location | Covers |
| --- | --- | --- |
| Unit | `#[cfg(test)]` modules in `src/**` | Descriptor metadata, identity, index policy, error display, waiter/lease state machines, graph path algorithms |
| Integration | `tests/*.rs` | Public registry contracts: registration, replacement, freeze, resolution, concurrency, cycles, diagnostics |
| Property | `tests/graph_properties.rs` | Generated dependency graphs checked with `proptest` |
| Concurrency | `tests/concurrent_initialization.rs`, `tests/singleton_failure_retry.rs` | Real threads racing singleton publication, waiting and failure retry; `tests/async_singleton_wakeup.rs` drives async waiters on one thread, and cancellation is covered in `tests/async_resolution.rs` |

Shared helpers live in `tests/common/mod.rs` and `tests/common/helpers.rs`:
registration and resolution shorthands, per-binary lock/counter/gate statics,
cycle barriers, and re-exports from `common::support` (`Gate`,
`AsyncGate`, `run_bounded`, error fixtures).

## Rules

- Prefer adding a case to the existing file for a capability over creating a
  new integration file.
- Never sleep or poll to synchronize: use the shared gates, condvars and
  `run_bounded`/`complete_within` bounds so a stuck case fails instead of
  hanging the suite.
- A concurrency test asserts an outcome (published once, cycle error, retry
  after failure), not timing.
- Unit helpers that several test binaries need go in `tests/common`; helpers
  used only inline go in a colocated module.
- A regression test names the defect it pins in its function name.

## Commands

```sh
cargo test -p coconsole-container --tests --locked
cargo test -p coconsole-container --locked          # includes unit tests
PROPTEST_CASES=4096 cargo test -p coconsole-container --test graph_properties
cargo clippy -p coconsole-container --all-targets --locked -- -D warnings
```
