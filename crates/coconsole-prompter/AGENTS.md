# AGENTS.md

Rules for the `coconsole-prompter` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-prompter/`.

## Context

- Role: backend-agnostic interactive prompt contract (`Prompter`,
  `PromptTerminal`, option and handle types, `PromptError`) plus the
  `LinePrompter` and optional `CliclackPrompter` adapters.
- Internal dependencies: none, normal or dev; the only dependency is
  optional `cliclack` behind the `cliclack` feature.
- Intent, boundaries and adapter behavior: [design notes](docs/design.md);
  public surface: [reference](docs/reference.md).

## Invariants

- `Prompter` is backend-agnostic: no `cliclack` type appears outside the
  `cliclack`-gated adapter.
- Optional capabilities stay optional: `default = []`, `cliclack` is off
  by default, and `LinePrompter` uses only `std`.
- Backends report unavailable interaction as `PromptError::Unavailable`,
  cancellation as `PromptError::Cancelled` and other failures as
  `PromptError::Other`; the facade maps these to command errors.
- The crate performs no interactivity check and owns no terminal streams;
  `CliclackPrompter` uses `cliclack`'s own process terminal I/O.
- No internal workspace dependency: the facade depends on this crate,
  never the reverse.

## Editing conventions

- Rustdoc beside the code; adapter behavior and boundaries in
  `docs/design.md`, public surface by purpose in `docs/reference.md`.
- Keep the `cliclack` adapter and its helpers behind
  `#[cfg(feature = "cliclack")]`, and test feature-gated behavior behind
  the same feature.
- Unit tests are colocated `#[cfg(test)]` modules; integration tests live
  in `tests/`.
- A new public surface or dependency needs recorded evidence first; record
  dependency reasons in `Cargo.toml` comments.

## Commands

```sh
cargo test -p coconsole-prompter --locked
cargo test -p coconsole-prompter --all-features --locked
cargo clippy -p coconsole-prompter --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Make `cliclack` mandatory or add an unfeatured prompt dependency.
- Depend on any workspace crate or on the facade.
- Add interactivity detection, machine-output gating or command-error
  mapping here.
- Expose `cliclack` types in the public API.
