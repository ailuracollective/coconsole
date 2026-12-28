//! Type inspection and normalization helpers.

use syn::{
    GenericArgument, PathArguments, PathSegment, Type, TypePath, punctuated::Punctuated,
    token::Comma,
};

/// Strips top-level parentheses and macro token groups from a type.
pub fn ungroup(mut ty: &Type) -> &Type {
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
pub fn spelled_path<'a>(ty: &'a Type, spellings: &[&[&str]]) -> Option<&'a TypePath> {
    spelled_by(ty, |segments| {
        spellings.iter().any(|spelling| {
            segments.len() == spelling.len()
                && segments
                    .iter()
                    .zip(spelling.iter())
                    .all(|(segment, name)| segment.ident == *name)
        })
    })
}

fn spelled_by(
    ty: &Type,
    matches_spelling: impl Fn(&syn::punctuated::Punctuated<PathSegment, syn::token::PathSep>) -> bool,
) -> Option<&TypePath> {
    let Type::Path(path) = ungroup(ty) else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    matches_spelling(&path.path.segments).then_some(path)
}

/// Returns the sole type argument of a spelled generic path
/// (`Option<T>`, `Vec<T>`, ...), when it has exactly one.
pub fn single_argument<'a>(ty: &'a Type, spellings: &[&[&str]]) -> Option<&'a Type> {
    sole_argument(spelled_path(ty, spellings)?)
}

/// Returns the last segment of `ty`'s path (after ungrouping), when
/// `ty` is a path type without a qualified self type.
pub fn last_segment(ty: &Type) -> Option<&PathSegment> {
    let Type::Path(path) = ungroup(ty) else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    path.path.segments.last()
}

/// Whether `ty` names `expected` as its final path segment.
pub fn last_is(ty: &Type, expected: &str) -> bool {
    last_segment(ty).is_some_and(|segment| segment.ident == expected)
}

/// Returns the angle-bracketed type arguments of `ty`'s last segment.
pub fn type_arguments(ty: &Type) -> Option<&Punctuated<GenericArgument, Comma>> {
    let PathArguments::AngleBracketed(arguments) = &last_segment(ty)?.arguments else {
        return None;
    };
    Some(&arguments.args)
}

fn sole_argument(path: &TypePath) -> Option<&Type> {
    let PathArguments::AngleBracketed(arguments) = &path.path.segments.last()?.arguments else {
        return None;
    };
    match arguments.args.first()? {
        GenericArgument::Type(inner) if arguments.args.len() == 1 => Some(inner),
        _ => None,
    }
}
