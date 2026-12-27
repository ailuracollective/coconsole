//! `#[middleware]` expansion: the preserved function plus a companion
//! module with a typed `invoke::<T>` entry.

use proc_macro2::{TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::{FnArg, GenericParam, Ident, Item, ItemFn, ReturnType, Type};

use crate::dependency::{WiringParameter, wire_parameters};
use crate::signature::InputMarker;
use crate::support;

pub(crate) fn expand_item(args: TokenStream, item: Item) -> syn::Result<TokenStream> {
    if let Some(token) = args.into_iter().next() {
        return Err(syn::Error::new(
            token.span(),
            "#[middleware] does not accept options",
        ));
    }
    match item {
        Item::Fn(function) => expand(function),
        other => Err(support::unsupported(
            &other,
            "#[middleware] requires a function",
        )),
    }
}

struct MiddlewareParameter {
    name: Ident,
    ty: Type,
    next: bool,
    cancellation: bool,
    cancellation_observer: bool,
    context: bool,
}

fn expand(mut function: ItemFn) -> syn::Result<TokenStream> {
    let facade = support::facade_path(function.sig.ident.span())?;
    let name = function.sig.ident.clone();
    let vis = function.vis.clone();
    let context = syn::Ident::new("context", name.span());

    // Another declarative attribute would generate a second `mod <name>`.
    if let Some(activation) = function.attrs.iter().find(|attr| {
        support::path_matches(
            attr.path(),
            &["command", "before", "after", "finally", "middleware"],
            &facade,
        )
    }) {
        return Err(support::unsupported(
            activation,
            "middleware cannot be combined with another declarative attribute on the same function",
        ));
    }

    let is_async = function.sig.asyncness.is_some();
    crate::signature::validate_head(
        &function.sig,
        &crate::signature::HeadRules {
            owner: "middleware",
            variadic_first: true,
            check_const: true,
            abi: crate::signature::AbiCheck::BeforeGenerics,
            check_generics: false,
        },
    )?;
    let output = output_parameter(&function.sig)?;
    validate_output(&function.sig, &output)?;

    for input in &function.sig.inputs {
        if let syn::FnArg::Typed(typed) = input {
            support::reject_foreign_param_markers(
                &typed.attrs,
                &["next", "cancellation", "context"],
                "middleware",
            )?;
        }
    }
    let mut params = Vec::new();
    let mut next_seen = false;
    let mut cancellation_seen = false;
    let mut context_seen = false;
    for input in &function.sig.inputs {
        let (input, binding) = crate::signature::named_typed_param(
            input,
            "middleware cannot take a self receiver",
            "use a named middleware parameter without destructuring",
            "use a plain or mutable middleware parameter name",
        )?;
        let mut is_next = false;
        let mut is_cancellation = false;
        let mut cancellation_observer = false;
        let mut is_context = false;
        for attr in &input.attrs {
            if attr.path().is_ident("next") {
                support::require_bare_marker(attr, "use bare #[next]")?;
                if next_seen {
                    return Err(support::unsupported(
                        attr,
                        "declare only one #[next] parameter",
                    ));
                }
                if !next_type_argument(&input.ty, &output, is_async) {
                    return Err(support::unsupported(
                        &input.ty,
                        "the #[next] parameter must be Next<'_, T> for the middleware's type parameter T",
                    ));
                }
                next_seen = true;
                is_next = true;
            } else if attr.path().is_ident("cancellation") {
                support::require_bare_marker(
                    attr,
                    "use bare #[cancellation] for the invocation cancellation token",
                )?;
                if cancellation_seen {
                    return Err(support::unsupported(
                        attr,
                        "declare only one #[cancellation] parameter",
                    ));
                }
                if crate::signature::is_cancellation_token_type(&input.ty) {
                    // writable token (default)
                } else if crate::signature::is_cancellation_observer_type(&input.ty) {
                    cancellation_observer = true;
                } else {
                    let _ = &input.ty;
                    return Err(support::unsupported(
                        &input.ty,
                        "the #[cancellation] middleware parameter must be a CancellationToken or CancellationObserver",
                    ));
                }
                cancellation_seen = true;
                is_cancellation = true;
            } else if attr.path().is_ident("context") {
                support::require_bare_marker(attr, "use bare #[context]")?;
                if context_seen {
                    return Err(support::unsupported(
                        attr,
                        "declare only one #[context] parameter",
                    ));
                }
                if !crate::signature::is_execution_context_type(&input.ty) {
                    return Err(support::unsupported(
                        &input.ty,
                        "the #[context] middleware parameter must be an ExecutionContext",
                    ));
                }
                context_seen = true;
                is_context = true;
            } else if InputMarker::from_path(attr.path()).is_some_and(InputMarker::is_command_input)
            {
                return Err(support::unsupported(
                    attr,
                    "middleware does not accept command input markers; declare only owned parameters",
                ));
            }
        }
        crate::type_check::validate_param_tail(
            input,
            is_input_marker,
            "middleware does not accept command input markers; declare only owned parameters",
            "conditional middleware parameters are not supported",
            "middleware needs an explicit type; opaque, inferred and macro types are unsupported",
            "borrowed middleware parameters are unsupported; use an owned parameter type",
        )?;
        params.push(MiddlewareParameter {
            name: binding.ident.clone(),
            ty: (*input.ty).clone(),
            next: is_next,
            cancellation: is_cancellation,
            cancellation_observer,
            context: is_context,
        });
    }
    if !next_seen {
        return Err(support::unsupported(
            &name,
            "middleware must declare one #[next] parameter",
        ));
    }
    // Only the continuation may mention the output parameter: every other
    // parameter is wired into `invoke`, where it is named `__T`.
    for parameter in params.iter().filter(|parameter| !parameter.next) {
        if mentions_ident(parameter.ty.to_token_stream(), &output) {
            return Err(support::unsupported(
                &parameter.ty,
                "only the #[next] parameter may mention the middleware's type parameter",
            ));
        }
    }

    // Marker attributes are consumed by expansion.
    for argument in &mut function.sig.inputs {
        if let FnArg::Typed(argument) = argument {
            argument.attrs.retain(|attr| {
                !attr.path().is_ident("next")
                    && !attr.path().is_ident("cancellation")
                    && !attr.path().is_ident("context")
            });
        }
    }

    let services = crate::inputs::fresh_local("services");
    let cancellation = crate::inputs::fresh_local("cancellation");
    let found = crate::inputs::fresh_local("services_found");
    let next = crate::inputs::fresh_local("next");
    let wired = wire_parameters(
        params.iter().map(|parameter| {
            (!parameter.next).then_some(WiringParameter {
                name: &parameter.name,
                ty: &parameter.ty,
                cancellation: parameter.cancellation,
                cancellation_observer: parameter.cancellation_observer,
                cancellation_from_source: true,
                context: parameter.context,
            })
        }),
        &facade,
        &services,
        &cancellation,
        Some(&context),
        &found,
        is_async,
    )?;
    let precheck = crate::dependency::sync_precheck(
        &facade,
        &services,
        &support::declared_name(&name),
        &wired.roots,
        is_async,
    );
    let assertions = wired.assertions;
    let resolutions = wired.resolutions;
    let Some(next_index) = params.iter().position(|parameter| parameter.next) else {
        return Err(support::unsupported(
            &name,
            "middleware must declare one #[next] parameter",
        ));
    };
    let mut arguments = wired.arguments;
    let Some(slot) = arguments.get_mut(next_index) else {
        return Err(support::unsupported(
            &name,
            "middleware must declare one #[next] parameter",
        ));
    };
    *slot = Some(quote!(#next));
    let locals: Vec<TokenStream> = arguments.into_iter().flatten().collect();

    let gates = support::conditional_attrs(&function.attrs)?;
    let head = if is_async {
        quote! {
            /// The typed middleware entry consumed by
            /// `#[command(middleware = [...])]`.
            #[doc(hidden)]
            #[allow(unused_variables)]
            pub async fn invoke<__T: 'static>(
                #next: #facade::AsyncNext<'_, __T>,
                #services: ::core::option::Option<&#facade::services::Registry>,
                #cancellation: ::std::sync::Arc<dyn #facade::__internal::CancellationSource>,
                #context: &#facade::__internal::ExecutionContext,
            ) -> #facade::Outcome<__T> {
                #precheck
                #(#assertions)*
                #(#resolutions)*
                super::#name(#(#locals),*).await
            }
        }
    } else {
        quote! {
            /// The typed middleware entry consumed by
            /// `#[command(middleware = [...])]`.
            #[doc(hidden)]
            #[allow(unused_variables)]
            pub fn invoke<__T: 'static>(
                #next: #facade::Next<'_, __T>,
                #services: ::core::option::Option<&#facade::services::Registry>,
                #cancellation: ::std::sync::Arc<dyn #facade::__internal::CancellationSource>,
                #context: &#facade::__internal::ExecutionContext,
            ) -> #facade::Outcome<__T> {
                #precheck
                #(#assertions)*
                #(#resolutions)*
                super::#name(#(#locals),*)
            }
        }
    };

    Ok(quote! {
        #function

        #(#gates)*
        #vis mod #name {
            #head
        }
    })
}

