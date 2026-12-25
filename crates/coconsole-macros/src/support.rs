//! Private attribute grammar, span diagnostics and generated facade paths.

use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::{
    Attribute, Error, Expr, GenericArgument, Ident, Lit, LitStr, Meta, Path, PathArguments, Result,
    Token, Type, TypePath, parse::Parser, punctuated::Punctuated,
};

/// Parses comma-separated Rust metadata without assigning command semantics.
pub(crate) fn parse_options(input: TokenStream) -> Result<Punctuated<Meta, Token![,]>> {
    Punctuated::parse_terminated.parse2(input)
}

/// Points to the input node rather than to the generated adapter.
pub(crate) fn unsupported(input: &impl ToTokens, message: &str) -> Error {
    Error::new_spanned(input, message)
}

/// Parses one marker's options: a bare marker yields `None`, a list
/// yields its options, and a name-value marker is rejected with `usage`.
/// A malformed list reports `malformed` at the parser's span.
pub(crate) fn marker_options(
    marker: &Attribute,
    usage: &str,
    malformed: &str,
) -> Result<Option<Punctuated<Meta, Token![,]>>> {
    match &marker.meta {
        Meta::Path(_) => Ok(None),
        Meta::List(list) => {
            let options = parse_options(list.tokens.clone())
                .map_err(|error| Error::new(error.span(), malformed))?;
            if options.is_empty() {
                return Err(unsupported(
                    &list,
                    "empty marker list; use the bare attribute",
                ));
            }
            Ok(Some(options))
        }
        Meta::NameValue(_) => Err(unsupported(marker, usage)),
    }
}

/// Parses one `#[name(...)]` attribute's options, requiring a list with
/// at least one option. `usage` is the suggested spelling shown in the
/// diagnostic, for example `#[config(...)]`.
pub(crate) fn meta_list_options(
    attr: &Attribute,
    name: &str,
    usage: &str,
) -> Result<Punctuated<Meta, Token![,]>> {
    let Meta::List(list) = &attr.meta else {
        return Err(unsupported(
            &attr.meta,
            &format!("{name} attribute needs an option; use {usage}"),
        ));
    };
    let parsed = parse_options(list.tokens.clone())?;
    if parsed.is_empty() {
        return Err(unsupported(
            &attr.meta,
            &format!("{name} attribute needs an option; use {usage}"),
        ));
    }
    Ok(parsed)
}

