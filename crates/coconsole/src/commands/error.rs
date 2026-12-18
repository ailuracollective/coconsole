use core::fmt;

/// Invalid effective metadata prevented the command set from being published.
#[derive(Debug, PartialEq, Eq)]
pub enum RegistrationError {
    /// Two declarations claimed the same command name or alias.
    DuplicateSpelling {
        /// The disputed CLI spelling.
        spelling: &'static str,
        /// The first declaration's Rust name.
        first: &'static str,
        /// The later declaration's Rust name.
        second: &'static str,
    },
    /// A command name or alias was not a single non-option token.
    InvalidCommandSpelling {
        /// The Rust declaration name.
        command: &'static str,
        /// The invalid effective name or alias.
        spelling: &'static str,
    },
    /// A group name was not a single non-option token.
    InvalidGroupName {
        /// The invalid group name.
        name: &'static str,
    },
    /// A child scope contained invalid metadata.
    InGroup {
        /// The canonical group containing the error.
        group: &'static str,
        /// The error in that group's scope.
        source: Box<RegistrationError>,
    },
    /// A second application-wide flag group was supplied.
    DuplicateGlobalGroup,
    /// A global declaration was placed in a child group.
    NestedGlobalGroup,
    /// Only named options can be projected into all scopes.
    GlobalOptionNotNamed {
        /// The non-option declaration name.
        input: String,
    },
    /// A global option overlaps another global or a local declaration.
    GlobalOptionCollision {
        /// Canonical leaf name for a local conflict, absent for global/global conflicts.
        command: Option<&'static str>,
        /// Spelling or declaration introducing the collision.
        input: String,
    },
    /// Input names, aliases or short spellings collided within one command.
    DuplicateInput {
        /// Canonical name of the affected command.
        command: &'static str,
        /// The disputed spelling or the input that introduced it.
        input: &'static str,
    },
    /// The application invocation name was not a single non-option token.
    InvalidApplicationName {
        /// The rejected application name supplied at the composition root.
        name: String,
    },
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateSpelling {
                spelling,
                first,
                second,
            } => write!(
                f,
                "command spelling '{spelling}' is shared by '{first}' and '{second}'",
            ),
            Self::InvalidCommandSpelling { command, spelling } => {
                write!(
                    f,
                    "invalid CLI spelling {spelling:?} for command '{command}'"
                )
            }
            Self::InvalidGroupName { name } => write!(f, "invalid command group name {name:?}"),
            Self::InGroup { group, source } => write!(f, "group '{group}': {source}"),
            Self::DuplicateGlobalGroup => {
                f.write_str("an application can declare only one global flag group")
            }
            Self::NestedGlobalGroup => {
                f.write_str("declare global flags on the root console registration")
            }
            Self::GlobalOptionNotNamed { input } => {
                write!(f, "global input '{input}' is not a named option")
            }
            Self::GlobalOptionCollision {
                command: Some(command),
                input,
            } => {
                write!(
                    f,
                    "command '{command}' input '{input}' conflicts with a global option"
                )
            }
            Self::GlobalOptionCollision {
                command: None,
                input,
            } => {
                write!(f, "duplicate global option spelling at '{input}'")
            }
            Self::DuplicateInput { command, input } => write!(
                f,
                "command '{command}' has conflicting CLI input metadata at '{input}'",
            ),
            Self::InvalidApplicationName { name } => write!(
                f,
                "invalid application name {name:?}: expected a single non-option token"
            ),
        }
    }
}

impl std::error::Error for RegistrationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InGroup { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}
