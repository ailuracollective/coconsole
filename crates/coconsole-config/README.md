# coconsole-config

Typed configuration for Coconsole applications: declared config structs,
neutral source documents, TOML loading, SPEC-19 merging, environment
snapshots, path resolution and typed extraction.
Status: experimental (Stage 07 in progress)

## Quick start

```sh
cargo test -p coconsole-config --tests --locked
```

## Where to look

- [Configuration specification](../../docs/specifications/configuration.md) —
  requirements; open before changing behavior.
- [ADR-33](../../docs/decisions/ADR-33.md) — the selected engine and its duties.
- [Crate documentation](docs/implementation-notes.md) — implemented
  surfaces, merge semantics, benchmark and dependency records.
- [Crate boundaries](../../docs/architecture/crate-boundaries.md) — allowed
  dependency graph.

## What this crate does not do

- **No CLI parsing**: flags and arguments belong to the facade parser.
- **No composition contracts**: command/service declarations live in
  `coconsole-core`; this crate only supplies typed configuration values.
- **No format types in the neutral contract**: `toml` types stay inside the
  TOML adapter; merge, validation and provenance consume the neutral tree.
- **Not complete yet**: layered loading assembly, validation, the provenance
  query surface and the store are planned Stage 07 substages.
- **No eager dependency adoption**: each dependency lands with the substage
  that needs it.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
