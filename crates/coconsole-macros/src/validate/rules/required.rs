//! `required` rule: the field (spelled `Option<T>`) must be `Some`.
//! State is the shared `FlagState` archetype; applicability is
//! compiler inference (garde `Required` is implemented for `Option`
//! only).

use crate::validate::{Family, FlagState, Rule, RuleState};

macro_rules! flag_rule {
    ($name:ident, $id:literal, $target:literal) => {
        pub(crate) struct $name;

        impl Rule for $name {
            fn options(&self) -> &'static [&'static str] {
                &[$id]
            }
            fn families(&self) -> &'static [Family] {
                &[Family::Any]
            }
            fn new_state(&self) -> Box<dyn RuleState> {
                Box::new(FlagState::new($id, $target))
            }
        }
    };
}

flag_rule!(RequiredRule, "required", "check_required");
