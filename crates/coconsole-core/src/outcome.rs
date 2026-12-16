//! Normalized command result contracts.
//!
//! These types distinguish successful values from classified failures
//! without binding to terminal output, JSON rendering, process exit
//! statuses, or stderr framing. A custom process status is carried by
//! the classified failure itself (`CommandErrorKind::Custom`); turning
//! it into a process `ExitCode` is the runtime's boundary, not core's.
//!
//! The native return shapes (`()`, `String`) and the compatible
//! `Result<T, E>` shape are represented as cases. Rendering, output traits,
//! native-return normalization, and stderr/error-object framing are
//! outside this module.

use crate::error::CommandError;
use crate::lifecycle::LifecyclePhase;

/// Normalized outcome of a command invocation.
///
/// This contract separates:
/// - A successful value (`()`, `String`, or another value).
/// - A classified failure (invalid usage, general failure, typed
///   confirmation/protection failures, or a validated custom code).
///
/// It does not render JSON, write to streams, decide output/error
/// framing, or carry a process exit status of its own.
#[derive(Debug)]
pub enum CommandOutcome<V = ()> {
    /// The command completed successfully with a value.
    Success(V),
    /// The command failed with a classified error.
    Failure(CommandError),
}

impl<V> CommandOutcome<V> {
    /// Returns the classified failure, if any.
    pub fn failure(&self) -> Option<&CommandError> {
        match self {
            Self::Failure(err) => Some(err),
            Self::Success(_) => None,
        }
    }
}

impl From<()> for CommandOutcome<()> {
    fn from((): ()) -> Self {
        Self::Success(())
    }
}

impl From<String> for CommandOutcome<String> {
    fn from(value: String) -> Self {
        Self::Success(value)
    }
}

impl<V> From<Result<V, CommandError>> for CommandOutcome<V> {
    fn from(result: Result<V, CommandError>) -> Self {
        match result {
            Ok(value) => Self::Success(value),
            Err(err) => Self::Failure(err),
        }
    }
}

/// A secondary failure reported during after/finalization work.
///
/// Secondary failures are reported without replacing the primary command
/// outcome. Within one invocation they are held in deterministic
/// execution order: after-hook failures first (reverse registration
/// order), then finally-hook failures (reverse registration order).
#[derive(Debug)]
pub struct SecondaryFailure {
    /// The lifecycle phase that reported this secondary failure.
    phase: LifecyclePhase,
    /// The reported secondary error.
    error: CommandError,
}

impl SecondaryFailure {
    /// Records a secondary failure from the given lifecycle phase.
    pub fn new(phase: LifecyclePhase, error: CommandError) -> Self {
        Self { phase, error }
    }

    /// The phase that reported this secondary failure.
    pub fn phase(&self) -> LifecyclePhase {
        self.phase
    }

    /// The reported secondary error.
    pub fn error(&self) -> &CommandError {
        &self.error
    }
}

#[cfg(test)]
mod tests {

    use super::CommandOutcome;
    use crate::error::{CommandError, CommandErrorKind};

    #[test]
    fn distinguishes_success_invalid_usage_general_failure_and_custom_failure() {
        let success = CommandOutcome::Success(());
        let invalid_usage: CommandOutcome<()> =
            CommandOutcome::Failure(CommandError::invalid_usage("missing required argument"));
        let general_failure: CommandOutcome<()> =
            CommandOutcome::Failure(CommandError::general("backend unavailable"));
        let custom_failure: CommandOutcome<()> =
            CommandOutcome::Failure(CommandError::custom(7, "policy rejected").unwrap());

        assert!(matches!(success, CommandOutcome::Success(())));
        assert!(success.failure().is_none());

        assert!(invalid_usage.failure().is_some());
        assert_eq!(
            invalid_usage.failure().map(CommandError::kind),
            Some(CommandErrorKind::InvalidUsage)
        );
        assert_eq!(
            invalid_usage.failure().map(CommandError::exit_code),
            Some(2)
        );

        assert!(general_failure.failure().is_some());
        assert_eq!(
            general_failure.failure().map(CommandError::kind),
            Some(CommandErrorKind::GeneralFailure)
        );
        assert_eq!(
            general_failure.failure().map(CommandError::exit_code),
            Some(1)
        );

        assert!(matches!(custom_failure, CommandOutcome::Failure(_)));
        assert!(!matches!(custom_failure, CommandOutcome::Success(_)));
        assert_eq!(
            custom_failure.failure().map(CommandError::kind),
            Some(CommandErrorKind::Custom(7))
        );
        assert_eq!(
            custom_failure.failure().map(CommandError::exit_code),
            Some(7)
        );
    }

    #[test]
    fn compatible_result_shape_maps_to_success_or_classified_failure() {
        let ok: Result<String, CommandError> = Ok(String::from("done"));
        let invalid: Result<String, CommandError> = Err(CommandError::invalid_usage("bad flag"));
        let general: Result<String, CommandError> = Err(CommandError::general("broken"));

        let ok_outcome: CommandOutcome<String> = ok.into();
        let invalid_outcome: CommandOutcome<String> = invalid.into();
        let general_outcome: CommandOutcome<String> = general.into();

        assert!(matches!(ok_outcome, CommandOutcome::Success(ref value) if value == "done"));
        assert_eq!(
            invalid_outcome.failure().map(CommandError::kind),
            Some(CommandErrorKind::InvalidUsage)
        );
        assert_eq!(
            general_outcome.failure().map(CommandError::kind),
            Some(CommandErrorKind::GeneralFailure)
        );
    }

    #[test]
    fn custom_code_is_the_only_custom_status_path() {
        let success = CommandOutcome::<()>::Success(());
        let custom_failure =
            CommandOutcome::<()>::Failure(CommandError::custom(23, "policy rejected").unwrap());

        assert!(success.failure().is_none());
        assert!(custom_failure.failure().is_some());
        assert_eq!(
            custom_failure.failure().map(CommandError::kind),
            Some(CommandErrorKind::Custom(23))
        );
        assert_eq!(
            custom_failure.failure().map(CommandError::exit_code),
            Some(23)
        );
    }
}