/// Forwards only `cfg` and nested `cfg_attr` gates to a generated companion,
/// so a gated declaration removes its companion with it.
pub(crate) fn conditional_attrs(attrs: &[Attribute]) -> Result<Vec<TokenStream>> {
    attrs
        .iter()
        .filter_map(|attr| conditional_meta(&attr.meta).transpose())
        .map(|meta| meta.map(|meta| quote!(#[#meta])))
        .collect()
}

fn conditional_meta(meta: &Meta) -> Result<Option<TokenStream>> {
    if meta.path().is_ident("cfg") {
        return Ok(Some(quote!(#meta)));
    }
    let Meta::List(list) = meta else {
        return Ok(None);
    };
    if !list.path.is_ident("cfg_attr") {
        return Ok(None);
    }
    let items = parse_options(list.tokens.clone())?;
    let mut items = items.iter();
    let Some(condition) = items.next() else {
        return Ok(None);
    };
    let nested: Vec<_> = items
        .filter_map(|item| conditional_meta(item).transpose())
        .collect::<Result<_>>()?;
    Ok((!nested.is_empty()).then(|| quote!(cfg_attr(#condition, #(#nested),*))))
}

/// Strips top-level parentheses and macro token groups from a type.
pub(crate) fn ungroup(mut ty: &Type) -> &Type {
    loop {
        ty = match ty {
            Type::Paren(value) => &value.elem,
            Type::Group(value) => &value.elem,
            _ => return ty,
        };
    }
}

/// Returns the type path when `ty` spells one of `spellings` exactly
/// (segment-for-segment, no qualified self type).
pub(crate) fn spelled_path<'a>(ty: &'a Type, spellings: &[&[&str]]) -> Option<&'a TypePath> {
    let Type::Path(path) = ungroup(ty) else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    let segments = &path.path.segments;
    spellings
        .iter()
        .any(|spelling| {
            segments.len() == spelling.len()
                && segments
                    .iter()
                    .zip(spelling.iter())
                    .all(|(segment, name)| segment.ident == *name)
        })
        .then_some(path)
}

/// Returns the sole type argument of a spelled generic path
/// (`Option<T>`, `Vec<T>`, ...), when it has exactly one.
pub(crate) fn single_argument<'a>(ty: &'a Type, spellings: &[&[&str]]) -> Option<&'a Type> {
    let path = spelled_path(ty, spellings)?;
    let PathArguments::AngleBracketed(arguments) = &path.path.segments.last()?.arguments else {
        return None;
    };
    match arguments.args.first()? {
        GenericArgument::Type(inner) if arguments.args.len() == 1 => Some(inner),
        _ => None,
    }
}

/// Extracts a string literal, or an error at `expr` with `message`.
pub(crate) fn string_literal(expr: &Expr, message: &str) -> Result<LitStr> {
    if let Expr::Lit(literal) = expr
        && let Lit::Str(value) = &literal.lit
    {
        Ok(value.clone())
    } else {
        Err(unsupported(expr, message))
    }
}

/// The identifier's text without a raw prefix.
pub(crate) fn ident_text(ident: &Ident) -> String {
    let raw = ident.to_string();
    raw.strip_prefix("r#").unwrap_or(&raw).to_string()
}

/// The declared identity of `ident` as a string literal (raw prefix stripped).
pub(crate) fn declared_name(ident: &Ident) -> LitStr {
    LitStr::new(&ident_text(ident), ident.span())
}

/// All declarative activation attributes in the facade.
pub(crate) const DECLARATIVE_ATTRIBUTES: &[&str] = &[
    "command",
    "service",
    "singleton",
    "before",
    "after",
    "finally",
    "middleware",
    "test",
];

/// All parameter markers owned by one of the declarative attributes.
pub(crate) const PARAMETER_MARKERS: &[&str] = &[
    "positional",
    "option",
    "args",
    "planned",
    "globals",
    "cancellation",
    "next",
    "context",
    "inject",
    "validate",
    "secret",
    "app",
];

/// Finds a declarative activation attribute outside `allowed`.
pub(crate) fn foreign_activation<'a>(
    attrs: &'a [Attribute],
    allowed: &[&str],
    facade: &Path,
) -> Option<&'a Attribute> {
    attrs.iter().find(|attr| {
        DECLARATIVE_ATTRIBUTES
            .iter()
            .any(|name| path_matches(attr.path(), &[name], facade))
            && !allowed
                .iter()
                .any(|name| path_matches(attr.path(), &[name], facade))
    })
}

/// Rejects a parameter marker owned by another declarative attribute.
pub(crate) fn reject_foreign_param_markers(
    attrs: &[Attribute],
    allowed: &[&str],
    owner: &str,
) -> Result<()> {
    for attr in attrs {
        let Some(name) = attr
            .path()
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
        else {
            continue;
        };
        if PARAMETER_MARKERS.contains(&name.as_str()) && !allowed.contains(&name.as_str()) {
            return Err(unsupported(
                attr,
                &format!("#[{name}] is not valid on {owner}"),
            ));
        }
    }
    Ok(())
}

/// Rejects a non-bare marker attribute (`#[name(...)]` / `#[name = ...]`).
pub(crate) fn require_bare_marker(attr: &Attribute, message: &str) -> Result<()> {
    if matches!(attr.meta, Meta::Path(_)) {
        Ok(())
    } else {
        Err(unsupported(attr, message))
    }
}

/// Whether `path` names one of the framework attributes in `names`.
///
/// A bare single-segment path is accepted, as is a path whose prefix
/// resolves the facade crate (for example `renamed_facade::service`). A
/// foreign path that merely ends in the same segment (for example
/// `other::service`) is rejected.
pub(crate) fn path_matches(path: &Path, names: &[&str], facade: &Path) -> bool {
    let Some(last) = path.segments.last() else {
        return false;
    };
    if !names.iter().any(|name| last.ident == *name) {
        return false;
    }
    if path.segments.len() == 1 {
        return true;
    }
    let prefix_len = path.segments.len() - 1;
    prefix_len == facade.segments.len()
        && path
            .segments
            .iter()
            .take(prefix_len)
            .zip(facade.segments.iter())
            .all(|(actual, expected)| actual.ident == expected.ident)
}

/// Whether `attr` names one of the framework attributes in `names`;
/// see [`path_matches`].
pub(crate) fn attribute_matches(attr: &Attribute, names: &[&str], facade: &Path) -> bool {
    path_matches(attr.path(), names, facade)
}

/// Returns the named fields of `item`, or an error at its type name
/// if it is not a named-field struct.
pub(crate) fn named_struct_fields<'a>(
    item: &'a syn::DeriveInput,
    message: &str,
) -> syn::Result<&'a syn::FieldsNamed> {
    let syn::Data::Struct(data) = &item.data else {
        return Err(unsupported(&item.ident, message));
    };
    let syn::Fields::Named(fields) = &data.fields else {
        return Err(unsupported(&item.ident, message));
    };
    Ok(fields)
}

/// Extracts the inline body of a module, or an error if the module is
/// not inline.
pub(crate) fn inline_items(item_mod: &syn::ItemMod) -> syn::Result<&[syn::Item]> {
    item_mod
        .content
        .as_ref()
        .map(|(_, items)| items.as_slice())
        .ok_or_else(|| {
            syn::Error::new(
                item_mod.ident.span(),
                "container attribute requires an inline module body",
            )
        })
}

/// Fresh `__coconsole_<name>` local at mixed site, so generated locals cannot capture or collide with user identifiers.
pub(crate) fn fresh_local(name: &str) -> Ident {
    format_ident!("__coconsole_{name}", span = Span::mixed_site())
}

/// Resolves the consumer's Cargo alias and generates an absolute extern path.
pub(crate) fn facade_path(span: Span) -> Result<Path> {
    package_path("coconsole", "the coconsole facade", "coconsole", span)
}

fn package_path(package: &str, unresolved: &str, alias_label: &str, span: Span) -> Result<Path> {
    let found = crate_name(package)
        .map_err(|error| Error::new(span, format!("cannot resolve {unresolved}: {error}")))?;

    match found {
        FoundCrate::Itself => Ok(syn::parse_quote_spanned!(span=> crate)),
        FoundCrate::Name(name) => {
            // Parsing replaces a direct `Ident::new_raw` call: special
            // identifiers such as `self` must produce a diagnostic rather than
            // a panic.
            let mut alias = syn::parse_str::<Ident>(&name)
                .or_else(|_| syn::parse_str::<Ident>(&format!("r#{name}")))
                .map_err(|_| {
                    Error::new(span, format!("invalid {alias_label} Cargo alias: {name}"))
                })?;
            alias.set_span(span);
            syn::parse2(quote_spanned!(span=> ::#alias))
        }
    }
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use quote::ToTokens;
    use syn::{Attribute, ItemFn, Path, Type};

    use super::{attribute_matches, conditional_attrs, ungroup};

    fn attrs(source: &str) -> Vec<syn::Attribute> {
        syn::parse_str::<ItemFn>(source)
            .expect("fixture function")
            .attrs
    }

    fn compact(tokens: &TokenStream) -> String {
        tokens
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    fn gates(source: &str) -> Vec<String> {
        conditional_attrs(&attrs(source))
            .expect("conditional attrs")
            .iter()
            .map(compact)
            .collect()
    }

    #[test]
    fn ordinary_cfg_is_forwarded() {
        assert_eq!(gates("#[cfg(any())] fn f() {}"), ["#[cfg(any())]"]);
    }

    #[test]
    fn nested_cfg_attr_is_forwarded() {
        assert_eq!(
            gates("#[cfg_attr(all(), cfg_attr(all(), cfg(any())))] fn f() {}"),
            ["#[cfg_attr(all(),cfg_attr(all(),cfg(any())))]"]
        );
    }

    #[test]
    fn non_conditional_attributes_are_not_forwarded() {
        assert!(gates("#[allow(dead_code)] fn f() {}").is_empty());
        assert!(gates("#[cfg_attr(all(), allow(dead_code))] fn f() {}").is_empty());
        assert!(gates("#[cfg_attr(all())] fn f() {}").is_empty());
        assert_eq!(
            gates("#[allow(dead_code)] #[cfg(any(unix))] fn f() {}"),
            ["#[cfg(any(unix))]"]
        );
    }

    fn parsed_attrs(source: &str) -> Vec<Attribute> {
        attrs(source)
    }

    #[test]
    fn attribute_matches_accepts_bare_and_facade_qualified_paths() {
        let parsed = parsed_attrs(
            "#[service] #[renamed_facade::service] #[other::service] #[renamed_facade::singleton] fn f() {}",
        );
        let facade: Path = syn::parse_str("::renamed_facade").expect("facade path");
        assert!(attribute_matches(
            &parsed[0],
            &["service", "singleton"],
            &facade
        ));
        assert!(attribute_matches(
            &parsed[1],
            &["service", "singleton"],
            &facade
        ));
        assert!(!attribute_matches(
            &parsed[2],
            &["service", "singleton"],
            &facade
        ));
        assert!(attribute_matches(
            &parsed[3],
            &["service", "singleton"],
            &facade
        ));
    }

    #[test]
    fn attribute_matches_rejects_other_name_or_longer_foreign_prefix() {
        let parsed = parsed_attrs(
            "#[command] #[renamed_facade::other::service] #[renamed_facade::service::extra] fn f() {}",
        );
        let facade: Path = syn::parse_str("::renamed_facade").expect("facade path");
        for attr in &parsed {
            assert!(!attribute_matches(attr, &["service", "singleton"], &facade));
        }
    }

    #[test]
    fn malformed_conditional_metadata_is_an_error() {
        assert!(conditional_attrs(&attrs("#[cfg_attr(all(), %%)] fn f() {}")).is_err());
    }

    #[test]
    fn ungroup_collapses_grouped_types() {
        let grouped = Type::Group(syn::TypeGroup {
            attrs: Vec::new(),
            group_token: syn::token::Group {
                span: proc_macro2::Span::call_site(),
            },
            elem: Box::new(syn::parse_str("bool").expect("inner type")),
        });
        assert_eq!(ungroup(&grouped).to_token_stream().to_string(), "bool");
        assert!(matches!(ungroup(&grouped), Type::Path(_)));

        let parenthesized: Type = syn::parse_str("((bool))").expect("parenthesized type");
        assert_eq!(
            ungroup(&parenthesized).to_token_stream().to_string(),
            "bool"
        );

        let reference: Type = syn::parse_str("&bool").expect("reference type");
        assert_eq!(ungroup(&reference).to_token_stream().to_string(), "& bool");
    }

    #[test]
    fn parse_options_rejects_malformed_metadata() {
        let tokens: TokenStream = "a = ,".parse().expect("tokens");
        assert!(super::parse_options(tokens).is_err());
        let tokens: TokenStream = "a, b = 1".parse().expect("tokens");
        assert_eq!(super::parse_options(tokens).expect("options").len(), 2);
    }

    #[test]
    fn unsupported_carries_the_given_message() {
        let ty: Type = syn::parse_str("u32").expect("type");
        let err = super::unsupported(&ty, "custom diagnostic");
        assert_eq!(err.to_string(), "custom diagnostic");
    }
}
