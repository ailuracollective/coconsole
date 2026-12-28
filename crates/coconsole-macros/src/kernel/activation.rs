//! Foreign-attribute and marker validation helpers.

use syn::{Attribute, Ident, Meta, Path, Result};

use crate::kernel::diag::unsupported;

/// Rejects a non-bare marker attribute (`#[name(...)]` / `#[name = ...]`).
/// The diagnostic spans the whole attribute, unlike [`bare_meta`].
pub fn bare_marker(attr: &Attribute, message: &str) -> Result<()> {
    if matches!(attr.meta, Meta::Path(_)) {
        Ok(())
    } else {
        Err(unsupported(attr, message))
    }
}

/// Rejects a non-bare marker meta (`name(...)` / `name = ...`).
pub fn bare_meta(meta: &Meta, message: &str) -> Result<()> {
    if matches!(meta, Meta::Path(_)) {
        Ok(())
    } else {
        Err(unsupported(meta, message))
    }
}

/// Whether `path` names one of the framework attributes in `names`.
///
/// A bare single-segment path is accepted, as is a path whose prefix
/// resolves the crate (for example `some_crate::service`). A
/// foreign path that merely ends in the same segment (for example
/// `other::service`) is rejected.
pub fn path_matches(path: &Path, names: &[&str], crate_path: &Path) -> bool {
    matches_by(path, crate_path, |last| {
        names.iter().any(|name| *last == *name)
    })
}

fn matches_by(path: &Path, crate_path: &Path, matches_name: impl Fn(&Ident) -> bool) -> bool {
    let Some(last) = path.segments.last() else {
        return false;
    };
    if !matches_name(&last.ident) {
        return false;
    }
    if path.segments.len() == 1 {
        return true;
    }
    let prefix_len = path.segments.len() - 1;
    prefix_len == crate_path.segments.len()
        && path
            .segments
            .iter()
            .take(prefix_len)
            .zip(crate_path.segments.iter())
            .all(|(actual, expected)| actual.ident == expected.ident)
}

/// Whether `attr` names one of the framework attributes in `names`;
/// see [`path_matches`].
pub fn attribute_matches(attr: &Attribute, names: &[&str], crate_path: &Path) -> bool {
    path_matches(attr.path(), names, crate_path)
}

/// Finds the first attribute activating any of `names`.
pub fn find_activation<'a>(
    attrs: &'a [Attribute],
    names: &[&str],
    crate_path: &Path,
) -> Option<&'a Attribute> {
    attrs
        .iter()
        .find(|attr| attribute_matches(attr, names, crate_path))
}

/// Rejects when any attribute activates one of `names`.
pub fn forbid_activation(
    attrs: &[Attribute],
    names: &[&str],
    crate_path: &Path,
    message: &str,
) -> Result<()> {
    match find_activation(attrs, names, crate_path) {
        Some(attr) => Err(unsupported(attr, message)),
        None => Ok(()),
    }
}

/// Removes and returns the first attribute activating any of `names`.
pub fn take_activation(
    attrs: &mut Vec<Attribute>,
    names: &[&str],
    crate_path: &Path,
) -> Option<Attribute> {
    let position = attrs
        .iter()
        .position(|attr| attribute_matches(attr, names, crate_path))?;
    Some(attrs.remove(position))
}
