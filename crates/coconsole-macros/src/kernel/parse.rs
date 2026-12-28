//! Attribute-option parsing helpers.

use quote::ToTokens;
use syn::{Attribute, Error, Meta, MetaList, Result, Token, parse::Parser, punctuated::Punctuated};

use crate::kernel::diag::unsupported;

/// Parses comma-separated Rust metadata without assigning command semantics.
pub fn parse_options(input: proc_macro2::TokenStream) -> Result<Punctuated<Meta, Token![,]>> {
    Punctuated::parse_terminated.parse2(input)
}

/// Shared core for list-shaped markers: parses `list`'s options,
/// remapping malformed-token errors to `malformed` when given, and
/// rejecting an empty list at `empty`'s span with its message.
fn parse_list(
    list: &MetaList,
    malformed: Option<&str>,
    empty: Option<(&impl ToTokens, &str)>,
) -> Result<Punctuated<Meta, Token![,]>> {
    let parsed = parse_options(list.tokens.clone());
    let parsed = match malformed {
        Some(message) => parsed.map_err(|error| Error::new(error.span(), message)),
        None => parsed,
    }?;
    if parsed.is_empty()
        && let Some((span, message)) = empty
    {
        return Err(unsupported(span, message));
    }
    Ok(parsed)
}

/// Parses one marker's options: a bare marker yields `None`, a list
/// yields its options, and a name-value marker is rejected with `usage`.
/// A malformed list reports `malformed` at the parser's span.
pub fn marker_options(
    marker: &Attribute,
    usage: &str,
    malformed: &str,
) -> Result<Option<Punctuated<Meta, Token![,]>>> {
    match &marker.meta {
        Meta::Path(_) => Ok(None),
        Meta::List(list) => Ok(Some(parse_list(
            list,
            Some(malformed),
            Some((list, "empty marker list; use the bare attribute")),
        )?)),
        Meta::NameValue(_) => Err(unsupported(marker, usage)),
    }
}

/// Parses one `#[name(...)]` attribute's options, requiring a list with
/// at least one option. `usage` is the suggested spelling shown in the
/// diagnostic, for example `#[config(...)]`.
pub fn list_options(
    attr: &Attribute,
    name: &str,
    usage: &str,
) -> Result<Punctuated<Meta, Token![,]>> {
    let required = format!("{name} attribute needs an option; use {usage}");
    let Meta::List(list) = &attr.meta else {
        return Err(unsupported(&attr.meta, &required));
    };
    parse_list(list, None, Some((&attr.meta, &required)))
}
