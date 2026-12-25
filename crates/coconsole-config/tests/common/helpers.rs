//! Conformance kit shared by this crate's integration tests.
//!
//! Each integration test file is its own crate, so the generic checks
//! an external adapter author needs live here and are pulled in with
//! `mod common;`. The checks are written against the public contract
//! only (`ConfigSource`, `SourceDocument`, `ConfigError`): point them
//! at any adapter — in this crate or a downstream one — to validate
//! origin reporting, load shape, and error redaction without
//! modifying `coconsole-config`. Copy this module into a downstream
//! crate's `tests/common/` and call the `assert_*` helpers with that
//! crate's adapter type.
use coconsole_config::{ConfigError, ConfigSource, SourceDocument, SourceOrigin, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Sentinel secret shared by the redaction tests.
pub const SECRET: &str = "s3cr3t-sentinel-value";

/// Shared self-cleaning scratch directory for config tests.
pub struct TestDir(PathBuf);

impl TestDir {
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

    /// Writes `contents` to `name` inside the directory and returns its path.
    pub fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create test file parent directory");
        }
        fs::write(&path, contents).expect("write test file");
        path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Creates a fresh empty directory namespaced by `test_name`.
pub fn test_dir(test_name: &str) -> TestDir {
    TestDir::with_label(test_name)
}

/// Conformance check: a loaded document carries the source's origin.
pub fn assert_origin_reporting(source: &dyn ConfigSource) {
    let document = source.load().expect("source loads its document");
    assert_eq!(
        document.origin(),
        &source.origin(),
        "document origin must be the winning source origin"
    );
}
/// Conformance check: neither the rendered nor the debug form of an
/// error may contain any of the given secret byte strings, wherever
/// the error came from.
pub fn assert_error_redacts_secrets(error: &ConfigError, secrets: &[&str]) {
    let rendered = error.to_string();
    let debugged = format!("{error:?}");
    for secret in secrets {
        assert!(
            !rendered.contains(secret),
            "error display must not contain secret bytes: {rendered}"
        );
        assert!(
            !debugged.contains(secret),
            "error debug must not contain secret bytes: {debugged}"
        );
    }
}
/// Conformance check: redaction plus no attached upstream source.
pub fn assert_error_redacts_secrets_without_source(error: &ConfigError, secrets: &[&str]) {
    assert_error_redacts_secrets(error, secrets);
    assert!(
        std::error::Error::source(error).is_none(),
        "upstream error attached"
    );
}

/// A minimal adapter written from outside the crate, against the
/// public contract only: no file-format types appear here. It proves
/// the extension surface a downstream author actually gets.
pub struct InMemorySource {
    /// Origin stamped on the loaded document and its errors.
    pub origin: SourceOrigin,
    /// Root table the source serves.
    pub root: BTreeMap<String, Value>,
    /// Whether loading fails instead of serving `root`.
    pub fail: bool,
}

impl InMemorySource {
    /// A source that loads `root` under `origin`.
    pub fn new(origin: SourceOrigin, root: BTreeMap<String, Value>) -> Self {
        Self {
            origin,
            root,
            fail: false,
        }
    }

    /// A source whose load reports an invalid document.
    pub fn failing(origin: SourceOrigin, root: BTreeMap<String, Value>) -> Self {
        Self {
            origin,
            root,
            fail: true,
        }
    }
}

impl ConfigSource for InMemorySource {
    fn origin(&self) -> SourceOrigin {
        self.origin.clone()
    }

    fn load(&self) -> Result<SourceDocument, ConfigError> {
        if self.fail {
            return Err(ConfigError::InvalidDocument {
                origin: self.origin.clone(),
                reason: "in-memory document is invalid",
            });
        }
        Ok(SourceDocument::new(self.origin.clone(), self.root.clone()))
    }
}

/// Conformance check: the pre-parse extension gate accepts a
/// supported extension, rejects an unsupported one, and accepts a
/// path without an extension (the parser alone decides there).
pub fn assert_extension_gate(
    source: &dyn ConfigSource,
    supported_path: &Path,
    unsupported_path: &Path,
    extensionless_path: &Path,
) {
    source
        .check_extension(supported_path)
        .expect("supported extension passes the gate");
    let rejected = source
        .check_extension(unsupported_path)
        .expect_err("unsupported extension is rejected before parsing");
    assert!(
        matches!(rejected, ConfigError::UnsupportedExtension { .. }),
        "unsupported extension must fail as UnsupportedExtension, got {rejected:?}"
    );
    source
        .check_extension(extensionless_path)
        .expect("extensionless path is left to the parser");
}

/// Builds a neutral table value from string-keyed entries.
pub fn table(entries: &[(&str, Value)]) -> Value {
    Value::Table(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

/// Builds a source document with a fresh origin label and root entries.
pub fn document(label: &str, entries: &[(&str, Value)]) -> SourceDocument {
    SourceDocument::new(
        SourceOrigin::new(label),
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}
