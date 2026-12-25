# coconsole-config

Typed configuration for Coconsole applications: declared config structs,
neutral source documents, TOML loading, merging, environment snapshots, path
resolution and typed extraction.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-config --tests --locked
```

## Where to look

- [Crate design notes](docs/design.md) — module map, invariants and
  verification.
- [Crate documentation](docs/implementation-notes.md) — implemented
  surfaces, merge semantics, benchmark and dependency records.
- [Crate reference](docs/reference.md) — the public surface by purpose.
- [How-to guides](docs/how-to.md) — one task per recipe (load, merge,
  extract, paths, environment, validate).
- Crate boundaries — allowed
  dependency graph.

## What this crate does not do

- **No CLI parsing**: flags and arguments belong to the facade parser.
- **No composition contracts**: command/service declarations live in
  `coconsole-core`; this crate only supplies typed configuration values.
- **No format types in the neutral contract**: `toml` types stay inside the
  TOML adapter; merge, validation and provenance consume the neutral tree.
- **Not complete yet**: merged-tree validation and the store are planned;
  field-level validation ships behind the `validation` feature and
  source-level provenance is available through
  `MergedConfiguration::source_of`/`explain`. Layered loading is `Loader`.
- **No eager dependency adoption**: each dependency lands with the work that
  needs it.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
