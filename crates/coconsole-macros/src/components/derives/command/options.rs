//! `#[derive(Command)]` option grammar: container and per-field
//! attribute parsing, CLI-token rules and value-shape classification.

use std::collections::HashSet;

use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{ToTokens, quote};
use syn::{Attribute, DeriveInput, Expr, Lit, LitStr, Path, Type};

use crate::kernel::activation::attribute_matches;
use crate::kernel::codegen::crate_path;
use crate::kernel::diag::unsupported;
use crate::kernel::ident::ident_text;
use crate::kernel::options::{OptionType, OptionsParser};
use crate::kernel::parse::marker_options;
use crate::kernel::structs::named_fields;
use crate::kernel::types::{last_is, last_segment, single_argument};

impl OptionType for char {
    fn parse(value: Expr, malformed: &str) -> syn::Result<Self> {
        let Expr::Lit(lit) = value else {
            return Err(unsupported(&value, malformed));
        };
        let Lit::Char(ch) = lit.lit else {
            return Err(unsupported(&lit, malformed));
        };
        Ok(ch.value())
    }
}

pub(super) fn options_tokens(
    attr: &Attribute,
    usage: &str,
    malformed: &str,
) -> syn::Result<TokenStream2> {
    Ok(marker_options(attr, usage, malformed)?
        .map(|options| options.into_token_stream())
        .unwrap_or_default())
}

pub(super) fn validate_closed_values(values: &[(String, Span)]) -> syn::Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for (value, span) in values {
        if !seen.insert(value) {
            return Err(syn::Error::new(
                *span,
                format!("duplicate value `{value}` in closed set"),
            ));
        }
    }
    Ok(())
}

pub(super) fn parse_command_attrs(
    input: &DeriveInput,
    macros: &Path,
) -> syn::Result<(String, Vec<(String, Span)>)> {
    let default_name = kebab(&ident_text(&input.ident));
    let Some(attr) = input
        .attrs
        .iter()
        .find(|attr| attribute_matches(attr, &["command"], macros))
    else {
        return Ok((default_name, Vec::new()));
    };
    let parsed = OptionsParser::new()
        .opt_with::<LitStr>(
            "name",
            "name must be a string literal",
            "duplicate name option",
        )
        .opt_strings(
            "aliases",
            "aliases must be an array of string literals",
            "aliases entries must be string literals",
            "duplicate aliases option",
        )
        .unknown_msg("unknown #[command] key; supported keys are `name` and `aliases`")
        .parse(
            options_tokens(
                attr,
                "expected #[command(name = \"...\")]",
                "malformed #[command] options",
            )?,
            "malformed #[command] options",
        )?;
    let name_lit = parsed.get::<LitStr>("name");
    let name = name_lit.map_or_else(|| default_name.clone(), LitStr::value);
    if let Some(lit) = name_lit {
        validate_cli_token(&lit.value(), lit.span())?;
    }
    let aliases: Vec<(String, Span)> = parsed
        .get::<Vec<LitStr>>("aliases")
        .map(|lits| lits.iter().map(|lit| (lit.value(), lit.span())).collect())
        .unwrap_or_default();
    let mut seen: HashSet<&str> = HashSet::new();
    seen.insert(&name);
    for (alias, span) in &aliases {
        validate_cli_token(alias, *span)?;
        if !seen.insert(alias) {
            return Err(syn::Error::new(
                *span,
                format!("duplicate command spelling `{alias}`"),
            ));
        }
    }
    Ok((name, aliases))
}

pub(super) fn validate_cli_token(value: &str, span: Span) -> syn::Result<()> {
    if coconsole_core::metadata::is_cli_token(value) {
        Ok(())
    } else {
        Err(syn::Error::new(
            span,
            format!("`{value}` is not a valid CLI token (kebab-case, no leading digit)"),
        ))
    }
}

pub(super) fn kebab(ident: &str) -> String {
    let mut out = String::new();
    for (index, ch) in ident.chars().enumerate() {
        match ch {
            '_' => {
                if !out.is_empty() && !out.ends_with('-') {
                    out.push('-');
                }
            }
            'A'..='Z' => {
                if index > 0 && !out.ends_with('-') {
                    out.push('-');
                }
                out.push(ch.to_ascii_lowercase());
            }
            _ => out.push(ch.to_ascii_lowercase()),
        }
    }
    out
}

pub(super) fn is_option(ty: &Type) -> bool {
    last_is(ty, "Option")
}

pub(super) fn is_vec(ty: &Type) -> bool {
    last_is(ty, "Vec")
}

pub(super) fn inner_type(mut ty: &Type) -> &Type {
    loop {
        if let Some(inner) = single_argument(
            ty,
            &[
                &["Option"],
                &["std", "option", "Option"],
                &["core", "option", "Option"],
            ],
        ) {
            ty = inner;
        } else if let Some(inner) = single_argument(
            ty,
            &[&["Vec"], &["std", "vec", "Vec"], &["alloc", "vec", "Vec"]],
        ) {
            ty = inner;
        } else {
            return ty;
        }
    }
}

pub(super) fn shape_tag(ty: &Type) -> Option<&'static str> {
    let inner = inner_type(ty);
    let last = last_segment(inner)
        .map(|segment| ident_text(&segment.ident))
        .unwrap_or_default();
    match last.as_str() {
        "bool" => Some("bool"),
        "String" | "str" | "PathBuf" => Some("string"),
        "u8" => Some("u8"),
        "u16" => Some("u16"),
        "u32" => Some("u32"),
        "u64" => Some("u64"),
        "u128" => Some("u128"),
        "usize" => Some("usize"),
        "i8" => Some("i8"),
        "i16" => Some("i16"),
        "i32" => Some("i32"),
        "i64" => Some("i64"),
        "i128" => Some("i128"),
        "isize" => Some("isize"),
        "f32" => Some("f32"),
        "f64" => Some("f64"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kebab_cases_type_names() {
        assert_eq!(kebab("Deploy"), "deploy");
        assert_eq!(kebab("DeployProject"), "deploy-project");
        assert_eq!(kebab("max_jobs"), "max-jobs");
    }

    #[test]
    fn cli_tokens_follow_the_core_rule() {
        for (value, expected) in [
            ("deploy", true),
            ("deploy-now2", true),
            ("v1", true),
            ("Deploy", true),
            ("2fast", true),
            ("x--y", true),
            ("", false),
            ("-", false),
            ("-x", false),
            ("--long", false),
            ("a b", false),
        ] {
            assert_eq!(
                coconsole_core::metadata::is_cli_token(value),
                expected,
                "{value:?}"
            );
        }
    }

    #[test]
    fn shapes_map_primitive_types() {
        assert_eq!(
            shape_tag(&syn::parse_str::<Type>("String").unwrap()),
            Some("string")
        );
        assert_eq!(
            shape_tag(&syn::parse_str::<Type>("Vec<u32>").unwrap()),
            Some("u32")
        );
        assert_eq!(
            shape_tag(&syn::parse_str::<Type>("Option<bool>").unwrap()),
            Some("bool")
        );
        assert_eq!(shape_tag(&syn::parse_str::<Type>("MyType").unwrap()), None);
    }
}
