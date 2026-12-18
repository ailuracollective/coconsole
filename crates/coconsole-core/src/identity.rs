//! Application identity contracts: the validated invocation identity shared
//! by the facade and configuration path resolution.

use thiserror::Error;

use crate::metadata::is_cli_token;

/// An application invocation name rejected at validation, carrying the
/// rejected name for diagnostics.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("invalid application name {name:?}: expected a single non-option token")]
pub struct InvalidApplicationName {
    /// The rejected name as supplied.
    name: String,
}

impl InvalidApplicationName {
    /// The rejected name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Stable identity carried from application composition into invocation.
///
/// Only constructible validated: the name is a nonempty CLI token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApplicationIdentity {
    /// The user-facing invocation name.
    name: String,
}

impl ApplicationIdentity {
    /// Creates an identity after validating that `name` is a nonempty
    /// CLI token (not an option, no whitespace or control characters).
    ///
    /// # Errors
    ///
    /// Returns [`InvalidApplicationName`] when the name is empty, starts
    /// with `-`, or contains whitespace or control characters.
    pub fn try_new(name: impl Into<String>) -> Result<Self, InvalidApplicationName> {
        let name = name.into();
        if is_cli_token(&name) {
            Ok(Self { name })
        } else {
            Err(InvalidApplicationName { name })
        }
    }

    /// The application name used as its user-facing invocation identity.
    pub fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(test)]
mod tests {
    use super::ApplicationIdentity;

    #[test]
    fn identity_rejects_non_cli_tokens_and_retains_the_rejected_name() {
        for invalid in ["", "-flag", "two words", "tab\tname"] {
            let error = ApplicationIdentity::try_new(invalid).expect_err("invalid name");
            assert_eq!(error.name(), invalid);
            assert!(error.to_string().contains("invalid application name"));
        }
        assert_eq!(
            ApplicationIdentity::try_new("valid-name")
                .expect("valid name")
                .name(),
            "valid-name"
        );
    }
}
