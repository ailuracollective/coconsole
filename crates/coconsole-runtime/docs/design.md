# coconsole-runtime design notes

Detailed documentation for `coconsole-runtime`; the [README](../README.md) is
the entry point.

## What the crate owns

Runtime coordination for dependency resolution: the wait-for graph between
blocked resolution chains, the per-thread attempt ancestry, active-lease
frames and the nested-resolution depth bound. It is runtime-neutral: `std`
threads, condvars and wakers only, no executor.

## Module map

`wait_edges` is the whole surface:

| Module | Responsibility |
| --- | --- |
| `shared` | Leaf state: wait-for graph storage and `LeaseKey` |
| `attempt` | One resolution chain, sharing a node identity with its leases |
| `edge` | One registered wait edge; dropping it retires the edge |
| `coordinator` | Owns the graph and reports cycles as `WaitError` |
| `scope` | Installs the per-thread attempt ancestry |
| `lease_frame` | Tracks leases actively executing on this thread |
| `depth_guard` | RAII bound on nested resolution depth |

Module direction is leaf-first: `shared` is the bottom; `attempt` and `edge`
build on it; `coordinator` owns the graph; `scope`, `lease_frame` and
`depth_guard` sit on top.

## Invariants

- One outbound wait edge per blocked chain, so walking the wait-for graph
  detects cross-task cycles before they can deadlock.
- Edges are retired per lease, not per attempt: publishing one lease cannot
  deactivate a live wait on another lease owned by the same attempt.
- Every registration and frame is RAII: dropping on the normal path or during
  unwinding removes the edge, pops the frame and decrements depth.
- Coordinator state is mutex-guarded; no lock is held across a poll of
  another future.
- Depth beyond `MAX_RESOLUTION_DEPTH` is reported as reentrancy
  (`Reentrant`), never as unbounded recursion.

## Verification

```sh
cargo test -p coconsole-runtime --locked
cargo clippy -p coconsole-runtime --all-targets --locked -- -D warnings
```
