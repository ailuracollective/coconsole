# AGENTS.md

Rules for the `coconsole-validation` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-validation/`.

## Context

- Role: reusable primitive validation rules shared by configuration and
  command input, with one error type and the `Validator` contract.
- Internal dependencies: none, normal or dev
  (crate boundaries).
- Surface and feature matrix: [design notes](docs/design.md).

## Invariants

- Features mirror garde's own names 1:1; default builds stay on garde's
  minimal tree and `full` opts into every rule.
- One error type serves every consumer; errors carry the field and a rule
  message, never the offending value.
- Custom validators uphold the same no-value rule for their messages.
- The `#[validate(...)]` grammar and code generation live in
  `coconsole-macros`; this crate exposes runtime entry points only.
- No configuration loading, command parsing or workspace dependency.

## Editing conventions

- Rustdoc beside the code; rule/feature matrix in `docs/design.md`.
- Unit tests are colocated `#[cfg(test)]` modules; feature-gated rules are
  tested behind the same feature that exposes them.
- A new rule follows garde's name and semantics; a departure is documented in
  `docs/design.md` with a reason.

## Commands

```sh
cargo test -p coconsole-validation --locked
cargo test -p coconsole-validation --all-features --locked
cargo clippy -p coconsole-validation --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Add a workspace dependency.
- Include a validated value in an error or panic message.
- Invent a rule garde does not provide under the same name.
- Pull `syn`, `quote` or parser code into this crate.
