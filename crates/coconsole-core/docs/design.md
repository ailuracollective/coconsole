# coconsole-core design notes

Detailed documentation for `coconsole-core`; the [README](../README.md) is the
entry point. Requirements are in the
[specification](../../../docs/specifications/README.md).

## What the crate owns

Parser- and runtime-neutral contracts shared by the facade, the container and
the macro generators: application identity, command metadata, lifecycle phase
names, hook declaration metadata, normalized outcomes and classified errors.

## Module map

| Module | Responsibility |
| --- | --- |
| `identity` | Application identity and the root-vs-composed choice |
| `error` | Classified failures and per-platform custom exit codes |
| `lifecycle` | Dispatch phases (`phase`) and hook declaration metadata (`hooks`) |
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
- Panics keep natural Rust behavior and are never represented as command
  errors.

## Verification

```sh
cargo test -p coconsole-core --locked
cargo clippy -p coconsole-core --all-targets --locked -- -D warnings
```
