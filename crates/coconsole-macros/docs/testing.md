# coconsole-macros testing

How this crate's tests are organized and how to extend them.
Workspace-wide rules: Test organization
and the testing catalog.

## Layers

| Layer | Location | Covers |
| --- | --- | --- |
| Unit | `#[cfg(test)]` modules in `src/**` | Grammar parsing, signature analysis, dependency classification, generated fragments |
| UI pass/fail | `tests/ui.rs` + `tests/fixtures/` | Accepted forms and pinned diagnostics through `trybuild` |
| Feature/alias specials | `tests/run-fixtures.py` + `tests/fixtures/` | Cases needing per-case Cargo features or dependency spellings |
| Probe crate | `tests/support/probe/` | Re-includes the real `kernel/`, `domain/`, `error` and `validate` module trees via `#[path]`, at the same crate-root paths `lib.rs` declares, to unit-test helpers in a proc-macro context |

`trybuild` is pinned exactly (`=1.0.128`): the MSRV-aware resolver would
otherwise pick a version that does not compile against the locked serde split.

## UI fixtures

- Passing cases prove an accepted form expands and compiles.
- Failing cases pair `case.rs` with a blessed `case.stderr`; the message and
  span are part of the expectation.
- Current fail set: `cli-migration`, `invalid-hooks`, `invalid-singleton`,
  `invalid-service`, `gates`, `invalid-activation`, `positional-conflicts`,
  `invalid-help`, `flag-conflicts`, `group-conflicts`, `handwritten-group`,
  `invalid-returns`, `invalid-machine-mode`, `invalid-config-derive`,
  `invalid-command-validate`, `invalid-secret`, `invalid-planned`,
  `invalid-middleware`, `invalid-command-hooks`, `duplicate-preservation`,
  `invalid-testing`, `invalid-command-parameters`, `invalid-grammar`,
  `invalid-derive-command`.

## Alias and feature specials

`run-fixtures.py` builds isolated downstream Cargo projects in a temporary
directory (copying the workspace `Cargo.lock`, running offline) and matches
compiler JSON diagnostics by message, line and source byte range. It covers:

- `consumer.rs` under the real and a renamed facade alias.
- `signature.rs` with a renamed facade and the probe dependency.
- `output-derive-json.rs` with and without the facade `json` feature.
- `invalid-output-derive.rs` (seven pinned diagnostics).
- `config-derive-renamed.rs` and `command-validation.rs` with renamed config
  and validation crates.
- `app.rs` with the facade `tokio-multithread` feature.
- `container.rs` for nested `#[commands]` modules registered as groups.

## Rules

- Every new diagnostic needs a failing fixture; every new accepted form needs
  a passing one.
- Never weaken or delete an expectation to make a test pass; update the
  fixture and explain the change in the commit.
- The probe fixture crate is excluded from the workspace on purpose; do not
  add it as a member.
- Fixture projects are downstream consumers: they must not depend on
  `crate::` paths that a real consumer could not name.

## Commands

```sh
cargo test -p coconsole-macros --tests --locked     # unit + UI cases
python3 crates/coconsole-macros/tests/run-fixtures.py
cargo clippy -p coconsole-macros --all-targets --locked -- -D warnings
```
