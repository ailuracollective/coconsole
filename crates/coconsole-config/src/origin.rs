//! Source identity for provenance and redacted diagnostics.

use std::fmt;
use std::path::{Path, PathBuf};

/// Identifies the source that won a document or a value, for
/// provenance and redacted diagnostics.
///
/// The `label` is a developer-chosen source name (for example
/// `"project"`, `"environment"`, or a downstream layer name) and
/// the optional `path` is the file the source read, when it read
/// one. Labels are names, never values: putting a configuration
/// value in a label would defeat error redaction, which treats the
/// origin as safe to display.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SourceOrigin {
    label: String,
    path: Option<PathBuf>,
}

impl SourceOrigin {
    /// An origin with only a label (for sources that read no file,
    /// such as an environment snapshot or explicit overrides).
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            path: None,
        }
    }

    /// An origin naming a layer and the file it read.
    pub fn with_path(label: impl Into<String>, path: impl AsRef<Path>) -> Self {
        Self {
            label: label.into(),
            path: Some(path.as_ref().to_path_buf()),
        }
    }

    /// The developer-chosen source name.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The file this source read, if it read one.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

impl fmt::Display for SourceOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label)?;
        if let Some(path) = &self.path {
            let rendered = path.display().to_string();
            if rendered != self.label {
                write!(f, " ({rendered})")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::SourceOrigin;

    #[test]
    fn origin_display_should_name_label_and_path() {
        let origin = SourceOrigin::with_path("project", Path::new("/tmp/app/config.toml"));
        assert_eq!(origin.to_string(), "project (/tmp/app/config.toml)");
        assert_eq!(origin.label(), "project");
        assert_eq!(origin.path(), Some(Path::new("/tmp/app/config.toml")));
    }

    #[test]
    fn origin_display_should_not_repeat_path_when_label_is_the_path() {
        let origin =
            SourceOrigin::with_path("/tmp/app/config.toml", Path::new("/tmp/app/config.toml"));
        assert_eq!(origin.to_string(), "/tmp/app/config.toml");
    }
}
