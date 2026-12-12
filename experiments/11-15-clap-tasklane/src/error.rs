//! Application error with the exit status it maps to.

use std::{fmt, process::ExitCode};

pub(crate) enum AppError {
    InvalidUsage(String),
    General(String),
}

impl AppError {
    pub(crate) fn invalid_usage(message: impl Into<String>) -> Self {
        Self::InvalidUsage(message.into())
    }

    pub(crate) fn general(message: impl Into<String>) -> Self {
        Self::General(message.into())
    }

    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::InvalidUsage(_) => ExitCode::from(2),
            Self::General(_) => ExitCode::FAILURE,
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUsage(message) | Self::General(message) => f.write_str(message),
        }
    }
}
