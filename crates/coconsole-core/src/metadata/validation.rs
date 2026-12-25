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
    command_spelling_collisions(commands)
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
    command_identity_collisions(identities)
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
pub fn command_identity_collisions<'a, 'm>(
    identities: impl Iterator<Item = &'m CommandIdentity<'a>>,
) -> Vec<CommandSpellingCollision<'a>>
where
    'a: 'm,
{
    command_spelling_pair_collisions(identities.flat_map(|identity| {
        let declared = identity.declared_name();
        identity
            .spellings()
            .map(move |spelling| (declared, spelling))
    }))
}

/// Returns every spelling collision among `(declared, spelling)` pairs,
/// in the order the pairs are yielded.
///
/// The pair form serves scopes whose reserved spellings are not all on a
/// [`CommandIdentity`] (for example a group's effective name plus its
/// aliases): yield each entry's declared name followed by its spellings in
/// declaration order to keep the same first-collision reporting as
/// [`command_identity_collisions`].
pub fn command_spelling_pair_collisions<'a>(
    spellings: impl Iterator<Item = (CommandName<'a>, CommandName<'a>)>,
) -> Vec<CommandSpellingCollision<'a>> {
    let mut seen: HashMap<&'a str, CommandName<'a>> = HashMap::new();
    let mut collisions = Vec::new();
    for (declared, spelling) in spellings {
        match seen.get(spelling.as_str()) {
            Some(first) => collisions.push(CommandSpellingCollision {
                spelling,
                first: *first,
                second: declared,
            }),
            None => {
                seen.insert(spelling.as_str(), declared);
            }
        }
    }
    collisions
}

/// Returns every spelling collision among commands that share a scope;
/// see [`command_identity_collisions`].
pub fn command_spelling_collisions<'a>(
    commands: &[CommandMetadata<'a>],
) -> Vec<CommandSpellingCollision<'a>> {
    command_identity_collisions(commands.iter().map(CommandMetadata::identity))
}
