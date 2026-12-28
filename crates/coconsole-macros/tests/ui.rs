//! UI tests for macro expansions and diagnostics, via trybuild.
//!
//! The standard pass/fail fixture sets live here as blessed `.stderr`
//! snapshots next to their sources. Cases that need per-case Cargo
//! features or dependency spellings (JSON on/off, tokio-multithread app,
//! consumer alias spellings) stay in `run-fixtures.py`, which builds
//! isolated projects per case.

const PASS: &[&str] = &[
    "hook-adapters.rs",
    "command.rs",
    "service.rs",
    "singleton.rs",
    "positionals.rs",
    "primitives.rs",
    "flags.rs",
    "secret-inputs.rs",
    "planned-inputs.rs",
    "middleware.rs",
    "command-hooks.rs",
    "help-text.rs",
    "groups.rs",
    "native-returns.rs",
    "machine-mode.rs",
    "output-derive.rs",
    "config-derive.rs",
    "container.rs",
    "app-sync.rs",
    "testing.rs",
    "container-gates.rs",
    "testing-doubles.rs",
    "derive-command.rs",
];

const FAIL: &[&str] = &[
    "cli-migration.rs",
    "invalid-hooks.rs",
    "invalid-singleton.rs",
    "invalid-service.rs",
    "gates.rs",
    "invalid-activation.rs",
    "positional-conflicts.rs",
    "invalid-help.rs",
    "flag-conflicts.rs",
    "group-conflicts.rs",
    "handwritten-group.rs",
    "invalid-returns.rs",
    "invalid-machine-mode.rs",
    "invalid-config-derive.rs",
    "invalid-command-validate.rs",
    "invalid-secret.rs",
    "invalid-planned.rs",
    "invalid-middleware.rs",
    "invalid-command-hooks.rs",
    "duplicate-preservation.rs",
    "invalid-testing.rs",
    "invalid-command-parameters.rs",
    "invalid-grammar.rs",
    "invalid-testing-doubles.rs",
    "invalid-derive-command.rs",
];

#[test]
fn pass_cases() {
    let t = trybuild::TestCases::new();
    for name in PASS {
        t.pass(format!("tests/fixtures/{name}"));
    }
}

#[test]
fn fail_cases() {
    let t = trybuild::TestCases::new();
    for name in FAIL {
        t.compile_fail(format!("tests/fixtures/{name}"));
    }
}
