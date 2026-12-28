//! Expands a lifecycle hook into the preserved fn plus its typed
//! descriptor and erased adapter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::{GenericArgument, Ident, Item, ItemFn, LitStr, Path, ReturnType, Type};

use crate::domain::dependency::{WiringParameter, wire_hook_parameters};
use crate::{
    domain::{descriptor, support},
    inputs,
};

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

fn expand(args: TokenStream, function: ItemFn, attribute: &str) -> syn::Result<TokenStream> {
    let _options = support::OptionsParser::new()
        .args(args)
        .malformed(&format!("#[{attribute}] does not accept options"))
        .build()?;
    let mut component = crate::components::HookBuilder::new(function)?;
    let facade = component.facade().clone();

    let sig = &component.function().sig;
    let name = sig.ident.clone();
    let vis = component.function().vis.clone();
    let (params, output, infallible) = analyze(sig, &facade)?;
    let asynchronous = sig.asyncness.is_some();
    // The preserved function must not carry the marker into Rust: like
    // command input markers, `#[cancellation]` is consumed by expansion.
    support::param_attrs(component.function_mut(), |attr| {
        !attr.path().is_ident("context")
            && crate::domain::signature::InputMarker::from_path(attr.path())
                != Some(crate::domain::signature::InputMarker::Cancellation)
    });
    let param_types: Vec<&Type> = params.iter().map(|parameter| &parameter.ty).collect();

    let declared = support::declared_name(&name);
    // The attribute spelling and variant name come from core's
    // `HookKind` (`Display`/`Debug`): the lifecycle kinds live in
    // exactly one place, and this macro only maps between them.
    let hook_kind = support::hook_kinds()
        .into_iter()
        .find(|kind| kind.to_string() == attribute)
        .unwrap_or_else(|| unreachable!("hook attributes are before, after, and finally"));
    let variant = format_ident!("{}", format!("{hook_kind:?}"));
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
    let component = component.gates()?;
    let adapter = generate_adapter(&params, &facade, &name, &declared, asynchronous, infallible)?;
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
    Ok(component.mod_body(head).declaration(body).build())
}

/// One analyzed hook parameter: an owned dependency parameter, the
/// single `#[cancellation]` read-only observer parameter, or the single
/// `#[context]` invocation context.
struct HookParameter {
    name: Ident,
    ty: Type,
    cancellation: bool,
    context: bool,
}

type HookAnalysis = (Vec<HookParameter>, Type, bool);

/// Claims the bare marker `name` on `input` (rejecting non-bare and
/// duplicate uses) and checks its type against `type_ok`; returns
/// whether the marker was present.
fn claim_typed_marker(
    input: &syn::PatType,
    name: &str,
    seen: &mut bool,
    bare_msg: &str,
    duplicate_msg: &str,
    type_ok: fn(&Type) -> bool,
    type_msg: &str,
) -> syn::Result<bool> {
    if support::claim_marker(&input.attrs, name, seen, bare_msg, duplicate_msg)?.is_none() {
        return Ok(false);
    }
    if !type_ok(&input.ty) {
        return Err(support::unsupported(&input.ty, type_msg));
    }
    Ok(true)
}

