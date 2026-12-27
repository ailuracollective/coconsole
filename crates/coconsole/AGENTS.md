# AGENTS.md

Rules for the `coconsole` facade crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole/`.

## Context

- Role: the public declarative surface and the wiring behind it (composition,
  Clap projection, dispatch, one output pipeline, hooks, optional runtimes).
- Normal internal dependencies: `coconsole-core`, `coconsole-container`,
  `coconsole-macros`; `coconsole-config` is an optional normal dependency
  behind the `config` feature (re-export only; the facade loads no
  configuration); `coconsole-prompter` is an optional normal dependency
  behind the `prompter` feature (enabled by default).
  The allowlist is
  crate boundaries.
- Module map and rationale: [design notes](docs/design.md).
- Adoption path: [tutorial](docs/tutorial.md),
  [how-to guides](docs/how-to.md) and the
  [reference](docs/reference.md).

## Invariants

- Declarative only: handlers, services and hooks are annotated functions, and
  registration goes through generated companions. No parallel manual API,
  factories or hand-written component adapters.
- `__internal` is a coordinated generated-code ABI, not a supported extension
  API. Changing it always updates the macros, the facade and the fixtures in
  one change.
- Sync and async paths stay separate: sync execution never inserts a hidden
  `block_on`, and async execution is caller-polled unless the `tokio` feature
  is enabled.
- Optional capabilities stay optional. The `prompter` feature (enabled by
  default) wires the independent `coconsole-prompter` crate (default adapter:
  cliclack). Builds with `--no-default-features` compile without interactive
  prompt support/dependencies. A build without `tokio` resolves no Tokio
  dependency.
- Output commits only after dispatch completes, finally hooks included; exit
  status and output precedence follow [exit_policy](src/exit_policy.rs).

## Editing conventions

- Rustdoc beside the code; behavior in `docs/`. Keep them aligned in the same
  change.
- Unit tests are colocated `#[cfg(test)]` modules; integration tests live in
  `tests/` with shared helpers in `tests/common`. Fixtures that need their own
  Cargo project live under `tests/fixtures/` and are excluded from the
  workspace.
- A public-contract change starts with a documented decision, not with code.

## Commands

```sh
cargo test -p coconsole --locked
cargo test -p coconsole --all-features --locked
cargo check -p coconsole --no-default-features --locked
cargo clippy -p coconsole --all-targets --features json --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Add a manual invocation API or a second registration path beside the
  declarative one.
- Make Tokio, a serializer or any optional dependency mandatory.
- Expose parser, container or macro-internal types in the public API.
- Edit generated-code ABI names without updating every generator and fixture.
- Add `coconsole-config` to the normal dependency graph without a documented
  decision.
