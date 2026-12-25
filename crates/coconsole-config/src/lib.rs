//! Typed configuration for Coconsole applications.
//!
//! Substages land in order. Available now: the
//! declaration contract — the [`Config`] trait and
//! its [`FieldMetadata`], implemented by `#[derive(Config)]`
//! through the facade macro pattern — and the format-neutral
//! source adapter contract: a
//! developer implements [`ConfigSource`] for a configuration
//! format and produces a [`SourceDocument`] — a tree of this
//! crate's own [`Value`] enum stamped with a [`SourceOrigin`] —
//! without the core ever seeing that format's types. Failures
//! are [`ConfigError`]s redacted by construction: they may name
//! the source, a file, an extension, or a line/column, but never
//! a configuration value. Merging those documents is
//! [`merge_layers`].
//!
//! ```rust
//! use coconsole_config::{ConfigSource, TomlFileSource};
//!
//! let source = TomlFileSource::with_label("project", "config.toml");
//! assert_eq!(source.supported_extensions(), ["toml"]);
//! assert!(source.check_extension(source.path()).is_ok());
//! ```
//!
//! The shipped default adapter is [`TomlFileSource`]: it reads
//! one real TOML file, rejects unsupported extensions before
//! parsing (a path without an extension is decided by the TOML
//! parser alone), and converts the document to the neutral tree
//! with keys and tables as written. Typed structs extract from
//! that tree through the approved engine construction:
//! [`from_document`] / [`from_value`] convert the
//! neutral tree to stamped engine values and retrieve through
//! the engine's uniform `try_deserialize`; [`to_value`] uses a
//! small crate-local serializer because the engine serializer
//! splits dotted keys into paths and drops empty containers,
//! both violating the neutral contract. Extraction never
//! mutates the source document, so unknown fields survive
//! loading for the store substages; failures are rebuilt
//! [`DeserializeError`]s naming the retrieval root and expected
//! type (engine error text, which quotes values, is discarded).
//! Merging is implemented: [`merge_layers`] and the
//! [`LayerStack`] precedence helper run layer merging on
//! the same `config` engine behind a
//! stamped-source wrapper owned by this crate, over neutral
//! documents only, returning the merged tree, stamped leaf
//! origins, and per-layer snapshot diffs.
//! Path resolution is also implemented: [`PathResolver`]
//! computes conventional, developer-declared, and explicit
//! user/project locations (with test-time root injection) for
//! the layer sources built later on it. The injectable
//! environment snapshot interface is also available
//! behind the off-by-default `environment` feature — not every
//! application configures from the environment, so it is opt-in,
//! never implicit: through `Environment`, `EnvironmentSnapshot`,
//! and `ProcessEnvironment`, plus the `EnvironmentSource`
//! adapter that produces a [`SourceDocument`] through the same
//! [`ConfigSource`] contract as the file adapters. Later
//! substages build merged-configuration
//! validation; generating
//! the environment mapping from declarations and coercing values,
//! the explicit-override adapter, and the TOML
//! store are not implemented yet. The conformance kit
//! under `tests/`
//! (`tests/conformance.rs` with helpers in `tests/common/mod.rs`)
//! shows external adapter authors how to validate an adapter
//! against the source contract.
//!
//! Validation errors always come from the independent
//! `coconsole-validation` crate through its lightweight
//! `ValidationError`; enabling the `validation` feature turns
//! on its garde-backed validators and re-exports its
//! `Validator`/`types` entry points at this crate's root.
//!
//! This crate never depends on the facade: consumers derive
//! `Config` via the facade re-export, and the generated code
//! names this crate's trait through the consumer's own
//! dependency on `coconsole-config`.

pub mod adapters;
pub mod declaration;
mod document;
mod engine;
#[cfg(feature = "environment")]
pub mod environment;
mod error;
mod loader;
mod merge;
mod origin;
pub mod paths;
mod source;
pub mod typed;
mod value;

/// Canonical validation failure type owned by the independent
/// `coconsole-validation` crate; always re-exported so `Config`
/// and the rest of configuration share one type.
pub use coconsole_validation::ValidationError;

/// Per-type validation entry points and the `Validator` contract,
/// exposed when the garde-backed `validation` feature is on, so
/// generated code can route spelled primitive fields to their
/// subtype validators (`types::int`, `types::float`, ...).
#[cfg(feature = "validation")]
pub use coconsole_validation::{Validator, types};

#[cfg(feature = "environment")]
pub use adapters::environment::EnvironmentSource;
pub use adapters::toml::TomlFileSource;
pub use declaration::{Config, FieldMetadata};
pub use document::SourceDocument;
#[cfg(feature = "environment")]
pub use environment::{Environment, EnvironmentSnapshot, ProcessEnvironment};
pub use error::ConfigError;
pub use loader::{LoadError, Loader};
pub use merge::{
    Explanation, LayerChange, LayerDiff, LayerStack, MergeError, MergedConfiguration, merge_layers,
};
pub use origin::SourceOrigin;
pub use paths::{LocationOrigin, PathResolver, PathSlug, ResolvedLocation};
pub use source::ConfigSource;
pub use typed::{DeserializeError, from_document, from_merged, from_value, to_value};
pub use value::Value;

#[cfg(all(test, feature = "validation"))]
mod validation_reexports {
    use super::{ValidationError, Validator, types};

    struct NonZero;

    impl Validator<u16> for NonZero {
        fn validate(&self, value: &u16, field: &str) -> Result<(), ValidationError> {
            match *value {
                0 => Err(ValidationError::new(field, "must not be zero")),
                _ => Ok(()),
            }
        }
    }

    #[test]
    fn validation_surface_is_reexported_under_the_feature() {
        assert!(types::string::check_min_length(&String::from("ab"), 2, "name").is_ok());
        assert!(NonZero.validate(&2, "n").is_ok());
        let error = NonZero.validate(&0, "n").expect_err("zero rejected");
        assert_eq!(error.field(), "n");
    }
}
