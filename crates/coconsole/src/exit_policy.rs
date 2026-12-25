//! Runtime-owned process exit policy: category codes, custom-code
//! validation, and conversion to [`ExitCode`].
//!
//! `coconsole-core` classifies failures without choosing process
//! statuses; this module owns the policy applied at the process
//! boundary.

use std::process::ExitCode;

use thiserror::Error;

use crate::core_contracts::error::{CommandError, CommandErrorKind};

/// Exit code for invalid usage.
pub(crate) const INVALID_USAGE_CODE: u16 = 2;
/// Exit code for a general failure.
pub(crate) const GENERAL_FAILURE_CODE: u16 = 1;
/// Exit code for a confirmation-requiring invocation without confirmation.
pub(crate) const CONFIRMATION_REQUIRED_CODE: u16 = 64;
/// Exit code for a declined confirmation prompt (`128 + SIGINT`).
pub(crate) const CONFIRMATION_DECLINED_CODE: u16 = 130;
/// Exit code for a protection-blocked plan.
pub(crate) const PROTECTION_BLOCKED_CODE: u16 = 77;

/// The process code for one classified failure category.
pub fn exit_code(error: &CommandError) -> u16 {
    kind_exit_code(error.kind())
}

/// The process code for one classified failure category.
///
/// A custom code that bypasses [`custom_error`] validation (for example
/// through the hidden facade seam) cannot name a process status: codes this
/// platform cannot carry, and codes reserved for standard categories, fall
/// back to the general failure code instead of colliding with success or a
/// typed kind.
pub const fn kind_exit_code(kind: CommandErrorKind) -> u16 {
    match kind {
        CommandErrorKind::InvalidUsage => INVALID_USAGE_CODE,
        CommandErrorKind::GeneralFailure => GENERAL_FAILURE_CODE,
        CommandErrorKind::ConfirmationRequired => CONFIRMATION_REQUIRED_CODE,
        CommandErrorKind::ConfirmationDeclined => CONFIRMATION_DECLINED_CODE,
        CommandErrorKind::ProtectionBlocked => PROTECTION_BLOCKED_CODE,
        CommandErrorKind::Custom(code) => {
            if is_valid_custom_code(code, cfg!(windows)) {
                code
            } else {
                GENERAL_FAILURE_CODE
            }
        }
        _ => GENERAL_FAILURE_CODE,
    }
}

/// The process status for one classified failure category.
///
/// [`kind_exit_code`] already normalizes codes the platform cannot carry, so
/// the `u8` conversion never rejects; the fallback keeps it total instead of
/// panicking if the policy ever changes.
pub(crate) fn validated_exit_code(kind: CommandErrorKind) -> ExitCode {
    match u8::try_from(kind_exit_code(kind)) {
        Ok(code) => ExitCode::from(code),
        Err(_) => ExitCode::FAILURE,
    }
}

/// A custom exit code rejected at construction, carrying the rejected
/// code so the caller can report or remap it.
#[derive(Clone, Copy, Debug, Eq, Error, Hash, PartialEq)]
#[error("invalid custom exit code: {code}")]
pub struct InvalidCustomCode {
    /// The rejected custom exit code.
    code: u16,
}

impl InvalidCustomCode {
    /// The rejected custom exit code.
    pub fn code(self) -> u16 {
        self.code
    }
}

/// Whether `code` is a permitted custom exit code on a platform with
/// the given Windows-ness; rules are proven on any host and
/// construction passes the host platform.
///
/// Reserved standard codes (`0`/`1`/`2`/`64`/`77`/`130`) are never
/// custom; the Unix range is `3..=127` (excluding `64`/`77` on Unix)
/// and Windows is `3..=255` excluding `64`, `77`, `130`, and the `141`
/// broken-pipe sentinel.
pub const fn is_valid_custom_code(code: u16, windows: bool) -> bool {
    if windows {
        code >= 3 && code <= 255 && !matches!(code, 64 | 77 | 130 | 141)
    } else {
        code >= 3 && code <= 127 && !matches!(code, 64 | 77)
    }
}

