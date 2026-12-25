# Template architectures

Project layouts for `coconsole new`.
Status: experimental

## Constraints

The framework shapes the layout:

- `#[commands]`, `#[services]` and `#[hooks]` require an inline module body,
  so a file that owns declarative items contains the annotated module itself,
  not only `mod` declarations.
- `app!` accepts a list of modules per area (`services`, `commands`, `hooks`),
  so several files can each expose `register_all` and be composed together.
- `generate` inserts items between marker pairs, so every section a generator
  targets lives in a file with its own marker pair.

## Shared layout

Every template uses the same layered tree; templates differ in content, not
in shape:

```text
<name>/
├── Cargo.toml
├── .gitignore
├── README.md
└── src/
    ├── main.rs
    ├── commands/
    │   ├── mod.rs
    │   └── surface.rs
    ├── services/
    │   ├── mod.rs
    │   └── surface.rs
    └── hooks/
        ├── mod.rs
        └── surface.rs
```

`src/main.rs` only declares modules, composes the application and runs it:

```rust
mod commands;
mod hooks;
mod services;

use coconsole::prelude::*;

app! {
    name: "{{name}}",
    services: [crate::services::services],
    commands: [crate::commands::commands],
    hooks: [crate::hooks::hooks]
}

fn main() -> Run {
    app::run()
}
```

Each concern owns one declarative module in its `surface.rs`; the sibling
`mod.rs` is a barrel that only declares and re-exports it:

```rust
// src/commands/mod.rs
mod surface;

pub use surface::commands;
```

```rust
// src/commands/surface.rs
#[coconsole::commands]
pub mod commands {
    // commands and
    // coconsole:generated-commands:begin
    // coconsole:generated-commands:end
}
```

`src/services/surface.rs` follows the same shape with
`#[coconsole::services]` and the `generated-services` markers, and
`src/hooks/surface.rs` with `#[coconsole::hooks]` and `generated-hooks`.

## Naming

The inner module keeps the concern name, so the composition reads
`crate::commands::commands`, `crate::services::services` and
`crate::hooks::hooks`.

Alternatives considered:

- `root` or `all` as the inner name: shorter paths, but a reader has to learn
  the convention to find the module.
- One file per top-level command, re-exported from the concern file: nicer
  paths, but every generator would edit three files (new file, re-export and
  the `app!` list) instead of one.

## Templates

### minimal (default)

One command, empty services and hooks, all markers present.

- `commands/surface.rs`: `greet` with one positional `name`.
- `services/surface.rs`, `hooks/surface.rs`: markers only.

### standard

Several commands, a group and a service.

- `commands/surface.rs`: `greet` and `add`, plus a nested `task` group with
  `done`; `add` receives an injected `Formatter`.
- `services/surface.rs`: `Formatter` transient service.
- `hooks/surface.rs`: markers only.

### advanced

Standard plus every declarative area in use.

- `commands/surface.rs`: standard content.
- `services/surface.rs`: `Formatter` transient plus a `Store` singleton.
- `hooks/surface.rs`: one `before` hook.
- `src/tests.rs` (behind `#[cfg(test)]`): one captured smoke test of the
  composed application.
- `AGENTS.md`: project rules (markers, generators, no hand-written
  descriptors).

### custom

`--template custom` plus repeatable `--with <part>`; the user owns the final
shape (clean, hexagonal or anything else) and the CLI only provides parts:

| Part | Effect |
| --- | --- |
| `command` | one example command |
| `group` | one example command group |
| `service` | one transient service example |
| `singleton` | one singleton example |
| `hook` | one before hook example |
| `test` | the smoke test |
| `agents` | `AGENTS.md` |
| `config` | typed `Settings` module, example `coconsole.toml` and the facade `config` feature |
| `json` | JSON-capable output example and the facade `json` feature |

The core tree and marker sections are always written; `--with` only adds
examples. A user who wants a clean or hexagonal architecture moves files and
rewrites `main.rs` themselves; the CLI documents the marker contract instead
of shipping those layouts.

## Generator targets

| Generator | File | Marker section |
| --- | --- | --- |
| `generate command` | `src/commands/surface.rs` | `generated-commands` |
| `generate service` | `src/services/surface.rs` | `generated-services` |
| `generate singleton` | `src/services/surface.rs` | `generated-services` |
| `generate hook` | `src/hooks/surface.rs` | `generated-hooks` |

The generator fails with a clear message when the target file or its marker
pair is absent (for example, a hand-reorganized project).

## Migration

No released user exists, so the flat single-file templates are replaced
outright. `tests/cli.rs` and the generator tests move their fixtures to the
layered tree.

## Verification

`crates/coconsole-cli/tests/run-templates.py` automates a representative
matrix of tiers and parts: it generates each case with a path dependency on
the workspace facade, checks every project with Cargo, runs the tests of the
cases that ship them, and exercises every generator plus `doctor` in the last
case. Run it with `make templates` after `cargo fetch --locked`.

## Decisions

1. Inner module naming: the concern name (`crate::commands::commands`).
2. Custom interface: repeatable `--with <part>`.
3. `advanced` stays text-only: `config` and `json` are opt-in parts, so no
   optional capability is wired into a project that did not ask for it.
