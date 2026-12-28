//! Builder for the `#[command]` component expansion.

use syn::ItemFn;

use crate::components::BaseBuilder;
use crate::domain::support;
use crate::error::MacroResult;

/// Builds a command expansion on the shared base: one command
/// activation, no hook attribute beside it, and no other
/// declarative attribute.
pub(crate) struct CommandBuilder {
    base: BaseBuilder,
}

impl CommandBuilder {
    pub fn new(function: ItemFn) -> MacroResult<Self> {
        let base = BaseBuilder::new(function)?;
        base.forbid(
            &["command"],
            "duplicate #[command] activation; keep only one command attribute",
        )?;
        let hook_spellings = support::hook_spellings();
        let hook_names: Vec<&str> = hook_spellings.iter().map(String::as_str).collect();
        base.forbid(
            &hook_names,
            "a command handler may have only one #[command], #[before], #[after], or #[finally] activation",
        )?;
        base.forbid_foreign(
            &["command"],
            "a command handler cannot be combined with another declarative attribute",
        )?;
        Ok(Self { base })
    }
}

crate::components::builder::delegate_builder!(CommandBuilder, gates, mod_body, declaration);
