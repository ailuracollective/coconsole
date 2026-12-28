//! Code generation helpers: fresh locals and crate path resolution.

use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::Span;
use quote::{format_ident, quote_spanned};
use syn::{Error, Ident, Path, Result};

/// Fresh `__<prefix>_<name>` local at mixed site, so generated locals cannot
/// capture or collide with user identifiers. `prefix` should be the name of
/// the project/crate that owns the macro (for example `macro`), instead of the
/// generic `macro` word.
///
/// # Examples
/// ```ignore
/// use kernel::prelude::*;
/// let id = fresh_local("macro", "value");
/// assert_eq!(id.to_string(), "__macro_value");
/// ```
pub fn fresh_local(prefix: &str, name: &str) -> Ident {
    let sanitize = |s: &str| -> String {
        let mut out = String::new();
        for c in s.chars() {
            if c.is_ascii_alphanumeric() || c == '_' {
                out.push(c);
            } else {
                out.push('_');
            }
        }
        if out.is_empty() || out.chars().next().unwrap().is_ascii_digit() {
            out = format!("_{}", out);
        }
        out
    };
    let prefix = sanitize(prefix);
    let name = sanitize(name);
    format_ident!("__{prefix}_{name}", span = Span::mixed_site())
}

/// Resolves a consumer crate's Cargo alias and generates an absolute extern path.
pub fn crate_path(package: &str, span: Span) -> Result<Path> {
    let found = crate_name(package)
        .map_err(|error| Error::new(span, format!("cannot resolve the crate: {error}")))?;

    match found {
        FoundCrate::Itself => Ok(syn::parse_quote_spanned!(span=> crate)),
        FoundCrate::Name(name) => {
            let normalized = name.replace('-', "_");
            let mut alias = syn::parse_str::<Ident>(&normalized)
                .or_else(|_| syn::parse_str::<Ident>(&format!("r#{}", normalized)))
                .map_err(|_| Error::new(span, format!("invalid {package} Cargo alias: {name}")))?;
            alias.set_span(span);
            syn::parse2(quote_spanned!(span=> ::#alias))
        }
    }
}
