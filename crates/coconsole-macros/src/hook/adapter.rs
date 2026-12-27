//! The erased hook adapter: dependency resolution and invocation.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{Ident, LitStr, Path};

use super::analyze::HookParameter;
use crate::dependency::{WiringParameter, wire_hook_parameters};
use crate::inputs;

/// Generates the erased adapter for one hook. A `#[cancellation]`
/// parameter receives a clone of the adapter's read-only observer argument
/// and bypasses registry resolution and the sync precheck; sync hooks run
/// the sync-handler precheck before any service is constructed.
pub(super) fn adapter(
    params: &[HookParameter],
    facade: &Path,
    handler: &Ident,
    handler_name: &LitStr,
    asynchronous: bool,
    infallible: bool,
) -> syn::Result<TokenStream> {
    let services = inputs::fresh_local("services");
    let cancellation = inputs::fresh_local("cancellation");
    let context = inputs::fresh_local("context");
    let found = inputs::fresh_local("services_found");
    let wired = wire_hook_parameters(
        params.iter().map(
            |HookParameter {
                 name,
                 ty,
                 cancellation,
                 context,
             }| {
                Some(WiringParameter {
                    name,
                    ty,
                    cancellation: *cancellation,
                    cancellation_observer: true,
                    cancellation_from_source: false,
                    context: *context,
                })
            },
        ),
        facade,
        &services,
        &cancellation,
        Some(&context),
        &found,
        asynchronous,
    )?;
    let assertions = wired.assertions;
    let resolutions = wired.resolutions;
    let roots = wired.roots;
    let locals: Vec<TokenStream> = wired.arguments.into_iter().flatten().collect();

    // Infallible hooks return `()`; the call is wrapped so the adapter
    // still yields `Result<(), CommandError>`.
    let call = quote!(#handler(#(#locals),*));
    let ok_unit = quote!(::core::result::Result::<(), #facade::__internal::CommandError>::Ok(()));
    let tail = match (asynchronous, infallible) {
        (true, true) => quote!({ #call.await; #ok_unit }),
        (true, false) => quote!(#call.await),
        (false, true) => quote!({ #call; #ok_unit }),
        (false, false) => call,
    };
    let result = quote! {
        ::core::result::Result<(), #facade::__internal::CommandError>
    };
    if asynchronous {
        return Ok(quote_spanned! {handler.span()=>
            #[doc(hidden)]
            pub fn __invoke_async<'a>(
                #services: ::core::option::Option<&'a #facade::__internal::Registry>,
                #cancellation: #facade::__internal::CancellationObserver,
                #context: &'a #facade::__internal::ExecutionContext,
            ) -> ::core::pin::Pin<::std::boxed::Box<dyn ::core::future::Future<
                Output = #result,
            > + ::core::marker::Send + 'a>> {
                ::std::boxed::Box::pin(async move {
                    #(#assertions)*
                    #(#resolutions)*
                    #tail
                })
            }
        });
    }

    let sync_precheck =
        crate::dependency::sync_precheck(facade, &services, handler_name, &roots, asynchronous);
    Ok(quote_spanned! {handler.span()=>
        #[doc(hidden)]
        pub fn __invoke_sync(
            #services: ::core::option::Option<&#facade::__internal::Registry>,
            #cancellation: #facade::__internal::CancellationObserver,
            #context: &#facade::__internal::ExecutionContext,
        ) -> #result {
            #(#assertions)*
            #sync_precheck
            #(#resolutions)*
            #tail
        }
    })
}
