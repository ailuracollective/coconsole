# coconsole-macros design notes

Detailed documentation for `coconsole-macros`; the [README](../README.md) is the
entry point.

## What the crate owns

The procedural macros behind the declarative facade: command and service
attributes, lifecycle hook attributes, argument collection, composition, the
`Command`, `Config` and `CommandOutput` derives, and the generated descriptors
and invocation adapters that connect them.

## Area map

| Area | Contents |
| --- | --- |
| `kernel` | Generic macro infrastructure with no coconsole vocabulary: activation matching, `cfg` forwarding, companion/registrar builders, diagnostics, signature-head validation, the options parser, `Meta` parsing, struct/module inspection and type inspection |
| `domain` | Coconsole vocabulary and activation policy (`support`), signature analysis (`signature`), explicit-type validation (`type_check`, `type_shapes`), shared dependency-resolution generation (`dependency`, with dependency classification in `dependency::deps`), and typed-descriptor emission (`descriptor`) |
| `inputs` | Argument/flag collection, binding, spelling and metadata generation |
| `validate` | `#[validate(...)]` grammar parsing and generation: rule registry and dispatch, shared bound/length states, one file per rule under `rules/` |
| `components` | One expansion per exposed macro over the shared `BaseBuilder`, each with its builder/options/expand triad: `command`, `service`, `hook`, `middleware`, `cli`, `composition` (containers, `app!`, `compose_*`) and `test` |
| `components/derives` | `#[derive(Command)]` (struct identity and public inputs), `#[derive(Args)]`, `#[derive(Config)]` and `#[derive(CommandOutput)]` with their helper attributes |
| `error` | `MacroError`, the macro layer's error type implementing core's `CoreError` contract over the underlying `syn::Error` |

## Invariants

- Analysis and generation are separate: classification produces a `Dep`
  intermediate representation, and only generation renders tokens from it.
- Diagnostics are `syn::Error` at the user's span. Fixture expectations pin
  messages and spans; changing them is a reviewed change.
- Layering is one-directional: `error` and `kernel` form the base (the
  kernel options parser reports through `error`), `domain` builds on
  `kernel`, `inputs`/`validate` build on `domain`, and `components` build
  on all of them. Every component and options builder implements core's
  `Builder` contract with `MacroError` as its error type; entry points in
  `lib.rs` only convert results to `compile_error!` tokens.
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
