# coconsole

A declarative Rust framework for console applications: attribute-declared
commands, generated descriptors, dependency injection and optional async.
Status: experimental (0.0.0, not published).

## Quick start

Consumers need stable Rust 1.91 or newer; install the pinned development
toolchain first (see [AGENTS.md](AGENTS.md)).

```sh
cargo check --workspace --locked
cargo test --workspace --locked
```

## Where to look

Start with the need, not the file:

| Need | Read |
| --- | --- |
| Understand the architecture and crate boundaries | [AGENTS.md](AGENTS.md) and the per-crate `README.md` / `AGENTS.md` files under `crates/` |
| Contribute or review a change | [AGENTS.md](AGENTS.md) and [.github/PULL_REQUEST_TEMPLATE/](.github/PULL_REQUEST_TEMPLATE/) |
| Run or extend tests | Per-crate `tests/` and [scripts/](scripts/) |
| Run the checks | [AGENTS.md](AGENTS.md#commands) and [.github/workflows/ci.yml](.github/workflows/ci.yml) |

## Crates

Each workspace crate's README is its entry point:

- [coconsole](crates/coconsole/README.md) — the public facade; start here.
- [coconsole-core](crates/coconsole-core/README.md) — parser- and
  runtime-neutral contracts.
- [coconsole-container](crates/coconsole-container/README.md) — service
  registry and dependency resolution.
- [coconsole-runtime](crates/coconsole-runtime/README.md) — wait-for graph and
  resolution scopes.
- [coconsole-macros](crates/coconsole-macros/README.md) — the procedural
  macros behind the facade.
- [coconsole-config](crates/coconsole-config/README.md) — typed configuration
  and source adapters.
- [coconsole-validation](crates/coconsole-validation/README.md) — shared
  primitive validation rules.
- [coconsole-testing](crates/coconsole-testing/README.md) — consumer testing
  support.
- [coconsole-prompter](crates/coconsole-prompter/README.md) — backend-agnostic
  interactive prompt abstraction and adapters.
- [coconsole-cli](crates/coconsole-cli/README.md) — developer CLI.

## What this repository does not do

- It is not a released API: version 0.0.0, no crates.io publication yet.
- No TUI and no mandatory Tokio or prompt backend.

## License

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT) or
[LICENSE-APACHE](LICENSE-APACHE). Contributions are offered under both.
