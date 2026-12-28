# coconsole-macros reference

The procedural macros the crate exports, what each one generates, and the
grammar it accepts. `cargo doc -p coconsole-macros --open` renders item-level
Rustdoc; [design notes](design.md) describe the module layout.

## Exported entry points

| Export | Kind | Helper attributes |
| --- | --- | --- |
| `command` | attribute | `#[positional]`, `#[option]`, `#[args]`, `#[planned]`, `#[validate]`, `#[secret]`, `#[globals]`, `#[cancellation]`, command options (`name`, `aliases`, `machine`, `middleware`, `hooks`) |
| `middleware` | attribute | `#[next]`, `#[cancellation]` |
| `test` | attribute | `app = path::to::factory`, `#[app]` on the single fixture parameter |
| `test_service`, `test_singleton` | attribute | `replaces = path::to::SERVICE`; requires an inner `#[service]`/`#[singleton]` |
| `service`, `singleton` | attribute | `#[inject(key = "...")]`, `bind(key = "dyn Trait")` on `singleton` |
| `before`, `after`, `finally` | attribute | `#[cancellation]` (`CancellationObserver` only), `#[context]` (`ExecutionContext` only) |
| `cli` | attribute | `#[cli(globals = FlagGroup)]`; the old name `console` always fails with a rename error |
| `Command` | derive | `#[command(...)]` on the struct; `#[option(...)]`, `#[positional(...)]`, `#[args(...)]` on fields |
| `Args` | derive | `#[positional]`, `#[option]`, `#[args]`, `#[planned]`, `#[validate]`, `#[secret]` |
| `Config` | derive | `#[config(...)]`, `#[secret]`, `#[validate(...)]` |
| `CommandOutput` | derive | `#[coconsole(json = ...)]` |
| `services`, `commands`, `hooks` | attribute (container) | None; require an inline module |
| `app` | function-like | `app! { ... }` composition grammar |
| `compose_services`, `compose_commands`, `compose_hooks` | function-like | Module lists exposing `register_all` |

