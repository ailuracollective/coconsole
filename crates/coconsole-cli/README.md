# coconsole-cli

Developer CLI scaffold for Coconsole tooling; no commands are implemented yet,
so the binary reports that tooling is unavailable and exits with failure.
Status: experimental (scaffold)

## Quick start

```sh
cargo build -p coconsole-cli --locked
```

## Where to look

- [Crate design notes](docs/design.md) — status, role and invariants.
- [Stage 10 plan](../../plan/10-coconsole-cli-and-developer-tooling.md) —
  planned tooling scope.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — allowed
  dependency graph.
- [Development](../../docs/development.md) — toolchain setup.

## What this crate does not do

- **No consumer role**: end-user applications are built on the `coconsole`
  facade library, never by shelling out to this binary.
- **No supported command surface**: commands land only with the Stage 10
  tooling design, behind the same declarative model as the library.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
