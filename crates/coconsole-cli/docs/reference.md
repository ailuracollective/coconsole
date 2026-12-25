# coconsole-cli reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole-cli --open` renders item-level Rustdoc.

## Binary

`coconsole` (`src/main.rs`) is the developer CLI, itself a declarative
Coconsole application. It is installed with
`cargo install --path crates/coconsole-cli`:

```text
Usage: coconsole <COMMAND>

Commands:
  doctor
  generate
  new
  help
```

Global options: `-h`/`--help` and `-V`/`--version`; both exit successfully.

### `new`

```text
Usage: coconsole new [OPTIONS] <NAME>

Arguments:
  <NAME>  Project name and generated package name

Options:
      --directory <DIRECTORY>      Parent directory for the project (default: .)
      --template <TEMPLATE>        Project template: minimal (default), standard, advanced or custom
      --with <WITH>                Add a template part (repeatable): command, group, service, singleton, hook, test, agents, config, json
      --facade-path <FACADE-PATH>  Depend on a local coconsole facade crate
      --dry-run                    List the files that would be created without writing
```

Creates the directory `<DIRECTORY>/<NAME>` with an application. `--dry-run`
prints what would be created without writing anything:

- `minimal` (default): one `greet` command.
- `standard`: the `greet` and `add` commands, a `task` command group and a
  `Formatter` service injected into `add`.
- `advanced`: every area in use (a singleton and a before hook too), a
  captured smoke test and `AGENTS.md`.
- `custom`: the core project tree plus the `--with` examples.

`--with` composes parts onto any template: `command`, `group`, `service`,
`singleton`, `hook`, `test`, `agents`, `config` and `json`. Parts are
idempotent, and the `service` and `singleton` parts bring the command that
consumes them. `config` writes `src/config/mod.rs` and `coconsole.toml` and
enables the facade `config` feature; `json` adds a JSON-capable output and
enables the facade `json` feature. Both add the `serde` derive they need.

Every template writes a layered project:

- `Cargo.toml` — package metadata, the `coconsole` dependency and an empty
  `[workspace]` table so the project builds standalone.
- `src/main.rs` — module declarations, `app!` composition and `main`.
- `src/commands/mod.rs`, `src/services/mod.rs`, `src/hooks/mod.rs` — the area
  barrels; each area's declarative module, its examples and its
  `coconsole:generated-*` marker pair live in the sibling `surface.rs`.
- `README.md` and `.gitignore`; `src/tests.rs` and `AGENTS.md` when selected.

Layouts and tier contents are detailed in
[template architectures](templates.md).

Rules:

- `<NAME>` is a lowercase package name: a letter, then letters, digits, `-`
  or `_`, at most 64 characters.
- The target must be absent or an empty directory. Existing files are never
  overwritten.
- `--facade-path` is resolved from the invocation directory, must contain a
  `Cargo.toml`, and is stored as an absolute path dependency. Without it the
  generated manifest depends on the facade version equal to this CLI's
  version.

Successful output:

```text
Created hello at ./hello
  Cargo.toml
  .gitignore
  README.md
  src/main.rs
  src/commands/mod.rs
  src/commands/surface.rs
  src/services/mod.rs
  src/services/surface.rs
  src/hooks/mod.rs
  src/hooks/surface.rs
Next: cd ./hello && cargo run -- --help
```

Exit status follows the framework policy: `0` on success, `2` for an invalid
project name, template or part (usage error), and `1` for an occupied target,
an invalid facade path or a filesystem failure.

### `generate`

```text
Usage: coconsole generate [OPTIONS] <KIND> <NAME>

Arguments:
  <KIND>  Item kind: command, service, singleton or hook
  <NAME>  Item name

Options:
      --phase <PHASE>  Hook phase for `hook`: before (default), after or finally
      --dry-run        Show the change that would be written without writing
```

Run from a project root. `--dry-run` reports the insertion without modifying
the file. It reads the area file, checks for a name collision
with an existing `fn <NAME>(` or companion type, and inserts the item before
the end marker of its section, reusing the marker's indentation and line
ending:

| Kind | File | Marker section | Generated item |
| --- | --- | --- | --- |
| `command` | `src/commands/surface.rs` | `coconsole:generated-commands` | `Args` group and `#[command]` handler |
| `service` | `src/services/surface.rs` | `coconsole:generated-services` | type and `#[service]` constructor |
| `singleton` | `src/services/surface.rs` | `coconsole:generated-services` | type and `#[singleton]` constructor |
| `hook` | `src/hooks/surface.rs` | `coconsole:generated-hooks` | `#[before]`, `#[after]` or `#[finally]` hook |

Services and singletons share the `services` module, so they share its marker
pair; every hook phase shares the `hooks` module. `--phase` only applies to
`generate hook`. The file is replaced atomically, preserving its permissions.

`<NAME>` is lowercase ASCII letters, digits or `_`, starting with a letter, and
must not be a Rust keyword. Missing markers, duplicated markers and duplicate
names are refused without modifying the file. Exit status is `0` on success,
`2` for an invalid name, kind or phase and `1` for a missing project, bad
markers, a duplicate name or a filesystem failure.

### `doctor`

```text
Usage: coconsole doctor [OPTIONS]

Options:
      --directory <DIRECTORY>  Project directory (default: .)
```

Checks that `Cargo.toml` and `src/main.rs` exist and that each area file
(`src/commands/surface.rs`, `src/services/surface.rs` and
`src/hooks/surface.rs`) carries exactly one ordered
`coconsole:generated-*` marker pair. It prints one line per
check plus a summary. Exit status is `0` when every check passes and `1`
otherwise; a failing report is written to standard error.

## Dependencies

`coconsole` (normal). The architecture allowlist also permits `coconsole` and
`coconsole-testing` as dev-dependencies; the current tests need neither.

## Limits

- Experimental command surface: it grows with the developer-tooling design.
- No consumer role: applications are built on the `coconsole` facade library,
  never by shelling out to this binary.
- No generated-project validation in the CLI itself;
  `tests/run-templates.py` compiles and tests the generated template matrix.
