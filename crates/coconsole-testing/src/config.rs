//! Temporary configuration documents.

use std::path::{Path, PathBuf};

use crate::dir::TestDir;

/// A configuration file written to a self-cleaning temporary directory.
///
/// ```rust
/// use coconsole_testing::TestConfig;
///
/// let config = TestConfig::from_toml("[server]\nport = 8080\n");
///
/// assert!(config.path().ends_with("config.toml"));
/// assert!(config.path().exists());
/// ```
pub struct TestConfig {
    dir: TestDir,
    path: PathBuf,
}

impl TestConfig {
    /// Writes `contents` as `config.toml` inside a fresh temporary directory.
    pub fn from_toml(contents: impl AsRef<[u8]>) -> Self {
        let dir = TestDir::with_label("coconsole-config");
        let path = dir.write("config.toml", contents);
        Self { dir, path }
    }

    /// The written configuration file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The temporary directory holding the configuration.
    pub fn directory(&self) -> &Path {
        self.dir.path()
    }

    /// Writes an additional file beside the configuration.
    pub fn write(&self, name: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> PathBuf {
        self.dir.write(name, contents)
    }
}
