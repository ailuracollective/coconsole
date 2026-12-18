# coconsole

The public declarative facade for console applications: commands, services and
hooks are declared with attributes, then composed, parsed and executed.
Status: experimental (0.0.0, not published)

## Quick start

```sh
cargo run -p coconsole --features json --example getting_started -- greet world
```

The example is a complete application built only on the public API. In your
own crate (not published yet), depend from git:

```toml
coconsole = { git = "https://github.com/ailuracollective/coconsole", rev = "<full-commit-sha>" }
```

## Where to look

- [Crate design notes](docs/design.md) — module map, execution model, features
  and invariants.
- [Normative specification](../../docs/specifications/README.md) —
  requirements; open before changing behavior.
- [ADRs](../../docs/decisions/README.md) — accepted decisions and history.
- [Architecture and crate boundaries](../../docs/architecture/README.md) —
  workspace split and dependency rules.
- [Development](../../docs/development.md) and
  [quality checks](../../docs/quality.md) — toolchain and commands.

## What this crate does not do

- **No parallel manual API**: handlers and services are annotated functions;
  registration goes through generated companions.
- **No hidden runtime**: sync execution never requires a runtime and rejects
  async handlers/dependencies; async execution is caller-polled unless the
  `tokio` feature is enabled.
- **No mandatory Tokio**: builds without the `tokio` feature resolve no Tokio
  dependency.
- **No nested `Args` groups**: `#[derive(Args)]` fields are leaf
  `#[arg]`/`#[flag]` fields; shared flags use a flag-only globals group.
- **No configuration loading yet**: `coconsole-config` is not wired into the
  facade; applications load their own configuration for now.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
