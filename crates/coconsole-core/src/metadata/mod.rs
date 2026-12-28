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
    InputCollision, InputCollisionKind, InputScope, first_input_collision,
    inherited_input_collisions, input_collisions,
};
pub use command::CommandMetadata;
pub use input::{
    FlagMode, FlagRules, FlagSpec, InputKind, PublicInput, ShortFlag, ValidationRepresentability,
    ValueSet, ValueShapeTag, for_each_group, for_each_leaf,
};
pub use name::{CommandIdentity, CommandName, CommandSpellingCollision, is_cli_token};
pub use schema::SchemaVersion;
pub use validation::{
    command_identity_collisions, command_spelling_collisions, command_spelling_pair_collisions,
    validate_command_identities, validate_command_spellings,
};

#[cfg(test)]
mod tests;
