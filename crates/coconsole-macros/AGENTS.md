# AGENTS.md

Rules for the `coconsole-macros` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-macros/`.

## Context

- Role: the procedural macros behind the declarative facade (`#[command]`,
  `#[service]`, `#[singleton]`, hooks, `Args`, `Config`, `CommandOutput`,
  composition and registration).
- Internal dependencies: a normal dependency on `coconsole-core` limited
  to the shared contracts (`Builder`, `CoreError`, lifecycle and metadata
  types used at expansion time), so macro builders implement core's
  builder protocol without depending on the facade; dev-only fixture
  edges to `coconsole`, `coconsole-config` and `coconsole-validation`
  (crate boundaries). This departure from the no-workspace-edge default
  is recorded here per the root AGENTS.md: the contracts are
  parser/runtime-neutral, and generated code still names only the
  facade (plus the core alias for `#[derive(Command)]` constants).
- Area map and rationale: [design notes](docs/design.md).

## Invariants

- Expansions reference only the consumer's facade alias (plus the config
  alias for `Config`, and the core alias for `#[derive(Command)]`
  generated constants) and `std`/`core`;
  `syn`, `quote` and `proc-macro2` are build-host only and never appear in
  generated code.
- Workspace crates are dev-dependencies for fixture availability only; the
  macro crate's normal dependency graph stays free of them.
- Pass/fail fixture expectations pin diagnostics and spans: changing either
  is a reviewed change that updates the fixtures in the same commit.
- Generated code uses the coordinated hidden ABI through the facade; the
  macro crate never depends back on the facade.
- Declarations come from attributes; handwritten descriptors are rejected by
  the generated registration paths.

## Editing conventions

- Rustdoc beside the code; expansion design in `docs/design.md`.
- Unit tests are colocated `#[cfg(test)]` modules. UI cases live in
  `tests/fixtures/` with expectations in `tests/ui.rs`; feature-specific
  fixtures run through `tests/run-fixtures.py`.
- Every new diagnostic needs a failing fixture, and every new accepted form a
  passing one.

## Commands

```sh
cargo test -p coconsole-macros --tests --locked
python3 crates/coconsole-macros/tests/run-fixtures.py
cargo clippy -p coconsole-macros --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Add a normal dependency on a workspace crate other than
  `coconsole-core` (contracts only, see Context).
- Emit paths into the facade's hidden module that the facade does not
  guarantee.
- Weaken or delete a fixture expectation instead of explaining the change.
- Put runtime logic in an expansion: generated code calls the consumer's
  crates.