/// Builds a failure with a permitted custom exit code.
///
/// # Errors
///
/// Returns [`InvalidCustomCode`] when the code is outside the permitted
/// custom range for this platform.
pub fn custom_error(
    code: u16,
    message: impl Into<String>,
) -> Result<CommandError, InvalidCustomCode> {
    if !is_valid_custom_code(code, cfg!(windows)) {
        return Err(InvalidCustomCode { code });
    }
    Ok(CommandError::from_parts_for_facade(
        CommandErrorKind::Custom(code),
        message.into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_custom_range_is_3_to_127_without_reserved_codes() {
        for code in 0..=u16::MAX {
            assert_eq!(
                is_valid_custom_code(code, false),
                (3..=127).contains(&code) && !matches!(code, 64 | 77),
                "unix range at {code}"
            );
        }
        for code in [3, 7, 42, 78, 127] {
            assert!(is_valid_custom_code(code, false), "unix valid {code}");
        }
        for code in [0, 1, 2, 64, 77, 128, 130, 141, 255, 256, u16::MAX] {
            assert!(!is_valid_custom_code(code, false), "unix invalid {code}");
        }
    }

    #[test]
    fn windows_custom_range_is_3_to_255_excluding_reserved_and_141() {
        for code in 0..=u16::MAX {
            assert_eq!(
                is_valid_custom_code(code, true),
                (3..=255).contains(&code) && !matches!(code, 64 | 77 | 130 | 141),
                "windows range at {code}"
            );
        }
        for code in [3, 7, 42, 63, 78, 128, 140, 142, 255] {
            assert!(is_valid_custom_code(code, true), "windows valid {code}");
        }
        for code in [0, 1, 2, 64, 77, 130, 141, 256, u16::MAX] {
            assert!(!is_valid_custom_code(code, true), "windows invalid {code}");
        }
    }

    #[test]
    fn custom_error_rejects_clashing_and_out_of_range_codes_on_this_platform() {
        let custom = custom_error(7, "policy rejected").unwrap();
        assert_eq!(custom.kind(), CommandErrorKind::Custom(7));
        assert_eq!(exit_code(&custom), 7);
        assert_eq!(custom.message(), "policy rejected");
        for code in [0, 1, 2, 64, 77, 130, 256, u16::MAX] {
            let invalid = custom_error(code, "policy rejected").unwrap_err();
            assert_eq!(invalid, InvalidCustomCode { code });
            assert_eq!(invalid.code(), code);
            assert_eq!(
                invalid.to_string(),
                format!("invalid custom exit code: {code}")
            );
        }
        #[cfg(windows)]
        assert_eq!(
            custom_error(141, "policy rejected").unwrap_err().code(),
            141
        );
    }

    #[test]
    fn seam_custom_codes_cannot_escape_as_process_status() {
        // Exhaustive over the code domain: every u16 either is a valid
        // custom code on this platform or normalizes to the general failure.
        for code in 0..=u16::MAX {
            let expected = if is_valid_custom_code(code, cfg!(windows)) {
                code
            } else {
                GENERAL_FAILURE_CODE
            };
            let error = CommandError::from_parts_for_facade(CommandErrorKind::Custom(code), "seam");
            assert_eq!(exit_code(&error), expected, "code {code}");
            assert_ne!(exit_code(&error), 0, "an error never succeeds: {code}");
            assert_eq!(
                validated_exit_code(CommandErrorKind::Custom(code)),
                ExitCode::from(u8::try_from(expected).expect("normalized codes fit a u8")),
                "code {code}"
            );
        }
    }

    #[test]
    fn kind_codes_match_the_published_policy() {
        assert_eq!(kind_exit_code(CommandErrorKind::InvalidUsage), 2);
        assert_eq!(kind_exit_code(CommandErrorKind::GeneralFailure), 1);
        assert_eq!(kind_exit_code(CommandErrorKind::ConfirmationRequired), 64);
        assert_eq!(kind_exit_code(CommandErrorKind::ConfirmationDeclined), 130);
        assert_eq!(kind_exit_code(CommandErrorKind::ProtectionBlocked), 77);
        assert_eq!(kind_exit_code(CommandErrorKind::Custom(9)), 9);
    }
}
