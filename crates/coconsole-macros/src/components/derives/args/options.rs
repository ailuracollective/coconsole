//! `#[derive(Args)]` field classification: per-field markers,
//! planned-field uniqueness, and validator/secret attachment.

use syn::{DeriveInput, Result};

use crate::domain::{signature, support};

pub(super) struct Options<'a> {
    pub(super) parameters: Vec<signature::Parameter<'a>>,
}

impl<'a> Options<'a> {
    pub(super) fn parse(item: &'a DeriveInput) -> Result<Self> {
        let name = &item.ident;
        let fields = support::named_fields(item, "Args requires a struct with named fields")?;
        if fields.named.is_empty() {
            return Err(support::unsupported(
                name,
                "Args requires at least one field",
            ));
        }
        if !item.generics.params.is_empty() || item.generics.where_clause.is_some() {
            return Err(support::unsupported(
                &item.generics,
                "generic Args structs are not supported yet",
            ));
        }

        let mut planned_seen = false;
        let fields = fields
            .named
            .iter()
            .map(|field| {
                let (source, marker) = signature::input_marker(&field.attrs, "Args field")?;
                if source == signature::Source::Planned {
                    if planned_seen {
                        return Err(support::unsupported(
                            field,
                            "declare only one #[planned] field",
                        ));
                    }
                    planned_seen = true;
                }
                if matches!(
                    source,
                    signature::Source::Grouped | signature::Source::Planned
                ) && field
                    .attrs
                    .iter()
                    .any(|attr| attr.path().is_ident("validate"))
                {
                    return Err(support::unsupported(
                        field,
                        "#[validate] is not supported on argument groups",
                    ));
                }
                let field_name = field.ident.as_ref().expect("named field");
                if matches!(
                    source,
                    signature::Source::Injected
                        | signature::Source::Globals
                        | signature::Source::Cancellation
                ) {
                    return Err(support::unsupported(
                        field_name,
                        "Args fields require #[positional], #[option], #[args] or #[planned]",
                    ));
                }
                signature::require_explicit_type(&field.ty)?;
                let validators =
                    crate::validate::parse_validate_attribute(&field.attrs, &field.ty)?;
                let secret =
                    signature::parse_secret_attribute(&field.attrs, &source, "Args field")?;
                Ok(signature::Parameter {
                    name: field_name,
                    ty: &field.ty,
                    source,
                    marker,
                    validators,
                    secret,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { parameters: fields })
    }
}
