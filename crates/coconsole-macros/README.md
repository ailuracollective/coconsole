# coconsole-macros

Procedural macros behind the declarative facade: `#[command]`, `#[service]`,
`#[singleton]`, the `Command` derive, lifecycle hooks, argument groups,
composition and service registration.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-macros --tests --locked
```

## Where to look

- [Crate design notes](docs/design.md) — area map, invariants and fixture
  harness.
- [Crate reference](docs/reference.md) — exported macros, expansions and the
  validation grammar.
- [Crate testing](docs/testing.md) — UI fixtures, specials and commands.
- Crate boundaries — allowed
  dependency graph; macros run on the build host only.
- Local quality checks — fixture harness and commands.

## What this crate does not do

- **No runtime code**: expansions reference only the consumer's facade alias
  (and, for `Config`, the config alias) plus `std`/`core`; `syn`, `quote` and
  `proc-macro2` are build-host only.
- **No manual API**: handwritten descriptors are rejected by the generated
  registration paths; declarations come from attributes.
- **No silent diagnostics changes**: pass/fail fixture expectations pin
  messages and spans; changing either is a reviewed change.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
