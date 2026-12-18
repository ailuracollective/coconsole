# coconsole-test-support

Shared harness helpers for the workspace's own tests: bounded waits for
futures and blocking work, deterministic synchronization gates, stream fixtures
and a call recorder.
Status: experimental (dev-only leaf, never published)

## Quick start

```sh
cargo test -p coconsole-test-support --tests --locked
```

## Where to look

- [Crate design notes](docs/design.md) — area map and invariants.
- [Testing catalog](../../docs/testing/README.md) — where each support home
  lives.
- [ADR-22](../../docs/decisions/ADR-22.md) and its amendment (#307) — the
  dev-only leaf decision.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — the
  zero-internal-dependency rule.

## What this crate does not do

- **Not a normal dependency**: consumed only as a dev-dependency by in-repo
  tests; never linked into shipped binaries.
- **Not the consumer API**: application authors use the planned
  `coconsole-testing` crate (Stage 08), not this leaf.
- **No shared failure domain beyond tests**: one bounded-wait implementation
  serves the workspace test builds only.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
