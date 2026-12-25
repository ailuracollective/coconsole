//! `collections` rule: `Vec`/array lengths, written
//! `#[validate(collections(min_length = 1, max_length = 8))]`.

use crate::validate::{Family, LengthState, Rule, RuleState};

macro_rules! length_rule {
    ($name:ident, $id:literal, $family:expr) => {
        pub(crate) struct $name;

        impl Rule for $name {
            fn options(&self) -> &'static [&'static str] {
                &[$id]
            }
            fn families(&self) -> &'static [Family] {
                $family
            }
            fn new_state(&self) -> Box<dyn RuleState> {
                Box::new(LengthState::new($id, $id))
            }
        }
    };
}

length_rule!(CollectionsRule, "collections", &[Family::Collections]);
