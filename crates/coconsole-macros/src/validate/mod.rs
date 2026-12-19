//! Macro-side support for the `#[validate(...)]` attribute: parses its
//! grammar into grouped validators and generates calls to the validation
//! crate's per-type entry points at the consumer's `coconsole-validation`
//! path.

mod bounds;
mod framework;
mod generate;
pub mod rules;
mod states;

pub(crate) use bounds::{BoundsState, LengthState};
pub use framework::{
    Family, GenCtx, Rule, RuleState, SiblingAccess, Validators, command_validation_block,
    is_option_type, parse_validate_attribute,
};
pub(crate) use states::{ExprListState, FlagState, PatternState};
