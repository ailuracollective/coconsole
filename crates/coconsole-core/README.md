# coconsole-core

Parser- and runtime-neutral contracts for composing a console application:
metadata, lifecycle phases, hook declaration metadata, application identity and
outcomes.
Status: experimental

## Quick start

```rust
use coconsole_core::Application;

let application = Application::new("greet")
    .expect("valid application name")
    .root("greet-command");

assert_eq!(application.identity().name(), "greet");
assert_eq!(*application.command(), "greet-command");
```

```sh
cargo test -p coconsole-core --locked
```

## Where to look

- [Crate design notes](docs/design.md) — module map, invariants and
  verification.
- [Normative specification](../../docs/specifications/README.md) —
  requirements these contracts implement; open before changing a contract.
- [ADRs](../../docs/decisions/README.md) — decisions behind the contracts.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — allowed
  dependency graph.
- [Local quality checks](../../docs/quality.md) — commands CI runs.

## What this crate does not do

- **No parsing**: metadata is declaration only; the facade projects it onto
  its parser.
- **No runtime**: no executors, runtimes, I/O or invocation state; execution
  modes, the invocation context and dispatch belong to the facade.
- **No resolution**: injected services are named by parameter;
  `coconsole-container` owns the registry.
- **No persistence**: configuration loading and storage belong to
  `coconsole-config`.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
