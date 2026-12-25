//! Generates binding for leaf fields of an explicitly declared argument group.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Result};

use crate::{inputs, signature, support};

pub(crate) fn expand(item: DeriveInput) -> Result<TokenStream> {
    let name = &item.ident;
    let fields = support::named_struct_fields(&item, "Args requires a struct with named fields")?;
    if fields.named.is_empty() {
        return Err(support::unsupported(
            name,
            "Args requires at least one field",
        ));
    }
    if !item.generics.params.is_empty() || item.generics.where_clause.is_some() {
        return Err(support::unsupported(
            &item.generics,
            "generic Args structs are not supported yet",
        ));
    }

    let mut planned_seen = false;
    let fields = fields
        .named
        .iter()
        .map(|field| {
            let (source, marker) = signature::input_marker(&field.attrs, "Args field")?;
            if source == signature::Source::Planned {
                if planned_seen {
                    return Err(support::unsupported(
                        field,
                        "declare only one #[planned] field",
                    ));
                }
                planned_seen = true;
            }
            if matches!(
                source,
                signature::Source::Grouped | signature::Source::Planned
            ) && field
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("validate"))
            {
                return Err(support::unsupported(
                    field,
                    "#[validate] is not supported on argument groups",
                ));
            }
            let field_name = field.ident.as_ref().expect("named field");
            if matches!(
                source,
                signature::Source::Injected
                    | signature::Source::Globals
                    | signature::Source::Cancellation
            ) {
                return Err(support::unsupported(
                    field_name,
                    "Args fields require #[positional], #[option], #[args] or #[planned]",
                ));
            }
            signature::require_explicit_type(&field.ty)?;
            let validators = crate::validate::parse_validate_attribute(&field.attrs, &field.ty)?;
            let secret = signature::parse_secret_attribute(&field.attrs, &source, "Args field")?;
            Ok(signature::Parameter {
                name: field_name,
                ty: &field.ty,
                source,
                marker,
                validators,
                secret,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let items = inputs::collect(&fields)?;
    let facade = support::facade_path(name.span())?;
    let metadata = inputs::metadata(&items, &facade);
    let pos = inputs::fresh_local("pos");
    let flags = inputs::fresh_local("flags");
    let assignments = fields.iter().zip(&items).map(|(field, item)| {
        let name = &field.name;
        // The generated closure already receives mutable borrows, so a
        // nested group binds them directly; leaf binders reborrow.
        let bind = if matches!(item.kind, inputs::Kind::Group) {
            let ty = item.ty;
            quote!(#facade::__internal::ArgumentGroup::<#ty>::bind(
                &<#ty>::__COCONSOLE_ARGS, #pos, #flags
            )?)
        } else {
            inputs::bind_value(item, &facade, &pos, &flags)
        };
        quote!(#name: #bind)
    });
    let parsed_local = inputs::fresh_local("parsed");
    let validation_block = if fields.iter().any(|field| !field.validators.is_empty()) {
        let bindings = fields
            .iter()
            .map(|field| {
                let field_name = field.name;
                crate::validate::Binding {
                    parameter: field,
                    access: quote!(&#parsed_local.#field_name),
                }
            })
            .collect::<Vec<_>>();
        crate::validate::binding_validation_block(&bindings, &facade, &facade, &|other| {
            crate::validate::SiblingAccess {
                access: quote!(&#parsed_local.#other),
                optional: false,
            }
        })
    } else {
        proc_macro2::TokenStream::new()
    };
    let globals = fields.iter().all(|field| field.source == signature::Source::Flag).then(|| quote! {
        /// The generated flag-only declaration for application-wide options.
        pub const GLOBAL_FLAGS: #facade::__internal::GlobalFlags =
            #facade::__internal::generated_globals(Self::__COCONSOLE_ARGS.inputs(), |input| {
                Self::__COCONSOLE_ARGS.bind(&mut ::core::iter::empty(), &mut |name| input.option(name))
                    .map(|value| ::std::boxed::Box::new(value) as ::std::boxed::Box<dyn ::std::any::Any>)
            });
    });
    Ok(quote! {
        impl #name {
            #globals
            #[doc(hidden)]
            pub const __COCONSOLE_ARGS: #facade::__internal::ArgumentGroup<Self> =
                #facade::__internal::generated_args(#metadata, |#pos, #flags| {
                    let #parsed_local = Self { #(#assignments,)* };
                    #validation_block
                    ::core::result::Result::Ok(#parsed_local)
                });
        }
    })
}
