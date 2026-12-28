//! Private attribute grammar, span diagnostics and generated facade paths.
//!
//! Generic helpers live in `crate::kernel`; only the
//! coconsole-specific vocabulary and activation logic live here.

pub(crate) use crate::kernel::companion::Companion;
pub(crate) use crate::kernel::options::OptionsParser;
pub(crate) use crate::kernel::registrar::Registrar;
pub(crate) use crate::kernel::{
    attribute_matches, bare_marker, bare_meta, bool_literal, claim_once, conditional_attrs,
    declared_name, forbid_activation, ident_text, inline_items, last_segment, list_options,
    marker_options, named_fields, param_attrs, parse_options, path_matches, single_argument,
    spelled_path, string_literal, take_activation, type_arguments, ungroup, unsupported,
};

use proc_macro2::Span;
use syn::{Attribute, Ident, Path, Result};

/// Convenience: checks whether `path` activates any of the named attributes.
pub(crate) fn activates(path: &Path, names: &[&str], facade: &Path) -> bool {
    path_matches(path, names, facade)
}

/// Finds the bare parameter marker `name`, claiming its singleton
/// slot: rejects a non-bare use and a second declaration.
pub(crate) fn claim_marker<'a>(
    attrs: &'a [Attribute],
    name: &str,
    seen: &mut bool,
    bare_message: &str,
    duplicate_message: &str,
) -> Result<Option<&'a Attribute>> {
    let Some(marker) = attrs.iter().find(|attr| attr.path().is_ident(name)) else {
        return Ok(None);
    };
    bare_marker(marker, bare_message)?;
    claim_once(seen, marker, duplicate_message)?;
    Ok(Some(marker))
}

// --- coconsole-specific annotation vocabulary ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnnotationVocabulary {
    pub command: &'static str,
    pub service: &'static str,
    pub singleton: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub finally: &'static str,
    pub middleware: &'static str,
    pub test: &'static str,
    pub positional: &'static str,
    pub option: &'static str,
    pub args: &'static str,
    pub planned: &'static str,
    pub globals: &'static str,
    pub cancellation: &'static str,
    pub next: &'static str,
    pub context: &'static str,
    pub inject: &'static str,
    pub validate: &'static str,
    pub secret: &'static str,
    pub app: &'static str,
    pub facade_crate: &'static str,
}

pub const DEFAULT_VOCABULARY: AnnotationVocabulary = AnnotationVocabulary {
    command: "command",
    service: "service",
    singleton: "singleton",
    before: "before",
    after: "after",
    finally: "finally",
    middleware: "middleware",
    test: "test",
    positional: "positional",
    option: "option",
    args: "args",
    planned: "planned",
    globals: "globals",
    cancellation: "cancellation",
    next: "next",
    context: "context",
    inject: "inject",
    validate: "validate",
    secret: "secret",
    app: "app",
    facade_crate: "coconsole",
};

pub fn vocabulary() -> AnnotationVocabulary {
    DEFAULT_VOCABULARY
}

pub fn foreign_activation<'a>(
    attrs: &'a [Attribute],
    allowed: &[&str],
    facade: &Path,
) -> Option<&'a Attribute> {
    let vocab = vocabulary();
    let declarative: [&str; 8] = [
        vocab.command,
        vocab.service,
        vocab.singleton,
        vocab.before,
        vocab.after,
        vocab.finally,
        vocab.middleware,
        vocab.test,
    ];
    attrs.iter().find(|attr| {
        declarative
            .iter()
            .any(|name| path_matches(attr.path(), &[*name], facade))
            && !path_matches(attr.path(), allowed, facade)
    })
}

/// The lifecycle hook kinds, from core's `HookKind`: the single
/// list every macro component maps attribute spellings through.
pub(crate) fn hook_kinds() -> [coconsole_core::lifecycle::HookKind; 3] {
    use coconsole_core::lifecycle::HookKind;
    [HookKind::Before, HookKind::After, HookKind::Finally]
}

/// The lifecycle hook attribute spellings (`before`/`after`/
/// `finally`), derived from core's `HookKind` `Display` so they
/// cannot drift from the kinds the generated descriptors carry.
pub(crate) fn hook_spellings() -> Vec<String> {
    hook_kinds().iter().map(ToString::to_string).collect()
}

pub fn reject_foreign(attrs: &[Attribute], allowed: &[&str], owner: &str) -> Result<()> {
    let vocab = vocabulary();
    let markers: [&str; 12] = [
        vocab.positional,
        vocab.option,
        vocab.args,
        vocab.planned,
        vocab.globals,
        vocab.cancellation,
        vocab.next,
        vocab.context,
        vocab.inject,
        vocab.validate,
        vocab.secret,
        vocab.app,
    ];
    for attr in attrs {
        let Some(name) = attr
            .path()
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
        else {
            continue;
        };
        if markers.contains(&name.as_str()) && !allowed.contains(&name.as_str()) {
            return Err(unsupported(
                attr,
                &format!("#[{name}] is not valid on {owner}"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn reject_foreign_inputs(
    inputs: &syn::punctuated::Punctuated<syn::FnArg, syn::token::Comma>,
    allowed: &[&str],
    owner: &str,
) -> Result<()> {
    for input in inputs {
        if let syn::FnArg::Typed(typed) = input {
            reject_foreign(&typed.attrs, allowed, owner)?;
        }
    }
    Ok(())
}

// --- coconsole-specific facade path / fresh local wrappers ---

pub fn facade_path(span: Span) -> Result<Path> {
    crate::kernel::crate_path(vocabulary().facade_crate, span)
}

pub fn fresh_local(name: &str) -> Ident {
    crate::kernel::fresh_local(vocabulary().facade_crate, name)
}
