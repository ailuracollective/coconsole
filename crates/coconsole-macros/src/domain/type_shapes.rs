//! Canonical type-shape classification shared by every macro layer.
//!
//! Spellings of `Option`, `Vec` and `bool` are declared once here; input,
//! service, validation and config code consume these helpers instead of
//! re-listing the paths with their own matching rules.

use syn::Type;

use crate::domain::support;

/// Returns the binding type inside `Option<T>`, when the whole type is that path.
pub(crate) fn option_argument(ty: &Type) -> Option<&Type> {
    support::single_argument(
        ty,
        &[
            &["Option"],
            &["core", "option", "Option"],
            &["std", "option", "Option"],
        ],
    )
}

/// Returns the element type inside `Vec<T>`, when the whole type is that path.
pub(crate) fn vec_argument(ty: &Type) -> Option<&Type> {
    support::single_argument(
        ty,
        &[
            &["Vec"],
            &["core", "vec", "Vec"],
            &["std", "vec", "Vec"],
            &["alloc", "vec", "Vec"],
        ],
    )
}

/// Returns the element type of a repeatable flag type: `Vec<T>` or `Option<Vec<T>>`.
pub(crate) fn repeatable_element(ty: &Type) -> Option<&Type> {
    vec_argument(ty).or_else(|| option_argument(ty).and_then(vec_argument))
}

/// Whether `ty` spells `bool` through any primitive alias path.
pub(crate) fn is_bool(ty: &Type) -> bool {
    support::spelled_path(
        ty,
        &[
            &["bool"],
            &["core", "primitive", "bool"],
            &["std", "primitive", "bool"],
        ],
    )
    .is_some()
}

/// Whether `ty` spells `Option<T>`.
pub(crate) fn is_option(ty: &Type) -> bool {
    option_argument(ty).is_some()
}
