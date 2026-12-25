# coconsole-cli design notes

Detailed documentation for `coconsole-cli`; the [README](../README.md) is the
entry point.

## What the crate owns

The developer CLI: scaffolding and project tooling for applications built on
Coconsole. It is itself a declarative Coconsole application, so the tooling
exercises the same public model it generates for consumers.

The current surface is project generation and item generation:

```sh
coconsole new <name> [--directory <DIR>] [--template <T>] [--with <PART>] [--facade-path <PATH>] [--dry-run]
coconsole generate <command|service|singleton|hook> <name> [--phase <PHASE>] [--dry-run]
coconsole doctor [--directory <DIR>]
```

`new` validates the project name, composes a layered template and writes an
application (`--dry-run` reports the file set without writing it). `generate`
inserts one declarative item into the owning area file of the project in the
current directory (`--dry-run` reports the change without writing it).
`doctor` checks the required files and marker pairs of a project. Generated
projects depend on the `coconsole` facade library, never on this binary.
Layouts and tiers are in [template architectures](templates.md).

## Module map

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Composition root: module declarations, `app!` and `main`. |
| `src/commands/mod.rs` | Barrel: one declaration per command file. |
| `src/commands/new.rs` | The `new` command and its inputs. |
| `src/commands/doctor.rs` | The `doctor` command and its inputs. |
| `src/commands/generate.rs` | The `generate` command: item kind selection and error mapping. |
| `src/services/mod.rs`, `src/hooks/mod.rs` | Barrels re-exporting their area's declarative module. |
| `src/services/surface.rs`, `src/hooks/surface.rs` | Declarative service and hook areas (markers only today). |
| `src/scaffold/mod.rs` | Barrel: the scaffolding entry point and its public types. |
| `src/scaffold/request.rs` | Generation inputs and failures. |
| `src/scaffold/template.rs` | Template model, parts, area rendering and manifest fragments. |
| `src/scaffold/create.rs` | Input validation, target preflight and file writes. |
| `src/codegen.rs` | Marker-based item insertion into an existing project. |
| `src/doctor.rs` | Structural diagnostics: required files and marker pairs. |
| `src/validators.rs` | `#[validate]` adapters delegating to the modules that own each grammar. |
| `src/test_support.rs` | Inline-test helpers (`TempDir`) behind `cfg(test)`. |
| `templates/` | Embedded templates (`include_str!`): shared files, area example blocks and the entry point. |
| `tests/cli.rs` | End-to-end binary behavior: generation, refusal and exit codes. |
| `tests/run-templates.py` | Generates a representative template matrix and verifies it with Cargo. |

## Generation rules

- Names are lowercase package names: a letter, then letters, digits, `-` or
  `_`, at most 64 characters. The same string is the package and application
  name.
- Four templates are presets over composable parts: `minimal` (default),
  `standard`, `advanced` and `custom`. Repeatable `--with` adds parts to any
  of them: `command`, `group`, `service`, `singleton`, `hook`, `test`,
  `agents`, `config` and `json`. Parts are deduplicated and each example is
  self-contained; `config` and `json` also enable their facade feature and
  bring the serde derive they need.
- Every project is layered: `src/main.rs` composes one declarative module per
  area, each `mod.rs` is a barrel, and `src/commands/surface.rs`,
  `src/services/surface.rs` and `src/hooks/surface.rs` own their area and
  marker pair.
- The target is `<directory>/<name>` and must be absent or an empty
  directory. Every file is opened with `create_new`, so an existing file is
  never replaced, even under a race.
- `--facade-path` is canonicalized from the invocation directory and must
  contain a `Cargo.toml`; it becomes an absolute path dependency. Without it,
  the generated manifest uses the CLI's own version of the facade.
- Generated manifests declare `[workspace]`, so a generated project builds
  standalone even when nested inside another workspace.
- Item generation is marker-based: each area file carries one
  `// coconsole:generated-<section>:begin` / `:end` pair
  (`commands`, `services` for both services and singletons, and `hooks`), and
  new items are inserted before the end marker reusing its indentation and
  line ending. Missing or duplicated markers and duplicate names are refused,
  never guessed, and the file is replaced atomically while keeping its
  permissions.

## Invariants

- No consumer role: end-user applications are built on the `coconsole`
  facade library, never by shelling out to this binary.
- Commands land behind the same declarative model as the library: handlers are
  annotated functions, registered through generated companions.
- Inputs are validated declaratively: `Args` fields carry `#[validate(...)]`
  adapters that delegate to the module owning the grammar, so an invalid
  value fails before the handler runs.
- Generation never overwrites: a failed preflight writes nothing, and the file
  set is staged and renamed into place so a failed write leaves no partial
  project.
- Templates stay minimal: no optional capability is wired into a generated
  project without a command flag that asks for it.

## Verification

```sh
cargo test -p coconsole-cli --tests --locked
cargo build -p coconsole-cli --locked
cargo clippy -p coconsole-cli --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

The integration suite runs the built binary. `tests/run-templates.py`
generates a representative matrix of template variants, checks each project
with Cargo and runs the tests of the cases that ship them:

```sh
cargo fetch --locked
python3 crates/coconsole-cli/tests/run-templates.py
```

The CI quality job runs it, and the last case exercises every generator and
`doctor` before checking.
