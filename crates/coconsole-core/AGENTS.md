# AGENTS.md

Rules for the `coconsole-core` crate. Read the root [AGENTS.md](../../AGENTS.md)
first; this file wins for paths under `crates/coconsole-core/`.

## Context

- Role: parser- and runtime-neutral contracts shared by the facade, the
  container and the macro generators.
- Internal dependencies: none, normal or dev
  (crate boundaries).
- Module map and rationale: [design notes](docs/design.md).

## Invariants

- No parser, executor, runtime, I/O, registry or persistence contract lives
  here. Execution modes, the invocation context and dispatch are facade-owned;
  resolution is container-owned; configuration loading is config-owned.
- Metadata is declaration only: it is the single shared source for parser,
  help, completion and introspection behavior.
- `HookKind::phase` is the only link between hook kinds and dispatch phases.
- Panics keep natural Rust behavior and are never represented as command
  errors.

## Editing conventions

- Rustdoc beside the code; behavior and rationale in `docs/design.md`.
- Unit tests are colocated `#[cfg(test)]` modules; shared fixtures live in
  `src/test_support.rs`.
- A contract change updates its consumer in the same change (facade,
  container, macros) or is not made.

## Commands

```sh
cargo test -p coconsole-core --locked
cargo clippy -p coconsole-core --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Add Clap, Tokio, the facade or any workspace dependency here.
- Move command parsing, service resolution or configuration loading into this
  crate.
- Duplicate a contract that the container or config crate already owns.
