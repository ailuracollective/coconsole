# coconsole-macros design notes

Detailed documentation for `coconsole-macros`; the [README](../README.md) is the
entry point.

## What the crate owns

The procedural macros behind the declarative facade: command and service
attributes, lifecycle hook attributes, argument collection, composition, the
`Config` and `CommandOutput` derives, and the generated descriptors and
invocation adapters that connect them.

## Area map

| Area | Contents |
| --- | --- |
| `command` | `#[command]` handlers, options, registration, activation |
| `service` | `#[service]`/`#[singleton]` constructors, invokers, generated descriptors |
| `dependency` | Shared dependency-resolution generation for services, hooks and commands |
| `inputs` | Argument/flag collection, binding, spelling and metadata generation |
| `hook` | `#[before]`/`#[after]`/`#[finally]` adapters |
| `middleware` | `#[middleware]` typed per-command middleware (`Next`, `Outcome`) |
| `testing` | `#[coconsole::test]` test attribute and optional `TestApp` fixture injection |
| `composition` | `#[services]`/`#[commands]`/`#[hooks]` modules, `app!`, `compose_services`, `compose_hooks` |
| `cli` | `#[cli]` application declaration (`#[console]` is a migration diagnostic only) |
| `config_derive`, `output_derive` | `#[derive(Config)]` and `#[derive(CommandOutput)]` with their helper attributes |
| `signature`, `type_check`, `support`, `companion`, `descriptor` | Parameter classification, explicit-type validation, facade-path resolution, shared generation helpers |

## Invariants

- Analysis and generation are separate: classification produces a `Dep`
  intermediate representation, and only generation renders tokens from it.
- Diagnostics are `syn::Error` at the user's span. Fixture expectations pin
  messages and spans; changing them is a reviewed change.
- Expansions reference the consumer's facade alias (and the config alias for
  `Config`) plus `std`/`core`. The
  macro crate's dependencies run on the build host and never enter the runtime
  binary.
- The development toolchain does not establish the consumer MSRV.

## Verification

```sh
cargo test -p coconsole-macros --tests --locked
python3 crates/coconsole-macros/tests/run-fixtures.py
cargo clippy -p coconsole-macros --all-targets --locked -- -D warnings
```
