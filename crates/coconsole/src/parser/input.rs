//! Shared input predicates over public metadata.

use crate::core_contracts::metadata::{FlagMode, InputKind, PublicInput};

/// Whether a declared input accepts repeated values: a value flag
/// declared repeatable.
pub(crate) fn is_repeatable(input: &PublicInput<'_>) -> bool {
    matches!(
        input.kind(),
        InputKind::Flag(spec) if spec.mode() == FlagMode::Value && spec.repeatable()
    )
}
