//! Layered loading assembly over the source adapters.

use std::fmt;
use std::path::PathBuf;

#[cfg(feature = "environment")]
use crate::adapters::environment::EnvironmentSource;
use crate::adapters::toml::TomlFileSource;
use crate::document::SourceDocument;
#[cfg(feature = "environment")]
use crate::environment::Environment;
use crate::error::ConfigError;
use crate::merge::{LayerStack, MergeError, MergedConfiguration};
use crate::source::ConfigSource;

/// One environment layer: the snapshot provider and its explicit mappings.
#[cfg(feature = "environment")]
type EnvironmentLayer = (Box<dyn Environment>, Vec<(String, String)>);

/// Assembles the conventional configuration layers from files and the
/// environment.
///
/// Precedence is [`LayerStack`]'s: defaults, then user, project and
/// environment, then overrides. Setting an explicit config file replaces the
/// user/project/environment layers (the `--config` sole-source rule);
/// defaults and overrides still apply around it.
///
/// User and project files that do not exist are skipped: an application
/// running without them is normal. An explicit config file must exist.
#[derive(Default)]
pub struct Loader {
    defaults: Option<SourceDocument>,
    user: Option<PathBuf>,
    project: Option<PathBuf>,
    #[cfg(feature = "environment")]
    environment: Option<EnvironmentLayer>,
    explicit: Option<PathBuf>,
    overrides: Option<SourceDocument>,
}

impl Loader {
    /// An empty loader: merging it yields an empty configuration.
    pub fn new() -> Self {
        Self::default()
    }

    /// The lowest-precedence layer: compiled-in defaults.
    #[must_use]
    pub fn defaults(mut self, document: SourceDocument) -> Self {
        self.defaults = Some(document);
        self
    }

    /// The user-settings TOML file, skipped when absent.
    #[must_use]
    pub fn user_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.user = Some(path.into());
        self
    }

    /// The project-settings TOML file, skipped when absent.
    #[must_use]
    pub fn project_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.project = Some(path.into());
        self
    }

    /// The environment snapshot provider plus explicit
    /// `(variable, document key)` mappings.
    #[cfg(feature = "environment")]
    #[must_use]
    pub fn environment(
        mut self,
        environment: Box<dyn Environment>,
        mappings: Vec<(String, String)>,
    ) -> Self {
        self.environment = Some((environment, mappings));
        self
    }

    /// The explicit `--config` file: when set, it is the only
    /// file-or-environment source, and it must exist.
    #[must_use]
    pub fn config_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.explicit = Some(path.into());
        self
    }

    /// The highest-precedence layer: explicit per-field overrides.
    #[must_use]
    pub fn overrides(mut self, document: SourceDocument) -> Self {
        self.overrides = Some(document);
        self
    }

    /// Loads and merges the assembled layers.
    ///
    /// # Errors
    ///
    /// Returns [`LoadError::Source`] when a configured source cannot be
    /// read or parsed, and [`LoadError::Merge`] when the merged snapshot is
    /// rejected.
    pub fn load(self) -> Result<MergedConfiguration, LoadError> {
        let mut stack = LayerStack::new();
        if let Some(defaults) = self.defaults {
            stack = stack.defaults(defaults);
        }
        if let Some(explicit) = self.explicit {
            stack = stack.sole_source(load_toml("config", explicit)?);
        } else {
            if let Some(user) = self.user.filter(|path| path.exists()) {
                stack = stack.user(load_toml("user", user)?);
            }
            if let Some(project) = self.project.filter(|path| path.exists()) {
                stack = stack.project(load_toml("project", project)?);
            }
            #[cfg(feature = "environment")]
            if let Some((environment, mappings)) = self.environment {
                stack = stack.environment(EnvironmentSource::new(environment, mappings).load()?);
            }
        }
        if let Some(overrides) = self.overrides {
            stack = stack.overrides(overrides);
        }
        stack.merge().map_err(LoadError::Merge)
    }
}

fn load_toml(
    label: &str,
    path: impl AsRef<std::path::Path>,
) -> Result<SourceDocument, ConfigError> {
    TomlFileSource::with_label(label, path.as_ref()).load()
}

/// A loader failure: one source could not be read, or the merge was
/// rejected.
#[derive(Debug)]
pub enum LoadError {
    /// A configured source failed to load.
    Source(ConfigError),
    /// The merged layers were rejected.
    Merge(MergeError),
}

impl From<ConfigError> for LoadError {
    fn from(error: ConfigError) -> Self {
        Self::Source(error)
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => write!(f, "configuration source failed: {error}"),
            Self::Merge(error) => write!(f, "configuration merge failed: {error}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Source(error) => Some(error),
            Self::Merge(error) => Some(error),
        }
    }
}
