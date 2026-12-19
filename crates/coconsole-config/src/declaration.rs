//! Typed configuration declaration contract (07.03, #99).
//!
//! A consumer declares a plain serializable struct and derives
//! [`Config`] (the derive lives in `coconsole-macros` and is
//! re-exported by the facade; this crate owns the trait and the
//! metadata types, never the macro). The generated implementation
//! reports one [`FieldMetadata`] per leaf field, in declaration
//! order, with nested structs flattened under their field prefix.
//! Later substages consume exactly this metadata: environment
//! mapping reads `path`/`env` (07.09), provenance reads `path` and
//! `secret` (07.13), and secret handling reads `secret` (07.21).
//! Loading, merging, and persistence are not part of this contract.

use coconsole_validation::ValidationError;

/// Declaration metadata for one leaf configuration field.
///
/// `path` is the canonical dotted path relative to the root struct
/// (for example `db.host`); nested structs flatten into it. `env`
/// is the exact environment variable name declared with
/// `#[config(env = ...)]`, when present. `secret` records the
/// orthogonal `#[secret]` classification. `has_default` records a
/// per-property `#[config(default = ...)]` declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldMetadata {
    /// Canonical dotted leaf path, relative to the root struct.
    pub path: String,
    /// Exact environment variable name override, when declared.
    pub env: Option<&'static str>,
    /// Whether the field is classified secret via `#[secret]`.
    pub secret: bool,
    /// Whether the field declares a `#[config(default = ...)]` value.
    pub has_default: bool,
}

/// Typed configuration declaration contract.
///
/// Implemented by derivation: `#[derive(Config)]` on a struct with
/// named fields generates this implementation from the field
/// attributes, so consumers write no manual component code. A
/// hand-written `Config` implementation beside the derive is a
/// duplicate implementation error, matching the facade's other
/// derives.
pub trait Config: Sized {
    /// Metadata for every leaf field, in declaration order, with
    /// nested structs flattened under their canonical prefix.
    fn field_metadata() -> Vec<FieldMetadata>;

    /// Runs the validators declared on this struct's fields (and,
    /// for `#[config(flatten)]` fields, the nested struct's own
    /// validators, with failures re-pathed under the prefix).
    ///
    /// The default implementation passes; the derive overrides it
    /// whenever the struct declares validators or flatten fields.
    fn validate(&self) -> Result<(), ValidationError> {
        let _ = self;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, FieldMetadata, ValidationError};

    struct Manual;

    impl Config for Manual {
        fn field_metadata() -> Vec<FieldMetadata> {
            vec![FieldMetadata {
                path: "manual.enabled".to_string(),
                env: Some("MANUAL_ENABLED"),
                secret: true,
                has_default: false,
            }]
        }
    }

    #[test]
    fn default_validate_passes_without_validators() {
        assert!(Manual.validate().is_ok());
    }

    #[test]
    fn validation_error_carries_field_and_message_without_value() {
        let error = ValidationError::new("db.port", "port must not be zero");
        assert_eq!(error.field(), "db.port");
        assert_eq!(error.message(), "port must not be zero");
        assert_eq!(error.to_string(), "db.port: port must not be zero");

        let unfielded = ValidationError::new("", "message only");
        assert_eq!(unfielded.to_string(), "message only");
    }

    #[test]
    fn validation_error_is_a_std_error_without_source() {
        fn assert_error<T: std::error::Error>() {}
        assert_error::<ValidationError>();
        let error = ValidationError::new("db.host", "bad host");
        assert!(std::error::Error::source(&error).is_none());
    }

    #[test]
    fn field_metadata_equality_covers_every_declared_property() {
        let base = FieldMetadata {
            path: "db.host".to_string(),
            env: None,
            secret: false,
            has_default: true,
        };
        assert_eq!(base.clone(), base);
        assert_ne!(
            base,
            FieldMetadata {
                secret: true,
                ..base.clone()
            }
        );
        assert_ne!(
            base,
            FieldMetadata {
                env: Some("DB_HOST"),
                ..base.clone()
            }
        );
    }
}
