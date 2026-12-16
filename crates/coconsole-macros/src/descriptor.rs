//! Generates a typed declaration at the handler's original lexical depth.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{Expr, Ident, Path, Type, Visibility};

/// Which declaration family a typed descriptor belongs to.
#[derive(Clone, Copy)]
pub(crate) enum DescriptorKind {
    Command,
    Hook,
}

/// Everything `emit` needs beyond the site: metadata type/expression,
/// callable signature, and the invoker argument tokens.
pub(crate) struct DescriptorSpec<'a> {
    pub(crate) vis: &'a Visibility,
    pub(crate) kind: DescriptorKind,
    pub(crate) metadata_type: &'a Type,
    pub(crate) metadata: &'a Expr,
    pub(crate) param_types: Vec<&'a Type>,
    pub(crate) output: TokenStream,
    pub(crate) invoker_arg: TokenStream,
}

/// Emits a sibling, leaving the original function and its lexical paths alone.
///
/// The caller supplies the name and already resolved metadata. This helper
/// does not select public names, interpret marker options or define registration.
pub(crate) fn emit(
    name: &Ident,
    facade: &Path,
    spec: &DescriptorSpec<'_>,
    asynchronous: bool,
) -> TokenStream {
    let DescriptorSpec {
        vis,
        kind,
        metadata_type,
        metadata,
        param_types,
        output,
        invoker_arg,
    } = spec;
    let (descriptor, invoker, callable, declaration, invoker_variant) = match (*kind, asynchronous)
    {
        (DescriptorKind::Command, false) => (
            quote!(Command),
            quote!(SyncInvoker),
            quote!(::core::ops::Fn),
            quote!(CommandDeclaration),
            quote!(Sync),
        ),
        (DescriptorKind::Command, true) => (
            quote!(Command),
            quote!(AsyncInvoker),
            quote!(::core::ops::AsyncFn),
            quote!(CommandDeclaration),
            quote!(Async),
        ),
        (DescriptorKind::Hook, false) => (
            quote!(Hook),
            quote!(SyncInvoker),
            quote!(::core::ops::Fn),
            quote!(HookDeclaration),
            quote!(Sync),
        ),
        (DescriptorKind::Hook, true) => (
            quote!(Hook),
            quote!(AsyncInvoker),
            quote!(::core::ops::AsyncFn),
            quote!(HookDeclaration),
            quote!(Async),
        ),
    };
    let invoker_type = match *kind {
        DescriptorKind::Command => quote!(Invoker),
        DescriptorKind::Hook => quote!(HookInvoker),
    };

    // The identifier's input span is preserved for the compiler's
    // duplicate-name diagnostic. The output and argument tokens keep their
    // original spans.
    // The typed accessor follows the handler's own visibility, like the
    // companion module: a `pub` accessor would expose the handler's
    // parameter and output types at `pub` reachability and trip
    // `private_interfaces` for consumers keeping those types private.
    quote_spanned! {name.span()=>
        #vis const fn #name(&self) -> #facade::__internal::#descriptor<
            #metadata_type,
            impl #callable(#(#param_types),*) -> #output + ::core::marker::Copy,
        > {
            #facade::__internal::#descriptor::new(
                #facade::__internal::#declaration::new(const { #metadata }),
                #facade::__internal::#invoker_type::#invoker_variant(
                    #facade::__internal::#invoker::new(#invoker_arg),
                ),
            )
        }
    }
}
