# coconsole-config design notes

Detailed documentation for `coconsole-config`; the [README](../README.md) is
the entry point.

## What the crate owns

Typed configuration for Coconsole applications: the `Config` declaration
contract and its field metadata, the format-neutral source adapter contract
with a default TOML adapter, the injectable environment snapshot (feature
`environment`), application path resolution, layer merging with provenance,
typed extraction to and from the neutral tree, and redacted error types.

## Module map

| Module | Responsibility |
| --- | --- |
| `adapters::toml` | `TomlFileSource`: reads one TOML file into the neutral tree; the only module naming `toml` types |
| `adapters::environment` | `EnvironmentSource` over an injectable environment plus explicit variable-to-key mappings (feature) |
| `declaration` | The `Config` trait and `FieldMetadata` |
| `document` | `SourceDocument`: one origin plus a root table of `Value` |
| `engine` | Private neutral-to-engine conversion with a caller-chosen key transform |
| `environment` | `Environment`, `ProcessEnvironment`, `EnvironmentSnapshot` (feature) |
| `error` | `ConfigError`, redacted by construction |
| `loader` | `Loader`: assembles defaults, user/project files, environment and overrides; `LoadError` |
| `merge` | Layer merging behind a stamped-source wrapper; `MergedConfiguration` (`source_of`, `explain`), `Explanation`, `LayerChange`, `LayerDiff`, `MergeError`, `LayerStack`, `merge_layers` |
| `origin` | `SourceOrigin`: label plus optional path |
| `paths` | `PathResolver`, `PathSlug`, `ResolvedLocation`, `LocationOrigin`; the only module naming `dirs` |
| `source` | The `ConfigSource` contract and extension normalization |
| `typed` | `from_document`, `from_merged`, `from_value`, `to_value`, `DeserializeError`; a local serializer |
| `value` | The crate's neutral `Value` model and payload accessors |

## Invariants

- No file-format type crosses the neutral contract: `toml` stays in its
  adapter, `dirs` in `paths`, engine types in their private modules.
- Errors are redacted by construction: they may name a source, file,
  extension, line/column or variable, never a configuration value, and carry
  no source chain.
- Optional capabilities stay optional: `validation` and `environment` are off
  by default and each dependency lands with the work that needs it.
- The crate never depends on the facade, Clap or the parser adapter;
  generated code reaches it through the consumer's own alias.
- Merge is not validation: a mistyped lower-layer leaf replaced above merges
  cleanly.

## Verification

```sh
cargo test -p coconsole-config --locked
cargo test -p coconsole-config --all-features --locked
cargo clippy -p coconsole-config --all-targets --all-features --locked -- -D warnings
```