/// The single unbounded type parameter naming the handler output.
fn output_parameter(sig: &syn::Signature) -> syn::Result<Ident> {
    let mut parameters = sig.generics.params.iter();
    let Some(GenericParam::Type(parameter)) = parameters.next() else {
        return Err(support::unsupported(
            &sig.ident,
            "middleware must declare one type parameter for the handler output",
        ));
    };
    if parameters.next().is_some() {
        return Err(support::unsupported(
            &sig.generics,
            "middleware must declare one type parameter for the handler output",
        ));
    }
    if !parameter.bounds.is_empty() || parameter.default.is_some() {
        return Err(support::unsupported(
            parameter,
            "the middleware type parameter must be unbounded",
        ));
    }
    Ok(parameter.ident.clone())
}

/// The return type must be the typed outcome of the output parameter.
fn validate_output(sig: &syn::Signature, output: &Ident) -> syn::Result<()> {
    let ReturnType::Type(_, ty) = &sig.output else {
        return Err(support::unsupported(
            &sig.ident,
            "middleware must return Outcome<T>",
        ));
    };
    if !outcome_of(ty, output) {
        return Err(support::unsupported(
            ty.as_ref(),
            "middleware must return Outcome<T> for its type parameter T",
        ));
    }
    Ok(())
}

