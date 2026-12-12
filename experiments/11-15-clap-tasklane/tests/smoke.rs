//! End-to-end smoke probes: run the built `tasklane` binary in a temp dir.

use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn fresh_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tasklane-smoke-{}-{tag}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tasklane"))
        .args(args)
        .current_dir(dir)
        .env("TASKLANE_FILE", dir.join("tasks.tsv"))
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn help_lists_the_command_tree() {
    let dir = fresh_dir("help");
    let out = run(&dir, &["--help"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    for needle in ["tasks", "report", "tick"] {
        assert!(text.contains(needle), "help missing {needle}:\n{text}");
    }
}

#[test]
fn version_display_works() {
    let dir = fresh_dir("version");
    let out = run(&dir, &["--version"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("0.1.0"), "out: {}", stdout(&out));
}

#[test]
fn add_list_done_remove_round_trip() {
    let dir = fresh_dir("flow");
    let add = run(
        &dir,
        &[
            "tasks",
            "add",
            "write spec",
            "--tag",
            "docs",
            "--priority",
            "1",
        ],
    );
    assert!(
        add.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&add.stderr)
    );
    assert!(stdout(&add).contains("#1"), "add out: {}", stdout(&add));

    let add2 = run(
        &dir,
        &["tasks", "add", "ship it", "-t", "docs", "-t", "release"],
    );
    assert!(add2.status.success());
    assert!(stdout(&add2).contains("#2"), "add2 out: {}", stdout(&add2));

    let list = run(&dir, &["tasks", "list", "--all"]);
    assert!(list.status.success());
    let text = stdout(&list);
    assert!(
        text.contains("write spec") && text.contains("ship it"),
        "list:\n{text}"
    );
    assert!(text.contains("docs"), "list missing tag:\n{text}");

    let done = run(&dir, &["tasks", "done", "1"]);
    assert!(
        done.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(
        stdout(&done).contains("[x] #1"),
        "done out: {}",
        stdout(&done)
    );

    let open = run(&dir, &["tasks", "list"]);
    let text = stdout(&open);
    assert!(
        !text.contains("write spec"),
        "done task leaked into open list:\n{text}"
    );
    assert!(text.contains("ship it"), "open list:\n{text}");

    let removed = run(&dir, &["tasks", "remove", "2"]);
    assert!(removed.status.success());
    assert!(
        stdout(&removed).contains("removed #2"),
        "remove out: {}",
        stdout(&removed)
    );

    let all = run(&dir, &["tasks", "list", "--all"]);
    let text = stdout(&all);
    assert!(
        text.contains("write spec") && !text.contains("ship it"),
        "final list:\n{text}"
    );
}

#[test]
fn report_summary_counts_open_and_done() {
    let dir = fresh_dir("summary");
    assert!(run(&dir, &["tasks", "add", "a"]).status.success());
    assert!(run(&dir, &["tasks", "add", "b"]).status.success());
    assert!(run(&dir, &["tasks", "done", "1"]).status.success());
    let out = run(&dir, &["report", "summary"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout(&out).contains("open=1 done=1 total=2"),
        "summary: {}",
        stdout(&out)
    );
}

#[test]
fn async_tick_runs_through_the_tokio_entry_point() {
    let dir = fresh_dir("tick");
    let out = run(&dir, &["tick", "hello"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout(&out).contains("tock:hello"),
        "tick out: {}",
        stdout(&out)
    );
}

#[test]
fn machine_output_carries_the_payload() {
    let dir = fresh_dir("json");
    assert!(run(&dir, &["tasks", "add", "write spec"]).status.success());
    let out = run(&dir, &["--json", "tasks", "list", "--all"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout(&out).contains("write spec"),
        "json out: {}",
        stdout(&out)
    );
}

#[test]
fn unknown_command_is_a_usage_error() {
    let dir = fresh_dir("bogus");
    let out = run(&dir, &["bogus"]);
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn repeated_json_same_level_is_an_error() {
    let dir = fresh_dir("json-repeat");
    let repeated = run(&dir, &["--json", "--json", "tasks", "list"]);
    assert!(!repeated.status.success());
    assert_eq!(repeated.status.code(), Some(2));

    let cross_level = run(&dir, &["--json", "tasks", "list", "--json"]);
    assert!(
        cross_level.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&cross_level.stderr)
    );
}

#[test]
fn repeated_json_follows_clap_boolean_global_semantics_at_every_level() {
    let dir = fresh_dir("json-repeat-levels");
    assert!(run(&dir, &["tasks", "add", "write spec"]).status.success());

    let leaf_repeat = run(&dir, &["tasks", "list", "--json", "--json"]);
    assert_eq!(leaf_repeat.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&leaf_repeat.stderr).contains("cannot be used multiple times"));

    let cross = run(&dir, &["--json", "tasks", "list", "--json"]);
    assert!(
        cross.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&cross.stderr)
    );
    assert!(stdout(&cross).contains("write spec"));
}

#[test]
fn invalid_typed_value_matches_clap_diagnostics() {
    let dir = fresh_dir("invalid-value");
    let out = run(&dir, &["tasks", "done", "abc"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("invalid value 'abc' for '<ID>': invalid digit found in string"),
        "stderr: {stderr}"
    );
}

#[test]
fn bare_invocation_shows_help_on_stderr() {
    let dir = fresh_dir("bare");
    let out = run(&dir, &[]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Usage: tasklane"), "stderr: {stderr}");

    let group = run(&dir, &["tasks"]);
    assert_eq!(group.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&group.stderr);
    assert!(stderr.contains("Usage: tasklane tasks"), "stderr: {stderr}");
}
