//! Validation of a command scope: global-group placement, spelling
//! collisions, and inherited global-option collisions.

use crate::core_contracts::metadata::{
    CommandName, InputScope, PublicInput, command_spelling_pair_collisions,
};

use super::RegistrationError;
use super::descriptor::validate_command;
use super::entry::{DeclaredGlobals, Entry};
use super::set::CommandSet;

impl CommandSet {
    pub(crate) fn validate(&self, root: bool) -> Result<(), RegistrationError> {
        match self.globals {
            DeclaredGlobals::Duplicate => return Err(RegistrationError::DuplicateGlobalGroup),
            DeclaredGlobals::One(_) if !root => return Err(RegistrationError::NestedGlobalGroup),
            _ => {}
        }

        // Spelling collisions over each entry's effective name and
        // aliases (group aliases live on the entry, not the identity).
        // The core scan keeps the reporting order: entries in order,
        // spellings in declaration order, a within-entry repeat
        // reported before an earlier-entry match.
        let collision = command_spelling_pair_collisions(self.entries.iter().flat_map(|entry| {
            let declared = entry.identity().declared_name();
            core::iter::once(entry.identity().effective_name())
                .chain(entry.aliases().iter().copied())
                .map(move |spelling| (declared, spelling))
        }))
        .into_iter()
        .next();
        if let Some(collision) = collision {
            return Err(RegistrationError::DuplicateSpelling {
                spelling: collision.spelling.as_str(),
                first: collision.first.as_str(),
                second: collision.second.as_str(),
            });
        }
        for entry in &self.entries {
            let name = entry.identity().effective_name().as_str();
            match entry {
                Entry::Command(command) => {
                    if let Some(Err(error)) = &command.command_hooks {
                        return Err(RegistrationError::InvalidHooks {
                            command: name,
                            source: error.clone(),
                        });
                    }
                    validate_command(&command.metadata)?;
                }
                Entry::Group {
                    identity: _,
                    aliases,
                    children,
                } => {
                    for spelling in
                        core::iter::once(CommandName::new(name)).chain(aliases.iter().copied())
                    {
                        if !spelling.is_cli_token() {
                            return Err(RegistrationError::InvalidGroupName {
                                name: spelling.as_str(),
                            });
                        }
                    }
                    children
                        .validate(false)
                        .map_err(|source| RegistrationError::InGroup {
                            group: name,
                            source: Box::new(source),
                        })?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn validate_inherited(
        &self,
        globals: &[PublicInput<'_>],
    ) -> Result<(), RegistrationError> {
        let inherited = InputScope::from_inputs(globals);
        self.validate_inherited_against(&inherited)
    }

    fn validate_inherited_against(
        &self,
        inherited: &InputScope<'_>,
    ) -> Result<(), RegistrationError> {
        for entry in &self.entries {
            match entry {
                Entry::Command(command) => {
                    let metadata = &command.metadata;
                    if let Some(collision) = inherited.first_collision(metadata.inputs()) {
                        return Err(RegistrationError::GlobalOptionCollision {
                            command: Some(metadata.identity().effective_name().as_str()),
                            input: collision.name().to_owned(),
                        });
                    }
                }
                Entry::Group {
                    identity, children, ..
                } => children
                    .validate_inherited_against(inherited)
                    .map_err(|source| RegistrationError::InGroup {
                        group: identity.effective_name().as_str(),
                        source: Box::new(source),
                    })?,
            }
        }
        Ok(())
    }
}
