//! Generic base registrar for macro-generated `register_all`
//! functions, expanded with each registry's specific case.
//!
//! Every container attribute (`#[commands]`, `#[services]`,
//! `#[hooks]`) generates the same function shape through this
//! builder: stage each companion descriptor through the facade's
//! uniform `RegisterDescriptor` trait, propagate its registration
//! error, and finish with `Ok(())`. The specific case (registry
//! type, error type, companion constant) is supplied once via
//! [`Registrar::commands`], [`Registrar::services`], or
//! [`Registrar::hooks`]; nested command groups expand through
//! [`Registrar::group`].

use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::Path;

use crate::kernel::ident::ident_text;

/// Builds one generated `register_all` function.
pub struct Registrar {
    param: Ident,
    registry_ty: TokenStream,
    error_ty: TokenStream,
    facade: Path,
    companion: &'static str,
    entries: Vec<TokenStream>,
}

impl Registrar {
    /// Generic case: `param` is the generated function's parameter
    /// name, `registry_ty`/`error_ty` spell the registry and
    /// registration-error types, and `companion` names the
    /// descriptor constant inside each item's companion module
    /// (for example `COMMAND`).
    fn new(
        param: &str,
        registry_ty: TokenStream,
        error_ty: TokenStream,
        facade: Path,
        companion: &'static str,
    ) -> Self {
        Self {
            param: Ident::new(param, Span::call_site()),
            registry_ty,
            error_ty,
            facade,
            companion,
            entries: Vec::new(),
        }
    }

    /// The `#[commands]` case: `&mut Commands -> Result<(), RegistrationError>`.
    pub fn commands(facade: Path) -> Self {
        Self::new(
            "commands",
            quote!(#facade::Commands),
            quote!(#facade::RegistrationError),
            facade,
            "COMMAND",
        )
    }

    /// The `#[services]` case:
    /// `&mut Services -> Result<(), RegistrationFailure>`.
    pub fn services(facade: Path) -> Self {
        Self::new(
            "services",
            quote!(#facade::services::Services),
            quote!(#facade::services::RegistrationFailure),
            facade,
            "SERVICE",
        )
    }

    /// The `#[hooks]` case: `&mut Hooks -> Result<(), HookRegistrationError>`.
    pub fn hooks(facade: Path) -> Self {
        Self::new(
            "hooks",
            quote!(#facade::Hooks),
            quote!(#facade::HookRegistrationError),
            facade,
            "HOOK",
        )
    }

    /// Stages one companion descriptor:
    /// `param.register_descriptor(<name>::<companion>)?;`, gated by
    /// `gates` (the item's forwarded `cfg` attributes).
    pub fn item(mut self, name: Ident, gates: Vec<TokenStream>) -> Self {
        let param = &self.param;
        let companion = Ident::new(self.companion, Span::call_site());
        self.entries.push(quote! {
            #(#gates)* #param.register_descriptor(#name::#companion)?;
        });
        self
    }

    /// Registers a nested `#[commands]` module as a named group.
    /// `Commands::group` stays an infallible staging closure, so the
    /// nested `register_all` result is discarded here; command
    /// validation (and any deferred registration error) runs at
    /// composition time.
    pub fn group(mut self, module: Ident, gates: Vec<TokenStream>) -> Self {
        let param = &self.param;
        let group = ident_text(&module);
        self.entries.push(quote! {
            #(#gates)* #param.group(#group, |#param| { let _ = #module::register_all(#param); });
        });
        self
    }

    /// Expands the accumulated entries into the generated
    /// `pub fn register_all` item.
    pub fn expand(self) -> syn::Item {
        let param = &self.param;
        let registry_ty = &self.registry_ty;
        let error_ty = &self.error_ty;
        let facade = &self.facade;
        let entries = &self.entries;
        syn::parse_quote! {
            pub fn register_all(#param: &mut #registry_ty) -> Result<(), #error_ty> {
                #[allow(unused_imports)]
                use #facade::__internal::RegisterDescriptor as _;
                #(#entries)*
                Ok(())
            }
        }
    }
}
