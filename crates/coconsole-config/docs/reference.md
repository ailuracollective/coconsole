# coconsole-config reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole-config --open` renders item-level Rustdoc.

## Declaration

| Item | Contract |
| --- | --- |
| `Config` | Trait implemented by `#[derive(Config)]`: `field_metadata()` and `validate(&self)`. The default `validate` passes. |
| `FieldMetadata` | One declared field: canonical path, environment variable, secret flag, default flag. |

## Neutral tree and provenance

| Item | Contract |
| --- | --- |
| `Value` | The crate's format-neutral model: `Null` (default), `Bool`, `Int(i64)`, `Float(f64)`, `String`, `Array`, `Table`. Scalar accessors (`as_bool`, `as_i64`, `as_f64`) return by value; container accessors (`as_str`, `as_array`, `as_table`) borrow. |
| `SourceDocument` | `SourceOrigin` plus a root table of `Value`; `new`, `origin`, `root`, `into_root`. The root is a table by construction. |
| `SourceOrigin` | Where a document came from: `new(label)` or `with_path(label, path)`; `label`, `path`; `Display` renders `label (path)`, or the label alone when the path text equals it. |

## Source adapters

| Item | Contract |
| --- | --- |
| `ConfigSource` | An adapter contract: `origin()`, `supported_extensions()` (default empty), `check_extension(path)` (default gate), `load() -> Result<SourceDocument, ConfigError>`. |
| `TomlFileSource` | The shipped TOML adapter: `new(path)` or `with_label(label, path)`; `path()`; supports `toml`. It gates the extension before reading, maps keys and tables as written, and maps datetimes to strings. |
| `EnvironmentSource` (feature `environment`) | Adapter over an `Environment` plus explicit `(variable, document key)` mappings, labeled `environment`. |
| `Loader` | Assembles defaults, user/project TOML files, environment and overrides into a `MergedConfiguration`; `config_file` applies the sole-source rule. Absent optional files are skipped, an explicit one must exist. |
| `LoadError` | `Source(ConfigError)` or `Merge(MergeError)`. |

## Environment (feature `environment`)

| Item | Contract |
| --- | --- |
| `Environment` | `snapshot()` for an injectable environment provider. |
| `ProcessEnvironment` | The real process environment; reads `vars_os` once per snapshot. |
| `EnvironmentSnapshot` | Immutable pairs; `from_pairs`, exact-name `get`. Values stay `OsString` until consulted; a non-UTF-8 consulted value is `ConfigError::NonUtf8Value`. |

## Merging

| Item | Contract |
| --- | --- |
| `merge_layers(&[SourceDocument])` | Merges lowest precedence first into a `MergedConfiguration`. |
| `LayerStack` | Layer selection and `merge`: `defaults`, then either a `sole_source` or `user` → `project` → `environment`, then `overrides`. |
| `MergedConfiguration` | `root`, `value_at`, `leaf_origins`, `layer_diffs`, `source_of`, `explain`. |
| `Explanation` | Redacted provenance for one leaf: `path`, `origin`, `changes`; `Display` never includes the value. |
| `LayerChange` | One layer's effect on an explained path: `origin`, `set`. |
| `LayerDiff` | `origin`, `set`, `removed` for one layer. |
| `MergeError` | `Rejected { origins }` when the engine rejects the merged snapshot or the tree exceeds the canonical depth limit. |

Tables recurse, arrays replace, scalars replace tables in both directions.
Keys are canonicalized by splitting on `.` at every level. Provenance
restores the winning leaf origin per path.

## Typed extraction

| Item | Contract |
| --- | --- |
| `from_document::<T>(&SourceDocument)` | Converts the neutral tree to engine values with literal keys and deserializes `T`. |
| `from_merged::<T>(&MergedConfiguration)` | The same extraction from an already-merged configuration's root. |
| `from_value::<T>(Value)` | The same extraction from one value. |
| `to_value::<T>(&T)` | Serializes into the neutral tree, preserving literal map keys and empty containers. |
| `DeserializeError` | Extraction or serialization failure; message only, no source chain. |

## Paths

| Item | Contract |
| --- | --- |
| `PathSlug` | Raw user-layer path slug kept verbatim; built from `ApplicationIdentity` or any path-like name (no CLI-token validation). |
| `LocationOrigin` | `Convention`, `Declared` or `Explicit`. |
| `PathResolver` | Captures the identity and roots: `new`, `with_roots`, `user_location(declared, explicit)`, `project_location(declared, explicit)`. Precedence is explicit > declared > convention; no filesystem access or upward discovery. |
| `ResolvedLocation` | The resolved path and its origin. |

`dirs` is confined to this module.

## Errors

`ConfigError` reports `origin()` plus one redacted reason:

| Variant | Produced when |
| --- | --- |
| `UnsupportedExtension` | The path's extension is not declared by the adapter (checked before reading). |
| `Io` | A read failed (missing file, permissions, directory or invalid UTF-8); only the `io::ErrorKind` is kept. |
| `Parse` | Invalid TOML; optional 1-based line and column. Upstream parser text is never forwarded. |
| `InvalidDocument` | An adapter rejects a document with a static reason. |
| `NonUtf8Value` | A consulted environment value is not valid UTF-8. |

Errors may name the source, file, extension, line/column or variable, never a
configuration value.

## Features

| Feature | Effect |
| --- | --- |
| `validation` | Enables garde through `coconsole-validation` and re-exports `Validator` and `types`. `ValidationError` is always re-exported. |
| `environment` | Compiles the environment module, adapter and exports. |

Both are off by default.

## Guarantees

- No format type crosses the neutral contract: `toml` stays in its adapter,
  `dirs` in `paths`, engine types in their private modules.
- No facade or Clap dependency; generated code names this crate through the
  consumer's alias.
- Merge is not validation; a mistyped lower-layer leaf can be replaced above.
