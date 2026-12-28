//! `#[singleton(bind(...))]` option parsing.

use proc_macro2::TokenStream;
use syn::{Ident, ItemFn, Meta, Result, Type};

use crate::domain::support;
use crate::error::MacroResult;

#[derive(Clone)]
pub(super) struct Binding {
    pub(super) name: Ident,
    pub(super) object: Type,
}

#[derive(Default)]
pub(super) struct Options {
    pub(super) bindings: Vec<Binding>,
}

/// Builds [`Options`] on the shared base parser: registers the
/// `bind(...)` handler, then extracts the typed bindings.
pub(super) struct ServiceOptionsBuilder<'a> {
    parser: support::OptionsParser<'a>,
}

impl<'a> ServiceOptionsBuilder<'a> {
    pub(super) fn new(
        args: TokenStream,
        function: &'a ItemFn,
        attribute: &str,
    ) -> MacroResult<Self> {
        const USAGE: &str = "use #[singleton(bind(Name = \"dyn Trait\"))]";

        if !args.is_empty() && attribute != "singleton" {
            return Err(support::unsupported(
                &function.sig.ident,
                &format!("#[{attribute}] does not accept options"),
            )
            .into());
        }

        Ok(Self {
            parser: support::OptionsParser::new()
                .on("bind", move |meta, parsed| {
                    parsed.claim_span("bind", &meta, USAGE)?;
                    let Meta::List(bind) = meta else {
                        return Err(support::unsupported(&meta, USAGE));
                    };
                    if !function.sig.inputs.is_empty() {
                        return Err(support::unsupported(
                            &bind,
                            "trait bindings currently require a singleton with no constructor parameters",
                        ));
                    }
                    let inner = support::parse_options(bind.tokens.clone())?;
                    if inner.is_empty() {
                        return Err(support::unsupported(
                            &bind,
                            "bind(...) requires at least one binding: Name = \"dyn Trait\"",
                        ));
                    }
                    let mut bindings = Vec::new();
                    for meta in inner {
                        let Meta::NameValue(nv) = meta else {
                            return Err(support::unsupported(
                                &meta,
                                "use Name = \"dyn Trait\" inside bind(...)",
                            ));
                        };
                        let Some(name) = nv.path.get_ident().cloned() else {
                            return Err(support::unsupported(
                                &nv.path,
                                "binding name must be a single identifier",
                            ));
                        };
                        let type_lit = support::string_literal(
                            &nv.value,
                            "binding type must be a string literal containing a dyn trait type",
                        )?;
                        let object: Type = syn::parse_str(&type_lit.value()).map_err(|e| {
                            syn::Error::new(type_lit.span(), format!("invalid binding type: {e}"))
                        })?;
                        if !matches!(&object, Type::TraitObject(object) if object.dyn_token.is_some())
                        {
                            return Err(support::unsupported(
                                &object,
                                "binding target must be a dyn trait type",
                            ));
                        }
                        bindings.push(Binding { name, object });
                    }
                    parsed.insert("bind", bindings);
                    Ok(())
                })
                .args(args)
                .malformed(USAGE),
        })
    }

    pub(super) fn build(self) -> MacroResult<Options> {
        let parsed = self.parser.build()?;
        Ok(Options {
            bindings: parsed
                .get::<Vec<Binding>>("bind")
                .cloned()
                .unwrap_or_default(),
        })
    }
}

crate::components::builder::options_builder!(ServiceOptionsBuilder<'_>, Options);
