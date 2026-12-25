# coconsole-internal-tools

Development tooling for the Coconsole repository: commit-message linting and
staged-file Rust formatting, plus the pinned analysis and mutation-testing
tools. Excluded from the workspace; never published.
Status: active

## Quick start

```sh
cargo test --manifest-path tools/Cargo.toml --locked
```

## Where to look

- [Crate design notes](docs/design.md) — tooling binaries and invariants.
- Development — toolchain setup and daily workflow.
- Quality checks and CI — how the
  tools plug into the gate.
- Crate boundaries — the
  workspace exclusion rule.

## What this crate does not do

- **No runtime role**: it is developer tooling, not part of any published
  crate's dependency graph.
- **No product behavior**: the `commitlint-hook` and `staged-rustfmt` binaries
  operate on a developer's commit, never on application code at run time.
- **No workspace membership**: it has its own lockfile and is excluded from the
  root workspace.

## License

MIT OR Apache-2.0, at your option: [MIT](../LICENSE-MIT) or
[Apache-2.0](../LICENSE-APACHE).
