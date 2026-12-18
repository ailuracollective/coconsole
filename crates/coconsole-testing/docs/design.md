# coconsole-testing design notes

Detailed documentation for `coconsole-testing`; the [README](../README.md) is
the entry point.

## Status

Scaffold. The crate currently contains only its crate-level documentation; no
public items are implemented. It stays experimental until its Stage 08 entry
gates pass and at least one external consumer has migrated to it (see the
[Stage 08 plan](../../../plan/08-testing-infrastructure.md)).

## Planned surface

An isolated test application, in-process invocation, container and singleton
isolation, declarative service overrides, input/output simulation and
assertions over results, for application authors testing their own commands
downstream of the public facade.

## Invariants

- Downstream only: it may depend on the facade and `coconsole-core`; framework
  crates never depend on it.
- It asserts on the supported facade API, never on `coconsole::__internal`.
- It is not the internal harness: in-repo tests use
  `coconsole-test-support` and per-crate `tests/common` modules, and the two
  crates share no helpers.

## Verification

```sh
cargo test -p coconsole-testing --tests --locked
cargo clippy -p coconsole-testing --all-targets --locked -- -D warnings
```
