# Core critique follow-ups — one-shot hardening

Branch: `feat/core-boundary-corrections` (working tree, parent of this work was pushed to `main` as `647f71a`). Delivery strategy: `ask-on-risk`. Test runner: `cargo test --workspace --locked` and `cargo test -p coconsole --locked --features json` (MSVC env via `vcvarsall.bat x64`; Python 3.15.3 at `C:\dev-tools\python\python.exe`).

## Specs

- S1 — "1 recordación": unify collision detection on the runtime hash scan; derive `first_input_collision`/`first_inherited_input_collision`/`validate_command_identities`/`validate_command_spellings` from the collect-all scans; drop `const fn` collision helpers and the generated `const` conflict assertions (composition-time validation reports the first collision; group collisions covered at runtime).
- S2 — "2 A": move the 17-variant primitive `ValueKind` enum and its Clap projection to the facade (`parser/value_kind.rs`); core `PublicInput` carries only an opaque tag string (`Option<&str>`), mapped back via `ValueKind::from_tag`/`as_tag`.
- S3 — "3 A": move exit-code policy out of core into facade `exit_policy` (category codes 2/1/64/130/77, custom-code platform ranges, `InvalidCustomCode`, `custom_error`, `validated_exit_code`, and the `CommandErrorExitCode` trait); core kinds are semantic only.
- S4 — "4 A": `Authorization` becomes a named-field struct with `Default`; remove the four-bool positional `new`.
- S5 — "5 A": shared CLI-token validation (`metadata::is_cli_token`) and `ApplicationIdentity::try_new`; facade application-name validation uses it.
- S6 — "6 Recomendación": `ExecutionContext::new` requires the runtime cancellation source (no silent noop default, no `with_cancellation_source`/`NoopCancellationSource`) and stores `command_path: Arc<[String]>`.
- S7 — "7 A": remove `CommandDeclaration`/`HookDeclaration` pass-through wrappers (`Command::new(meta, invoker)`, `meta()`); remove `execution_mode()` from `Command`/`Hook` (mode truth is the invoker variant; `Invoker::execution_mode` remains a derived helper).
- S8 — "8 Recomendación": `InputKind::Flag(FlagSpec)` named declaration struct (constructor-based, `#[non_exhaustive]`, `Default` field mode) and rename `Validation` to `ValidationRepresentability`.

## Tasks

- T1 — S1 — route: inline (parent) — status: done — verification: workspace tests + new `group_collisions` runtime tests.
- T2 — S2 — route: inline (parent) — status: done.
- T3 — S3 — route: inline (parent) — status: done; `outcome_inflight` trait imports in tests replaced by free fn `exit_code(&error)`.
- T4 — S4 — route: inline (parent) — status: done.
- T5 — S5 — route: inline (parent) — status: done.
- T6 — S6 — route: inline (parent) — status: done.
- T7 — S7 — route: inline (parent) — status: done.
- T8 — S8 — route: inline (parent) — status: done.

## Log

- L1 (2026-12-15, user verbatim): "1 recordación, 2 A, 3A, 4A, 5A, 6 Recomendación, 7A, 8 Recomendación, hazlo todo el One-shot y vuelve a iterar" — all eight solutions from the re-critique accepted in one implementation pass with iterative compile/test fixes.
- L2 (2026-12-15, progress): All eight implemented in one pass; compile/test iterations fixed mechanical fallout (Validation rename, `FlagSpec` constructors/patterns, removed declaration/mode methods, exit_code trait/free fn in tests, macro fixtures, trybuild snapshots for removed const collision compile-fail and rustc type-name output). `cargo check` for core/facade/macros all targets, `cargo test --workspace --locked`, `cargo test -p coconsole --locked --features json`, scoped clippy (`-D warnings`), JSON-feature clippy, `cargo fmt --all -- --check`, `git diff --check`, and `scripts/check_architecture.py` all EXIT 0. Pre-existing untouched failures remain: `coconsole-config/examples/merge_benchmark.rs` unused_mut warning, Python test-organization path-separator cases; no commits made in this pass. Tracking: `odd/tasks/core-critique-follow-ups.md`; mirror in Engram topic `odd/core-critique-followups/tasks`.
