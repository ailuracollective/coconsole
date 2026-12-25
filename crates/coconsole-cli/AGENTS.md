# AGENTS.md

Rules for the `coconsole-cli` crate. Read the root [AGENTS.md](../../AGENTS.md)
first; this file wins for paths under `crates/coconsole-cli/`.

## Context

- Role: developer CLI for project scaffolding and item generation (`new`,
  `generate`, `doctor`), itself a declarative Coconsole application with the
  layered layout it generates.
- Internal dependencies: `coconsole` normally (with the `validation`
  feature). The architecture allowlist permits `coconsole` normally and
  `coconsole`, `coconsole-testing` as dev-dependencies
  (crate boundaries); current
  tests need no dev-dependency.
- Scope and invariants: [design notes](docs/design.md).

## Invariants

- No consumer role: end-user applications use the `coconsole` facade library,
  never this binary.
- The command surface stays declarative, behind the same model as the
  library, and grows only with its documented design.
- The binary never pretends to succeed: failures exit nonzero with a message,
  and usage errors exit with the framework's usage status.

## Editing conventions

- Rustdoc beside the code; status and verification in `docs/design.md`.
- Do not add a command without its design; keep `README.md` and
  `docs/design.md` aligned in the same change.

## Commands

```sh
cargo test -p coconsole-cli --tests --locked
cargo build -p coconsole-cli --locked
cargo clippy -p coconsole-cli --all-targets --locked -- -D warnings
cargo fmt --all -- --check
python3 crates/coconsole-cli/tests/run-templates.py
```

## Do not

- Implement developer commands ahead of their design.
- Make the binary a runtime dependency of an application.
- Turn this scaffold into a second public API beside the facade.
