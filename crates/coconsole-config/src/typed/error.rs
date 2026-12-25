//! The redacted typed-extraction failure.

use std::any::type_name;
use std::fmt;

use serde_core::ser;

/// A typed-extraction failure, rebuilt redacted:
/// it names the retrieval root, the expected type, and the leaf
/// origin when there is one — never the offending value and never
/// upstream engine text.
///
/// `Display` is implemented manually, with this note as its
/// recorded reason (`references/coding-standard.md` §5): the
/// optional origin suffix must render only when present, and
/// keeping the single format site here makes this module the one
/// place an auditor reads to verify redaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeserializeError {
    message: String,
}

impl DeserializeError {
    pub(super) fn type_error<T>(origin: Option<String>) -> Self {
        let where_from = origin.map_or_else(String::new, |origin| format!(" (from {origin})"));
        Self {
            message: format!(
                "configuration value at '<root>' is not a {}{where_from}",
                type_name::<T>()
            ),
        }
    }

    pub(super) fn conversion_error<T>() -> Self {
        Self {
            message: format!(
                "value of type {} could not be converted to the neutral tree",
                type_name::<T>()
            ),
        }
    }

    pub(super) fn serializer_error() -> Self {
        Self {
            message: "value could not be converted to the neutral tree".to_owned(),
        }
    }
}

impl fmt::Display for DeserializeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DeserializeError {}

impl ser::Error for DeserializeError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self {
            message: message.to_string(),
        }
    }
}
