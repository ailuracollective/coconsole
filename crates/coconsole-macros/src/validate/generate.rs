//! Subtype classification for `#[validate(...)]`: the spelled
//! primitive family of a field type. One taxonomy only —
//! [`Family`] — used for compatibility enforcement; generation
//! itself is fixed per rule module. Type-shape spellings come from
//! [`crate::type_shapes`].

use syn::Type;

use crate::domain::support::ungroup;
use crate::domain::type_shapes::{option_argument, vec_argument};

use super::Family;

const NUMERIC_SPELLINGS: &[&str] = &[
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32",
    "f64",
];

fn spelled_last(ty: &Type) -> Option<String> {
    let Type::Path(path) = ungroup(ty) else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    path.path
        .segments
        .last()
        .map(|segment| crate::domain::support::ident_text(&segment.ident))
}

/// The family of a field type, unwrapping one `Option`.
///
/// Collections require a canonical `Vec` spelling ([`vec_argument`]),
/// exactly like the repeatable-input classification: `my::Vec<T>` is
/// not a collection for validation either, so both macro layers
/// agree on which spellings name a `Vec`. An unknown family leaves
/// rule compatibility unchecked rather than guessing.
pub(super) fn family_of(ty: &Type) -> Option<Family> {
    let inner = option_argument(ty).unwrap_or(ty);
    if matches!(inner, Type::Array(_)) || vec_argument(inner).is_some() {
        return Some(Family::Collections);
    }
    match spelled_last(inner).as_deref() {
        Some(name) if NUMERIC_SPELLINGS.contains(&name) => Some(Family::Numeric),
        Some("String") => Some(Family::Text),
        Some("char") => Some(Family::Char),
        Some("bool") => Some(Family::Bool),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use syn::Type;

    use super::family_of;
    use crate::validate::Family;

    #[test]
    fn collections_require_canonical_vec_spellings() {
        for source in [
            "Vec<u32>",
            "std::vec::Vec<u8>",
            "Option<Vec<String>>",
            "[u8; 3]",
        ] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert_eq!(family_of(&ty), Some(Family::Collections), "{source}");
        }
        // Same canonical-spelling rule as the repeatable-input
        // classification: a foreign `Vec` path is not a collection.
        for source in ["my::Vec<u32>", "Vec", "Vec<u32, u8>"] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert_eq!(family_of(&ty), None, "{source}");
        }
    }
}
