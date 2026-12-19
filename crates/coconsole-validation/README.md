# coconsole-validation

Reusable primitive validation rules shared by configuration and command input:
garde-backed per-type entry points, `ValidationError` and the `Validator`
contract.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-validation --locked
```

## Where to look

- [Crate design notes](docs/design.md) — surface, feature matrix and
  invariants.
- [Configuration specification](../../docs/specifications/configuration.md) —
  how config fields consume these rules.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — allowed
  dependency graph; this crate has no internal dependencies.
- [Local quality checks](../../docs/quality.md) — commands CI runs.

## What this crate does not do

- **No configuration loading**: it validates values; `coconsole-config` loads
  and merges them.
- **No command parsing**: `#[validate(...)]` grammar parsing lives in
  `coconsole-macros`; this crate only exposes the runtime entry points.
- **No extra garde surface**: features mirror garde's own names; default builds
  stay on garde's minimal tree.
- **No value leakage**: built-in rules never include the offending value, and
  custom validators must uphold the same rule.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
