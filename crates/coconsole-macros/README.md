# coconsole-macros

Procedural macros behind the declarative facade: `#[command]`, `#[service]`,
`#[singleton]`, lifecycle hooks, argument groups, composition and service
registration.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-macros --tests --locked
```

## Where to look

- [Crate design notes](docs/design.md) — area map, invariants and fixture
  harness.
- [Command specification](../../docs/specifications/commands.md) —
  requirements for the declarative surface.
- [ADRs 01, 06 and 07](../../docs/decisions/README.md) — declarative API,
  handler signature boundary and parser conventions.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — allowed
  dependency graph; macros run on the build host only.
- [Local quality checks](../../docs/quality.md) — fixture harness and commands.

## What this crate does not do

- **No runtime code**: expansions reference only the consumer's facade alias
  and `std`/`core`; `syn`, `quote` and `proc-macro2` are build-host only.
- **No manual API**: handwritten descriptors are rejected by the generated
  registration paths; declarations come from attributes.
- **No silent diagnostics changes**: pass/fail fixture expectations pin
  messages and spans; changing either is a reviewed change.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
