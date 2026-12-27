# coconsole-prompter

Backend-agnostic interactive prompt abstraction and built-in adapters for
Coconsole applications.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-prompter --locked
cargo test -p coconsole-prompter --all-features --locked
```

## Where to look

- [Crate design notes](docs/design.md) — intent, boundaries, invariants and
  adapter behavior.
- [Crate reference](docs/reference.md) — the public surface by purpose.
- [Crate rules](AGENTS.md) — invariants and commands for editing this crate.

## What this crate does not do

- **No prompt policy**: interactivity checks, machine-invocation gating and
  error-to-command mapping belong to the `coconsole` facade.
- **No terminal implementation**: line-based prompts use the
  `PromptTerminal` supplied by the caller; `CliclackPrompter` uses
  `cliclack`'s process terminal I/O.
- **No CLI parsing or dispatch**: those belong to `coconsole` and
  `coconsole-core`.
- **No mandatory backend**: `cliclack` stays behind an opt-in feature;
  `LinePrompter` needs only `std`. This crate ships with `default = []`;
  enable `cliclack` for the terminal adapter, or implement `Prompter`
  yourself. The `coconsole` facade enables `prompter` (and therefore
  `cliclack`) by default.
- **Cancellation is cooperative and thread-local**:
  `PromptTerminal::is_cancelled` defaults to `false`. `LinePrompter` consults it
  before writing, after writing and after a blocking read returns; when backed
  by `coconsole::Console`, a blocking read is polled for cancellation and
  returns `Interrupted` (mapped to `Cancelled`) instead of waiting for
  EOF/input. `CliclackPrompter` relies on its caller's pre-call check. A
  prompt invoked from a thread that did not run the dispatch (or between
  async poll segments) observes `false`.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
