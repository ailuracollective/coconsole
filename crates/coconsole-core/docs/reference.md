# coconsole-core reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole-core --open` renders item-level Rustdoc.

## `identity`

| Item | Contract |
| --- | --- |
| `ApplicationIdentity` | Stable invocation identity, constructible only validated via `try_new(name)`: a nonempty CLI token (no leading `-`, no whitespace or control characters). `name()` returns it. |
| `InvalidApplicationName` | Rejected name with `name()` for diagnostics. |

## `error`

| Item | Contract |
| --- | --- |
| `CommandErrorKind` | Caller-visible category: `InvalidUsage`, `GeneralFailure`, `ConfirmationRequired`, `ConfirmationDeclined`, `ProtectionBlocked`, `Custom(u16)`. Non-exhaustive. |
| `CommandError` | Minimal typed failure: `kind()`, `message()`, `source()`. Constructors: `invalid_usage`, `general`, `confirmation_required`, `confirmation_declined`, `protection_blocked`, `with_source`; `from_parts_for_facade` is the hidden runtime seam. |
| `CoreError` | Contract trait every crate error implements: `std::error::Error` + `Send + Sync + 'static` + stable `code()` (`"<crate>.<domain>.<detail>"`). |

Confirmation kinds carry no message; the runtime renders their wording.
The type never decides stderr framing, exit status or machine fields.

## `lifecycle`

| Item | Contract |
| --- | --- |
| `LifecyclePhase` | `Before`, `Handler`, `After`, `Finally`. Non-exhaustive. |
| `HookKind` | `Before`, `After`, `Finally`; `phase()` maps to `LifecyclePhase`. |
| `HookMetadata` | Generated metadata for one hook: declared Rust name and kind. |
| `LifecyclePlan<P>` | Ordered phases to run (`phases`); `contains(phase)`. |
| `LifecycleBuilder<P>` | Generic builder: `new()`, `enable`/`disable`, `build()`; implements `Builder` with `Error = Infallible`. |
| `ApplicationLifecyclePhase` | `Init`, `Run`, `Shutdown`. Non-exhaustive. |
| `ApplicationLifecyclePlan` / `ApplicationLifecycleBuilder` | `LifecyclePlan`/`LifecycleBuilder` specialized over `ApplicationLifecyclePhase`, with `init`/`run`/`shutdown` toggles and `run_init`/`run_run`/`run_shutdown` accessors. |

Command phases get `before`/`handler`/`after`/`finally` toggles and
`run_before`/`run_handler`/`run_after`/`run_finally` accessors, generated
from the same generic base via the `lifecycle_phases!` table.

Before hooks run in registration order; after and finally hooks run in
reverse registration order. Dispatch is facade-owned.

## `builder`

| Item | Contract |
| --- | --- |
| `Builder` | `Output`/`Error` associated types and consuming `build()`; the uniform protocol every builder in the application implements. |

## `metadata`

| Item | Contract |
| --- | --- |
| `CommandMetadata` | Aggregate command declaration: identity, schema version and inputs. |
| `CommandIdentity`, `CommandName` | Command identity and spelling wrappers; scope validators decide CLI-token validity; `CommandSpellingCollision`. |
| `PublicInput`, `InputKind`, `FlagSpec`, `FlagMode`, `ShortFlag`, `FlagRules`, `ValueShapeTag`, `ValueSet`, `ValidationRepresentability` | Declared inputs: flags, groups, value shapes and what the parser can represent. `ValueSet` is the closed set of accepted values a flag restricts itself to via `with_allowed_values` (`allowed_values()` reads it back). |
| `InputScope`, `InputCollision`, `InputCollisionKind`, `first_input_collision`, `input_collisions`, `inherited_input_collisions` | Collision detection across a scope and its inherited globals. |
| `SchemaVersion` | Independent version of machine-readable metadata contracts, not coupled to release versions. |
| `for_each_group`, `for_each_leaf` | Walk declared groups and leaves without exposing the internal shape. |
| `is_cli_token` | CLI-token predicate shared by identity validation. |
| `validate_command_identities`, `validate_command_spellings`, `command_identity_collisions`, `command_spelling_collisions`, `command_spelling_pair_collisions` | Scope-wide spelling checks with deterministic reporting order. |

## `outcome`

| Item | Contract |
| --- | --- |
| `CommandOutcome<V = ()>` | `Success(V)` or `Failure(CommandError)`; `From<()>`, `From<String>` and `From<Result<V, CommandError>>`; `failure()` reads the error. |
| `SecondaryFailure` | A failure reported by an after/finally phase without replacing the primary outcome: `phase()` and `error()`. |

## Guarantees

- No parser, executor, runtime, I/O, registry or persistence contract.
- No process exit code: `CommandErrorKind::Custom` carries the code, and the
  runtime maps it.
- Panics keep natural Rust behavior and are never represented as command
  errors.
- `HookKind::phase` is the only link between hook kinds and dispatch phases.
