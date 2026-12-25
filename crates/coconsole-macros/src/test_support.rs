//! Shared helpers for this crate's unit tests.

use syn::Type;

/// Parses a fixture type from its source spelling.
pub(crate) fn ty(source: &str) -> Type {
    syn::parse_str(source).expect("fixture type")
}
