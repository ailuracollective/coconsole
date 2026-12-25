//! End-to-end behavior of the `coconsole` binary.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

/// A unique self-cleaning temporary directory for tests.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "coconsole-cli-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create test scratch directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Path to the binary built for this test run.
const BINARY: &str = env!("CARGO_BIN_EXE_coconsole");

/// Runs the binary with `arguments`.
fn run(arguments: &[&str]) -> Output {
    Command::new(BINARY)
        .args(arguments)
        .output()
        .expect("binary runs")
}

/// Runs the binary with `arguments` in `directory`.
fn run_in(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(BINARY)
        .current_dir(directory)
        .args(arguments)
        .output()
        .expect("binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn new_creates_a_project() {
    let directory = TempDir::new();
    let directory = directory.path().to_str().unwrap();

    let created = run(&["new", "demo", "--directory", directory]);
    assert!(created.status.success(), "{}", stderr(&created));
    for relative in [
        "Cargo.toml",
        ".gitignore",
        "README.md",
        "src/main.rs",
        "src/commands/mod.rs",
        "src/commands/surface.rs",
        "src/services/mod.rs",
        "src/services/surface.rs",
        "src/hooks/mod.rs",
        "src/hooks/surface.rs",
    ] {
        assert!(
            Path::new(directory).join("demo").join(relative).is_file(),
            "{relative}"
        );
    }
}

#[test]
fn new_refuses_to_repeat_an_occupied_target() {
    let directory = TempDir::new();
    let directory = directory.path().to_str().unwrap();
    let created = run(&["new", "demo", "--directory", directory]);
    assert!(created.status.success(), "{}", stderr(&created));

    let repeated = run(&["new", "demo", "--directory", directory]);
    assert_eq!(repeated.status.code(), Some(1));
    assert!(stderr(&repeated).contains("already exists"));
}

#[test]
fn new_creates_the_standard_template() {
    let directory = TempDir::new();
    let directory_text = directory.path().to_str().unwrap();
    let created = run(&[
        "new",
        "tasks",
        "--template",
        "standard",
        "--directory",
        directory_text,
    ]);
    assert!(created.status.success(), "{}", stderr(&created));
    let commands =
        fs::read_to_string(directory.path().join("tasks/src/commands/surface.rs")).unwrap();
    assert!(commands.contains("pub mod task {"));
    let services =
        fs::read_to_string(directory.path().join("tasks/src/services/surface.rs")).unwrap();
    assert!(services.contains("#[service]"));
}

#[test]
fn new_advanced_template_ships_test_and_agents() {
    let directory = TempDir::new();
    let directory_text = directory.path().to_str().unwrap();
    let created = run(&[
        "new",
        "full",
        "--template",
        "advanced",
        "--directory",
        directory_text,
    ]);
    assert!(created.status.success(), "{}", stderr(&created));
    let root = directory.path().join("full");
    assert!(root.join("src/tests.rs").is_file());
    assert!(root.join("AGENTS.md").is_file());
    assert!(
        fs::read_to_string(root.join("src/hooks/surface.rs"))
            .unwrap()
            .contains("pub fn setup")
    );
}

#[test]
fn new_custom_template_accepts_repeated_parts() {
    let directory = TempDir::new();
    let directory_text = directory.path().to_str().unwrap();
    let created = run(&[
        "new",
        "bare",
        "--template",
        "custom",
        "--with",
        "hook",
        "--with",
        "test",
        "--directory",
        directory_text,
    ]);
    assert!(created.status.success(), "{}", stderr(&created));
    let root = directory.path().join("bare");
    assert!(
        fs::read_to_string(root.join("src/hooks/surface.rs"))
            .unwrap()
            .contains("pub fn setup")
    );
    assert!(root.join("src/tests.rs").is_file());
    assert!(
        !fs::read_to_string(root.join("src/commands/surface.rs"))
            .unwrap()
            .contains("fn greet(")
    );
}

#[test]
fn unknown_templates_are_usage_errors() {
    let directory = TempDir::new();
    let output = run(&[
        "new",
        "demo",
        "--template",
        "fancy",
        "--directory",
        directory.path().to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("unknown template"));
}

#[test]
fn invalid_names_are_usage_errors() {
    let directory = TempDir::new();
    let output = run(&[
        "new",
        "Bad Name",
        "--directory",
        directory.path().to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("invalid project name"));
}

#[test]
fn unknown_parts_are_usage_errors() {
    let directory = TempDir::new();
    let output = run(&[
        "new",
        "demo",
        "--template",
        "custom",
        "--with",
        "teleporter",
        "--directory",
        directory.path().to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("unknown template part"));
}

#[test]
fn generate_command_extends_a_generated_project() {
    let directory = TempDir::new();
    let parent = directory.path().to_str().unwrap();
    let facade = Path::new(env!("CARGO_MANIFEST_DIR")).join("../coconsole");
    let created = run(&[
        "new",
        "demo",
        "--directory",
        parent,
        "--facade-path",
        facade.to_str().unwrap(),
    ]);
    assert!(created.status.success(), "{}", stderr(&created));

    let project = directory.path().join("demo");
    for (arguments, relative, expected) in [
        (
            ["generate", "command", "hello"],
            "src/commands/surface.rs",
            "pub fn hello(",
        ),
        (
            ["generate", "service", "clock"],
            "src/services/surface.rs",
            "pub fn clock() -> Clock",
        ),
        (
            ["generate", "singleton", "store"],
            "src/services/surface.rs",
            "pub fn store() -> Store",
        ),
        (
            ["generate", "hook", "guard"],
            "src/hooks/surface.rs",
            "pub fn guard()",
        ),
    ] {
        let generated = run_in(&project, &arguments);
        assert!(generated.status.success(), "{}", stderr(&generated));
        let source = fs::read_to_string(project.join(relative)).unwrap();
        assert!(source.contains(expected), "{expected}");
    }
}

#[test]
fn generate_refuses_a_duplicate_item() {
    let directory = TempDir::new();
    let parent = directory.path().to_str().unwrap();
    let created = run(&["new", "demo", "--directory", parent]);
    assert!(created.status.success(), "{}", stderr(&created));
    let project = directory.path().join("demo");

    let generated = run_in(&project, &["generate", "command", "hello"]);
    assert!(generated.status.success(), "{}", stderr(&generated));

    let repeated = run_in(&project, &["generate", "command", "hello"]);
    assert_eq!(repeated.status.code(), Some(1));
    assert!(stderr(&repeated).contains("already declared"));
}

#[test]
fn generate_dry_run_leaves_the_project_unchanged() {
    let directory = TempDir::new();
    let parent = directory.path().to_str().unwrap();
    let created = run(&["new", "demo", "--directory", parent]);
    assert!(created.status.success(), "{}", stderr(&created));
    let project = directory.path().join("demo");
    let relative = "src/commands/surface.rs";
    let original = fs::read_to_string(project.join(relative)).unwrap();

    let output = run_in(&project, &["generate", "command", "hello", "--dry-run"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Would generate"));
    assert_eq!(
        fs::read_to_string(project.join(relative)).unwrap(),
        original
    );
}

#[test]
fn generate_into_an_empty_area_writes_self_contained_code() {
    let directory = TempDir::new();
    let parent = directory.path().to_str().unwrap();
    // `custom` without a command part: the commands area imports no prelude.
    let created = run(&["new", "demo", "--template", "custom", "--directory", parent]);
    assert!(created.status.success(), "{}", stderr(&created));
    let project = directory.path().join("demo");

    let output = run_in(&project, &["generate", "command", "hello"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let source = fs::read_to_string(project.join("src/commands/surface.rs")).unwrap();
    assert!(!source.contains("use coconsole::prelude::*;"));
    assert!(source.contains("#[derive(coconsole::Args)]"));
    assert!(source.contains("#[coconsole::command]"));
}

#[test]
fn generate_rejects_invalid_options_as_usage_errors() {
    let directory = TempDir::new();
    let parent = directory.path().to_str().unwrap();
    let created = run(&["new", "demo", "--directory", parent]);
    assert!(created.status.success(), "{}", stderr(&created));
    let project = directory.path().join("demo");

    for arguments in [
        ["generate", "hook", "guard", "--phase", "during"],
        ["generate", "command", "hello", "--phase", "before"],
    ] {
        let output = run_in(&project, &arguments);
        assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    }
}

#[test]
fn generate_command_outside_a_project_fails() {
    let directory = TempDir::new();
    let output = run_in(directory.path(), &["generate", "command", "hello"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("not a Coconsole project"));
}

#[test]
fn doctor_checks_a_generated_project() {
    let directory = TempDir::new();
    let parent = directory.path().to_str().unwrap();
    let created = run(&["new", "demo", "--directory", parent]);
    assert!(created.status.success(), "{}", stderr(&created));

    let project = directory.path().join("demo");
    let healthy = run_in(&project, &["doctor"]);
    assert!(healthy.status.success(), "{}", stderr(&healthy));
    assert!(stdout(&healthy).contains("5 checks, 0 failures"));

    fs::remove_file(project.join("src/hooks/surface.rs")).unwrap();
    let broken = run(&["doctor", "--directory", project.to_str().unwrap()]);
    assert_eq!(broken.status.code(), Some(1));
    assert!(stderr(&broken).contains("fail  src/hooks/surface.rs"));
}

#[test]
fn version_succeeds() {
    let version = run(&["--version"]);
    assert!(version.status.success());
    assert!(stdout(&version).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn help_succeeds() {
    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("new"));
}
