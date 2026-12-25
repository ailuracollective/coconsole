//! The format-neutral source adapter contract.
//!
//! An external developer implements [`ConfigSource`] for a new
//! configuration format and produces a [`SourceDocument`]: a tree of
//! this crate's own [`Value`] enum bounded by a root table. Merge,
//! validation, and provenance code consume only that
//! neutral tree; no file-format value type appears in this module,
//! so adapters never leak their format's model into the core
//! contract. Each adapter translates its own syntax toward the
//! tree as written — TOML keys and tables map as written, and any
//! other format's mappings are owned by that adapter.

use std::path::Path;

use crate::document::SourceDocument;
use crate::error::ConfigError;
use crate::origin::SourceOrigin;

/// Normalizes an extension for the gate: a leading dot is dropped
/// and ASCII case is folded, so `"toml"`, `".toml"`, and `"TOML"`
/// all compare equal.
pub(crate) fn normalize_extension(extension: &str) -> String {
    extension
        .strip_prefix('.')
        .unwrap_or(extension)
        .to_ascii_lowercase()
}

/// A configuration source an adapter implements (extension
/// surface). External adapters implement this trait against the
/// public API alone; the conformance kit in `tests/` validates the
/// result.
///
/// `load` is synchronous. Implementations must return errors that
/// carry no secret values (see [`ConfigError`]): the trait's
/// extension gate and the error enum are built so a correctly
/// written adapter cannot leak file contents through diagnostics.
pub trait ConfigSource: Send + Sync {
    /// The origin stamped on everything this source produces.
    fn origin(&self) -> SourceOrigin;

    /// The file extensions this source parses, without regard to
    /// case or a leading dot (for example `&["toml"]`).
    ///
    /// The default declares no extensions: a source with no file
    /// syntax (an in-memory snapshot, for instance) rejects every
    /// path that carries an extension at the gate, while an
    /// extensionless path still passes (the parser alone decides
    /// there), so such a source is normally loaded directly rather
    /// than through a path. File-based adapters override this.
    fn supported_extensions(&self) -> &[&str] {
        &[]
    }

    /// The pre-parse extension gate: decides whether `path` may be
    /// handed to this source's parser at all.
    ///
    /// A path with no extension always passes — the parser alone
    /// decides validity there. A path whose extension is not in
    /// [`ConfigSource::supported_extensions`] fails before any
    /// parsing, so an unsupported file (for example `.env` where
    /// TOML is expected) is rejected unread.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::UnsupportedExtension`] when `path`
    /// carries an extension this source does not declare.
    fn check_extension(&self, path: &Path) -> Result<(), ConfigError> {
        let Some(extension) = path.extension() else {
            return Ok(());
        };
        let found = normalize_extension(&extension.to_string_lossy());
        let supported: Vec<String> = self
            .supported_extensions()
            .iter()
            .map(|declared| normalize_extension(declared))
            .collect();
        if supported.contains(&found) {
            Ok(())
        } else {
            Err(ConfigError::UnsupportedExtension {
                origin: self.origin(),
                extension: found,
                supported,
            })
        }
    }

    /// Loads this source into a neutral [`SourceDocument`].
    ///
    /// Implementations stamp the returned document with
    /// [`ConfigSource::origin`]; the loader relies on that stamp
    /// for provenance. File-based implementations should run
    /// [`ConfigSource::check_extension`] before reading or parsing,
    /// so the gate holds even when `load` is called directly.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigError`] redacted by construction: it may
    /// name the source, a file, an extension, or a line/column
    /// position, but never a configuration value.
    fn load(&self) -> Result<SourceDocument, ConfigError>;
}

#[cfg(test)]
mod tests {
    use super::normalize_extension;

    #[test]
    fn normalize_extension_should_fold_case_and_leading_dot() {
        assert_eq!(normalize_extension("toml"), "toml");
        assert_eq!(normalize_extension(".TOML"), "toml");
        assert_eq!(normalize_extension("Env"), "env");
    }
}
