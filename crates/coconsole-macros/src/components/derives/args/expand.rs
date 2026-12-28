//! Generates binding for leaf fields of an explicitly declared argument group.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Result};

use crate::{
    domain::{signature, support},
    inputs,
};

pub(crate) fn expand(item: DeriveInput) -> Result<TokenStream> {
    let name = &item.ident;
    let parameters = super::options::Options::parse(&item)?.parameters;
    let items = inputs::collect(&parameters)?;
    let facade = support::facade_path(name.span())?;
    let metadata = inputs::metadata(&items, &facade);
    let pos = inputs::fresh_local("pos");
    let flags = inputs::fresh_local("flags");
    let assignments = parameters.iter().zip(&items).map(|(field, item)| {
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
    let validation_block = if parameters.iter().any(|field| !field.validators.is_empty()) {
        let bindings = parameters
            .iter()
            .map(|field| {
                let field_name = field.name;
                crate::validate::Binding {
                    name: field_name,
                    ty: field.ty,
                    validators: &field.validators,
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
    let globals = parameters.iter().all(|field| field.source == signature::Source::Flag).then(|| quote! {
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
