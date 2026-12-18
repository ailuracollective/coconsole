use std::collections::HashMap;

use super::command::CommandMetadata;
use super::name::{CommandIdentity, CommandName, CommandSpellingCollision};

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
    validate_command_spellings_all(commands)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Validates identities that share a scope, including nodes without CLI inputs.
///
/// # Errors
///
/// Returns the first [`CommandSpellingCollision`] found in declaration
/// order.
pub fn validate_command_identities<'a, 'm>(
    identities: impl Iterator<Item = &'m CommandIdentity<'a>>,
) -> Result<(), CommandSpellingCollision<'a>>
where
    'a: 'm,
{
    validate_command_identities_all(identities)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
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
