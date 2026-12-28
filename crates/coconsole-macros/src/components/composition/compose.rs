//! `compose_services!`/`compose_commands!`/`compose_hooks!`: build a
//! frozen service registry, a validated command set, or a validated
//! hook set from modules exposing a generated `register_all`. The
//! proc-macro form avoids `macro_rules` path-fragment follow
//! restrictions around `::register_all`.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Path;
use syn::parse::ParseStream;

use crate::domain::support;

/// Composes a frozen service registry from the listed modules,
/// registering each module's generated `register_all`.
pub fn compose_services(input: TokenStream) -> TokenStream {
    compose(input, ComposeKind::Services)
}

/// Composes a validated command set from the listed modules,
/// registering each module's generated `register_all`.
pub fn compose_commands(input: TokenStream) -> TokenStream {
    compose(input, ComposeKind::Commands)
}

/// Composes a validated `HookSet` from the listed modules.
pub fn compose_hooks(input: TokenStream) -> TokenStream {
    compose(input, ComposeKind::Hooks)
}

#[derive(Clone, Copy)]
enum ComposeKind {
    Services,
    Commands,
    Hooks,
}

impl ComposeKind {
    fn param(self) -> &'static str {
        match self {
            ComposeKind::Services => "services",
            ComposeKind::Commands => "commands",
            ComposeKind::Hooks => "hooks",
        }
    }
}

/// Shared body of the three compose macros. Each returns its
/// registry's own composition result type; callers map into
/// `CompositionError` with `?` where needed.
fn compose(input: TokenStream, kind: ComposeKind) -> TokenStream {
    let expanded = (|| -> syn::Result<TokenStream2> {
        let parsed: Vec<Path> = syn::parse::Parser::parse2(
            |input: ParseStream| parse_module_list(input),
            TokenStream2::from(input),
        )?;
        let facade = support::facade_path(proc_macro2::Span::call_site())?;
        let param = syn::Ident::new(kind.param(), proc_macro2::Span::call_site());
        Ok(match kind {
            ComposeKind::Services => quote! {
                #facade::services::Services::compose(|#param| {
                    #(#parsed::register_all(#param)?;)*
                    Ok(())
                })
            },
            // `Commands::compose`/`Hooks::compose` validate after the
            // staging closure runs, so discarding the staging
            // `register_all` result is safe: any deferred error is
            // reported by that validation.
            ComposeKind::Commands => quote! {
                #facade::Commands::compose(|#param| {
                    #(let _ = #parsed::register_all(#param);)*
                })
            },
            ComposeKind::Hooks => quote! {
                #facade::Hooks::compose(|#param| {
                    #(let _ = #parsed::register_all(#param);)*
                })
            },
        })
    })();
    super::finish(expanded)
}

/// Parses the bare comma-separated module path list.
fn parse_module_list(input: ParseStream) -> syn::Result<Vec<Path>> {
    super::options::parse_comma_paths(input)
}
