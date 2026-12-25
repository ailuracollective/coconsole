# Design

`coconsole-prompter` separates the prompt contract from the rendering
backend. An application can inject a custom `Prompter`, use the line-based
fallback, or opt into a terminal UI library without changing its handlers.

## Boundaries

- **Owns**: the `Prompter` trait, its option, error and handle types, and
  the `LinePrompter` and `CliclackPrompter` adapters.
- **Does not own**: interactivity detection, machine-invocation gating,
  command error mapping, CLI parsing or stream ownership.
- **Dependencies**: no workspace crates; `cliclack` is optional and
  gated by the `cliclack` feature. The workspace dependency allowlist is
  in [check_architecture.py](../../../scripts/check_architecture.py).
- **Direction**: `coconsole` depends on `coconsole-prompter` behind its
  `prompter` feature (enabled by default) and re-exports the public
  surface. This crate never depends on the facade.

### Facade integration

The facade supplies `Console` as `&dyn PromptTerminal`: `write_stderr`
targets the diagnostic sink and `read_line` reads from the input stream.
`Console::compose` picks `CliclackPrompter` for process-owned streams and
`LinePrompter` otherwise, unless `ConsoleBuilder::prompter` injects an
adapter. Before calling `Prompter`, the facade enforces interactivity; it
maps `PromptError::Unavailable` to `confirmation_required`,
`PromptError::Cancelled` to `confirmation_declined` and
`PromptError::Other` to `general`. `spinner()` and `progress_bar()` return
no-op handles when interaction is disallowed.

Source: [facade.rs](../../coconsole/src/console/facade.rs).

## Feature strategy

`default = []` keeps the crate free of prompt backends. Enabling
`cliclack` adds `CliclackPrompter`; the facade's `prompter` feature
forwards `coconsole-prompter/cliclack` so process terminals render with
`cliclack` by default. Builds without `prompter` resolve neither this
crate nor `cliclack`.

## Adapter behavior

`LinePrompter` uses only the injected `PromptTerminal`: it writes prompts
to stderr, reads one line per question and returns no-op progress handles.
It is suited to injected streams and scripted or pipe-backed tests.

`CliclackPrompter` ignores the `PromptTerminal` argument and renders on
the process terminal through `cliclack`. It applies placeholder, default,
mask, hint and static autocomplete suggestions where `cliclack` supports
them, and wraps `cliclack` progress indicators.

| Aspect | `LinePrompter` | `CliclackPrompter` |
| --- | --- | --- |
| I/O | Injected `PromptTerminal` | `cliclack` process terminal |
| `InputOptions::placeholder` | Ignored in `input` | Applied |
| `PasswordOptions::mask` | Ignored; reads an unmasked line | Applied |
| `SelectOption::hint` | Printed in the option list | Passed to `cliclack` |
| `AutocompleteOptions` | Print suggestions; line input | Static suggestions |
| Spinner and progress bar | No-op handles | `cliclack` indicators |

Both adapters return `PromptError::Other("no options available")` for
empty `select`/`multiselect` option slices. `LinePrompter` maps
`Unsupported` and `NotConnected` I/O errors to `Unavailable`,
`Interrupted` to `Cancelled` and every other error to `Other`.
`CliclackPrompter` maps `Interrupted` to `Cancelled`, `NotConnected` to
`Unavailable` and every other error to `Other`.

## Invariants

- Adding a backend means implementing `Prompter` without changing the
  facade: every backend accepts `&dyn PromptTerminal` even when it does
  not use it.
- `PromptError` carries the outcome category, not terminal-specific
  error types, so callers map one enum to their own error policy.
- Feature-gated code stays confined to the `cliclack` adapter and its
  helpers; `default` builds never name `cliclack`.

## Future work

- **Async prompter**: an opt-in `prompter-async` feature with async
  variants that integrate with `CancellationToken::cancelled()` via
  `select!`. The sync `Prompter` stays the base contract.
- **Cancellable reader**: a `ConsoleInput` variant (or a deadline on
  `read_line`) so `LinePrompter` can return on cancellation while a read
  is in flight, instead of waiting for EOF/input.
- **Secure input**: a `secure-input` feature (candidate: `rpassword`)
  for no-echo password reads in `LinePrompter`, keeping
  `PromptTerminal`-based reads for tests and pipes.
- **Autocomplete**: the closure now filters by query; a user-supplied
  `Completer` trait would allow richer (async, ranked) completion.
