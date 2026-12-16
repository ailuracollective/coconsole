# Core critique follow-ups (round 2)

Branch: `feat/core-boundary-corrections` (working tree; prior work pushed to main as `647f71a`). Test runner: `cargo test --workspace --locked`.

## Specs (user selections verbatim)

- S1 — "1A": validated `ValueShapeTag` newtype in core; facade `ValueKind::shape_tag()`/`from_shape()`; macros emit `with_value_shape`.
- S2 — "2A": sealed `CommandError` construction (`message: Option<String>`, hidden `from_parts_for_facade`, public `rebuild`/`with_message` removed, non-empty `Display` fallback).
- S3 — "3B": validated `ApplicationIdentity::try_new` (with rejected name in `InvalidApplicationName`), `PathSlug` domain type in `coconsole-config`, facade draft stores raw name and validates at composition.
- S4 — "4A+B": `CommandPath` newtype, `ExecutionContext::is_cancelled`, `CancellationSource::debug_label` in context `Debug`, documented pointer-identity `PartialEq`.
- S5 — "5A+C": `HookInvoker` alias of `Invoker`, invoker `execution_mode()` removed, hook descriptor/entry derive mode from populated adapter slot; generated_hook no longer takes a separate mode argument.
- S6 — "6B": public reusable `InputSpellingsIndex` hash index used by collision scans.
- S7 — "7A": rules/help/value-shape moved into `InputKind`/`FlagSpec` (`Positional { help, value_shape }`, `Group { members, help }`, `FlagSpec { ..., rules, help, value_shape }`); `PublicInput { name, kind, validation }`; builders keep macro compatibility while only applying where the kind carries the field.
- S8 — "8A+B": `Authorization` private fields with `with_*` builders; `Plan::protection_error` returns typed `ProtectionBlocked`; wording centralized in facade presentation seam.
- S9 — "9A": `#[non_exhaustive]` on core public enums (`CommandErrorKind`, `ExecutionMode`, `InputKind`, `ValidationRepresentability`, `HookKind`, `LifecyclePhase`, `InputCollisionKind`); wildcards added at facade boundaries.

## Log

- L1 (2026-12-15, user verbatim): "1A, 2A, 3B, 4A+B, 5A+C, 6B, 7A, 8A+B, 9A, válida que las opciones no habrán nuevos problemas" — implement selections and validate no regressions.
- L2 (2026-12-15, progress + verification): Implemented all selections in one pass. Verification observed: `cargo test --workspace --locked` EXIT 0; `cargo test -p coconsole --locked --features json` EXIT 0; scoped clippy core/facade/macros (`-D warnings`) EXIT 0; clippy `json` EXIT 0; `cargo check -p coconsole --no-default-features` and `--all-features --all-targets` EXIT 0; `cargo fmt --all -- --check` EXIT 0; `git diff --check` EXIT 0; `scripts/check_architecture.py` EXIT 0. Known pre-existing untouched failures remain (`merge_benchmark.rs` unused_mut warning, Python organization script pre-existing violations/path-separator cases). No commits made in this round.
