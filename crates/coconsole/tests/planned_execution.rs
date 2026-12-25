//! Planned execution: a handler prepares an
//! immutable plan, the runtime authorizes it under its dry-run /
//! confirmation / force policy, and then simulates or applies it.
//! Handlers never decide that policy: they declare `--dry-run`,
//! `--yes` and `--force` as ordinary flag inputs, build the
//! [`Authorization`], and hand prepare/simulate/apply closures to
//! the runtime pipeline. Simulation runs prepare and simulate only —
//! never apply — so it returns the packaged outcome with no domain
//! side effects; a protection error blocks apply even under force;
//! an unconfirmed, non-interactive invocation fails closed.

mod common;
use crate::common::{record, run_planned, take_calls};

use coconsole::{Application, Authorization, CommandError, Plan, ProtectionBlocked, command};

/// One prepared plan for the composed-application cases: applying it
/// changes the target, so it requires confirmation, and the
/// `protected` target is under a hard protection error.
struct SyncPlan {
    target: String,
    protected: bool,
}

impl Plan for SyncPlan {
    fn requires_confirmation(&self) -> bool {
        true
    }

    fn protection_error(&self) -> Option<ProtectionBlocked> {
        self.protected
            .then(|| ProtectionBlocked::new("target is protected"))
    }
}

#[command]
fn sync_project(
    #[positional] target: String,
    #[option] dry_run: bool,
    #[option] yes: bool,
    #[option] force: bool,
) -> Result<String, CommandError> {
    let authorization = Authorization::default()
        .with_dry_run(dry_run)
        .with_confirmed(yes)
        .with_force(force);
    let protected = target == "protected";
    let outcome = run_planned(
        authorization,
        || {
            record("prepare");
            Ok(SyncPlan {
                target: target.clone(),
                protected,
            })
        },
        |plan| {
            record("simulate");
            Ok(format!("would-sync:{}", plan.target))
        },
        |plan, auth| {
            record("apply");
            Ok(format!("synced:{}:force={}", plan.target, auth.force()))
        },
        None,
    )?;
    Ok(outcome.fold(
        |applied| format!("applied:{applied}"),
        |simulated| format!("simulated:{simulated}"),
    ))
}

fn app() -> coconsole::App {
    let commands = crate::common::commands_of(sync_project::COMMAND);
    Application::new("tool").commands(commands).unwrap()
}

#[test]
fn dry_run_simulates_without_applying() {
    let _serial = crate::common::lock_serial();
    let outcome = app()
        .capture(["tool", "sync-project", "alpha", "--dry-run"])
        .run();

    assert_eq!(outcome.exit_code, std::process::ExitCode::from(0));
    assert_eq!(outcome.stdout, "simulated:would-sync:alpha\n");
    assert_eq!(take_calls(), ["prepare", "simulate"]);
}

#[test]
fn confirmed_apply_runs_apply_once_and_receives_force() {
    let _serial = crate::common::lock_serial();
    let outcome = app()
        .capture(["tool", "sync-project", "alpha", "--yes", "--force"])
        .run();

    assert_eq!(outcome.exit_code, std::process::ExitCode::from(0));
    assert_eq!(outcome.stdout, "applied:synced:alpha:force=true\n");
    assert_eq!(take_calls(), ["prepare", "apply"]);
}

#[test]
fn unconfirmed_non_interactive_fails_closed_before_apply() {
    let _serial = crate::common::lock_serial();
    let outcome = app().capture(["tool", "sync-project", "alpha"]).run();

    assert_eq!(outcome.exit_code, std::process::ExitCode::from(64));
    assert!(outcome.stdout.is_empty(), "stdout: {}", outcome.stdout);
    assert!(
        outcome.stderr.contains("confirmation required"),
        "stderr: {}",
        outcome.stderr
    );
    assert_eq!(take_calls(), ["prepare"]);
}

#[test]
fn protection_blocks_apply_even_under_force() {
    let _serial = crate::common::lock_serial();
    let outcome = app()
        .capture(["tool", "sync-project", "protected", "--yes", "--force"])
        .run();

    assert_eq!(outcome.exit_code, std::process::ExitCode::from(77));
    assert!(
        outcome.stderr.contains("target is protected"),
        "stderr: {}",
        outcome.stderr
    );
    assert_eq!(take_calls(), ["prepare"]);
}

#[test]
fn dry_run_simulates_even_a_protected_plan() {
    let _serial = crate::common::lock_serial();
    let outcome = app()
        .capture(["tool", "sync-project", "protected", "--dry-run"])
        .run();

    assert_eq!(outcome.exit_code, std::process::ExitCode::from(0));
    assert_eq!(outcome.stdout, "simulated:would-sync:protected\n");
    assert_eq!(take_calls(), ["prepare", "simulate"]);
}

#[command]
fn planned_flags(#[planned] authorization: Authorization) -> String {
    format!(
        "dry={} yes={} force={}",
        authorization.dry_run(),
        authorization.confirmed(),
        authorization.force()
    )
}

#[test]
fn planned_marker_declares_the_standard_switches() {
    let _serial = crate::common::lock_serial();
    let app = Application::new("tool")
        .root(planned_flags::COMMAND)
        .unwrap();

    let outcome = app.capture(["tool", "--dry-run", "--yes", "--force"]).run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::from(0));
    assert_eq!(outcome.stdout, "dry=true yes=true force=true\n");

    let outcome = app.capture(["tool"]).run();
    assert_eq!(outcome.stdout, "dry=false yes=false force=false\n");

    let help = app.capture(["tool", "--help"]).run();
    for flag in ["--dry-run", "--yes", "--force"] {
        assert!(help.stdout.contains(flag), "{flag}: {}", help.stdout);
    }
}
