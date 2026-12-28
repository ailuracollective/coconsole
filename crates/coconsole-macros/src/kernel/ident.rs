//! Identifier text helpers.

use syn::{Ident, LitStr};

/// The identifier's text without a raw prefix.
///
/// # Examples
/// ```ignore
/// use kernel::prelude::*;
/// let id: syn::Ident = syn::parse_str("foo").unwrap();
/// assert_eq!(ident_text(&id), "foo");
/// let raw: syn::Ident = syn::parse_str("r#type").unwrap();
/// assert_eq!(ident_text(&raw), "type");
/// ```
pub fn ident_text(ident: &Ident) -> String {
    let raw = ident.to_string();
    raw.strip_prefix("r#").unwrap_or(&raw).to_string()
}

/// The declared identity of `ident` as a string literal (raw prefix stripped).
pub fn declared_name(ident: &Ident) -> LitStr {
    LitStr::new(&ident_text(ident), ident.span())
}
