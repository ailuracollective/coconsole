//! Canonical command metadata contracts.
//!
//! These types carry effective command identity and public inputs without
//! choosing serialization, parser, or runtime representation.
//!
//! Split by responsibility: `name` (command naming and spelling
//! validation), `input` (public input declarations), and `collision`
//! (input-collision detection). This module root keeps the schema
//! version and the `CommandMetadata` aggregate.

mod collision;
mod input;
mod name;

pub use collision::{
    InputCollision, InputCollisionKind, all_inherited_input_collisions, all_input_collisions,
    first_inherited_input_collision, first_input_collision, input_conflicts_with_previous,
};
pub use input::{FlagMode, FlagRules, InputKind, PublicInput, ShortFlag, Validation, ValueKind};
pub use name::{CommandIdentity, CommandName, CommandSpellingCollision};

use std::collections::HashMap;

/// Independent version for machine-readable metadata/schema contracts.
///
/// This is not coupled to crate or workspace release versions.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SchemaVersion(u16);

impl SchemaVersion {
    /// Creates a machine-schema version.
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    /// The numeric version value.
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Validates canonical names and aliases before a parser uses an effective scope.
///
/// Separate scopes can reuse names. Earlier inferred or annotated names that
/// have been overridden are not reserved unless explicitly retained as aliases.
///
/// # Errors
///
/// Returns the first [`CommandSpellingCollision`] found in declaration
/// order.
pub fn validate_command_spellings<'a>(
    commands: &[CommandMetadata<'a>],
) -> Result<(), CommandSpellingCollision<'a>> {
    validate_command_identities(commands.iter().map(CommandMetadata::identity))
}

/// Validates identities that share a scope, including nodes without CLI inputs.
///
/// # Errors
///
/// Returns the first [`CommandSpellingCollision`] found in declaration
/// order.
pub fn validate_command_identities<'a, 'm>(
    identities: impl Iterator<Item = &'m CommandIdentity<'a>> + Clone,
) -> Result<(), CommandSpellingCollision<'a>>
where
    'a: 'm,
{
    for (index, current) in identities.clone().enumerate() {
        for (number, spelling) in current.spellings().enumerate() {
            let earlier = if current
                .spellings()
                .take(number)
                .any(|earlier| earlier == spelling)
            {
                Some(current)
            } else {
                identities
                    .clone()
                    .take(index)
                    .find(|earlier| earlier.matches(spelling.as_str()))
            };
            if let Some(earlier) = earlier {
                return Err(CommandSpellingCollision {
                    spelling,
                    first: earlier.declared_name(),
                    second: current.declared_name(),
                });
            }
        }
    }
    Ok(())
}

/// Returns every spelling collision among identities that share a scope,
/// in declaration order.
///
/// Runtime counterpart of [`validate_command_identities`]: the
/// first-collision form stays for contexts that need one error, while
/// composition-time callers collect each conflicting occurrence once
/// (hash-indexed by spelling) instead of stopping at the first.
pub fn validate_command_identities_all<'a, 'm>(
    identities: impl Iterator<Item = &'m CommandIdentity<'a>>,
) -> Vec<CommandSpellingCollision<'a>>
where
    'a: 'm,
{
    let mut seen: HashMap<&'a str, CommandName<'a>> = HashMap::new();
    let mut collisions = Vec::new();
    for identity in identities {
        for spelling in identity.spellings() {
            let key = spelling.as_str();
            match seen.get(key) {
                Some(first) => collisions.push(CommandSpellingCollision {
                    spelling,
                    first: *first,
                    second: identity.declared_name(),
                }),
                None => {
                    seen.insert(key, identity.declared_name());
                }
            }
        }
    }
    collisions
}

/// Returns every spelling collision among commands that share a scope;
/// see [`validate_command_identities_all`].
pub fn validate_command_spellings_all<'a>(
    commands: &[CommandMetadata<'a>],
) -> Vec<CommandSpellingCollision<'a>> {
    validate_command_identities_all(commands.iter().map(CommandMetadata::identity))
}

/// Canonical metadata shared by parser, help, completion, and introspection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandMetadata<'a> {
    /// Canonical command identity.
    identity: CommandIdentity<'a>,
    /// The independent machine-schema version.
    schema_version: SchemaVersion,
    /// Ordered public inputs, excluding injected parameters.
    inputs: &'a [PublicInput<'a>],
}

