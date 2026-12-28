//! Error type of the macro layer.
//!
//! Every failure a macro builder reports is a [`MacroError`]: the
//! underlying `syn::Error` diagnostic (span + message, ready to
//! become a compile error) wrapped in core's error contract
//! ([`CoreError`]). Builders in this crate use it as their
//! [`Builder`](coconsole_core::Builder) `Error` type;
//! internal `syn` helpers keep returning `syn::Error`, which
//! converts into `MacroError` at the builder boundary and back
//! when a `syn::Result` caller needs it.

use coconsole_core::CoreError;

/// Result alias for macro-layer operations.
pub type MacroResult<T> = std::result::Result<T, MacroError>;

/// A macro expansion failure.
#[derive(Debug)]
pub struct MacroError(syn::Error);

impl std::fmt::Display for MacroError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl std::error::Error for MacroError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

impl CoreError for MacroError {
    fn code(&self) -> &'static str {
        "macros.expansion.error"
    }
}

impl From<syn::Error> for MacroError {
    fn from(error: syn::Error) -> Self {
        Self(error)
    }
}

impl From<MacroError> for syn::Error {
    fn from(error: MacroError) -> Self {
        error.0
    }
}
