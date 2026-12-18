# coconsole-test-support design notes

Detailed documentation for `coconsole-test-support`; the
[README](../README.md) is the entry point.

## What the crate owns

Shared harness helpers for the workspace's own tests. It is a dev-only leaf:
no internal dependencies, `std` only, never published (ADR-22 amendment, #307).

## Area map

| Area | Contents |
| --- | --- |
| Bounded waits | `complete` (10s poll deadline), `complete_within`, `complete_immediately`, `poll`, `run_bounded` (spawned-thread watchdog) |
| Synchronization | `Gate` (sync rendezvous), `AsyncGate` (waker-based), `CountingWaker`/`counting_waker` |
| Streams | `SharedBuffer` (cloneable in-memory writer), `ScriptedWriter` (the one scripted sink double: per-call accept/partial/error/gated steps, clone-shared observations), `BlockingReader` |
| Records & errors | `record_call`/`take_calls`, `MessageError`, `OuterError`/`RootError` source-chain fixtures |

## Invariants

- Consumed only as a dev-dependency by in-repo tests; never linked into a
  shipped binary.
- Helpers land here only when at least two in-repo test sites need them.
- The zero-internal-dependency constraint is permanent and enforced by the
  architecture checker.
- Application authors use the planned `coconsole-testing` crate instead.

## Verification

```sh
cargo test -p coconsole-test-support --tests --locked
cargo clippy -p coconsole-test-support --all-targets --locked -- -D warnings
```
