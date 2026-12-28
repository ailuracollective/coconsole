//! Struct and module body inspection helpers.

use syn::{Attribute, Error, FnArg, ItemFn, ItemMod};

use crate::kernel::diag::unsupported;

/// Returns the named fields of `item`, or an error at its type name
/// if it is not a named-field struct.
pub fn named_fields<'a>(
    item: &'a syn::DeriveInput,
    message: &str,
) -> syn::Result<&'a syn::FieldsNamed> {
    let syn::Data::Struct(data) = &item.data else {
        return Err(unsupported(&item.ident, message));
    };
    let syn::Fields::Named(fields) = &data.fields else {
        return Err(unsupported(&item.ident, message));
    };
    Ok(fields)
}

/// Extracts the inline body of a module, or an error if the module is
/// not inline.
pub fn inline_items(item_mod: &ItemMod) -> syn::Result<&[syn::Item]> {
    item_mod
        .content
        .as_ref()
        .map(|(_, items)| items.as_slice())
        .ok_or_else(|| {
            Error::new(
                item_mod.ident.span(),
                "container attribute requires an inline module body",
            )
        })
}

/// Retains only the attributes `keep` accepts on each typed parameter
/// of `function` (the preserved item must not carry consumed markers).
pub fn param_attrs(function: &mut ItemFn, mut keep: impl FnMut(&Attribute) -> bool) {
    for argument in &mut function.sig.inputs {
        if let FnArg::Typed(argument) = argument {
            argument.attrs.retain(|attr| keep(attr));
        }
    }
}
