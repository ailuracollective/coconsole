# coconsole-validation

Reusable primitive validation rules shared by configuration and command input:
garde-backed per-type entry points, `ValidationError` and the `Validator`
contract.
Status: experimental

## Quick start

```rust
use coconsole_validation::types;

types::int::check_min(&8080_u16, &1, "server.port")?;
```

## Where to look

- [How-to guides](docs/how-to.md) — the complete validation guide (built-in
  rules, custom validators, configuration and command input).
- [Crate design notes](docs/design.md) — surface, feature matrix and
  invariants.
- [Crate reference](docs/reference.md) — error, validator contract and every
  rule entry point.
- Crate boundaries — allowed
  dependency graph; this crate has no internal dependencies.
- Local quality checks — commands CI runs.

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
