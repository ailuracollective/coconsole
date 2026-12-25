# AGENTS.md

Rules for the `coconsole-runtime` crate. Read the root
[AGENTS.md](../../AGENTS.md) first; this file wins for paths under
`crates/coconsole-runtime/`.

## Context

- Role: runtime coordination for dependency resolution (wait-for graph,
  attempt scopes, active-lease frames, resolution depth).
- Internal dependencies: none, normal or dev
  (crate boundaries).
- Module map and rationale: [design notes](docs/design.md).

## Invariants

- Runtime-neutral: `std` threads, condvars and wakers only; no executor is
  started and no runtime is owned.
- One outbound wait edge per blocked chain, so walking the graph detects
  cross-task cycles before they deadlock.
- Edges retire per lease, not per attempt.
- Every registration and frame is RAII: normal return and unwinding both
  remove the edge, pop the frame and decrement depth.
- No lock is held while polling another future.

## Editing conventions

- Rustdoc beside the code; protocol rationale in `docs/design.md` and the
  module docs in `src/wait_edges/mod.rs`.
- Unit tests are colocated `#[cfg(test)]` modules; concurrency tests use real
  threads with deterministic gates and bounded waits, never sleeps.

## Commands

```sh
cargo test -p coconsole-runtime --locked
cargo clippy -p coconsole-runtime --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

## Do not

- Add a dependency, an executor or a runtime here.
- Hold a coordinator lock across user code or a poll.
- Paper over a would-be deadlock with a timeout instead of a cycle error.
