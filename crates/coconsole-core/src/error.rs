//! Minimal typed failures for caller-visible command error categories.
//!
//! These contracts classify failures without choosing stderr framing,
//! process exit codes, machine fields, termination behavior, or panic
//! handling. The runtime layer owns the category-to-process-status
//! policy, custom-code validation, and presentation wording.

use std::error::Error;
use std::fmt;

/// Caller-visible category for a command failure.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum CommandErrorKind {
    /// Invalid input or usage.
    InvalidUsage,
    /// General execution failure.
    GeneralFailure,
    /// A confirmation-requiring plan was invoked without confirmation.
    /// Carries no user-facing text; the runtime renders it.
    ConfirmationRequired,
    /// A confirmation prompt was declined. Carries no user-facing
    /// text; the runtime renders it.
    ConfirmationDeclined,
    /// A plan was rejected because its target is protected.
    ProtectionBlocked,
    /// A permitted custom exit code, validated by the runtime layer.
    Custom(u16),
}

impl CommandErrorKind {
    fn fallback_text(self) -> &'static str {
        match self {
            Self::InvalidUsage => "invalid usage",
            Self::GeneralFailure => "general failure",
            Self::ConfirmationRequired => "confirmation required",
            Self::ConfirmationDeclined => "confirmation declined",
            Self::ProtectionBlocked => "protection blocked",
            Self::Custom(_) => "command failed",
        }
    }

    /// The machine-mode wire spelling of this kind: the snake_case
    /// token emitted in the structured error document. `Custom(_)` collapses
    /// to `"custom"`; the exit code travels separately.
    pub fn machine_spelling(self) -> &'static str {
        match self {
            Self::InvalidUsage => "invalid_usage",
            Self::GeneralFailure => "general_failure",
            Self::ConfirmationRequired => "confirmation_required",
            Self::ConfirmationDeclined => "confirmation_declined",
            Self::ProtectionBlocked => "protection_blocked",
            Self::Custom(_) => "custom",
        }
    }
}

/// A minimal typed command failure.
///
/// Construction is owned by the semantic constructors below and one
/// coordinated runtime seam ([`Self::from_parts_for_facade`]) for
/// facade-owned wording and custom codes. Typed confirmation kinds
/// start with no message; their display fallback is non-empty.
#[derive(Debug)]
pub struct CommandError {
    /// The classified failure category.
    kind: CommandErrorKind,
    /// The optional human-readable message; `None` for text-free
    /// typed kinds whose wording belongs to the runtime layer.
    message: Option<String>,
    /// The optional underlying cause, when the error type supports one.
    source: Option<Box<dyn Error + Send + Sync + 'static>>,
}

impl CommandError {
    /// Creates an invalid-usage failure.
    pub fn invalid_usage(message: impl Into<String>) -> Self {
        Self::with_parts(CommandErrorKind::InvalidUsage, Some(message.into()))
    }

    /// Creates a general failure.
    pub fn general(message: impl Into<String>) -> Self {
        Self::with_parts(CommandErrorKind::GeneralFailure, Some(message.into()))
    }

    /// Creates a confirmation-required failure.
    ///
    /// Typed and text-free: the runtime layer that presents the
    /// failure owns the user-facing wording.
    pub fn confirmation_required() -> Self {
        Self::with_parts(CommandErrorKind::ConfirmationRequired, None)
    }

    /// Creates a confirmation-declined failure.
    ///
    /// Typed and text-free: the runtime layer that presents the
    /// failure owns the user-facing wording.
    pub fn confirmation_declined() -> Self {
        Self::with_parts(CommandErrorKind::ConfirmationDeclined, None)
    }

    /// Creates a protection-blocked failure with the caller's message.
    pub fn protection_blocked(message: impl Into<String>) -> Self {
        Self::with_parts(CommandErrorKind::ProtectionBlocked, Some(message.into()))
    }

    /// Coordinated generated/runtime ABI for facade-owned wording and
    /// validated custom codes; not a supported manual constructor.
    #[doc(hidden)]
    pub fn from_parts_for_facade(kind: CommandErrorKind, message: impl Into<String>) -> Self {
        Self::with_parts(kind, Some(message.into()))
    }

    fn with_parts(kind: CommandErrorKind, message: Option<String>) -> Self {
        Self {
            kind,
            message,
            source: None,
        }
    }

    /// Attaches an optional underlying cause.
    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    /// Returns the failure category.
    pub fn kind(&self) -> CommandErrorKind {
        self.kind
    }

    /// Returns the human-readable message, empty when the typed kind
    /// leaves wording to the runtime layer.
    pub fn message(&self) -> &str {
        self.message.as_deref().unwrap_or("")
    }

    /// Returns the optional underlying cause.
    pub fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|error| error as _)
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.message.as_deref() {
            Some(message) => formatter.write_str(message),
            None => formatter.write_str(self.kind.fallback_text()),
        }
    }
}

impl Error for CommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        CommandError::source(self)
    }
}

/// Contract that **all** errors in the application must follow.
///
/// Every error type exposed by any crate must implement this trait in
/// addition to `std::error::Error`. It is intentionally minimal so that it
/// can be reused by every crate without imposing domain-specific categories.
///
/// # Requirements
///
/// - Implement `std::error::Error` (and therefore `Display` and `Debug`).
/// - Be `Send + Sync + 'static` so they can propagate across threads/tasks.
/// - Expose a stable, machine-readable [`CoreError::code`] unique to that error.
///
/// # Example
///
/// ```rust
/// use coconsole_core::CoreError;
/// use thiserror::Error;
///
/// #[derive(Debug, Error)]
/// #[error("user {0} not found")]
/// pub struct UserNotFound(pub String);
///
/// impl CoreError for UserNotFound {
///     fn code(&self) -> &'static str { "core.user.not_found" }
/// }
/// ```
pub trait CoreError: std::error::Error + Send + Sync + 'static {
    /// Stable, machine-readable code identifying this error.
    ///
    /// Format: `"<crate>.<domain>.<detail>"`. Must not change between
    /// compatible versions.
    fn code(&self) -> &'static str;
}

#[cfg(test)]
mod tests {
    use super::{CommandError, CommandErrorKind};

    #[test]
    fn typed_confirmation_and_protection_kinds_carry_no_core_codes() {
        let required = CommandError::confirmation_required();
        assert_eq!(required.kind(), CommandErrorKind::ConfirmationRequired);
        assert_eq!(required.message(), "");
        assert_eq!(required.to_string(), "confirmation required");

        let declined = CommandError::confirmation_declined();
        assert_eq!(declined.kind(), CommandErrorKind::ConfirmationDeclined);
        assert_eq!(declined.message(), "");
        assert_eq!(declined.to_string(), "confirmation declined");

        let protected = CommandError::protection_blocked("target is protected");
        assert_eq!(protected.kind(), CommandErrorKind::ProtectionBlocked);
        assert_eq!(protected.message(), "target is protected");

        let custom =
            CommandError::from_parts_for_facade(CommandErrorKind::Custom(23), "policy rejected");
        assert_eq!(custom.kind(), CommandErrorKind::Custom(23));
        assert_eq!(custom.message(), "policy rejected");
    }

    #[test]
    fn retains_optional_cause_without_fixing_machine_fields() {
        #[derive(Debug)]
        struct Underlying;

        impl core::fmt::Display for Underlying {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str("underlying")
            }
        }

        impl std::error::Error for Underlying {}

        let err = CommandError::general("failed").with_source(Underlying);
        assert!(err.source().is_some());
        assert_eq!(err.to_string(), "failed");
    }
}
