# coconsole

The public declarative facade for console applications: commands, services and
hooks are declared with attributes, then composed, parsed and executed.
Status: experimental (0.0.0)

## Quick start

```sh
cargo test -p coconsole --locked
```

The [tutorial](docs/tutorial.md) is a complete application built only on
the public API. In your own crate, declare the published dependency:

```toml
coconsole = "0.0.0"
```

Cancellation observation is thread-local and per-poll: `Console::is_cancelled()`
reads the token registered for the current dispatch thread (or poll
segment); spawned tasks observe `false` unless given a facade carrying
the token via `Console::builder().cancellation_token(...)`.

## Where to look

- [Crate design notes](docs/design.md) — module map, execution model, features
  and invariants.
- [Crate reference](docs/reference.md) — the public surface by purpose.
- [Tutorial](docs/tutorial.md) — build one application step by step.
- [How-to guides](docs/how-to.md) — one task per recipe.
- [Crate testing](docs/testing.md) — test layers, fixtures and commands.
- [Architecture and crate boundaries](../../AGENTS.md) —
  workspace split and dependency rules.
- [Development and quality checks](../../AGENTS.md#commands) —
  toolchain and commands.

## What this crate does not do

- **No parallel manual API**: handlers and services are annotated functions;
  registration goes through generated companions.
- **No hidden runtime**: sync execution never requires a runtime and rejects
  async handlers/dependencies; async execution is caller-polled unless the
  `tokio` feature is enabled.
- **No mandatory Tokio**: builds without the `tokio` feature resolve no Tokio
  dependency.
- **No mandatory prompt backend**: the `prompter` feature is enabled by
  default but can be disabled with `--no-default-features`.
- **No manual argument groups**: `#[args]` is supported only on
  `#[derive(Args)]` types; a handwritten binder or metadata provider is not a
  supported declaration path.
- **No configuration loading**: the `config` feature re-exports
  `coconsole-config` as `coconsole::config`, but the application does not load
  configuration; consumers assemble their own layers.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