Every macro error is converted to `compile_error!` at the entry point; spans
point at the offending tokens. Builder failures travel as `MacroError`
(core's `CoreError` contract over the underlying `syn::Error`).

## What each expansion produces

- `#[command]` preserves the function (markers stripped), validates the
  signature, and emits sync/async adapters, typed binders, metadata
  (`CommandMetadata`, `SchemaVersion`, `PublicInput`s) and a gated companion
  module with `COMMAND: __internal::CommandDescriptor<Declaration>`. With
  `hooks = [module, ...]` the companion also emits a hook-set
  builder attached to the descriptor; composition builds and validates it as a
  command-scoped `HookSet` (duplicates reject as
  `RegistrationError::InvalidHooks`).
- `#[service]` / `#[singleton]` wraps the constructor in typed and erased
  invokers, records dependency requests, and emits
  `__COCONSOLE_SERVICE_DESCRIPTOR_<name>` plus `mod <name> { SERVICE }`.
- `#[before]`, `#[after]`, `#[finally]` emit a typed `HOOK` descriptor and the
  erased invoker adapter; infallible hooks are wrapped to return
  `Result<(), CommandError>`. Hook `#[cancellation]` parameters must be
  `CancellationObserver` (read-only); command input markers are rejected.
- `#[services]`, `#[commands]`, `#[hooks]` scan an inline module for tagged
  functions and append a uniform `register_all` staging each companion
  descriptor through `RegisterDescriptor`: `&mut Services` returning
  `Result<(), RegistrationFailure>`, `&mut Commands` returning
  `Result<(), RegistrationError>`, and `&mut Hooks` returning
  `Result<(), HookRegistrationError>`, respectively. A `#[commands]`
  module nested inside another registers as a group named after the
  module.
- `app!` generates `build`, optional `build_sync` and one `run()` returning
  the facade's dual `Run`, calling the composition macros and
  `Commands::compose`.
- `#[derive(Command)]` generates `COMMAND_IDENTITY` and `PUBLIC_INPUTS`
  associated constants on the struct from its annotated fields (closed
  `values = [...]` sets on options are embedded via `ValueSet`).
- `#[derive(Args)]` generates `__COCONSOLE_ARGS: ArgumentGroup<Self>` (and
  `GLOBAL_FLAGS` when every field is a flag), binding positionals and flags
  and running field validation before returning `Self`.
- `#[derive(Config)]` generates the `Config` impl (`field_metadata`,
  `validate`) and a `Default` impl when any field declares a default.
- `#[derive(CommandOutput)]` generates the `CommandOutput` impl
  (`JSON_CAPABLE`, `render_text`, optional `render_json`) and a
  `NativeValue` preservation impl.

## Hidden ABI

Generated code names the consumer's resolved facade alias only, plus — for
`#[derive(Command)]` only — the consumer's resolved `coconsole-core` alias,
whose `metadata` types the generated constants name. The macro crate depends
on `coconsole-core` normally, but only for the shared contracts (`Builder`,
`CoreError`, lifecycle and metadata types used at expansion time);
`coconsole` and `coconsole-config` remain dev-dependencies for fixtures only,
and validation and configuration are reached through the facade's
`validation` and `config` features. A new generated path must already be
guaranteed by the facade.

## `#[validate(...)]` grammar

| Rule | Grammar |
| --- | --- |
| `int`, `float` | `int(min = <literal>, max = <literal>)` |
| `string`, `collections` | `min_length` / `max_length`, with `bytes_`, `utf16_`, `graphemes_` variants |
| `ascii`, `alphanumeric`, `ip`, `email`, `url`, `credit_card`, `phone_number` | Bare flag |
| `contains(...)`, `prefix(...)`, `suffix(...)`, `pattern(...)` | One string-literal pattern |
| `required` | Bare flag; checks the `Option` itself, not its value |
| `matches = other` | Sibling identifier or string literal |
| `inner = <expr>` | Repeatable per-element validator |
| `function = <path>` | Repeatable `fn(&Field) -> Result<(), E>` |
| `custom = <expr>` | Repeatable `Validator<Field>` expression |

Bounds are ordered at parse time. Rule/type compatibility is inferred by
spelled type family; unknown or alias types defer to compiler inference.
Rules on `Option<T>` run inside `if let Some(value)` unless they apply to the
`Option` itself. For command inputs a validation failure becomes
`CommandError::invalid_usage` before the handler runs. An input carrying a
custom validator is marked `ValidationRepresentability::CustomUnrepresentable`
in its public metadata, so consumers are not promised a fully representable
constraint.

## `#[secret]`

`#[secret]` accompanies `#[positional]` or `#[option]` on a command parameter
or an `Args` field. It classifies the input in `PublicInput` metadata without
changing the bound Rust type. Help omits the input's declared default, and
parser diagnostics replace its offending value with `<redacted>` while still
naming the input. The guarantee covers parser and framework diagnostics only;
`Secret<T>` remains the output-boundary guard. The bare attribute takes no
arguments.

## `#[coconsole::test]`

Expands to an ordinary synchronous Rust test. Without options the function is
kept as a normal `#[test]` function. With `app = path::to::factory` the
expansion calls the zero-argument factory and passes one fresh value to the
test body; the single parameter may be marked `#[app]`. Async functions,
generics, `unsafe`, `const`, explicit ABIs, variadics and unsupported
parameter attributes are rejected with spanned diagnostics. The macro is
re-exported by the facade as `coconsole::test`; the factory is the consumer's
fixture function (for example returning `coconsole_testing::TestApp`), so the
macro itself needs no dependency on the testing crate.

## `#[middleware]`

Declares typed middleware around a handler: the function is generic over the
handler output and takes one `#[next] Next<'_, T>` parameter. The generated
companion module exposes `invoke::<T>`, and
`#[command(middleware = [module, ...])]` composes the listed middleware
modules, outermost first. Injected services resolve from the registry and
`#[cancellation]` receives the invocation token. Middleware may be
synchronous or asynchronous; an async handler requires async middleware and a
sync handler requires sync middleware. Mixing the two is a compile error.

The facade's `middleware` feature must be enabled: the expansion names `Next`
and `Outcome`, which the facade gates on that feature.

## `#[command(hooks = [...])]`

Attaches lifecycle hooks to one command. Each entry is the module path emitted
by `#[before]`, `#[after]`, or `#[finally]`; the command composes their `HOOK`
descriptors into a command-scoped `HookSet` at registration or root selection.
The list may be empty. A duplicate `(kind, name)` within the list rejects as
`RegistrationError::InvalidHooks`. Command hooks run only for that command and
compose with application-wide hooks: application-wide before hooks run first;
command hooks may only be after or finally (before hooks are not allowed on a
single command: use middleware), and after and finally hooks run in reverse
(command hooks first, then application-wide). Standalone roots, trees, nested
groups, and both execution paths carry the command set; help, version, parse
errors, and other commands never run it.

## Attribute ownership and grammar

One declarative activation per item. A `#[service]`/`#[singleton]`,
`#[command]`, hook (`#[before]`/`#[after]`/`#[finally]`), `#[middleware]` or
`#[coconsole::test]` cannot be combined with another activation on the same
function. The generated companion modules carry `cfg`/`cfg_attr` gates from
their declarations, and container attributes propagate those gates to every
generated registration statement.

Parameter markers belong to one owner; markers from another owner are
compile errors with the offending span:

| Owner | Accepted markers |
| --- | --- |
| `#[command]` | `#[positional]`, `#[option]`, `#[args]`, `#[planned]`, `#[globals]`, `#[cancellation]`, `#[validate]`, `#[secret]` |
| `#[service]` / `#[singleton]` | `#[inject(key = "...")]` |
| `#[before]` / `#[after]` / `#[finally]` | `#[cancellation]`, `#[context]` |
| `#[middleware]` | `#[next]`, `#[cancellation]` |
| `#[coconsole::test]` | `#[app]` |

Bare markers are canonical; an empty marker list such as `#[option()]` is
rejected. Duplicate option attributes, duplicate `#[secret]`, duplicate
`#[planned]` fields and duplicate `app!` fields are errors. `#[validate]` is
rejected on argument groups. Rust naming style of an implicit command name is
checked at expansion; CLI-token validity of explicit names and aliases is
checked once at registration.

## Features

None: the macros are unconditional. JSON rendering is a facade feature, and a
derive that asks for it fails loudly when the facade lacks it.

## Limits

- `Args` accepts named-field, non-generic structs whose fields are
  `#[positional]`, `#[option]`, nested `#[args]` groups or one `#[planned]`
  field (ADR-39).
- `Command` accepts named-field, non-generic structs whose fields each carry
  exactly one of `#[option]`, `#[positional]` or `#[args]`; explicit
  spellings and aliases must be valid CLI tokens (core's `is_cli_token` rule)
  and are collision-checked at expansion.
- Handler signatures reject generics, `where` clauses, `self` receivers,
  destructuring, borrowed injected services and duplicate marker attributes.
- `#[command(machine = ...)]` accepts only literal `false`; a command cannot
  force machine mode on.
- Hook attributes accept no options; container attributes take no arguments.
