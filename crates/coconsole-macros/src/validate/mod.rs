//! Macro-side support for the `#[validate(...)]` attribute: parses its
//! grammar into grouped validators and generates calls to the validation
//! crate's per-type entry points through the facade's re-export.

mod bounds;
mod framework;
mod generate;
pub mod rules;
mod states;

pub(crate) use bounds::{BoundsState, LengthState};
pub use framework::{
    Binding, Family, GenCtx, Rule, RuleState, SiblingAccess, Validators, binding_validation_block,
    parse_validate_attribute,
};
pub(crate) use states::{ExprListState, FlagState, PatternState};
