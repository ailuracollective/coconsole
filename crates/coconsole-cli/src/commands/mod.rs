//! The command area.
//!
//! `mod.rs` is a barrel: every command owns a file with its declarative
//! module.

use std::{
    io,
    path::{Path, PathBuf},
};

use coconsole::CommandError;

pub mod doctor;
pub mod generate;
pub mod new;

/// Maps a filesystem failure to the framework's classified error.
pub(crate) fn filesystem_error(path: &Path, source: io::Error) -> CommandError {
    let message = format!("filesystem error at {}: {source}", path.display());
    CommandError::general(message).with_source(source)
}

/// Returns the current working directory or a classified command error.
pub(crate) fn current_dir() -> Result<PathBuf, CommandError> {
    std::env::current_dir().map_err(|source| {
        CommandError::general(format!("cannot determine the current directory: {source}"))
            .with_source(source)
    })
}
