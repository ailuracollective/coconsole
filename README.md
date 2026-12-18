# coconsole

A declarative Rust framework for console applications: attribute-declared
commands, generated descriptors, dependency injection and optional async.
Status: experimental (0.0.0, not published)

## Quick start

Consumers need stable Rust 1.91 or newer; install the pinned development
toolchain first ([Development](docs/development.md)).

```sh
cargo check --workspace --locked
cargo run -p coconsole --features json --example getting_started -- greet world
```

## Where to look

- [Normative specification](docs/specifications/README.md) — approved
  requirements; read before changing behavior.
- [Architecture decision records](docs/decisions/README.md) — accepted decisions
  and their history.
- [Architecture and workspace boundaries](docs/architecture/README.md) — crate
  graph and dependency rules.
- [Implementation plan](plan/README.md) — stage and substage breakdown.
- [Open evidence register](docs/specifications/open-evidence.md) — unresolved
  decisions and required proof-of-concept evidence.
- [Design references](references/README.md) — design input, subordinate to
  specifications and ADRs.
- [Local quality checks](docs/quality.md) — the full verification gate.

## What this repository does not do

- It is not a released API: version 0.0.0, no crates.io publication yet.
- `coconsole-cli` ships no developer commands; it reports that tooling is
  unavailable and exits with failure.
- No TUI, no mandatory Tokio, and no configuration loading in the facade yet.

## License

MIT OR Apache-2.0, at your option: [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE). Contributions are offered under both.
