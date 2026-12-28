# coconsole-core design notes

Detailed documentation for `coconsole-core`; the [README](../README.md) is the
entry point.

## What the crate owns

Parser- and runtime-neutral contracts shared by the facade, the container and
the macro generators: application identity, command metadata, lifecycle phase
names, hook declaration metadata, normalized outcomes and classified errors.

## Module map

| Module | Responsibility |
| --- | --- |
| `builder` | The `Builder` contract trait every builder in the application implements |
| `identity` | Application identity and its validated invocation name |
| `error` | Classified failures, plus the `CoreError` contract trait every crate error implements |
| `lifecycle` | Dispatch phases and hook declaration metadata, the generic `LifecyclePlan`/`LifecycleBuilder`, and the `lifecycle_phases!` table that generates per-phase toggles/accessors for every specialization |
| `metadata` | Command naming, public inputs, collision detection, the aggregate and its schema version |
| `outcome` | Normalized command outcomes and secondary failures |

`metadata` splits by responsibility: `name` (identity and spelling
validation), `input` (public input declarations), `collision` (input-collision
scans), `command` (the `CommandMetadata` aggregate), `schema` (the independent
machine-schema version) and `validation` (scope-wide spelling checks). Every
type is re-exported at its module root.

## Invariants

- No parser, executor, runtime, I/O, registry or persistence contract lives
  here. Execution modes, the invocation context and dispatch are facade-owned.
- Metadata is declaration only; it is the shared source for parser, help,
  completion and introspection behavior.
- `HookKind::phase` is the only link between hook kinds and dispatch phases;
  dispatch ordering is not implemented here.
- Lifecycle specializations (command dispatch, application) declare only
  their phase table; per-phase toggles and accessors are generated from
  the generic base by `lifecycle_phases!`, so the pattern lives once.
- Panics keep natural Rust behavior and are never represented as command
  errors.

## Verification

```sh
cargo test -p coconsole-core --locked
cargo clippy -p coconsole-core --all-targets --locked -- -D warnings
```
