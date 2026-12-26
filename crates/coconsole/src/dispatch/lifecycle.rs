//! Phase advancement, cancellation gate, and secondary-failure
//! recording shared by the sync and async dispatch paths.

use crate::core_contracts::{
    error::{CommandError, CommandErrorKind},
    lifecycle::LifecyclePhase,
    outcome::SecondaryFailure,
};
use crate::execution::CancellationSource;
use crate::output::OutputMode;

/// Feature-off rejection for a resolved machine mode: with
/// the `json` feature absent, machine mode is unavailable, so a
/// per-call `Machine` selection fails before before-hooks and the
/// handler (finally hooks still finalize, as for a globals-binding
/// failure), exit 1 with a text diagnostic. The command layer is
/// evaluated before this gate during resolution, so a
/// `machine = false` leaf resolves text and never lands here.
pub(super) fn machine_feature_rejection(mode: OutputMode) -> Option<CommandError> {
    if mode.is_machine() && !cfg!(feature = "json") {
        Some(CommandError::general(
            "machine output mode requires the 'json' feature, which is not enabled in this build",
        ))
    } else {
        None
    }
}

/// Advances the dispatcher-owned phase state to `target`, as a typed
/// failure.
///
/// A backwards move leaves the phase unchanged and fails, so the
/// phase after a failure still names the phase dispatch was stuck
/// at. Callers decide the failure's precedence by where the advance
/// sits: before the handler outcome exists it is primary, and once
/// that outcome exists it is secondary and never replaces it.
pub(super) fn advance_phase(
    current: &mut LifecyclePhase,
    target: LifecyclePhase,
) -> Result<(), CommandError> {
    // Secondary-failure precedence (see module doc).
    if phase_rank(target) >= phase_rank(*current) {
        *current = target;
        Ok(())
    } else {
        Err(CommandError::general(format!(
            "failed to advance dispatch phase from {current:?} to {target:?}"
        )))
    }
}

/// Ordering rank of a dispatch phase; later phases rank higher.
fn phase_rank(phase: LifecyclePhase) -> u8 {
    match phase {
        LifecyclePhase::Before => 0,
        LifecyclePhase::Handler => 1,
        LifecyclePhase::After => 2,
        LifecyclePhase::Finally => 3,
        _ => u8::MAX,
    }
}

/// Cooperative-cancellation gate: a cancelled invocation is the primary
/// failure and no further participating work runs.
pub(super) fn check_not_cancelled(
    cancellation: &dyn CancellationSource,
) -> Result<(), CommandError> {
    if cancellation.is_cancelled() {
        Err(CommandError::from_parts_for_facade(
            CommandErrorKind::ConfirmationDeclined,
            "invocation cancelled",
        ))
    } else {
        Ok(())
    }
}

/// Advances the phase for a secondary boundary: a failed advance replaces
/// nothing and is recorded first in execution order.
pub(super) fn advance_secondary(
    current: &mut LifecyclePhase,
    target: LifecyclePhase,
    failures: &mut Vec<SecondaryFailure>,
) {
    if let Err(error) = advance_phase(current, target) {
        failures.push(SecondaryFailure::new(target, error));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_phase_rejects_backwards_moves_and_keeps_the_phase() {
        let mut phase = LifecyclePhase::After;
        let error = advance_phase(&mut phase, LifecyclePhase::Handler).unwrap_err();
        assert_eq!(
            error.message(),
            "failed to advance dispatch phase from After to Handler"
        );
        assert_eq!(phase, LifecyclePhase::After);

        assert!(advance_phase(&mut phase, LifecyclePhase::Finally).is_ok());
        assert_eq!(phase, LifecyclePhase::Finally);
        // Repeating the current phase succeeds.
        assert!(advance_phase(&mut phase, LifecyclePhase::Finally).is_ok());
    }

    #[test]
    fn advance_secondary_records_failed_advances_first() {
        let mut phase = LifecyclePhase::Finally;
        let mut failures = Vec::new();
        advance_secondary(&mut phase, LifecyclePhase::After, &mut failures);
        assert_eq!(phase, LifecyclePhase::Finally);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].phase(), LifecyclePhase::After);
        assert!(
            failures[0]
                .error()
                .message()
                .contains("failed to advance dispatch phase")
        );
    }
}
