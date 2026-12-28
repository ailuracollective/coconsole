//! Generated sync/async adapters invoking handlers from bound inputs.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, Path, Result};

use super::{Input, Kind, fresh_local, has_group};
use crate::domain::dependency::{WiringParameter, wire_parameters};
use crate::domain::signature;
use crate::domain::support;

/// Sync invocation adapter; empty for async handlers.
pub(crate) fn sync_adapter(
    inputs: &[Input<'_>],
    analysis: &signature::Analysis<'_>,
    facade: &Path,
    handler: &Ident,
    middlewares: &[Path],
) -> Result<TokenStream> {
    if analysis.mode != signature::Mode::Sync {
        return Ok(TokenStream::new());
    }
    adapter_impl(inputs, analysis, facade, handler, middlewares, false)
}

/// Async invocation adapter; empty for sync handlers.
pub(crate) fn async_adapter(
    inputs: &[Input<'_>],
    analysis: &signature::Analysis<'_>,
    facade: &Path,
    handler: &Ident,
    middlewares: &[Path],
) -> Result<TokenStream> {
    if analysis.mode != signature::Mode::Async {
        return Ok(TokenStream::new());
    }
    adapter_impl(inputs, analysis, facade, handler, middlewares, true)
}

/// Generate the invocation adapter body for one execution mode.
fn adapter_impl(
    inputs: &[Input<'_>],
    analysis: &signature::Analysis<'_>,
    facade: &Path,
    handler: &Ident,
    middlewares: &[Path],
    asynchronous: bool,
) -> Result<TokenStream> {
    let context = syn::Ident::new("context", handler.span());
    let services = fresh_local("services");
    let cancellation = fresh_local("cancellation");
    let found = fresh_local("services_found");
    let wired = wire_parameters(
        analysis
            .parameters
            .iter()
            .map(|parameter| match parameter.source {
                signature::Source::Injected => Some(WiringParameter {
                    name: parameter.name,
                    ty: parameter.ty,
                    cancellation: false,
                    cancellation_observer: false,
                    cancellation_from_source: false,
                    context: false,
                }),
                _ => None,
            }),
        facade,
        &services,
        &cancellation,
        None,
        &found,
        asynchronous,
    )?;
    let assertions = wired.assertions;
    let resolutions = wired.resolutions;
    let injected_locals = wired.arguments;
    let handler_roots = wired.roots;

    let input = fresh_local(if inputs.is_empty() {
        "_invocation"
    } else {
        "invocation"
    });
    let arguments = inputs
        .iter()
        .enumerate()
        .map(|(index, _)| fresh_local(&format!("arg_{index}")))
        .collect::<Vec<_>>();
    let bind = cli_bind(inputs, handler, &input, &arguments);

    // Direct-parameter validation (`#[validate(...)]` on #[positional]/#[option]
    // parameters) runs after binding, before services resolve or the
    // handler is invoked. Grouped inputs validate inside their Args
    // bind, so they carry no direct validators here.
    let direct_parameters: Vec<&signature::Parameter<'_>> = analysis
        .parameters
        .iter()
        .filter(|parameter| {
            matches!(
                parameter.source,
                signature::Source::Positional
                    | signature::Source::Flag
                    | signature::Source::Grouped
            )
        })
        .collect();
    let validation_block = if direct_parameters
        .iter()
        .any(|parameter| !parameter.validators.is_empty())
    {
        let bindings = direct_parameters
            .iter()
            .zip(&arguments)
            .map(|(parameter, local)| crate::validate::Binding {
                name: parameter.name,
                ty: parameter.ty,
                validators: &parameter.validators,
                access: quote!(&#local),
            })
            .collect::<Vec<_>>();
        crate::validate::binding_validation_block(&bindings, facade, facade, &|other| {
            crate::validate::SiblingAccess {
                access: quote!(&#other),
                optional: false,
            }
        })
    } else {
        TokenStream::new()
    };

    let wants_globals = analysis
        .parameters
        .iter()
        .any(|p| p.source == signature::Source::Globals);
    let globals = fresh_local(if wants_globals { "globals" } else { "_globals" });
    let globals_value = fresh_local("globals_value");
    let globals_result = fresh_local("globals_result");
    let globals_opt = fresh_local("globals_opt");
    let globals_param = analysis
        .parameters
        .iter()
        .find(|p| p.source == signature::Source::Globals);
    let output_mode = fresh_local("output_mode");
    let globals_stmt = match globals_param {
        Some(parameter) => {
            let ty = parameter.ty;
            quote! {
                let #globals_value = #facade::__internal::take_globals::<#ty>(#globals)?;
            }
        }
        None => TokenStream::new(),
    };
    let mut locals = arguments.iter();
    let handler_arguments = analysis
        .parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| match parameter.source {
            signature::Source::Globals => quote!(#globals_value),
            signature::Source::Cancellation => {
                quote!(#facade::__internal::CancellationToken::from_source(#cancellation.clone()))
            }
            signature::Source::Injected => {
                let local = injected_locals[index]
                    .as_ref()
                    .expect("injected parameter local");
                quote!(#local)
            }
            _ => {
                let local = locals.next().expect("local CLI input");
                quote!(#local)
            }
        })
        .collect::<Vec<_>>();

    let handler_name = support::declared_name(handler);
    let sync_precheck = crate::domain::dependency::sync_precheck(
        facade,
        &services,
        &handler_name,
        &handler_roots,
        asynchronous,
    );

    if asynchronous {
        // Opted-in globals are bound before the `Send` future captures them:
        // the boxed value is not `Send`. A failed downcast reports at binding.
        let globals_prebound = if wants_globals {
            let ty = globals_param.expect("globals parameter").ty;
            quote! {
                let #globals_result =
                    #facade::__internal::take_globals::<#ty>(::core::mem::take(&mut #globals_opt));
            }
        } else {
            TokenStream::new()
        };
        let globals_unpack = if wants_globals {
            quote! {
                let #globals_value = match #globals_result {
                    ::core::result::Result::Ok(value) => value,
                    ::core::result::Result::Err(error) => return ::core::result::Result::Err(error),
                };
            }
        } else {
            TokenStream::new()
        };
        // Async middleware chain: outermost first, innermost awaits the
        // handler. Each level awaits its invoke.
        let chained = if middlewares.is_empty() {
            quote!(::core::result::Result::Ok(#handler(#(#handler_arguments),*).await))
        } else {
            middlewares.iter().rev().enumerate().fold(
                quote!(::core::result::Result::Ok(#handler(#(#handler_arguments),*).await)),
                |inner, (index, middleware)| {
                    let token = fresh_local(&format!("middleware_cancellation_{index}"));
                    quote! {
                        {
                            let #token = #cancellation.clone();
                            #middleware::invoke(
                                #facade::AsyncNext::new(#input, move |_input| ::std::boxed::Box::pin(async move { #inner })),
                                #services,
                                #token,
                                #context,
                            ).await
                        }
                    }
                },
            )
        };
        return Ok(quote! {
            #[doc(hidden)]
            #[allow(unused_variables)]
            fn __invoke_async<'a>(
                #input: &'a #facade::__internal::Invocation,
                #globals: ::core::option::Option<::std::boxed::Box<dyn ::std::any::Any>>,
                #services: ::core::option::Option<&'a #facade::__internal::Registry>,
                #cancellation: ::std::sync::Arc<dyn #facade::__internal::CancellationSource>,
                #context: &'a #facade::__internal::ExecutionContext,
                #output_mode: #facade::__internal::OutputMode,
            ) -> ::core::pin::Pin<::std::boxed::Box<dyn ::core::future::Future<Output = ::core::result::Result<::std::boxed::Box<dyn ::core::any::Any>, #facade::__internal::CommandError>> + ::core::marker::Send + 'a>> {
                let mut #globals_opt = #globals;
                #globals_prebound
                ::std::boxed::Box::pin(async move {
                    #(#assertions)*
                    #facade::__internal::invoke_native_async_with_mode(#output_mode, || async move {
                        #(#bind)*
                        #globals_unpack
                        #validation_block
                        #(#resolutions)*
                        #chained
                    }).await
                })
            }
        });
    }

    // Middleware composes at compile time, outermost first. The innermost
    // call is the handler itself, so `Outcome<T>` is the handler's own type.
    // Each level clones the token before its `move` closure captures it.
    let chained = middlewares.iter().rev().enumerate().fold(
        quote!(::core::result::Result::Ok(#handler(#(#handler_arguments),*))),
        |inner, (index, middleware)| {
            let token = fresh_local(&format!("middleware_cancellation_{index}"));
            quote! {
                {
                    let #token = #cancellation.clone();
                    #middleware::invoke(
                        #facade::Next::new(#input, move |#input| #inner),
                        #services,
                        #token,
                        #context,
                    )
                }
            }
        },
    );

    Ok(quote! {
        #[doc(hidden)]
        #[allow(unused_variables)]
        fn __invoke_sync(
            #input: &#facade::__internal::Invocation,
            #globals: ::core::option::Option<::std::boxed::Box<dyn ::std::any::Any>>,
            #services: ::core::option::Option<&#facade::__internal::Registry>,
            #cancellation: ::std::sync::Arc<dyn #facade::__internal::CancellationSource>,
            #context: &#facade::__internal::ExecutionContext,
            #output_mode: #facade::__internal::OutputMode,
        ) -> ::core::result::Result<
            ::std::boxed::Box<dyn ::std::any::Any>,
            #facade::__internal::CommandError,
        > {
            #(#assertions)*
            #facade::__internal::invoke_native_with_mode(#output_mode, || {
                #(#bind)*
                #globals_stmt
                #validation_block
                #sync_precheck
                #(#resolutions)*
                #chained
            })
        }
    })
}

/// Binds CLI inputs through the handler's generated parsers (group
/// inputs go through the single `__parse_inputs` entry).
fn cli_bind(
    inputs: &[Input<'_>],
    handler: &Ident,
    input: &Ident,
    arguments: &[Ident],
) -> Vec<TokenStream> {
    let mut bind = Vec::new();
    if has_group(inputs) {
        bind.push(quote! {
            let (#(#arguments,)*) = #handler::COMMAND.__parse_inputs(
                #input.positionals(), |name| #input.option(name),
            )?;
        });
    } else {
        let positionals = inputs
            .iter()
            .zip(arguments)
            .filter_map(|(input, arg)| matches!(input.kind, Kind::Positional).then_some(arg))
            .collect::<Vec<_>>();
        let flags = inputs
            .iter()
            .zip(arguments)
            .filter_map(|(input, arg)| matches!(input.kind, Kind::Flag { .. }).then_some(arg))
            .collect::<Vec<_>>();
        if !positionals.is_empty() {
            bind.push(quote! {
            let (#(#positionals,)*) = #handler::COMMAND.__parse_positionals(#input.positionals())?;
        });
        }
        if !flags.is_empty() {
            bind.push(quote! {
                let (#(#flags,)*) = #handler::COMMAND.__parse_flags(|name| #input.option(name))?;
            });
        }
    }
    bind
}
