//! `#[test_service]`/`#[test_singleton]`: a declarative test double that
//! reuses the service expansion and adds a checked registration helper.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{ItemFn, Path, Result};

use crate::domain::support;

pub(crate) struct TestDoubleArgs {
    replaces: Path,
}

impl TestDoubleArgs {
    fn parse(args: TokenStream) -> Result<Self> {
        const EXPECTED: &str = "expected only `replaces = path::to::SERVICE`";
        let parsed = support::OptionsParser::new()
            .unknown_msg(EXPECTED)
            .opt_with::<Path>("replaces", EXPECTED, "duplicate `replaces` option")
            .parse(args, EXPECTED)?;
        let Some(replaces) = parsed.get::<Path>("replaces").cloned() else {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "missing `replaces = path::to::SERVICE`",
            ));
        };
        Ok(Self { replaces })
    }
}

pub(crate) fn expand(
    args: TokenStream,
    mut function: ItemFn,
    expected: Option<&str>,
) -> Result<TokenStream> {
    let args = TestDoubleArgs::parse(args)?;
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
    let activation =
        support::take_activation(&mut function.attrs, &["service", "singleton"], &facade)
            .ok_or_else(|| {
                support::unsupported(
                    &name,
                    "a test double needs #[service] or #[singleton] declaring its lifetime",
                )
            })?;
    let is_singleton = support::activates(activation.path(), &["singleton"], &facade);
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
