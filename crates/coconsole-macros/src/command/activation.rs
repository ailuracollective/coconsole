//! Duplicate-activation detection for command handlers.

use syn::Path;

pub(super) fn activates_hook(path: &Path, facade: &Path) -> bool {
    crate::support::path_matches(path, &["before", "after", "finally"], facade)
}

pub(super) fn activates_command(path: &Path, facade: &Path) -> bool {
    crate::support::path_matches(path, &["command"], facade)
}
