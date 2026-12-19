# coconsole-container design notes

Detailed documentation for `coconsole-container`; the [README](../README.md) is
the entry point. Requirements are in the
[dependency-injection specification](../../../docs/specifications/dependency-injection.md).

## What the crate owns

The service registry behind the declarative facade: generated descriptors are
recorded without construction, frozen into an immutable registry, validated as
a declared graph, and resolved through typed or erased invokers. Wait-for graph
coordination, attempt and poll scopes, active-lease frames, cross-task cycle
detection and resolution-depth guards live in `coconsole-runtime`.

## Module map

| Module | Responsibility |
| --- | --- |
| `registry` | Composition (`Services`), frozen `Registry`, borrowed `Resolver`, explicit replacement, graph validation entry points |
| `registry::storage` | Metadata-only frozen storage: entries, first-wins name index, projected graph |
| `registry::registration` | Generated descriptors and erased invokers accepted by registration |
| `registry::graph` | Declared-graph projection, cycle and sync/async root validation with deterministic paths |
| `descriptor` | Constructor modes, lifetimes and service descriptors |
| `identity` | Typed service identities |
| `request` | Dependency requests and ownership |
| `invocation` | Opaque typed invocation value and erased invocation error/future boundary |
| `binding` | Generated trait bindings and constructor-failure capture |
| `erased_error` | Erased error payloads preserving sources where supported |
| `registry::singleton_slot` | Lazy singleton slots: lease, handoff, waiter wakeup |
| `registry::frozen` | Frozen registry state and erased invoker contracts |

## Invariants

- Registration accepts generated declarations only; raw descriptors are
  crate-private and cannot reach registration.
- No constructor runs during registration, freeze or declared-graph
  validation.
- Duplicate keys are rejected; replacement is explicit and atomic before
  freeze; a frozen registry is sealed.
- Resolution is lazy and typed or erased; a missing required dependency is an
  error, an absent optional one is `None`, and a present-but-failing
  constructor propagates its failure.
- No parsing or command execution lives here.

## Verification

```sh
cargo test -p coconsole-container --tests --locked
cargo clippy -p coconsole-container --all-targets --locked -- -D warnings
```
