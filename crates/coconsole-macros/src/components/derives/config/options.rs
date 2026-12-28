//! `#[derive(Config)]` field options: `#[config(...)]`,
//! `#[validate(...)]` and `#[secret]` declaration parsing.

use syn::{Attribute, DeriveInput, Expr, Ident, Lit, LitStr, Meta, Result, Type, spanned::Spanned};

use crate::domain::support;
use crate::validate::Validators;

/// One field's parsed `#[config(...)]` / `#[secret]` declaration.
#[derive(Default)]
pub(super) struct FieldOptions {
    pub(super) path: Option<LitStr>,
    pub(super) env: Option<LitStr>,
    env_span: Option<proc_macro2::Span>,
    pub(super) default: Option<Expr>,
    pub(super) validators: Validators,
    pub(super) flatten: bool,
    pub(super) secret: bool,
}

pub(super) struct FieldDecl {
    pub(super) ident: Ident,
    pub(super) ty: Type,
    pub(super) options: FieldOptions,
}

/// Names the fields of a named-field struct, with their parsed
/// declaration options. Anything else is rejected on the type name.
pub(super) fn named_fields(item: &DeriveInput) -> Result<Vec<FieldDecl>> {
    let fields = support::named_fields(
        item,
        "Config can only be derived for structs with named fields",
    )?;
    fields
        .named
        .iter()
        .map(|field| {
            let ident = field.ident.clone().expect("named fields carry identifiers");
            Ok(FieldDecl {
                ident,
                ty: field.ty.clone(),
                options: {
                    let options = parse_field_options(&field.attrs)?;
                    options.validators.check_compatibility(&field.ty)?;
                    options
                },
            })
        })
        .collect()
}

/// `#[config]`, `#[validate]`, and `#[secret]` classify fields,
/// never the struct.
pub(super) fn reject_container_attrs(attrs: &[Attribute]) -> Result<()> {
    if let Some(attr) = attrs.iter().find(|attr| {
        attr.path().is_ident("config")
            || attr.path().is_ident("validate")
            || attr.path().is_ident("secret")
    }) {
        return Err(support::unsupported(
            &attr.meta,
            "config attributes belong on fields, not on the struct",
        ));
    }
    Ok(())
}

/// Parses one field's `#[config(...)]` and `#[validate(...)]`
/// options and `#[secret]`.
pub(super) fn parse_field_options(attrs: &[Attribute]) -> Result<FieldOptions> {
    let mut options = FieldOptions::default();
    let mut seen_config = false;
    let mut seen_validate = false;
    let mut seen_secret = false;
    for attr in attrs {
        if attr.path().is_ident("secret") {
            support::claim_once(&mut seen_secret, &attr.meta, "declare #[secret] once")?;
            support::bare_meta(&attr.meta, "#[secret] takes no arguments; write #[secret]")?;
            options.secret = true;
        } else if attr.path().is_ident("config") {
            support::claim_once(
                &mut seen_config,
                &attr.meta,
                "duplicate #[config] attribute; keep only one",
            )?;
            let parsed = support::list_options(attr, "config", "#[config(...)]")?;
            for option in &parsed {
                apply_option(&mut options, option)?;
            }
        } else if attr.path().is_ident("validate") {
            support::claim_once(
                &mut seen_validate,
                &attr.meta,
                "duplicate #[validate] attribute; keep only one",
            )?;
            let parsed = support::list_options(attr, "validate", "#[validate(...)]")?;
            for option in &parsed {
                options.validators.apply(option)?;
            }
        }
    }
    if options.flatten
        && let Some(span) = options.env_span
    {
        return Err(syn::Error::new(
            span,
            "config option `env` names a leaf field and cannot combine with `flatten`",
        ));
    }
    options.validators.check_bounds()?;
    Ok(options)
}

fn apply_option(options: &mut FieldOptions, option: &Meta) -> Result<()> {
    let name = option.path();
    if name.is_ident("flatten") {
        support::bare_meta(
            option,
            "config option `flatten` takes no value; write #[config(flatten)]",
        )?;
        support::claim_once(
            &mut options.flatten,
            name,
            "duplicate config option `flatten`",
        )?;
        return Ok(());
    }
    if !matches!(name.get_ident(), Some(ident) if ident == "path" || ident == "env" || ident == "default")
    {
        return Err(support::unsupported(
            name,
            "unknown config option; use `path`, `default`, `env`, or `flatten` \
             (validation lives in #[validate(...)])",
        ));
    }
    let Meta::NameValue(value) = option else {
        return Err(support::unsupported(
            option,
            "config option needs a value; write #[config(... = ...)]",
        ));
    };
    let key = name.get_ident().expect("known option names are idents");
    if key == "path" || key == "env" {
        let slot = if key == "path" {
            &mut options.path
        } else {
            &mut options.env
        };
        if slot.is_some() {
            return Err(support::unsupported(
                name,
                if key == "path" {
                    "duplicate config option `path`"
                } else {
                    "duplicate config option `env`"
                },
            ));
        }
        let literal = string_value(&value.value, key)?;
        if key == "path" {
            validate_path(&literal)?;
        } else if literal.value().is_empty() {
            return Err(support::unsupported(
                &value.value,
                "config option `env` needs a non-empty environment name",
            ));
        } else {
            options.env_span = Some(value.value.span());
        }
        *slot = Some(literal);
    } else if key == "default" {
        if options.default.is_some() {
            return Err(support::unsupported(
                name,
                "duplicate config option `default`",
            ));
        }
        options.default = Some(value.value.clone());
    }
    Ok(())
}

/// Reads a string literal for a `#[config(...)]` option
/// (`path`/`env`); any other value shape is rejected at the
/// value's span.
fn string_value(expr: &Expr, key: &Ident) -> Result<LitStr> {
    let message = format!("config option `{key}` needs a string value");
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(value) => Ok(value.clone()),
            _ => Err(support::unsupported(expr, &message)),
        },
        _ => Err(support::unsupported(expr, &message)),
    }
}

/// A canonical path is dotted segments with no empty segment and no
/// whitespace, so `db..host`, `.db.host`, and `db.host.` are all
/// malformed at expansion instead of silently never matching.
pub(super) fn validate_path(literal: &LitStr) -> Result<()> {
    let value = literal.value();
    let malformed = value.is_empty()
        || value
            .split('.')
            .any(|segment| segment.is_empty() || segment.chars().any(char::is_whitespace));
    if malformed {
        return Err(support::unsupported(
            literal,
            "config option `path` needs non-empty dotted segments; \
             write #[config(path = \"db.host\")]",
        ));
    }
    Ok(())
}
