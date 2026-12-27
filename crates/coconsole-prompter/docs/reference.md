# Reference

Public surface of `coconsole-prompter`, grouped by purpose. The facade
re-exports every item below under `#[cfg(feature = "prompter")]`.

## Contracts

- `Prompter: Send + Sync` — backend for prompts and indicators:
  `confirm(&dyn PromptTerminal, &str) -> Result<bool, PromptError>`,
  `input` / `password` / `autocomplete` taking their matching options
  type, `select(&dyn PromptTerminal, &str, &[SelectOption]) ->
  Result<String, PromptError>`, `multiselect(..., required: bool) ->
  Result<Vec<String>, PromptError>`, `spinner(&dyn PromptTerminal) ->
  Box<dyn SpinnerHandle>` and `progress_bar(&dyn PromptTerminal, total:
  u64) -> Box<dyn ProgressHandle>`.
- `PromptTerminal: Send + Sync` — I/O supplied to a backend:
  `write_stderr(&self, &[u8]) -> io::Result<()>`,
  `read_line(&self, &mut String) -> io::Result<usize>` and
  `is_cancelled(&self) -> bool` (defaults to `false`). `LinePrompter`
  consults it before writing, after writing, and after each blocking
  read returns; a cancellation that arrives while the read is blocked
  is therefore observed only once the read returns. `CliclackPrompter`
  ignores `PromptTerminal` and relies on its caller's pre-call check.
  `map_io` maps `io::ErrorKind::Interrupted` to
  `PromptError::Cancelled` and `Unsupported`/`NotConnected` to
  `PromptError::Unavailable`.
- `SpinnerHandle: Send` — `start`, `stop`, `error` and `message`, each
  taking `&str`.
- `ProgressHandle: Send` — `start`, `stop`, `error` and `message` (`&str`)
  plus `inc(&self, delta: u64)`.

## Values and options

All types derive `Clone`, `Debug`, `Eq` and `PartialEq`.

- `PromptError` — `Unavailable`, `Cancelled` or `Other(String)`;
  `PromptError::other(impl Into<String>)` builds `Other`. Display is
  `"prompt unavailable"`, `"prompt cancelled"` or the message.
  Implements `std::error::Error`.
- `SelectOption` — `value`, `label`, `hint: String`.
  `SelectOption::new(value, label)` leaves the hint empty;
  `.hint(impl Into<String>)` sets it. `value` is returned on selection;
  `label` and `hint` are display text.
- `InputOptions` — `placeholder: String`, `default: String`;
  `Default` is empty. Builders: `.placeholder(...)`, `.default_value(...)`.
- `PasswordOptions` — `mask: Option<char>`; `Default` is `None`.
  Builder: `.mask(char)`.
- `AutocompleteOptions` — `placeholder: String`, `default: String`,
  `suggestions: Vec<String>`; `Default` is empty.
  Builders: `.placeholder(...)`, `.default_value(...)`, `.suggestions(...)`.

## Adapters

- `LinePrompter` — zero-sized `Clone + Copy + Debug + Default`, always
  available. Uses `PromptTerminal` for every prompt.
- `CliclackPrompter` — zero-sized `Clone + Copy + Debug + Default`,
  gated by the `cliclack` feature. Uses `cliclack` process I/O and
  ignores `PromptTerminal`.

`LinePrompter` observable behavior:

- `confirm` writes `"{prompt} [y/N] "` to stderr and returns `true` only
  for trimmed, ASCII case-insensitive `"y"` or `"yes"`.
- `input` writes `"{prompt}: "` or `"{prompt} ({default}) : "` when a
  default is set, strips trailing `\n`/`\r` and returns `default` for an
  empty line. `placeholder` is not rendered.
- `password` writes `"{prompt}: "` and reads one unmasked line; `mask`
  is ignored.
- `select` and `multiselect` print a 1-based numbered list with optional
  `" ({hint})"`, then read a line. `select` parses one index;
  `multiselect` parses comma-separated indices, deduplicates returned
  values and returns an empty vector for blank input unless `required`
  is set. Empty options, unparsable input and out-of-range indices
  return `PromptError::Other`. Selection indices saturate at zero, so
  `"0"` resolves to the first option.
- `autocomplete` delegates to `input`; when suggestions are present, it
  first prints `Suggestions: ...` and, if set, `Placeholder: ...` to
  stderr. `LinePrompter` filters suggestions case-insensitively by the
  default value (empty default shows all); `CliclackPrompter` filters
  suggestions by the current query.
- `spinner` and `progress_bar` return no-op handles.

`CliclackPrompter` forwards `InputOptions`, `PasswordOptions`,
`SelectOption` fields and `multiselect`'s `required` flag to `cliclack`,
uses static `AutocompleteOptions::suggestions`, and returns
`PromptError::Other("no options available")` for empty selection lists.

## Features

| Feature | Default | Effect |
| --- | --- | --- |
| `cliclack` | Off | Adds `CliclackPrompter` and `cliclack` dependency. |

## Cancellation and I/O

- `PromptTerminal::is_cancelled` defaults to `false`; backends consult it
  at the points noted above. A blocking `read_line` is not interrupted
  by cancellation for arbitrary `PromptTerminal` implementations: the read
  runs to completion (or EOF) and the cancellation is observed afterwards.
  `coconsole::Console` overrides this and polls cancellation while the
  read is in flight, returning `Interrupted` (mapped to `Cancelled`).
- `LinePrompter` performs no interactivity detection and owns no streams;
  it relies entirely on the supplied `PromptTerminal`.
- `CliclackPrompter` uses `cliclack`'s own process-terminal I/O and
  cannot observe `PromptTerminal::is_cancelled`; callers must check
  cancellation before invoking it.
- `Escape` is not treated specially by `LinePrompter` (it is ordinary
  input); `Ctrl+C` surfaces as `io::ErrorKind::Interrupted` and maps to
  `PromptError::Cancelled` when the platform delivers it that way.

See [design notes](design.md) for boundaries, error mapping and the
facade integration.
