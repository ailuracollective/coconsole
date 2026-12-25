# AGENTS.md

Rules for the `coconsole-config` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-config/`.

## Context

- Role: typed configuration declarations, the format-neutral source adapter
  contract and TOML adapter, injectable environment snapshot, path
  resolution, merging and typed extraction.
- Normal internal dependencies: `coconsole-core`, `coconsole-validation`; no
  parser or facade edge
  (crate boundaries).
- Module map and rationale: [design notes](docs/design.md); implemented
  surfaces and merge semantics:
  [implementation notes](docs/implementation-notes.md).

## Invariants

- No file-format type crosses the neutral contract: `toml` types stay inside
  the TOML adapter; merge, validation and provenance consume the neutral tree.
- Errors are redacted by construction: they may name the source, file,
  extension or line/column, never a configuration value.
- Optional capabilities stay optional: `validation` and `environment` are
  off by default, and `dirs` is confined to `src/paths.rs`.
- Each dependency lands with the work that needs it; no eager adoption.
- The crate never depends on Clap or the parser adapter.

## Editing conventions

- Rustdoc beside the code; implemented surface and semantics in
  `docs/implementation-notes.md`.
- Unit tests are colocated `#[cfg(test)]` modules; integration tests live in
  `tests/` with helpers in `tests/common`. Feature-gated suites stay behind
  their feature.
- A new dependency or public surface needs recorded evidence first; record
  dependency reasons in `Cargo.toml` comments.

## Commands

```sh
cargo test -p coconsole-config --locked
cargo test -p coconsole-config --all-features --locked
cargo clippy -p coconsole-config --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Put a value into an error message, a `Debug` output or a log line.
- Make `validation` or `environment` mandatory.
- Expose `toml`, `dirs` or engine types outside their owning module.
- Add a dependency before the work that needs it.