fn outcome_of(ty: &Type, output: &Ident) -> bool {
    let Type::Path(type_path) = support::ungroup(ty) else {
        return false;
    };
    if type_path.qself.is_some() {
        return false;
    }
    let Some(segment) = type_path.path.segments.last() else {
        return false;
    };
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return false;
    };
    let mut types = arguments.args.iter().filter_map(|argument| match argument {
        syn::GenericArgument::Type(ty) => Some(ty),
        _ => None,
    });
    let Some(first) = types.next() else {
        return false;
    };
    if !is_output_type(first, output) {
        return false;
    }
    match segment.ident.to_string().as_str() {
        "Outcome" => types.next().is_none(),
        "Result" => {
            matches!(types.next(), Some(error) if crate::signature::final_segment_is(error, "CommandError"))
                && types.next().is_none()
        }
        _ => false,
    }
}

fn next_type_argument(ty: &Type, output: &Ident, is_async: bool) -> bool {
    let Type::Path(type_path) = support::ungroup(ty) else {
        return false;
    };
    if type_path.qself.is_some() {
        return false;
    }
    let Some(segment) = type_path.path.segments.last() else {
        return false;
    };
    let expected = if is_async { "AsyncNext" } else { "Next" };
    if segment.ident != expected {
        return false;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return false;
    };
    let mut types = arguments.args.iter().filter_map(|argument| match argument {
        syn::GenericArgument::Type(ty) => Some(ty),
        _ => None,
    });
    let Some(ty) = types.next() else {
        return false;
    };
    types.next().is_none() && is_output_type(ty, output)
}

fn is_output_type(ty: &Type, output: &Ident) -> bool {
    matches!(
        support::ungroup(ty),
        Type::Path(path) if path.qself.is_none() && path.path.is_ident(output)
    )
}

/// Whether any identifier token of `tokens` (at any group depth) is `ident`.
fn mentions_ident(tokens: TokenStream, ident: &Ident) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(found) => found == *ident,
        TokenTree::Group(group) => mentions_ident(group.stream(), ident),
        _ => false,
    })
}

fn is_input_marker(path: &syn::Path) -> bool {
    InputMarker::from_path(path).is_some_and(InputMarker::is_command_input)
}
