//! Expands `#[command]` into the preserved handler, its companion
//! descriptor, binders and sync/async adapters.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{ItemFn, LitStr, Result};

use crate::{
    domain::{descriptor, signature, support},
    inputs,
};

use super::options::CommandOptionsBuilder;

/// Expands `#[command]` on a handler into the preserved fn plus its typed companion descriptor and sync/async adapters.
pub(crate) fn expand(args: TokenStream, function: ItemFn) -> Result<TokenStream> {
    let options = CommandOptionsBuilder::new(args).build()?;

    // The analysis borrows signature types, so it reads from an owned
    // clone; the original function moves into the builder below.
    let sig_owned = function.sig.clone();
    let sig = &sig_owned;
    let name = &sig.ident;
    let analysis = signature::analyze(sig)?;
    let public_inputs = inputs::collect(&analysis.parameters)?;

    // The authored Rust identity is preserved even when the CLI spelling is explicit.
    let declared = support::declared_name(name);
    let declared_value = declared.value();
    let parts = declared_value.split('_');
    if options.name.is_none()
        && !parts.clone().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
    {
        return Err(support::unsupported(
            name,
            "for now, use a lowercase snake_case command name without empty segments",
        ));
    }
    let effective = LitStr::new(&parts.collect::<Vec<_>>().join("-"), name.span());
    let annotation = match options.name {
        Some(name) => quote!(::core::option::Option::Some(CommandName::new(#name))),
        None => quote!(::core::option::Option::None),
    };
    let aliases = options.aliases.unwrap_or_default();
    let component = crate::components::CommandBuilder::new(function)?;
    let facade = component.facade().clone();
    let name = &component.function().sig.ident;
    let vis = &component.function().vis;
    let machine_disabled = options.machine_disabled;
    let metadata_type = syn::parse_quote!(#facade::__internal::CommandMetadata<'static>);
    let metadata_inputs = inputs::metadata(&public_inputs, &facade);
    let adapter = inputs::sync_adapter(
        &public_inputs,
        &analysis,
        &facade,
        name,
        &options.middlewares,
    )?;
    let install_adapter = if adapter.is_empty() {
        quote!(::core::option::Option::None)
    } else {
        quote!(::core::option::Option::Some(Declaration::__invoke_sync))
    };
    let async_adapter = inputs::async_adapter(
        &public_inputs,
        &analysis,
        &facade,
        name,
        &options.middlewares,
    )?;
    let install_async_adapter = if async_adapter.is_empty() {
        quote!(::core::option::Option::None)
    } else {
        quote!(::core::option::Option::Some(Declaration::__invoke_async))
    };
    let binder = if inputs::has_group(&public_inputs) {
        inputs::group_binder(&public_inputs, &facade)
    } else {
        let positionals = inputs::positional_binder(&public_inputs, &facade);
        let flags = inputs::flag_binder(&public_inputs, &facade);
        quote!(#positionals #flags)
    };
    let metadata = syn::parse_quote!({
        use #facade::__internal::{CommandIdentity, CommandMetadata, CommandName, SchemaVersion};
        const INPUTS: &[#facade::__internal::PublicInput<'static>] = #metadata_inputs;
        const ALIASES: &[CommandName<'static>] = &[#(CommandName::new(#aliases)),*];
        CommandMetadata::new(
            CommandIdentity::new(CommandName::new(#declared), CommandName::new(#effective), &[]),
            SchemaVersion::new(2),
            INPUTS,
        )
        .resolve_names(#annotation, ::core::option::Option::None, ::core::option::Option::Some(ALIASES))
    });

    // Keeping the inherent impl beside the handler preserves relative type
    // paths. The companion need not name the async function's opaque future.
    let method = format_ident!("__typed", span = name.span());
    let output = match &analysis.output {
        signature::Return::ImplicitUnit => quote!(()),
        signature::Return::Declared(ty) => quote!(#ty),
    };
    let typed = descriptor::emit(
        &method,
        &facade,
        &descriptor::DescriptorSpec {
            vis,
            kind: descriptor::DescriptorKind::Command,
            metadata_type: &metadata_type,
            metadata: &metadata,
            param_types: analysis
                .parameters
                .iter()
                .map(|parameter| parameter.ty)
                .collect(),
            output,
            invoker_arg: quote!(#name),
        },
        analysis.mode == signature::Mode::Async,
    );
    let mut component = component.gates()?;
    inputs::strip_markers(component.function_mut());

    let hook_registrations = options
        .hooks
        .iter()
        .map(|hook| quote!(hooks.register(#hook::HOOK);))
        .collect::<Vec<_>>();
    let hooks_builder = if options.hooks.is_empty() {
        TokenStream::new()
    } else {
        // `Before` spelled from core's `HookKind`, not hard-coded here.
        let before = format_ident!(
            "{}",
            format!("{:?}", coconsole_core::lifecycle::HookKind::Before)
        );
        quote! {
            #[doc(hidden)]
            fn __command_hooks() -> ::core::result::Result<
                #facade::HookSet,
                #facade::HookRegistrationError,
            > {
                let set = #facade::Hooks::compose(|hooks| {
                    #(#hook_registrations)*
                })?;
                if let Some(entry) = set.for_kind(#facade::HookKind::#before).next() {
                    return ::core::result::Result::Err(
                        #facade::HookRegistrationError::BeforeHookNotAllowedOnCommand {
                            name: entry.declared_name(),
                        },
                    );
                }
                ::core::result::Result::Ok(set)
            }
        }
    };
    let command = quote! {
        #facade::__internal::generated_command(
            Declaration { _private: () },
            |declaration| *declaration.__typed().meta(),
            #install_adapter,
            #install_async_adapter,
            #machine_disabled,
        )
    };
    let command = if options.hooks.is_empty() {
        command
    } else {
        quote! {
            #facade::__internal::generated_command_hooks(
                #command,
                Declaration::__command_hooks,
            )
        }
    };
    let head = quote! {
        /// The typed declaration produced by the command attribute.
        pub const COMMAND: #facade::__internal::CommandDescriptor<Declaration> =
            #command;
    };
    let body = quote! {
        #[doc(hidden)]
        #typed
        #binder
        #adapter
        #async_adapter
        #hooks_builder
    };
    Ok(component.mod_body(head).declaration(body).build())
}
