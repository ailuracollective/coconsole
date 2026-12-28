//! The `app!` entry macro: grammar parsing and the generated
//! `pub mod <name>` with build/run entry points.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use crate::domain::support;

pub fn app(input: TokenStream) -> TokenStream {
    super::finish(expand_app(input))
}

/// Expands `app!` into the generated `pub mod <name>` with build/run entry points.
fn expand_app(input: TokenStream) -> syn::Result<TokenStream2> {
    let args: super::options::AppOptions = syn::parse(input)?;
    let super::options::AppOptions {
        name,
        services,
        commands,
        hooks,
        module,
        sync_hooks,
        flavor_multi_thread,
    } = args;
    let facade = support::facade_path(proc_macro2::Span::call_site())?;
    let flavor_line = if flavor_multi_thread {
        quote!(.tokio_multithread())
    } else {
        TokenStream2::new()
    };
    let build_sync_fn = if sync_hooks {
        quote! {
            pub fn build_sync(
            ) -> Result<#facade::App, #facade::CompositionError> {
                build_inner(#facade::compose_hooks![#(#hooks),*]?)
            }
        }
    } else {
        TokenStream2::new()
    };
    let run_fn = {
        let builder = if sync_hooks {
            quote!(build_sync())
        } else {
            quote!(build())
        };
        quote! {
            pub fn run() -> #facade::Run {
                match #builder {
                    Ok(app) => app.run(),
                    Err(error) => #facade::Run::failed(error),
                }
            }
        }
    };
    Ok(quote! {
        pub mod #module {
            use #facade::{App, Application, CompositionError, HookSet};

            fn build_inner(
                hook_set: HookSet,
            ) -> Result<App, CompositionError> {
                Ok(Application::new(#name)
                    .version(env!("CARGO_PKG_VERSION"))
                    #flavor_line
                    .services(#facade::compose_services![#(#services),*]?)
                    .hooks(hook_set)
                    .commands(#facade::compose_commands![#(#commands),*]?)?
                )
            }

            pub fn build() -> Result<App, CompositionError> {
                build_inner(#facade::compose_hooks![#(#hooks),*]?)
            }

            #build_sync_fn

            #run_fn
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::options::AppOptions;

    fn parse(source: &str) -> Result<AppOptions, syn::Error> {
        syn::parse_str(source)
    }

    fn parse_err(source: &str) -> String {
        match parse(source) {
            Ok(_) => panic!("expected a parse error for {source:?}"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn minimal_grammar_defaults() {
        let args = parse(r#"name: "tool", hooks: []"#).unwrap();
        assert_eq!(args.module, "app");
        assert!(!args.sync_hooks);
        assert!(!args.flavor_multi_thread);
        assert!(args.services.is_empty() && args.commands.is_empty());
    }

    #[test]
    fn rename_sync_hooks_and_flavor() {
        let args = parse(
            r#"name: "tool", hooks: [], as: console, sync_hooks: derived, flavor: multi_thread"#,
        )
        .unwrap();
        assert_eq!(args.module, "console");
        assert!(args.sync_hooks);
        assert!(args.flavor_multi_thread);
    }

    #[test]
    fn missing_required_fields() {
        let err = parse_err("hooks: []");
        assert!(err.contains("app! requires `name:`"), "{err}");
        let err = parse_err(r#"name: "tool""#);
        assert!(err.contains("app! requires `hooks:`"), "{err}");
    }

    #[test]
    fn unknown_and_unsupported_values() {
        for (source, expected) in [
            (
                r#"name: "tool", hooks: [], bogus: 1"#,
                "unknown app field `bogus`",
            ),
            (
                r#"name: "tool", hooks: [], sync_hooks: foo"#,
                "sync_hooks only supports `derived`",
            ),
            (
                r#"name: "tool", hooks: [], flavor: current_thread"#,
                "flavor only supports `multi_thread`",
            ),
        ] {
            let err = parse_err(source);
            assert!(err.contains(expected), "{err}");
        }
    }
}
