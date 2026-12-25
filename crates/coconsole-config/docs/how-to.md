# coconsole-config how-to

Short recipes for one task each. The [design notes](design.md) explain the
layering and the [reference](reference.md) lists every item.

## Load a TOML file

```rust
use coconsole_config::{ConfigSource, TomlFileSource};

let source = TomlFileSource::with_label("project", "config.toml");
source.check_extension(source.path())?;   // gate before reading
let document = source.load()?;            // SourceDocument
```

`load` also gates the extension itself; the explicit call only makes the
failure earlier. Keys and tables map as written, and TOML datetimes become
strings because the neutral tree has no datetime kind.

## Merge layers

```rust
use coconsole_config::{LayerStack, SourceDocument};

let merged = LayerStack::new()
    .defaults(defaults_document)
    .user(user_document)
    .project(project_document)
    .overrides(override_document)
    .merge()?;

let root = merged.root();
let origins = merged.leaf_origins();
```

Later layers win: tables merge recursively, arrays replace wholesale, and a
scalar replaces a table in both directions. `leaf_origins` maps each leaf path
to the `SourceOrigin` that supplied the winning value.

## Trace where a value came from

```rust
let merged = LayerStack::new()
    .defaults(defaults_document)
    .project(project_document)
    .merge()?;

let origin = merged.source_of("server.port");     // Option<&SourceOrigin>
let explanation = merged.explain("server.port");  // Option<Explanation>
if let Some(explanation) = explanation {
    println!("{explanation}");
}
```

`source_of` reports the winning origin for a leaf path (table and unknown
paths return `None`). `explain` also lists every layer that set or removed the
path, and never renders the value: use `value_at` only when the path is not
secret.

## Load the standard layers

```rust
use coconsole_config::Loader;

let merged = Loader::new()
    .defaults(defaults_document)
    .user_file(user_path)       // skipped when absent
    .project_file(project_path) // skipped when absent
    .overrides(override_document)
    .load()?;

// `--config`: the explicit file replaces user, project and environment.
let merged = Loader::new()
    .user_file(user_path)
    .config_file(explicit_path)
    .load()?;
```

`Loader` assembles the conventional precedence and returns the merged view
(with provenance). An absent user or project file is normal and skipped; an
explicit config file must exist. With the `environment` feature, add
`.environment(snapshot, mappings)` before `load`.

## Extract a typed struct

```rust
use coconsole_config::{from_document, from_merged, to_value};

#[derive(serde::Deserialize, serde::Serialize)]
struct Database {
    host: String,
    port: u16,
}

let database: Database = from_document(&document)?;
let neutral = to_value(&database)?;

// From an already-merged configuration:
let database: Database = from_merged(&merged)?;
```

Extraction borrows the document and keeps unknown fields untouched.
`to_value` preserves literal map keys and empty containers; integers that do
not fit `i64` are rejected, never truncated.

## Declare a configuration struct

```rust
use coconsole::Config;
use coconsole_config::{Config, FieldMetadata, ValidationError};

#[derive(Config)]
struct AppConfig {
    #[config(path = "server.port", env = "APP_PORT", default = 8080)]
    port: u16,
    #[secret]
    token: String,
}

let metadata: Vec<FieldMetadata> = AppConfig::field_metadata();
assert!(metadata.iter().any(|field| field.path.as_str() == "token" && field.secret));

let app = AppConfig { port: 8080, token: String::new() };
let errors: Result<(), ValidationError> = app.validate();
```

`#[config(flatten)]` expands a nested `Config` under the field's path and
`default = ...` also generates the struct's `Default` impl. `#[secret]`
classifies the field; it never changes the value.

## Resolve user and project paths

```rust
use coconsole::ApplicationIdentity;
use coconsole_config::PathResolver;

let identity = ApplicationIdentity::try_new("my-app")?;
let resolver = PathResolver::new(identity);

let user = resolver.user_location(None, None);      // Option: None when no root
let project = resolver.project_location(None, None);
```

Precedence is explicit path, then declared path, then convention
(`dirs::config_dir()` for the user layer, the captured working directory for
the project). The resolver touches no filesystem and does no upward search.

## Map environment variables

```rust
// Requires the `environment` feature.
use coconsole_config::{ConfigSource, EnvironmentSource, ProcessEnvironment};

let source = EnvironmentSource::new(
    Box::new(ProcessEnvironment),
    vec![("APP_PORT".to_string(), "server.port".to_string())],
);
let document = source.load()?;
```

Each load takes one fresh snapshot. A mapped variable that is absent is
omitted, an empty one stays an empty string, and a later present mapping for
the same key wins. A consulted non-UTF-8 value is a redacted `NonUtf8Value`
error.

## Validate values

```rust
// Requires the `validation` feature.
use coconsole_config::types;

types::int::check_min(&8080_u16, &1, "server.port")?;
```

A `#[validate(...)]` attribute on a field runs when `validate()` is called;
the rule entry points from `types` and the `Validator` contract are also
usable directly. The `validation` feature exposes `Validator` and `types`
here, while `ValidationError` is always re-exported.

The complete guide (custom validators, collections, cross-field rules, error
handling and command input) is in
[coconsole-validation's how-to](../../coconsole-validation/docs/how-to.md);
the attribute grammar is in the
[coconsole-macros reference](../../coconsole-macros/docs/reference.md#validate-grammar).
