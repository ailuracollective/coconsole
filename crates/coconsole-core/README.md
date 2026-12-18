# coconsole-core

> [!NOTE]
> Coconsole is under active development; APIs, configuration, and
> documentation are subject to change without notice.

Parser- and runtime-neutral contracts for composing a console
application: typed metadata, lifecycle phases and hook declaration
metadata, application identity, and the outcomes commands produce.
This crate decides no parsing, scheduling, rendering,
execution-mode or dependency-resolution behaviour — those live in
the facade (`coconsole`), the DI container
(`coconsole-container`), and the macro generators
(`coconsole-macros`), which build on the types defined here.

## What's inside

| Module | Responsibility |
| --- | --- |
| `identity` | Application identity and the root-vs-composed choice |
| `error` | Classified failures and per-platform custom exit codes |
| `lifecycle` | Dispatch phases and hook declaration metadata |
| `metadata` | Command naming, public inputs, and input-collision rules |
| `outcome` | Normalized command outcomes and secondary failures |

The `lifecycle` module is split by responsibility: `phase`
(dispatch phase boundaries) and `hooks` (hook kind and declaration
metadata). The `metadata` module splits into `name` (identity and
spelling validation), `input` (public input declarations),
`collision` (collision detection), `command` (the aggregate),
`schema` (the independent schema version) and `validation`
(scope-wide checks). Every type is also re-exported at its module
root.

## Example

Composing an application is a pure value transformation — nothing
runs until a host (the facade) executes it:

```rust
use coconsole_core::Application;

let application = Application::new("greet")
    .expect("valid application name")
    .root("greet-command");

assert_eq!(application.identity().name(), "greet");
assert_eq!(*application.command(), "greet-command");
```

## Boundaries

- **No parsing**: metadata here is declaration only; the facade
  projects it onto its parser.
- **No runtime**: no executors, runtimes, I/O, or invocation
  state. Execution modes, the invocation context and dispatch
  belong to the facade.
- **No resolution**: injected services are named by parameter, not
  resolved here; `coconsole-container` owns the registry.
- **No persistence**: configuration loading and storage belong to
  `coconsole-config`, not to these composition contracts.

## Verification

From the repository root, with the pinned toolchain:

```sh
cargo test -p coconsole-core --locked
cargo clippy -p coconsole-core --all-targets --locked -- -D warnings
```

See the [crate boundaries](../../docs/architecture/crate-boundaries.md)
for the allowed dependency graph and the
[normative specifications](../../docs/specifications/README.md) for
the requirements these contracts implement.
