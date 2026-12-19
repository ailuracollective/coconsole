//! Rule descriptors by type. Shared archetype states live in
//! `super`; each module is a thin descriptor over them. Small
//! descriptors live inline here; rules with custom parsing or
//! generation live in sibling files.

use syn::Expr;

/// Validates an arbitrary expression: every expression is acceptable.
pub(super) fn validate_any_expr(_expr: &Expr) -> syn::Result<()> {
    Ok(())
}

/// `int` rule: integer bounds, written
/// `#[validate(int(min = 1, max = 65535))]`.
pub mod int {
    use crate::validate::{BoundsState, Family, Rule, RuleState};

    pub(crate) struct IntRule;

    impl Rule for IntRule {
        fn options(&self) -> &'static [&'static str] {
            &["int"]
        }
        fn families(&self) -> &'static [Family] {
            &[Family::Numeric]
        }
        fn new_state(&self) -> Box<dyn RuleState> {
            Box::new(BoundsState::new("int", "int"))
        }
    }
}

/// `float` rule: decimal bounds, written
/// `#[validate(float(min = 0.5, max = 9.99))]`.
pub mod float {
    use crate::validate::{BoundsState, Family, Rule, RuleState};

    pub(crate) struct FloatRule;

    impl Rule for FloatRule {
        fn options(&self) -> &'static [&'static str] {
            &["float"]
        }
        fn families(&self) -> &'static [Family] {
            &[Family::Numeric]
        }
        fn new_state(&self) -> Box<dyn RuleState> {
            Box::new(BoundsState::new("float", "float"))
        }
    }
}

/// `collections` rule: `Vec`/array lengths, written
/// `#[validate(collections(min_length = 1, max_length = 8))]`.
pub mod collections {
    use crate::validate::{Family, LengthState, Rule, RuleState};

    pub(crate) struct CollectionsRule;

    impl Rule for CollectionsRule {
        fn options(&self) -> &'static [&'static str] {
            &["collections"]
        }
        fn families(&self) -> &'static [Family] {
            &[Family::Collections]
        }
        fn new_state(&self) -> Box<dyn RuleState> {
            Box::new(LengthState::new("collections", "collections"))
        }
    }
}

/// `required` rule: the field (spelled `Option<T>`) must be `Some`.
/// State is the shared `FlagState` archetype; applicability is
/// compiler inference (garde `Required` is implemented for `Option`
/// only).
pub mod required {
    use crate::validate::{Family, FlagState, Rule, RuleState};

    pub(crate) struct RequiredRule;

    impl Rule for RequiredRule {
        fn options(&self) -> &'static [&'static str] {
            &["required"]
        }
        fn families(&self) -> &'static [Family] {
            &[Family::Any]
        }
        fn new_state(&self) -> Box<dyn RuleState> {
            Box::new(FlagState::new("required", "check_required"))
        }
    }
}

pub mod custom;
pub mod function;
pub mod inner;
pub mod matches;
pub mod string;
