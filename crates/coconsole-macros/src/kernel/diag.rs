//! Span diagnostics and literal extraction helpers.

use quote::ToTokens;
use syn::{Error, Expr, Lit, LitBool, LitStr, Result};

/// Points to the input node rather than to the generated adapter.
pub fn unsupported(input: &impl ToTokens, message: &str) -> Error {
    Error::new_spanned(input, message)
}

/// Claims a singleton option/attribute slot, rejecting a second
/// declaration at `node` with `message`.
pub fn claim_once(seen: &mut bool, node: &impl ToTokens, message: &str) -> Result<()> {
    if *seen {
        return Err(unsupported(node, message));
    }
    *seen = true;
    Ok(())
}

/// Unwraps parenthesized/grouped expressions at any interleaving.
fn unwrap_expr(mut expr: &Expr) -> &Expr {
    loop {
        expr = match expr {
            Expr::Paren(paren) => &paren.expr,
            Expr::Group(group) => &group.expr,
            _ => return expr,
        };
    }
}

/// The literal inside `expr`, unwrapping parens/groups first when asked.
fn literal(expr: &Expr, unwrap: bool) -> Option<&Lit> {
    let expr = if unwrap { unwrap_expr(expr) } else { expr };
    let Expr::Lit(literal) = expr else {
        return None;
    };
    Some(&literal.lit)
}

/// Extracts a boolean literal, or an error at `expr` with `message`.
/// Unlike [`string_literal`], parenthesized expressions are not unwrapped.
pub fn bool_literal(expr: &Expr, message: &str) -> Result<LitBool> {
    match literal(expr, false) {
        Some(Lit::Bool(value)) => Ok(value.clone()),
        _ => Err(unsupported(expr, message)),
    }
}

/// Extracts a string literal, or an error at `expr` with `message`.
/// Unwraps parenthesized/grouped expressions before matching.
pub fn string_literal(expr: &Expr, message: &str) -> Result<LitStr> {
    match literal(expr, true) {
        Some(Lit::Str(value)) => Ok(value.clone()),
        _ => Err(unsupported(unwrap_expr(expr), message)),
    }
}
