# coconsole-core

Parser- and runtime-neutral contracts for composing a console application:
metadata, lifecycle phases and plans, hook declaration metadata, application
identity, generic builder/error contracts and outcomes.
Status: experimental

## Quick start

```rust
use coconsole_core::ApplicationIdentity;

let identity = ApplicationIdentity::try_new("greet")
    .expect("valid application name");

assert_eq!(identity.name(), "greet");
```

```sh
cargo test -p coconsole-core --locked
```

## Where to look

- [Crate design notes](docs/design.md) — module map, invariants and
  verification.
- [Crate reference](docs/reference.md) — every public contract by module.
- Crate boundaries — allowed
  dependency graph.
- Local quality checks — commands CI runs.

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
