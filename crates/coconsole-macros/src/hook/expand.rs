use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{FnArg, Ident, Item, ItemFn, Type};

use crate::{descriptor, support};

use super::adapter::adapter;
use super::analyze::{activates_hook, analyze};

/// Expands a `#[before]`/`#[after]`/`#[finally]` hook into the preserved fn plus typed descriptor and erased adapter.
pub(crate) fn expand_item(
    args: TokenStream,
    item: Item,
    attribute: &str,
) -> syn::Result<TokenStream> {
    match item {
        Item::Fn(function) => expand(args, function, attribute),
        other => Err(support::unsupported(
            &other,
            &format!("#[{attribute}] requires a hook function"),
        )),
    }
}

fn expand(args: TokenStream, mut function: ItemFn, attribute: &str) -> syn::Result<TokenStream> {
    if let Some(token) = args.into_iter().next() {
        return Err(syn::Error::new(
            token.span(),
            format!("#[{attribute}] does not accept options"),
        ));
    }
    let facade = support::facade_path(function.sig.ident.span())?;
    if let Some(activation) = function
        .attrs
        .iter()
        .find(|attr| activates_hook(attr.path(), &facade))
    {
        return Err(support::unsupported(
            activation,
            "lifecycle hooks may have only one #[before], #[after], #[finally], or #[command] activation",
        ));
    }
    if let Some(activation) =
        support::foreign_activation(&function.attrs, &["before", "after", "finally"], &facade)
    {
        return Err(support::unsupported(
            activation,
            "lifecycle hooks cannot be combined with another declarative attribute",
        ));
    }

    let sig = &function.sig;
    let name = sig.ident.clone();
    let vis = function.vis.clone();
    let (params, output, infallible) = analyze(sig, &facade)?;
    let asynchronous = sig.asyncness.is_some();
    // The preserved function must not carry the marker into Rust: like
    // command input markers, `#[cancellation]` is consumed by expansion.
    for argument in &mut function.sig.inputs {
        if let FnArg::Typed(argument) = argument {
            argument.attrs.retain(|attr| {
                !attr.path().is_ident("context")
                    && crate::signature::InputMarker::from_path(attr.path())
                        != Some(crate::signature::InputMarker::Cancellation)
            });
        }
    }
    let param_types: Vec<&Type> = params.iter().map(|parameter| &parameter.ty).collect();

    let declared = support::declared_name(&name);
    let variant = format_ident!(
        "{}",
        match attribute {
            "before" => "Before",
            "after" => "After",
            "finally" => "Finally",
            _ => unreachable!("hook attributes are before, after, and finally"),
        }
    );
    let kind: syn::Path = syn::parse_quote!(#facade::__internal::HookKind::#variant);
    let metadata: syn::Expr =
        syn::parse_quote!(#facade::__internal::HookMetadata::new(#declared, #kind));
    let method = format_ident!("__typed", span = name.span());
    // Infallible hooks (no return value) keep the
    // typed-descriptor contract by wrapping the plain function in a
    // closure that discards `()` into `Ok(())`.
    let invoker_arg = if infallible {
        let names: Vec<&Ident> = params.iter().map(|parameter| &parameter.name).collect();
        if asynchronous {
            quote!(async |#(#names),*| {
                #name(#(#names),*).await;
                ::core::result::Result::<(), #facade::__internal::CommandError>::Ok(())
            })
        } else {
            quote!(|#(#names),*| {
                #name(#(#names),*);
                ::core::result::Result::<(), #facade::__internal::CommandError>::Ok(())
            })
        }
    } else {
        quote!(#name)
    };
    let typed = descriptor::emit(
        &method,
        &facade,
        &descriptor::DescriptorSpec {
            vis: &vis,
            kind: descriptor::DescriptorKind::Hook,
            metadata_type: &syn::parse_quote!(#facade::__internal::HookMetadata<'static>),
            metadata: &metadata,
            param_types: param_types.clone(),
            output: quote!(#output),
            invoker_arg,
        },
        asynchronous,
    );
    let gates = support::conditional_attrs(&function.attrs)?;
    let adapter = adapter(&params, &facade, &name, &declared, asynchronous, infallible)?;
    let (sync_slot, async_slot) = if asynchronous {
        (quote!(None), quote!(Some(Declaration::__invoke_async)))
    } else {
        (quote!(Some(Declaration::__invoke_sync)), quote!(None))
    };

    let head = quote! {
        /// The typed declaration produced by the lifecycle hook attribute.
        pub const HOOK: #facade::__internal::HookDescriptor<Declaration> =
            #facade::__internal::generated_hook(
                Declaration { _private: () },
                |declaration| *declaration.__typed().meta(),
                #sync_slot,
                #async_slot,
            );
    };
    let body = quote! {
        #[doc(hidden)]
        #typed

        #adapter
    };
    let companion = crate::companion::emit(&vis, &name, &gates, head, body);

    Ok(quote! {
        #function

        #companion
    })
}
