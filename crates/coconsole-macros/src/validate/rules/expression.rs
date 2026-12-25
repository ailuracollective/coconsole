//! Shared expression placeholder validation for rules that accept an
//! arbitrary expression.

use syn::Expr;

/// Validates an arbitrary expression: every expression is acceptable.
pub(super) fn validate_any_expr(_expr: &Expr) -> syn::Result<()> {
    Ok(())
}
