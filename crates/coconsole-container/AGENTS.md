# AGENTS.md

Rules for the `coconsole-container` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-container/`.

## Context

- Role: the parser-neutral service registry and dependency resolution behind
  the declarative facade.
- Normal internal dependency: `coconsole-runtime`; dev only:
  no workspace test-support crate
  (crate boundaries).
- Module map and rationale: [design notes](docs/design.md).

## Invariants

- Registration accepts generated declarations only; raw descriptors are
  crate-private and cannot reach registration.
- No constructor runs during registration, freeze or declared-graph
  validation.
- Duplicate keys are rejected; replacement is explicit and atomic before
  freeze; a frozen registry is sealed.
- Resolution is lazy and typed or erased: a missing required dependency is an
  error, an absent optional one is `None`, and a failing constructor
  propagates its failure.
- Wait coordination belongs to `coconsole-runtime`; this crate does not
  reimplement graph walking or lease frames.

## Editing conventions

- Rustdoc beside the code; registry semantics in `docs/design.md`.
- Unit tests are colocated `#[cfg(test)]` modules; integration tests live in
  `tests/` with helpers in `tests/common`. Property tests go in
  `tests/graph_properties.rs`.
- Concurrency suites run under real threads; keep them deterministic with the
  shared gates and bounded waits, never sleeps.

## Commands

```sh
cargo test -p coconsole-container --tests --locked
PROPTEST_CASES=4096 cargo test -p coconsole-container --test graph_properties
cargo clippy -p coconsole-container --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Depend on the facade, the macros, or a parser.
- Construct services to validate declarations.
- Accept handwritten descriptors or reopen a frozen registry.
- Copy wait-for-graph logic from `coconsole-runtime`.
