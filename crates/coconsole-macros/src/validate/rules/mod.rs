//! Rule descriptors by type. Shared archetype states live in
//! `super`; each module is a thin descriptor over them. Each
//! descriptor lives in its own file; rules with custom parsing or
//! generation have theirs too.

mod expression;

/// Defines a numeric bounds rule (`int`/`float`) over
/// [`super::super::BoundsState`]. Both rules share the same
/// option/family/state shape; only the id and type name differ.
macro_rules! bounds_rule {
    ($name:ident, $id:literal) => {
        pub(crate) struct $name;

        impl $crate::validate::Rule for $name {
            fn options(&self) -> &'static [&'static str] {
                &[$id]
            }
            fn families(&self) -> &'static [$crate::validate::Family] {
                &[$crate::validate::Family::Numeric]
            }
            fn new_state(&self) -> Box<dyn $crate::validate::RuleState> {
                Box::new($crate::validate::BoundsState::new($id, $id))
            }
        }
    };
}

pub mod collections;
pub mod custom;
pub mod float;
pub mod function;
pub mod inner;
pub mod int;
pub mod matches;
pub mod required;
pub mod string;
