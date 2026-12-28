//! Generates a facade `CommandOutput` implementation for a custom
//! output type.
//!
//! The derive is unconditional (no cargo feature gates it): the
//! expansion is the same in every feature combination. A bare derive
//! is text-only -- `render_text` delegates to the type's `Display`
//! implementation and JSON capability stays `false`, so no serializer
//! enters the dependency graph. The type-level `#[coconsole(json)]`
//! helper opts into JSON capability: the expansion then also delegates
//! `render_json` to the facade's internal serializer (available only
//! under the facade `json` feature, so opting in without that feature
//! fails to compile instead of silently degrading to text). The bound
//! that makes serialization possible is the user's own
//! `serde::Serialize` implementation (typically a serde derive beside
//! this one); field selection, renaming and skipping stay serde's
//! grammar, and this derive adds no field attributes of its own.
//!
//! The facade preserves every `CommandOutput` value automatically, so a
//! derived type is directly returnable from a handler — plain, `Result`,
//! sync or async — with no hand-written preservation glue. The derive
//! computes `CONTAINS_SECRET` from fields whose type is `Secret`; a
//! hand-written implementation with a typed secret must declare it.

use proc_macro2::TokenStream;
use quote::quote_spanned;
use syn::{Data, DeriveInput, Result};

use crate::domain::support;

pub(crate) fn expand(item: DeriveInput) -> Result<TokenStream> {
    let name = &item.ident;
    let json = super::options::OutputOptionsBuilder::new(&item.attrs)
        .build()?
        .json;
    let facade = support::facade_path(name.span())?;
    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
    let render_json = json.then(|| {
        quote_spanned!(name.span() =>
            fn render_json(&self) -> Option<String> {
                #facade::__internal::serialize_json(self)
            }
        )
    });
    let contains_secret = match &item.data {
        Data::Struct(data) => {
            let parts: Vec<_> = data
                .fields
                .iter()
                .filter(|field| crate::domain::signature::last_is(&field.ty, "Secret"))
                .map(|_| quote_spanned!(name.span()=> true))
                .collect();
            if parts.is_empty() {
                quote_spanned!(name.span()=> false)
            } else {
                quote_spanned!(name.span()=> #(#parts)||*)
            }
        }
        _ => quote_spanned!(name.span()=> false),
    };

    // Spanning the expansion at the type name keeps trait-bound
    // diagnostics (a missing `Display` or `Serialize`) on the type the
    // user wrote instead of on generated tokens.
    Ok(quote_spanned!(name.span() =>
        impl #impl_generics #facade::CommandOutput for #name #ty_generics #where_clause {
            const CONTAINS_SECRET: bool = #contains_secret;
            const JSON_CAPABLE: bool = #json;

            fn render_text(&self) -> Option<String> {
                Some(::std::format!("{}", self))
            }

            #render_json
        }
    ))
}