fn analyze(sig: &syn::Signature, facade: &Path) -> syn::Result<HookAnalysis> {
    crate::domain::signature::validate_head(sig, &crate::domain::signature::HeadRules::hook())?;
    support::reject_foreign_inputs(&sig.inputs, &["cancellation", "context"], "lifecycle hooks")?;
    let mut params = Vec::new();
    let mut cancellation_seen = false;
    let mut context_seen = false;
    for input in &sig.inputs {
        let (input, binding) = crate::domain::signature::typed_param(
            input,
            "lifecycle hooks cannot take a self receiver",
            "use a named hook parameter without destructuring",
            "use a plain or mutable hook parameter name",
        )?;
        let is_cancellation = claim_typed_marker(
            input,
            "cancellation",
            &mut cancellation_seen,
            "use bare #[cancellation] for the invocation cancellation observer",
            "declare only one #[cancellation] parameter",
            crate::domain::signature::is_cancellation_observer_type,
            "the #[cancellation] hook parameter must be a CancellationObserver",
        )?;
        let is_context = claim_typed_marker(
            input,
            "context",
            &mut context_seen,
            "use bare #[context] for the invocation context",
            "declare only one #[context] parameter",
            crate::domain::signature::is_execution_context_type,
            "the #[context] hook parameter must be an ExecutionContext",
        )?;
        crate::domain::type_check::validate_param_tail(
            input,
            is_input_marker,
            "#[option] is not valid on lifecycle hooks",
            "conditional hook parameters are not supported",
            "lifecycle hooks need an explicit type; opaque, inferred and macro types are unsupported",
            "borrowed hook parameters are unsupported; use an owned parameter type",
        )?;
        params.push(HookParameter {
            name: binding.ident.clone(),
            ty: (*input.ty).clone(),
            cancellation: is_cancellation,
            context: is_context,
        });
    }

    // `()`/absent returns are infallible hooks;
    // the typed descriptor still exposes the Result contract.
    let synthesized: Type =
        syn::parse_quote!(::core::result::Result<(), #facade::__internal::CommandError>);
    let (output, infallible) = match &sig.output {
        ReturnType::Default => (synthesized, true),
        ReturnType::Type(_, ty) if is_unit_type(ty) => (synthesized, true),
        ReturnType::Type(_, ty) if is_hook_result(ty) => ((**ty).clone(), false),
        ReturnType::Type(_, ty) => {
            return Err(support::unsupported(
                ty.as_ref(),
                "lifecycle hooks must return Result<(), CommandError>",
            ));
        }
    };
    Ok((params, output, infallible))
}

fn is_input_marker(path: &Path) -> bool {
    crate::domain::signature::InputMarker::from_path(path)
        .is_some_and(crate::domain::signature::InputMarker::is_command_input)
}

fn is_unit_type(ty: &Type) -> bool {
    matches!(support::ungroup(ty), Type::Tuple(tuple) if tuple.elems.is_empty())
}

fn is_hook_result(ty: &Type) -> bool {
    let Some(segment) = support::last_segment(ty) else {
        return false;
    };
    if segment.ident != "Result" {
        return false;
    }
    let Some(args) = support::type_arguments(ty) else {
        return false;
    };
    if args.len() != 2 {
        return false;
    }
    let mut args = args.iter();
    let unit_ok = matches!(
        args.next(),
        Some(GenericArgument::Type(Type::Tuple(tuple))) if tuple.elems.is_empty()
    );
    let error_ok = matches!(
        args.next(),
        Some(GenericArgument::Type(Type::Path(err)))
            if err.qself.is_none()
                && err
                    .path
                    .segments
                    .last()
                    .is_some_and(|last| last.ident == "CommandError")
    );
    unit_ok && error_ok
}

fn generate_adapter(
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

    let sync_precheck = crate::domain::dependency::sync_precheck(
        facade,
        &services,
        handler_name,
        &roots,
        asynchronous,
    );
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

#[cfg(test)]
mod tests {
    use quote::ToTokens as _;
    use syn::{Path, Type};

    use super::{analyze as analyze_hook, is_hook_result, is_unit_type};

    fn facade() -> Path {
        syn::parse_quote!(::coconsole)
    }

    fn run_analyze(source: &str) -> Result<(Vec<String>, String, bool), String> {
        let function: syn::ItemFn = syn::parse_str(source).expect("fixture fn");
        analyze_hook(&function.sig, &facade())
            .map(|(params, output, infallible)| {
                (
                    params
                        .iter()
                        .map(|parameter| {
                            if parameter.cancellation {
                                format!("{}:cancellation", parameter.name)
                            } else if parameter.context {
                                format!("{}:context", parameter.name)
                            } else {
                                parameter.name.to_string()
                            }
                        })
                        .collect(),
                    output.to_token_stream().to_string(),
                    infallible,
                )
            })
            .map_err(|error| error.to_string())
    }

    fn analyze_err(source: &str) -> String {
        match run_analyze(source) {
            Ok(_) => panic!("expected rejection for {source}"),
            Err(error) => error,
        }
    }

    #[test]
    fn analyze_classifies_params_and_returns() {
        let (params, output, infallible) = run_analyze("fn hook() {}").expect("bare hook");
        assert!(params.is_empty());
        assert!(output.contains("CommandError"), "{output}");
        assert!(infallible);

        let (params, _, infallible) = run_analyze("fn hook() -> () {}").expect("unit hook");
        assert!(params.is_empty());
        assert!(infallible);

        let (params, output, infallible) =
            run_analyze("fn hook(token: Config) -> Result<(), CommandError> {}")
                .expect("result hook");
        assert_eq!(params, ["token"]);
        assert!(output.contains("CommandError"), "{output}");
        assert!(!infallible);

        let (params, _, infallible) =
            run_analyze("fn hook(#[cancellation] token: CancellationObserver, config: Config) {}")
                .expect("cancellation hook");
        assert_eq!(params, ["token:cancellation", "config"]);
        assert!(infallible);

        let (params, _, infallible) =
            run_analyze("fn hook(#[context] context: ExecutionContext, config: Config) {}")
                .expect("context hook");
        assert_eq!(params, ["context:context", "config"]);
        assert!(infallible);
    }

    #[test]
    fn analyze_rejections() {
        let cases: &[(&str, &str)] = &[
            (
                "fn hook() -> u8 {}",
                "lifecycle hooks must return Result<(), CommandError>",
            ),
            ("unsafe fn hook() {}", "lifecycle hooks cannot be unsafe"),
            (
                "const fn hook() {}",
                "lifecycle hooks cannot be const functions",
            ),
            (
                "extern \"C\" fn hook() {}",
                "lifecycle hooks cannot declare an explicit ABI",
            ),
            (
                "fn hook<T>() {}",
                "lifecycle hooks cannot declare generic parameters",
            ),
            (
                "fn hook() where u32: Sized {}",
                "lifecycle hooks cannot have a where clause",
            ),
            (
                "fn hook(x: &u32) {}",
                "borrowed hook parameters are unsupported; use an owned parameter type",
            ),
            (
                "fn hook(#[option] x: u32) {}",
                "#[option] is not valid on lifecycle hooks",
            ),
            (
                "fn hook(#[planned] auth: u32) {}",
                "#[planned] is not valid on lifecycle hooks",
            ),
            (
                "fn hook(#[cfg(feature = \"x\")] x: u32) {}",
                "conditional hook parameters are not supported",
            ),
            (
                "fn hook(#[cancellation] token: u32) {}",
                "the #[cancellation] hook parameter must be a CancellationObserver",
            ),
            (
                "fn hook(#[cancellation] token: CancellationToken) {}",
                "the #[cancellation] hook parameter must be a CancellationObserver",
            ),
            (
                "fn hook(#[cancellation] a: CancellationObserver, #[cancellation] b: CancellationObserver) {}",
                "declare only one #[cancellation] parameter",
            ),
            (
                "fn hook(#[cancellation(x)] token: CancellationObserver) {}",
                "use bare #[cancellation] for the invocation cancellation observer",
            ),
            (
                "fn hook(#[context] context: u32) {}",
                "the #[context] hook parameter must be an ExecutionContext",
            ),
            (
                "fn hook(#[context] a: ExecutionContext, #[context] b: ExecutionContext) {}",
                "declare only one #[context] parameter",
            ),
            (
                "fn hook(#[context(x)] context: ExecutionContext) {}",
                "use bare #[context] for the invocation context",
            ),
            (
                "fn hook(x: impl Sized) {}",
                "lifecycle hooks need an explicit type; opaque, inferred and macro types are unsupported",
            ),
        ];
        for (source, expected) in cases {
            let err = analyze_err(source);
            assert!(err.contains(expected), "{source}: {err}");
        }
    }

    #[test]
    fn hook_result_accepts_any_result_spelling() {
        // Deliberately broader than service `result_parts`: any path
        // whose last segment is `Result` with `()` + a `CommandError`
        // last segment. Pinning it keeps the two from being merged.
        for source in [
            "Result<(), CommandError>",
            "std::result::Result<(), CommandError>",
            "my::Result<(), CommandError>",
            "Result<(), crate::CommandError>",
        ] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert!(is_hook_result(&ty), "{source}");
        }
        for source in [
            "Result<u8, CommandError>",
            "Result<(), String>",
            "Result<()>",
            "Result<(), OtherError>",
            "u32",
        ] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert!(!is_hook_result(&ty), "{source}");
        }
    }

    #[test]
    fn unit_type_ungroups_parens() {
        for (source, expected) in [
            ("()", true),
            ("(())", true),
            ("(u32,)", false),
            ("u32", false),
        ] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert_eq!(is_unit_type(&ty), expected, "{source}");
        }
    }
}
