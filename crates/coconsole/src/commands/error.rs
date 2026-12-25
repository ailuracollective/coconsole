use crate::hooks::HookRegistrationError;

/// Invalid effective metadata prevented the command set from being published.
#[non_exhaustive]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum RegistrationError {
    /// Two declarations claimed the same command name or alias.
    #[error("command spelling '{spelling}' is shared by '{first}' and '{second}'")]
    DuplicateSpelling {
        /// The disputed CLI spelling.
        spelling: &'static str,
        /// The first declaration's Rust name.
        first: &'static str,
        /// The later declaration's Rust name.
        second: &'static str,
    },
    /// A command name or alias was not a single non-option token.
    #[error("invalid CLI spelling {spelling:?} for command '{command}'")]
    InvalidCommandSpelling {
        /// The Rust declaration name.
        command: &'static str,
        /// The invalid effective name or alias.
        spelling: &'static str,
    },
    /// A group name was not a single non-option token.
    #[error("invalid command group name {name:?}")]
    InvalidGroupName {
        /// The invalid group name.
        name: &'static str,
    },
    /// A child scope contained invalid metadata.
    #[error("group '{group}': {source}")]
    InGroup {
        /// The canonical group containing the error.
        group: &'static str,
        /// The error in that group's scope.
        #[source]
        source: Box<RegistrationError>,
    },
    /// A second application-wide flag group was supplied.
    #[error("an application can declare only one global flag group")]
    DuplicateGlobalGroup,
    /// A global declaration was placed in a child group.
    #[error("declare global flags on the root console registration")]
    NestedGlobalGroup,
    /// Only named options can be projected into all scopes.
    #[error("global input '{input}' is not a named option")]
    GlobalOptionNotNamed {
        /// The non-option declaration name.
        input: String,
    },
    /// A global option overlaps another global or a local declaration.
    #[error("{}", collision_message(*command, input))]
    GlobalOptionCollision {
        /// Canonical leaf name for a local conflict, absent for global/global conflicts.
        command: Option<&'static str>,
        /// Spelling or declaration introducing the collision.
        input: String,
    },
    /// Input names, aliases or short spellings collided within one command.
    #[error("command '{command}' has conflicting CLI input metadata at '{input}'")]
    DuplicateInput {
        /// Canonical name of the affected command.
        command: &'static str,
        /// The disputed spelling or the input that introduced it.
        input: &'static str,
    },
    /// The application invocation name was not a single non-option token.
    #[error(transparent)]
    InvalidApplicationName(#[from] coconsole_core::InvalidApplicationName),
    /// A command's declared hooks could not be composed.
    #[error("command '{command}' has invalid lifecycle hooks: {source}")]
    InvalidHooks {
        /// Effective name of the command carrying the rejected hooks.
        command: &'static str,
        /// The hook registration error.
        #[source]
        source: HookRegistrationError,
    },
}

fn collision_message(command: Option<&'static str>, input: &str) -> String {
    match command {
        Some(command) => {
            format!("command '{command}' input '{input}' conflicts with a global option")
        }
        None => format!("duplicate global option spelling at '{input}'"),
    }
}
