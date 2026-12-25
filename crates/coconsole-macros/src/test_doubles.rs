//! `#[test_service]`/`#[test_singleton]`: a declarative test double that
//! reuses the service expansion and adds a checked registration helper.

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, ItemFn, Path, Result, Token};

use crate::support;

pub(crate) struct TestDoubleArgs {
    replaces: Path,
}

impl Parse for TestDoubleArgs {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mut replaces = None;
        while !input.is_empty() {
            let name: Ident = input.parse()?;
            if name != "replaces" {
                return Err(syn::Error::new(
                    name.span(),
                    "expected only `replaces = path::to::SERVICE`",
                ));
            }
            if replaces.is_some() {
                return Err(syn::Error::new(name.span(), "duplicate `replaces` option"));
            }
            input.parse::<Token![=]>()?;
            replaces = Some(input.parse()?);
            if input.peek(Token![,]) {
                input.parse::<Token![,]>()?;
            }
        }
        replaces
            .map(|replaces| Self { replaces })
            .ok_or_else(|| syn::Error::new(input.span(), "missing `replaces = path::to::SERVICE`"))
    }
}

pub(crate) fn expand(
    args: TokenStream,
    mut function: ItemFn,
    expected: Option<&str>,
) -> Result<TokenStream> {
    let args: TestDoubleArgs = syn::parse2(args)?;
    let replaces = args.replaces;
    let name = function.sig.ident.clone();
    let facade = support::facade_path(name.span())?;

    if let Some(activation) =
        support::foreign_activation(&function.attrs, &["service", "singleton"], &facade)
    {
        return Err(support::unsupported(
            activation,
            "test doubles cannot be combined with another declarative attribute",
        ));
    }
    let index = function
        .attrs
        .iter()
        .position(|attr| support::attribute_matches(attr, &["service", "singleton"], &facade))
        .ok_or_else(|| {
            support::unsupported(
                &name,
                "a test double needs #[service] or #[singleton] declaring its lifetime",
            )
        })?;
    let activation = function.attrs.remove(index);
    let is_singleton = support::path_matches(activation.path(), &["singleton"], &facade);
    if let Some(expected) = expected
        && (expected == "singleton") != is_singleton
    {
        return Err(support::unsupported(
            &activation,
            &format!("#[test_{expected}] requires #[{expected}]"),
        ));
    }
    let service_args = match activation.meta {
        syn::Meta::List(list) => list.tokens,
        _ => TokenStream::new(),
    };
    let lifetime = if is_singleton {
        quote!(Singleton)
    } else {
        quote!(Transient)
    };
    let service_name = support::declared_name(&name);
    let helper = quote! {
        /// Registers this test double in place of the production declaration.
        ///
        /// The constructor must share the production service's declared name.
        pub fn register(
            services: &mut #facade::services::Services,
        ) -> ::core::result::Result<(), #facade::services::RegistrationFailure> {
            if #replaces.identity().name() != #service_name {
                return ::core::result::Result::Err(
                    #facade::services::RegistrationFailure::Missing { name: #service_name },
                );
            }
            services.replace(SERVICE)
        }
    };
    crate::service::expand_with_module_items(
        service_args,
        function,
        lifetime,
        if is_singleton { "singleton" } else { "service" },
        helper,
    )
}
