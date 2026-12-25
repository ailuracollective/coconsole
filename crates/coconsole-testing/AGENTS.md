# AGENTS.md

Rules for the `coconsole-testing` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-testing/`.

## Context

- Role: consumer-facing testing support for Coconsole applications:
  isolated fixtures, in-process invocation, captured-output assertions and
  `#[coconsole::test]`; experimental initial slice plus dev-only benches.
- Normal internal dependency: `coconsole` with default features off (and the
  allowlist also permits `coconsole-core`).
  (crate boundaries).
- Requirements: testing catalog; status and
  planned surface: [design notes](docs/design.md).

## Invariants

- It sits downstream of the facade: framework crates never depend on it.
- In-repo tests use per-crate test support modules and per-crate
  `tests/common` modules, not this crate.
- The supported API targets the facade's public surface, never
  `coconsole::__internal`; dev-only benches may use the hidden seam to drive
  execution for measurement.
- A bench is dev-only: it must not reshape the public API.

## Editing conventions

- Rustdoc beside the code; implemented and pending surface in `docs/design.md`.
- Do not add a public item without a design that specifies it; a scaffold API
  is not a commitment.
- Benches live in `benches/` with shared code in `benches/common/`, and stay
  `cfg(unix)`-gated where the profiler requires it.

## Commands

```sh
cargo test -p coconsole-testing --tests --locked
cargo bench -p coconsole-testing --no-run --locked
cargo clippy -p coconsole-testing --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Make a framework crate dev-depend on this crate.
- Assert on hidden ABI items from the supported API.
- Land new consumer testing surfaces before their design and ADR.
