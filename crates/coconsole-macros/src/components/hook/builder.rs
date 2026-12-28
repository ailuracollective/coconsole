//! Builder for the lifecycle-hook component expansion.

use syn::ItemFn;

use crate::components::BaseBuilder;
use crate::domain::support;
use crate::error::MacroResult;

/// Builds a hook expansion on the shared base: one of
/// `#[before]`/`#[after]`/`#[finally]` (or a command), and no other
/// declarative attribute.
pub(crate) struct HookBuilder {
    base: BaseBuilder,
}

impl HookBuilder {
    pub fn new(function: ItemFn) -> MacroResult<Self> {
        let base = BaseBuilder::new(function)?;
        let hook_spellings = support::hook_spellings();
        let hook_names: Vec<&str> = hook_spellings.iter().map(String::as_str).collect();
        let mut with_command = hook_names.clone();
        with_command.push("command");
        base.forbid(
            &with_command,
            "lifecycle hooks may have only one #[before], #[after], #[finally], or #[command] activation",
        )?;
        base.forbid_foreign(
            &hook_names,
            "lifecycle hooks cannot be combined with another declarative attribute",
        )?;
        Ok(Self { base })
    }
}

crate::components::builder::delegate_builder!(HookBuilder, gates, mod_body, declaration);
