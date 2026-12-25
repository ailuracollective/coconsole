//! Project-generation inputs and failures.

use std::{io, path::PathBuf};

/// One project-generation request.
///
/// All inputs are the text received from the command line; the project
/// root is `directory/name`.
pub struct NewProject<'a> {
    /// Project name, also the generated package and application name.
    pub name: &'a str,
    /// Parent directory of the generated project.
    pub directory: &'a str,
    /// Template name: `minimal`, `standard`, `advanced` or `custom`.
    pub template: &'a str,
    /// Extra template parts from repeatable `--with`.
    pub parts: &'a [String],
    /// Optional local facade crate to depend on instead of the published
    /// version.
    pub facade_path: Option<&'a str>,
}

/// Why project generation failed.
#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    /// The project name is not a valid package name.
    #[error(
        "invalid project name {name:?}: use lowercase ASCII letters, \
         digits, '-' or '_', starting with a letter (at most 64 characters)"
    )]
    InvalidName {
        /// The rejected name.
        name: String,
    },
    /// The template name is unknown.
    #[error(
        "unknown template {template:?}: expected \"minimal\", \"standard\", \
         \"advanced\" or \"custom\""
    )]
    InvalidTemplate {
        /// The rejected template.
        template: String,
    },
    /// A `--with` part is unknown.
    #[error(
        "unknown template part {part:?}: expected \"command\", \"group\", \
         \"service\", \"singleton\", \"hook\", \"test\", \"agents\", \
         \"config\" or \"json\""
    )]
    InvalidPart {
        /// The rejected part.
        part: String,
    },
    /// The target exists and is not an empty directory.
    #[error("target {} already exists and is not an empty directory", path.display())]
    TargetOccupied {
        /// The existing target.
        path: PathBuf,
    },
    /// A local facade path was supplied but is not a Cargo package.
    #[error("facade path {} is not a Cargo package (no Cargo.toml)", path.display())]
    InvalidFacadePath {
        /// The resolved path.
        path: PathBuf,
    },
    /// A filesystem operation failed.
    #[error("failed to write {}: {source}", path.display())]
    Io {
        /// The path the operation was working on.
        path: PathBuf,
        /// The underlying failure.
        source: io::Error,
    },
}
