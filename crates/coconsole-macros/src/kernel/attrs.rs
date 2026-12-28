//! Conditional attribute (`cfg`/`cfg_attr`) forwarding helpers.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Meta, Result};

use crate::kernel::parse::parse_options;

/// Forwards only `cfg` and nested `cfg_attr` gates to a generated companion,
/// so a gated declaration removes its companion with it.
pub fn conditional_attrs(attrs: &[Attribute]) -> Result<Vec<TokenStream>> {
    attrs
        .iter()
        .filter_map(|attr| conditional_meta(&attr.meta).transpose())
        .map(|meta| meta.map(|meta| quote!(#[#meta])))
        .collect()
}

fn conditional_meta(meta: &Meta) -> Result<Option<TokenStream>> {
    if meta.path().is_ident("cfg") {
        return Ok(Some(quote!(#meta)));
    }
    let Meta::List(list) = meta else {
        return Ok(None);
    };
    if !list.path.is_ident("cfg_attr") {
        return Ok(None);
    }
    let items = parse_options(list.tokens.clone())?;
    let mut items = items.iter();
    let Some(condition) = items.next() else {
        return Ok(None);
    };
    let nested: Vec<_> = items
        .filter_map(|item| conditional_meta(item).transpose())
        .collect::<Result<_>>()?;
    Ok((!nested.is_empty()).then(|| quote!(cfg_attr(#condition, #(#nested),*))))
}
