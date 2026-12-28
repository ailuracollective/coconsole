//! Public-input metadata generation from analyzed inputs.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{Path, Type, spanned::Spanned};

use super::{Input, Kind};
use crate::domain::type_shapes::{option_argument, repeatable_element};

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
    let secret = input.secret.then(|| quote!(.with_secret(true)));
    let validation = if input.has_validators {
        quote!(#facade::__internal::ValidationRepresentability::CustomUnrepresentable)
    } else {
        quote!(#facade::__internal::ValidationRepresentability::None)
    };
    quote!(#facade::__internal::PublicInput::new(
        #facade::__internal::CommandName::new(#name),
        #kind,
        #validation,
    ) #rules #help #value_kind #secret)
}

/// Emits `.with_value_shape_opt(...)`, letting the facade resolve the
/// parameter type (inside `Option`/`Vec` wrappers) against the core tag
/// vocabulary; unknown types resolve to `None` and keep binder-side
/// parsing.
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
    let spelling = segment.ident.to_string();
    quote!(.with_value_shape_opt(#facade::__internal::ValueKind::tag_for_type_name(#spelling)))
}
