# coconsole-cli

Developer CLI for Coconsole: project scaffolding and developer tooling,
built on the declarative framework it generates.
Status: experimental

## Install

```sh
cargo install --path crates/coconsole-cli
```

This puts the `coconsole` helper on the cargo path, so the commands below run
without writing `cargo`.

## Quick start

```sh
coconsole new hello
cd hello
cargo run -- greet world
```

`new` writes a minimal application that compiles and runs. Until the
facade is published, point the generated project at a local checkout with
`--facade-path`; the path is resolved from the current directory and
stored as an absolute path:

```sh
coconsole new hello --facade-path crates/coconsole
```

## Commands

- `new <name>`: generates an application at `<directory>/<name>`.
  - `--directory <DIR>`: parent directory (default: the current directory).
  - `--template <NAME>`: `minimal` (default), `standard`, `advanced` or
    `custom`.
  - `--with <PART>`: adds a template part (repeatable): `command`, `group`,
    `service`, `singleton`, `hook`, `test`, `agents`, `config` or `json`.
  - `--facade-path <PATH>`: depends on a local facade crate instead of the
    published version.
- `generate <item> <name>`: inserts a declarative item into the project in
  the current directory; `item` is `command`, `service`, `singleton` or
  `hook`. Each kind requires its marker pair in the owning area file, and
  missing markers or duplicate names are refused. `--phase before|after|finally`
  applies to `hook`.
- `doctor [--directory <DIR>]`: checks the project's required files and
  generator marker pairs; exits with failure when a check fails.

Every project is layered: `src/main.rs` composes the application, and
`src/commands/`, `src/services/` and `src/hooks/` each own one declarative
module. See [template architectures](docs/templates.md).

The target directory must be absent or empty: existing files are never
overwritten, and the command fails instead.

## Where to look

- [Crate design notes](docs/design.md) — status, role and invariants.
- [Crate reference](docs/reference.md) — the binary's exact behavior.
- [Template architectures](docs/templates.md) — project layouts and tiers.
- [Crate boundaries](../../AGENTS.md) — allowed
  dependency graph.
- [Development](../../AGENTS.md#commands) — toolchain setup.

## What this crate does not do

- **No consumer role**: end-user applications are built on the `coconsole`
  facade library, never by shelling out to this binary.
- **No runtime role**: the binary is developer tooling, not an application
  dependency.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
