//! Macro-support for the `#[validate(...)]` attribute.
//!
//! Parses its grammar into grouped validators and generates calls to the
//! per-type entry points. Behind the off-by-default `macro-support` feature
//! so runtime consumers never compile syn/quote.

mod bounds;
mod framework;
mod generate;
pub mod rules;
mod states;
pub(crate) mod support;

pub(crate) use bounds::{BoundsState, LengthState};
pub use framework::{
    Family, GenCtx, RULES, Rule, RuleState, SiblingAccess, Validators, command_validation_block,
    is_option_type, parse_validate_attribute,
};
pub(crate) use states::{ExprListState, FlagState, PatternState};
