# coconsole-testing

The planned consumer-facing testing API for Coconsole applications: an
isolated test application, in-process invocation, container and singleton
isolation, declarative service overrides, input/output simulation and
assertions over results.
Status: experimental (scaffold, Stage 08)

## Quick start

```sh
cargo test -p coconsole-testing --tests --locked
```

## Where to look

- [Crate design notes](docs/design.md) — status, planned surface and
  invariants.
- [Testing catalog](../../docs/testing/README.md) — harness layers and support
  homes.
- [Stage 08 plan](../../plan/08-testing-infrastructure.md) — entry gates and
  scope.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — allowed
  dependency graph.
- [References: QA toolchain](../../references/qa-toolchain.md) — framework QA
  tiers.

## What this crate does not do

- **Not for framework crates**: it is downstream of the facade; framework
  crates never depend on it.
- **Not the internal harness**: in-repo tests use the dev-only
  `coconsole-test-support` leaf and per-crate `tests/common` modules.
- **No hidden-ABI assertions**: it tests the supported facade API, never
  `coconsole::__internal`.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