impl<'a> CommandMetadata<'a> {
    /// Creates canonical command metadata.
    pub const fn new(
        identity: CommandIdentity<'a>,
        schema_version: SchemaVersion,
        inputs: &'a [PublicInput<'a>],
    ) -> Self {
        Self {
            identity,
            schema_version,
            inputs,
        }
    }

    /// Applies naming choices to declaration metadata with its inferred name.
    ///
    /// Registration takes precedence over the annotation and the already
    /// generated kebab-case name. The original declaration name remains
    /// available for diagnostics. No displaced name becomes an implicit alias.
    /// An explicit alias list is used as-is; otherwise retain declaration aliases.
    pub const fn resolve_names(
        mut self,
        annotation: Option<CommandName<'a>>,
        registration: Option<CommandName<'a>>,
        aliases: Option<&'a [CommandName<'a>]>,
    ) -> Self {
        let effective = match (registration, annotation) {
            (Some(name), _) | (None, Some(name)) => name,
            (None, None) => self.identity.effective_name(),
        };
        let aliases = match aliases {
            Some(explicit) => explicit,
            None => self.identity.aliases(),
        };
        self.identity = CommandIdentity::new(self.identity.declared_name(), effective, aliases);
        self
    }

    /// Canonical command identity.
    pub const fn identity(&self) -> &CommandIdentity<'a> {
        &self.identity
    }

    /// The independent machine-schema version.
    pub const fn schema_version(&self) -> SchemaVersion {
        self.schema_version
    }

    /// Ordered public inputs, excluding injected parameters.
    pub const fn inputs(&self) -> &'a [PublicInput<'a>] {
        self.inputs
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CommandIdentity, CommandMetadata, CommandName, FlagMode, InputKind, PublicInput, ShortFlag,
        Validation,
    };
    use super::{
        validate_command_identities, validate_command_identities_all, validate_command_spellings,
    };
    use crate::command::CommandDeclaration;
    use crate::test_support::SCHEMA_V1;

    #[test]
    fn metadata_can_be_carried_as_command_declaration() {
        const INPUTS: &[PublicInput<'static>] = &[PublicInput::new(
            CommandName::new("tag"),
            InputKind::Flag {
                mode: FlagMode::Value,
                repeatable: false,
                short: Some(match ShortFlag::new('t') {
                    Some(value) => value,
                    None => panic!("valid short"),
                }),
                aliases: &[],
                required: true,
            },
            Validation::CustomUnrepresentable,
        )];
        static META: CommandMetadata<'static> = CommandMetadata::new(
            CommandIdentity::new(
                CommandName::new("render-declaration"),
                CommandName::new("render"),
                &[CommandName::new("r")],
            ),
            SCHEMA_V1,
            INPUTS,
        );
        static DECLARATION: CommandDeclaration<CommandMetadata<'static>> =
            CommandDeclaration::new(META);

        assert_eq!(
            DECLARATION.meta().identity().declared_name().as_str(),
            "render-declaration"
        );
        assert_eq!(
            DECLARATION.meta().identity().effective_name().as_str(),
            "render"
        );
        assert_eq!(DECLARATION.meta().inputs()[0].name().as_str(), "tag");
        assert_eq!(
            DECLARATION.meta().inputs()[0].validation(),
            Validation::CustomUnrepresentable
        );
    }

    #[test]
    fn validate_identities_rejects_self_and_cross_identity_collisions() {
        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let self_colliding = CommandIdentity::new(
            CommandName::new("deploy"),
            CommandName::new("deploy"),
            &dup_aliases,
        );
        let err = validate_command_identities(std::iter::once(&self_colliding))
            .expect_err("duplicate alias within one identity");
        assert_eq!(err.spelling.as_str(), "ship");
        assert_eq!(err.first.as_str(), "deploy");
        assert_eq!(err.second.as_str(), "deploy");

        let aliases = [CommandName::new("ship")];
        let first = CommandIdentity::new(
            CommandName::new("deploy-src"),
            CommandName::new("deploy"),
            &aliases,
        );
        let second =
            CommandIdentity::new(CommandName::new("ship-src"), CommandName::new("ship"), &[]);
        let err = validate_command_identities([&first, &second].iter().copied())
            .expect_err("alias of first collides with effective name of second");
        assert_eq!(err.spelling.as_str(), "ship");
        assert_eq!(err.first.as_str(), "deploy-src");
        assert_eq!(err.second.as_str(), "ship-src");

        let a = CommandIdentity::new(CommandName::new("build"), CommandName::new("build"), &[]);
        let b = CommandIdentity::new(CommandName::new("test"), CommandName::new("test"), &[]);
        assert!(validate_command_identities([&a, &b].iter().copied()).is_ok());
    }

    #[test]
    fn validate_command_spellings_rejects_duplicate_effective_names() {
        let meta = |declared: &'static str, effective: &'static str| {
            CommandMetadata::new(
                CommandIdentity::new(CommandName::new(declared), CommandName::new(effective), &[]),
                SCHEMA_V1,
                &[],
            )
        };
        let first = meta("deploy-src", "deploy");
        let second = meta("ship-src", "deploy");
        let err =
            validate_command_spellings(&[first, second]).expect_err("duplicate effective name");
        assert_eq!(err.spelling.as_str(), "deploy");
        assert_eq!(err.first.as_str(), "deploy-src");
        assert_eq!(err.second.as_str(), "ship-src");

        let a = meta("build", "build");
        let b = meta("test", "test");
        assert!(validate_command_spellings(&[a, b]).is_ok());
    }

    #[test]
    fn validate_all_collects_self_and_cross_identity_collisions() {
        let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
        let self_dup = CommandIdentity::new(
            CommandName::new("deploy-src"),
            CommandName::new("deploy"),
            &dup_aliases,
        );
        let second =
            CommandIdentity::new(CommandName::new("ship-src"), CommandName::new("ship"), &[]);
        let third = CommandIdentity::new(
            CommandName::new("deploy-2-src"),
            CommandName::new("deploy"),
            &[],
        );
        let collisions =
            validate_command_identities_all([&self_dup, &second, &third].iter().copied());
        let found: Vec<_> = collisions
            .iter()
            .map(|collision| {
                (
                    collision.spelling.as_str(),
                    collision.first.as_str(),
                    collision.second.as_str(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("ship", "deploy-src", "deploy-src"),
                ("ship", "deploy-src", "ship-src"),
                ("deploy", "deploy-src", "deploy-2-src"),
            ]
        );

        let clean = CommandIdentity::new(CommandName::new("build"), CommandName::new("build"), &[]);
        assert!(validate_command_identities_all([&clean].iter().copied()).is_empty());
    }
}
