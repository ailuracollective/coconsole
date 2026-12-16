//! Application identity contracts: identity plus the choice between a
//! standalone root command and explicitly composed commands. Composition
//! behaviour (builders and run entry points) lives in the facade.

use thiserror::Error;

use crate::metadata::is_cli_token;

/// An application invocation name rejected at validation, carrying the
/// rejected name for diagnostics.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("invalid application name {name:?}: expected a single non-option token")]
pub struct InvalidApplicationName {
    /// The rejected name as supplied.
    name: String,
}

impl InvalidApplicationName {
    /// The rejected name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Stable identity carried from application composition into invocation.
///
/// Only constructible validated: the name is a nonempty CLI token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApplicationIdentity {
    /// The user-facing invocation name.
    name: String,
}

impl ApplicationIdentity {
    /// Creates an identity after validating that `name` is a nonempty
    /// CLI token (not an option, no whitespace or control characters).
    ///
    /// # Errors
    ///
    /// Returns [`InvalidApplicationName`] when the name is empty, starts
    /// with `-`, or contains whitespace or control characters.
    pub fn try_new(name: impl Into<String>) -> Result<Self, InvalidApplicationName> {
        let name = name.into();
        if is_cli_token(&name) {
            Ok(Self { name })
        } else {
            Err(InvalidApplicationName { name })
        }
    }

    /// The application name used as its user-facing invocation identity.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// An application identity that can be completed with one composition input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Application {
    /// The application identity selected at composition.
    identity: ApplicationIdentity,
}

impl Application {
    /// Starts composing an application with its user-facing name.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidApplicationName`] when the name is not a CLI token.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidApplicationName> {
        Ok(Self {
            identity: ApplicationIdentity::try_new(name)?,
        })
    }

    /// Completes an application with one root command and no subcommands.
    pub fn root<C>(self, command: C) -> RootApplication<C> {
        RootApplication {
            identity: self.identity,
            command,
        }
    }

    /// Completes an application with an explicitly composed command set.
    pub fn commands<C>(self, commands: C) -> CommandApplication<C> {
        CommandApplication {
            identity: self.identity,
            commands,
        }
    }
}

/// A composed application with one standalone root command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RootApplication<C> {
    /// The application identity selected at composition.
    identity: ApplicationIdentity,
    /// The single root command input.
    command: C,
}

impl<C> RootApplication<C> {
    /// The identity selected for this application.
    pub fn identity(&self) -> &ApplicationIdentity {
        &self.identity
    }

    /// The root command input selected at composition.
    pub fn command(&self) -> &C {
        &self.command
    }
}

/// A composed application with an explicitly composed command set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandApplication<C> {
    /// The application identity selected at composition.
    identity: ApplicationIdentity,
    /// The explicit command set input.
    commands: C,
}

impl<C> CommandApplication<C> {
    /// The identity selected for this application.
    pub fn identity(&self) -> &ApplicationIdentity {
        &self.identity
    }

    /// The explicit command set input selected at composition.
    pub fn commands(&self) -> &C {
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::{Application, ApplicationIdentity};

    #[test]
    fn root_application_keeps_only_its_identity_and_root_input() {
        let application = Application::new("greet")
            .expect("valid application name")
            .root("greet-command");

        assert_eq!(application.identity().name(), "greet");
        assert_eq!(*application.command(), "greet-command");
    }

    #[test]
    fn explicitly_composed_application_keeps_its_command_set_input() {
        let application = Application::new("tool")
            .expect("valid application name")
            .commands(["build", "check"]);

        assert_eq!(application.identity().name(), "tool");
        assert_eq!(application.commands(), &["build", "check"]);
    }

    #[test]
    fn identity_rejects_non_cli_tokens_and_retains_the_rejected_name() {
        for invalid in ["", "-flag", "two words", "tab\tname"] {
            let error = ApplicationIdentity::try_new(invalid).expect_err("invalid name");
            assert_eq!(error.name(), invalid);
            assert!(error.to_string().contains("invalid application name"));
        }
        assert_eq!(
            ApplicationIdentity::try_new("valid-name")
                .expect("valid name")
                .name(),
            "valid-name"
        );
    }
}
