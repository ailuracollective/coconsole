//! Builder for the `#[middleware]` component expansion.

use syn::ItemFn;

use crate::components::BaseBuilder;
use crate::domain::support;
use crate::error::MacroResult;

/// Builds a middleware expansion on the shared base: no other
/// declarative attribute on the same function (it would generate a
/// second `mod <name>`).
pub(crate) struct MiddlewareBuilder {
    base: BaseBuilder,
}

impl MiddlewareBuilder {
    pub fn new(function: ItemFn) -> MacroResult<Self> {
        let base = BaseBuilder::new(function)?;
        let hook_spellings = support::hook_spellings();
        let mut names: Vec<&str> = vec!["command"];
        names.extend(hook_spellings.iter().map(String::as_str));
        names.push("middleware");
        base.forbid(
            &names,
            "middleware cannot be combined with another declarative attribute on the same function",
        )?;
        Ok(Self { base })
    }
}

crate::components::builder::delegate_builder!(MiddlewareBuilder, gates, mod_body);
