//! `#[middleware]` expansion: the preserved function plus a companion
//! module with a typed `invoke::<T>` entry.

use proc_macro2::{TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::{GenericParam, Ident, Item, ItemFn, ReturnType, Type};

use crate::domain::dependency::{WiringParameter, wire_parameters};
use crate::domain::signature::InputMarker;
use crate::domain::support;

pub(crate) fn expand_item(args: TokenStream, item: Item) -> syn::Result<TokenStream> {
    let _options = support::OptionsParser::new()
        .args(args)
        .malformed("#[middleware] does not accept options")
        .build()?;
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

fn expand(function: ItemFn) -> syn::Result<TokenStream> {
    let name = function.sig.ident.clone();
    let context = syn::Ident::new("context", name.span());
    let mut component = crate::components::MiddlewareBuilder::new(function)?;
    let facade = component.facade().clone();

    let is_async = component.function().sig.asyncness.is_some();
    crate::domain::signature::validate_head(
        &component.function().sig,
        &crate::domain::signature::HeadRules::middleware(),
    )?;
    let output = output_parameter(&component.function().sig)?;
    validate_output(&component.function().sig, &output)?;

    component.reject_foreign_inputs(&["next", "cancellation", "context"], "middleware")?;
    let mut params = Vec::new();
    let mut next_seen = false;
    let mut cancellation_seen = false;
    let mut context_seen = false;
    for input in &component.function().sig.inputs {
        let (input, binding) = crate::domain::signature::typed_param(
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
                support::bare_marker(attr, "use bare #[next]")?;
                support::claim_once(&mut next_seen, attr, "declare only one #[next] parameter")?;
                if !next_type_argument(&input.ty, &output, is_async) {
                    return Err(support::unsupported(
                        &input.ty,
                        "the #[next] parameter must be Next<'_, T> for the middleware's type parameter T",
                    ));
                }
                is_next = true;
            } else if attr.path().is_ident("cancellation") {
                support::bare_marker(
                    attr,
                    "use bare #[cancellation] for the invocation cancellation token",
                )?;
                support::claim_once(
                    &mut cancellation_seen,
                    attr,
                    "declare only one #[cancellation] parameter",
                )?;
                if crate::domain::signature::is_cancellation_token_type(&input.ty) {
                    // writable token (default)
                } else if crate::domain::signature::is_cancellation_observer_type(&input.ty) {
                    cancellation_observer = true;
                } else {
                    let _ = &input.ty;
                    return Err(support::unsupported(
                        &input.ty,
                        "the #[cancellation] middleware parameter must be a CancellationToken or CancellationObserver",
                    ));
                }
                is_cancellation = true;
            } else if attr.path().is_ident("context") {
                support::bare_marker(attr, "use bare #[context]")?;
                support::claim_once(
                    &mut context_seen,
                    attr,
                    "declare only one #[context] parameter",
                )?;
                if !crate::domain::signature::is_execution_context_type(&input.ty) {
                    return Err(support::unsupported(
                        &input.ty,
                        "the #[context] middleware parameter must be an ExecutionContext",
                    ));
                }
                is_context = true;
            } else if InputMarker::from_path(attr.path()).is_some_and(InputMarker::is_command_input)
            {
                return Err(support::unsupported(
                    attr,
                    "middleware does not accept command input markers; declare only owned parameters",
                ));
            }
        }
        crate::domain::type_check::validate_param_tail(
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
    support::param_attrs(component.function_mut(), |attr| {
        !attr.path().is_ident("next")
            && !attr.path().is_ident("cancellation")
            && !attr.path().is_ident("context")
    });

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
    let precheck = crate::domain::dependency::sync_precheck(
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

    let component = component.gates()?;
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

    Ok(component.mod_body(head).build())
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
    let Some(segment) = support::last_segment(ty) else {
        return false;
    };
    let Some(arguments) = support::type_arguments(ty) else {
        return false;
    };
    let mut types = arguments.iter().filter_map(|argument| match argument {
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
            matches!(types.next(), Some(error) if crate::domain::signature::last_is(error, "CommandError"))
                && types.next().is_none()
        }
        _ => false,
    }
}

fn next_type_argument(ty: &Type, output: &Ident, is_async: bool) -> bool {
    let Some(segment) = support::last_segment(ty) else {
        return false;
    };
    let expected = if is_async { "AsyncNext" } else { "Next" };
    if segment.ident != expected {
        return false;
    }
    let Some(arguments) = support::type_arguments(ty) else {
        return false;
    };
    let mut types = arguments.iter().filter_map(|argument| match argument {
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
