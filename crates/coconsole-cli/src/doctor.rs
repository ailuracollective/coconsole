//! Structural diagnostics for a generated project.
//!
//! The doctor verifies the files every project owns and the marker contract
//! the generators rely on. It never guesses: a missing, duplicated or
//! inverted marker pair is reported as a failure for that area.

use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

use crate::codegen::Item;

/// One diagnostic check.
pub struct Check {
    /// Checked subject, relative to the project root.
    label: String,
    /// Failure detail; `None` when the check passed.
    failure: Option<String>,
}

impl Check {
    /// A passing check.
    fn ok(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            failure: None,
        }
    }

    /// A failing check.
    fn failed(label: impl Into<String>, failure: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            failure: Some(failure.into()),
        }
    }

    /// Whether the check passed.
    pub fn healthy(&self) -> bool {
        self.failure.is_none()
    }
}

impl fmt::Display for Check {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.failure {
            Some(failure) => write!(formatter, "fail  {}: {failure}", self.label),
            None => write!(formatter, "ok    {}", self.label),
        }
    }
}

/// Result of one doctor run.
pub struct Report {
    /// Diagnosed project root.
    root: PathBuf,
    /// Checks in display order.
    checks: Vec<Check>,
}

impl Report {
    /// Whether every check passed.
    pub fn healthy(&self) -> bool {
        self.checks.iter().all(Check::healthy)
    }

    /// Number of failed checks.
    pub fn failures(&self) -> usize {
        self.checks.iter().filter(|check| !check.healthy()).count()
    }

    /// Human-readable report.
    pub fn render(&self) -> String {
        let mut report = format!("coconsole doctor: {}\n", self.root.display());
        for check in &self.checks {
            report.push_str(&check.to_string());
            report.push('\n');
        }
        let checks = self.checks.len();
        let failures = self.failures();
        report.push_str(&format!(
            "\n{checks} {}, {failures} {}",
            plural(checks, "check"),
            plural(failures, "failure"),
        ));
        report
    }
}

/// `singular` or its `s`-suffixed plural, for one count.
fn plural(count: usize, singular: &str) -> String {
    if count == 1 {
        singular.to_owned()
    } else {
        format!("{singular}s")
    }
}

/// Diagnoses the project rooted at `root`.
pub fn diagnose(root: &Path) -> Report {
    let mut checks = vec![
        file_check(root, "Cargo.toml"),
        file_check(root, "src/main.rs"),
    ];
    // Services and singletons share a file and its markers, so the areas are
    // checked once each.
    for item in [Item::Command, Item::Service, Item::BeforeHook] {
        checks.push(marker_check(root, item));
    }
    Report {
        root: root.to_path_buf(),
        checks,
    }
}

/// Checks that one required file exists.
fn file_check(root: &Path, relative: &str) -> Check {
    if root.join(relative).is_file() {
        Check::ok(relative)
    } else {
        Check::failed(relative, "not found")
    }
}

/// Checks that the area file has exactly one ordered marker pair.
fn marker_check(root: &Path, item: Item) -> Check {
    let relative = item.path();
    let source = match fs::read_to_string(root.join(relative)) {
        Ok(source) => source,
        Err(error) => return Check::failed(relative, error.to_string()),
    };
    let (begin, end) = item.markers();
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    if crate::codegen::marker_end_index(&lines, begin, end).is_some() {
        Check::ok(relative)
    } else {
        let (begins, ends) = crate::codegen::marker_counts(&source, begin, end);
        Check::failed(
            relative,
            format!("expected one ordered {begin} / {end} pair, found {begins} / {ends}"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scaffold::{self, NewProject};
    use crate::test_support::TempDir;

    fn project(directory: &Path) -> PathBuf {
        let directory_text = directory.to_str().unwrap();
        let request = NewProject {
            name: "demo",
            directory: directory_text,
            template: "minimal",
            parts: &[],
            facade_path: None,
        };
        scaffold::create(&request).expect("generated project");
        directory.join("demo")
    }

    #[test]
    fn a_generated_project_is_healthy() {
        let directory = TempDir::new();
        let root = project(directory.path());
        let report = diagnose(&root);
        assert!(report.healthy(), "{}", report.render());
        assert_eq!(report.failures(), 0);
        assert!(report.render().contains("coconsole doctor:"));
    }

    #[test]
    fn missing_files_and_markers_fail() {
        let directory = TempDir::new();
        let root = project(directory.path());

        fs::remove_file(root.join("Cargo.toml")).unwrap();
        let hooks = root.join("src/hooks/surface.rs");
        let source = fs::read_to_string(&hooks).unwrap();
        fs::write(
            &hooks,
            source.replace("// coconsole:generated-hooks:end\n", ""),
        )
        .unwrap();

        let report = diagnose(&root);
        assert!(!report.healthy());
        let rendered = report.render();
        assert!(rendered.contains("fail  Cargo.toml"), "{rendered}");
        assert!(
            rendered.contains("fail  src/hooks/surface.rs"),
            "{rendered}"
        );
        assert!(!rendered.contains("fail  src/main.rs"), "{rendered}");
        assert!(rendered.contains("2 failures"), "{rendered}");
    }

    #[test]
    fn duplicated_markers_fail() {
        let directory = TempDir::new();
        let root = project(directory.path());
        let commands = root.join("src/commands/surface.rs");
        let source = fs::read_to_string(&commands).unwrap();
        fs::write(
            &commands,
            format!("{source}// coconsole:generated-commands:end\n"),
        )
        .unwrap();

        let report = diagnose(&root);
        assert!(!report.healthy());
        assert!(report.render().contains("found 1 / 2"));
    }
}
