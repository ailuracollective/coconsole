//! Public-input metadata generation from analyzed inputs.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{Path, Type, spanned::Spanned};

use super::classify::{option_argument, repeatable_element};
use super::{Input, Kind};

/// Generate the canonical `PublicInput` metadata for analyzed inputs.
pub(crate) fn metadata(inputs: &[Input<'_>], facade: &Path) -> TokenStream {
    let entries = inputs.iter().map(|input| metadata_entry(input, facade));
    quote!(&[#(#entries),*])
}

/// Generate the metadata entry for one analyzed input.
pub(crate) fn metadata_entry(input: &Input<'_>, facade: &Path) -> TokenStream {
    let name = &input.name;
    let mut rules = TokenStream::new();
    let kind = match &input.kind {
        Kind::Positional => quote!(#facade::__internal::InputKind::Positional {
            help: ::core::option::Option::None,
            value_shape: ::core::option::Option::None,
        }),
        Kind::Group => {
            let ty = input.ty;
            quote_spanned!(ty.span()=> #facade::__internal::InputKind::Group {
                members: #facade::__internal::ArgumentGroup::<#ty>::inputs(&<#ty>::__COCONSOLE_ARGS),
                help: ::core::option::Option::None,
            })
        }
        Kind::Flag {
            short,
            aliases,
            conflicts,
            requires,
            default,
            switch,
        } => {
            let short = short.as_ref().map_or_else(
                || quote!(::core::option::Option::None),
                |short| quote!(#facade::__internal::ShortFlag::new(#short)),
            );
            let mode = if *switch {
                quote!(Switch)
            } else {
                quote!(Value)
            };
            let repeatable = repeatable_element(input.ty).is_some();
            let required =
                !*switch && option_argument(input.ty).is_none() && default.is_none() && !repeatable;
            if !conflicts.is_empty() || !requires.is_empty() || default.is_some() {
                let default = default.as_ref().map_or_else(
                    || quote!(::core::option::Option::None),
                    |default| quote!(::core::option::Option::Some(#default)),
                );
                rules = quote!(.with_flag_rules(#facade::__internal::FlagRules::new(
                    #default,
                    &[#(#facade::__internal::CommandName::new(#requires)),*],
                    &[#(#facade::__internal::CommandName::new(#conflicts)),*],
                )));
            }
            quote!(#facade::__internal::InputKind::Flag(
                #facade::__internal::FlagSpec::new(
                    #facade::__internal::FlagMode::#mode,
                    #short,
                    &[#(#facade::__internal::CommandName::new(#aliases)),*],
                    #required,
                    #repeatable,
                )
            ))
        }
    };
    let help = input
        .help
        .as_ref()
        .map_or_else(TokenStream::new, |help| quote!(.with_help(#help)));
    let value_kind = value_kind(input.ty, facade);
    quote!(#facade::__internal::PublicInput::new(
        #facade::__internal::CommandName::new(#name),
        #kind,
        #facade::__internal::ValidationRepresentability::None,
    ) #rules #help #value_kind)
}

/// Emits `.with_value_kind(...)` when the parameter type (inside
/// `Option`/`Vec` wrappers) names a recognized primitive; custom
/// types keep the `Custom` default and binder-side parsing.
fn value_kind(ty: &Type, facade: &Path) -> TokenStream {
    let inner = repeatable_element(ty)
        .or_else(|| option_argument(ty))
        .unwrap_or(ty);
    let Type::Path(type_path) = inner else {
        return TokenStream::new();
    };
    if type_path.qself.is_some() {
        return TokenStream::new();
    }
    let Some(segment) = type_path.path.segments.last() else {
        return TokenStream::new();
    };
    let variant = match segment.ident.to_string().as_str() {
        "String" => "String",
        "bool" => "Bool",
        "u8" => "U8",
        "u16" => "U16",
        "u32" => "U32",
        "u64" => "U64",
        "u128" => "U128",
        "usize" => "Usize",
        "i8" => "I8",
        "i16" => "I16",
        "i32" => "I32",
        "i64" => "I64",
        "i128" => "I128",
        "isize" => "Isize",
        "f32" => "F32",
        "f64" => "F64",
        _ => return TokenStream::new(),
    };
    let variant = syn::parse_str::<syn::Ident>(variant).expect("known variant name");
    quote!(.with_value_shape(#facade::__internal::ValueKind::#variant.shape_tag()))
}
