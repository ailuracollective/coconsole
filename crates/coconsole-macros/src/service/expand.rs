use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{ItemFn, Result, ReturnType};

use crate::support;
use crate::type_check::require_explicit_type;

use super::bindings::{bind_entries, parse_bindings};
use super::descriptor::{dep_assertions, dep_entries};
use super::invoker::{erased_wrapper_name, select_invocation};
use super::params::{collect_deps, strip_markers};
use super::result_type::{result_error_type, result_success_type};

/// Expands a `#[service]`/`#[singleton]` constructor into the preserved fn, invoker wrappers, and generated descriptor (plus trait bindings for `#[singleton(bind(...))]`).
pub(crate) fn expand(
    args: TokenStream,
    function: ItemFn,
    lifetime: TokenStream,
    attribute: &str,
) -> Result<TokenStream> {
    expand_with_module_items(args, function, lifetime, attribute, TokenStream::new())
}

/// Expands a service constructor and appends `extra_module_items` to its
/// companion module (the testing declarations use this for their
/// registration helper).
pub(crate) fn expand_with_module_items(
    args: TokenStream,
    mut function: ItemFn,
    lifetime: TokenStream,
    attribute: &str,
    extra_module_items: TokenStream,
) -> Result<TokenStream> {
    let bindings = parse_bindings(args, &function, attribute)?;
    let name = function.sig.ident.clone();
    let facade = support::facade_path(name.span())?;

    if let Some(activation) = function
        .attrs
        .iter()
        .find(|attr| support::attribute_matches(attr, &["service", "singleton"], &facade))
    {
        return Err(support::unsupported(
            activation,
            "service constructors may have only one #[service] or #[singleton] activation",
        ));
    }
    if let Some(activation) =
        support::foreign_activation(&function.attrs, &["service", "singleton"], &facade)
    {
        return Err(support::unsupported(
            activation,
            "service constructors cannot be combined with another declarative attribute",
        ));
    }
    for input in &function.sig.inputs {
        if let syn::FnArg::Typed(typed) = input {
            support::reject_foreign_param_markers(
                &typed.attrs,
                &["inject"],
                "service constructors",
            )?;
        }
    }

    let vis = function.vis.clone();
    let sig = &function.sig;

    crate::signature::validate_head(
        sig,
        &crate::signature::HeadRules {
            owner: "service constructors",
            variadic_first: false,
            check_const: false,
            abi: crate::signature::AbiCheck::AfterVariadic,
            check_generics: true,
        },
    )?;

    let deps = collect_deps(sig)?;

    let output = match &sig.output {
        ReturnType::Default => syn::parse_quote!(()),
        ReturnType::Type(_, ty) => {
            require_explicit_type(
                ty,
                "service constructors need an explicit type; opaque, inferred and macro types are unsupported",
            )?;
            (**ty).clone()
        }
    };
    let service_identity_ty = result_success_type(&output).unwrap_or_else(|| output.clone());

    let service_name = support::declared_name(&name);
    let gates = support::conditional_attrs(&function.attrs)?;

    let dep_entries = dep_entries(&deps, &facade);
    let dep_assertions = dep_assertions(&deps);

    let mode = if sig.asyncness.is_some() {
        quote!(#facade::__internal::ConstructorMode::Async)
    } else {
        quote!(#facade::__internal::ConstructorMode::Sync)
    };

    let hidden = format_ident!(
        "__COCONSOLE_SERVICE_DESCRIPTOR_{}",
        crate::support::ident_text(&name),
        span = name.span()
    );

    let asynchronous = sig.asyncness.is_some();
    let error_ty = result_error_type(&output)
        .unwrap_or_else(|| syn::parse_quote!(::core::convert::Infallible));
    let wrapper = format_ident!(
        "__coconsole_service_invoke_{}",
        crate::support::ident_text(&name),
        span = name.span()
    );
    let erased_wrapper = erased_wrapper_name(&name);
    let registry = format_ident!("__coconsole_services", span = name.span());
    let await_suffix = if asynchronous {
        quote!(.await)
    } else {
        TokenStream::new()
    };

    let (invocation_ty, invocation_value, helper, erased_attach) = select_invocation(
        asynchronous,
        &name,
        &deps,
        &facade,
        &gates,
        &output,
        &service_identity_ty,
        &error_ty,
        &wrapper,
        &erased_wrapper,
        &registry,
        &await_suffix,
    );

    let bind = bind_entries(
        &bindings,
        &facade,
        &service_identity_ty,
        &invocation_ty,
        &service_name,
        &mode,
        asynchronous,
    );

    strip_markers(&mut function);
    let original = function;
    let name_mod = name.clone();
    let inner_vis: TokenStream = match &vis {
        syn::Visibility::Inherited => quote!(pub(super)),
        other => quote!(#other),
    };

    // Key constants stay in the constructor's scope, where the declared
    // relative type paths resolve, and the companion re-exports them.
    let service_key = format_ident!(
        "__COCONSOLE_SERVICE_KEY_{}",
        crate::support::ident_text(&name),
        span = name.span()
    );
    let mut seen_bindings = std::collections::HashSet::new();
    let mut binding_key_consts = Vec::new();
    let mut binding_key_uses = Vec::new();
    for binding in &bindings {
        let binding_text = crate::support::ident_text(&binding.name);
        // A repeated binding name is rejected at registration today; keep
        // that diagnostic by generating the key only for the first entry.
        if !seen_bindings.insert(binding_text.clone()) {
            continue;
        }
        let key_ident = format_ident!(
            "{}",
            binding_text.to_uppercase(),
            span = binding.name.span()
        );
        let hidden_key = format_ident!(
            "__COCONSOLE_BINDING_KEY_{}_{}",
            crate::support::ident_text(&name),
            binding_text,
            span = binding.name.span()
        );
        let object = &binding.object;
        let binding_name = syn::LitStr::new(&binding_text, binding.name.span());
        binding_key_consts.push(quote! {
            #[doc(hidden)]
            #[allow(non_upper_case_globals)]
            #vis const #hidden_key: #facade::__internal::ServiceKey<#object> =
                #facade::__internal::ServiceKey::new(#binding_name);
        });
        binding_key_uses.push(quote! {
            #[allow(non_upper_case_globals)]
            /// Typed key of the generated trait view.
            #inner_vis use super::#hidden_key as #key_ident;
        });
    }
    let service_key_use = quote! {
        /// Typed key of the concrete service.
        #inner_vis use super::#service_key as SERVICE_KEY;
    };

    Ok(quote! {
        #original

        #helper

        #(#dep_assertions)*

        #[doc(hidden)]
        #[allow(non_upper_case_globals)]
        #vis const #service_key: #facade::__internal::ServiceKey<#service_identity_ty> =
            #facade::__internal::ServiceKey::new(#service_name);

        #(#binding_key_consts)*

        #(#gates)*
        #[doc(hidden)]
        #[allow(non_upper_case_globals)]
        #vis const #hidden: #facade::__internal::GeneratedServiceDescriptor<#service_identity_ty, #invocation_ty> =
            #facade::__internal::GeneratedServiceDescriptor::generated(
                #facade::__internal::ServiceIdentity::<#service_identity_ty>::new(#service_name),
                #facade::__internal::ServiceLifetime::#lifetime,
                #mode,
                &[#(#dep_entries),*],
                #invocation_value,
            ) #bind #erased_attach;

        #(#gates)*
        #vis mod #name_mod {
            /// The generated service descriptor.
            #inner_vis use super::#hidden as SERVICE;

            #service_key_use

            #(#binding_key_uses)*

            #extra_module_items
        }
    })
}
