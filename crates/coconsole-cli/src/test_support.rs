//! Small test-only helpers for the coconsole CLI crate.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A unique self-cleaning temporary directory for tests.
pub struct TempDir(PathBuf);

impl TempDir {
    /// Creates an anonymous unique temporary directory.
    pub fn new() -> Self {
        Self::with_label("scratch")
    }

    /// Creates a unique temporary directory namespaced by `label`.
    pub fn with_label(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let safe: String = label
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let path = std::env::temp_dir().join(format!(
            "coconsole-{safe}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create test scratch directory");
        Self(path)
    }

    /// The directory path.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
