# coconsole-container

Parser-neutral dependency-injection registry: generated service descriptors
are recorded without constructing anything, frozen into an immutable registry,
and resolved through typed and erased invokers.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-container --tests --locked
```

## Where to look

- [Crate design notes](docs/design.md) — module map, invariants and
  verification.
- [Crate reference](docs/reference.md) — the public surface by purpose.
- [Crate testing](docs/testing.md) — test layers and concurrency rules.
- Crate boundaries — allowed
  dependency graph.
- Local quality checks — commands CI runs.

## What this crate does not do

- **No manual declarations**: services are declared by the facade macros;
  generated descriptors are the only registration-facing values, and raw
  descriptors are not publicly constructible.
- **No construction during validation**: graph validation and
  `validate_sync_roots` inspect declarations only.
- **No mutation after freeze**: a frozen registry cannot be re-registered
  into; replacement happens atomically before freeze.
- **No parsing, handler dispatch or execution**: command concerns belong to the
  facade; this crate only resolves services.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
