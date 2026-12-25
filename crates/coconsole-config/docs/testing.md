# coconsole-config testing

How this crate's tests are organized and how to extend them.
Workspace-wide rules: Test organization
and the testing catalog.

## Layout

| Layer | Location | Covers |
| --- | --- | --- |
| Unit | `#[cfg(test)]` modules in `src/**` | Neutral values, merge engine, origins, paths, typed extraction, redaction |
| Integration | `tests/*.rs` | Public contracts: TOML adapter conformance, environment source, loader, merge, paths, typed extraction, redaction |
| Conformance kit | `tests/common/helpers.rs` | Reusable checks for any external `ConfigSource`: origin reporting, extension gate, secret redaction |

Integration files: `conformance`, `environment`, `loader`, `merge`,
`paths`, `paths_probes`, `redaction`, `typed`, `verification_100`.
`environment` runs with the `environment` feature; validation cases need
`validation`.

The kit is written against the public contract only (`ConfigSource`,
`SourceDocument`, `ConfigError`). A downstream crate can copy
`tests/common/helpers.rs` and run the same `assert_*` helpers against its own
adapter.

## Rules

- Never write fixture files into the worktree: `TestDir` creates a unique
  scratch directory under the system temp directory and removes it on drop.
- Tests never mutate the process environment; the environment suite injects a
  fake `Environment` implementation.
- A redaction test asserts on `Display` and `Debug` of the error, never on the
  secret value.
- Prefer a case in an existing file for the same capability over a new
  integration file.

## Commands

```sh
cargo test -p coconsole-config --locked
cargo test -p coconsole-config --features environment --locked
cargo test -p coconsole-config --features validation --locked
cargo clippy -p coconsole-config --all-targets --locked -- -D warnings
```
