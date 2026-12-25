//! `#[coconsole::test]` expansion: a normal Rust test, optionally running
//! with a fixture value supplied by a named factory.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::parse::{Parse, ParseStream};
use syn::{Ident, ItemFn, Path, Token};

use crate::support;

pub(crate) struct TestArgs {
    app: Option<Path>,
}

impl Parse for TestArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut app = None;
        while !input.is_empty() {
            let name: Ident = input.parse()?;
            if name != "app" {
                return Err(syn::Error::new(
                    name.span(),
                    "expected only `app = path::to::factory`",
                ));
            }
            if app.is_some() {
                return Err(syn::Error::new(name.span(), "duplicate `app` option"));
            }
            input.parse::<Token![=]>()?;
            let path: Path = input.parse()?;
            app = Some(path);
            if input.peek(Token![,]) {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(Self { app })
    }
}

pub(crate) fn expand(args: TokenStream, item: ItemFn) -> syn::Result<TokenStream> {
    let args: TestArgs = syn::parse2(args)?;
    let signature = &item.sig;
    if signature.asyncness.is_some() {
        return Err(support::unsupported(
            &signature.asyncness,
            "#[coconsole::test] supports synchronous test functions; drive async work with the caller's executor",
        ));
    }
    if !signature.generics.params.is_empty() || signature.generics.where_clause.is_some() {
        return Err(support::unsupported(
            &signature.generics,
            "test functions cannot declare generic parameters",
        ));
    }
    if signature.variadic.is_some() {
        return Err(support::unsupported(
            &signature.variadic,
            "test functions cannot be variadic",
        ));
    }
    if let syn::Safety::Unsafe(unsafety) = &signature.safety {
        return Err(support::unsupported(
            unsafety,
            "test functions cannot be unsafe",
        ));
    }
    if let Some(constness) = &signature.constness {
        return Err(support::unsupported(
            constness,
            "test functions cannot be const",
        ));
    }
    if let Some(abi) = &signature.abi {
        return Err(support::unsupported(
            abi,
            "test functions cannot declare an explicit ABI",
        ));
    }

    if args.app.is_none() && !signature.inputs.is_empty() {
        return Err(support::unsupported(
            &signature.inputs,
            "test functions taking a fixture need `#[coconsole::test(app = path::to::factory)]`",
        ));
    }
    if signature.inputs.len() > 1 {
        return Err(support::unsupported(
            &signature.inputs,
            "test functions take no arguments or one injected application argument",
        ));
    }

    let injected = if let Some(input) = signature.inputs.first() {
        let (typed, binding) = crate::signature::named_typed_param(
            input,
            "test functions cannot take a self receiver",
            "use a named test parameter without destructuring",
            "use a plain test parameter name",
        )?;
        for attr in &typed.attrs {
            if attr.path().is_ident("app") {
                if !matches!(attr.meta, syn::Meta::Path(_)) {
                    return Err(support::unsupported(attr, "use bare #[app]"));
                }
            } else {
                return Err(support::unsupported(
                    attr,
                    "unsupported test parameter attribute; only #[app] is accepted",
                ));
            }
        }
        Some((binding.ident.clone(), typed.ty.clone()))
    } else {
        None
    };

    if let Some(app) = args.app {
        let body = &item.block;
        let setup = match injected {
            Some((ident, ty)) => {
                quote_spanned! { ident.span()=>
                    let #ident: #ty = (#app)();
                }
            }
            None => {
                quote! {
                    let _app = (#app)();
                }
            }
        };
        let attrs = &item.attrs;
        let vis = &item.vis;
        let name = &item.sig.ident;
        let output = &item.sig.output;
        return Ok(quote! {
            #(#attrs)*
            #[::core::prelude::v1::test]
            #vis fn #name() #output {
                #setup
                #body
            }
        });
    }

    Ok(quote! {
        #[::core::prelude::v1::test]
        #item
    })
}
