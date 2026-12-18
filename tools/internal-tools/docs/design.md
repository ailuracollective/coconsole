# coconsole-internal-tools design notes

Detailed documentation for the excluded tooling crate; the
[README](../README.md) is the entry point.

## What the crate owns

Developer tooling for this repository, not part of any published crate:

- `commitlint-hook` (`src/main.rs`): lints a commit message file through
  `commitlint-rs`, exiting 1 on violations and 2 on usage or configuration
  errors.
- `staged-rustfmt` (`src/bin/staged-rustfmt.rs`): formats staged Rust files.

The dependencies pin the analysis and mutation-testing tools the repository
uses (`cargo-mutants`, `cargo-strata`, `commitlint-rs`,
`rust-code-analysis-cli`), so their versions are explicit here rather than
resolved ad hoc.

## Invariants

- Excluded from the root workspace and carrying its own lockfile.
- Never published and never a dependency of a published crate.
- No runtime role in applications; it operates on a developer's commit.

## Verification

```sh
cargo test --manifest-path tools/internal-tools/Cargo.toml --locked
```
