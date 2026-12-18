//! Canonical command metadata contracts.
//!
//! These types carry effective command identity and public inputs without
//! choosing serialization, parser, or runtime representation.

mod collision;
mod command;
mod input;
mod name;
mod schema;
mod validation;

pub use collision::{
    InputCollision, InputCollisionKind, InputSpellingsIndex, all_inherited_input_collisions,
    all_input_collisions, first_inherited_input_collision, first_input_collision,
};
pub use command::CommandMetadata;
pub use input::{
    FlagMode, FlagRules, FlagSpec, InputKind, PublicInput, ShortFlag, ValidationRepresentability,
    ValueShapeTag,
};
pub use name::{CommandIdentity, CommandName, CommandSpellingCollision, is_cli_token};
pub use schema::SchemaVersion;
pub use validation::{
    validate_command_identities, validate_command_identities_all, validate_command_spellings,
    validate_command_spellings_all,
};

#[cfg(test)]
mod tests;
