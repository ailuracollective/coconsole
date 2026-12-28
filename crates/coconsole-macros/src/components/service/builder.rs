//! Builder for the `#[service]`/`#[singleton]` component expansion.

use syn::ItemFn;

use crate::components::BaseBuilder;
use crate::error::MacroResult;

/// Builds a service expansion on the shared base: one constructor
/// activation, no other declarative attribute, and no foreign
/// parameter markers beside `#[inject]`.
pub(crate) struct ServiceBuilder {
    base: BaseBuilder,
}

impl ServiceBuilder {
    pub fn new(function: ItemFn) -> MacroResult<Self> {
        let base = BaseBuilder::new(function)?;
        base.forbid(
            &["service", "singleton"],
            "service constructors may have only one #[service] or #[singleton] activation",
        )?;
        base.forbid_foreign(
            &["service", "singleton"],
            "service constructors cannot be combined with another declarative attribute",
        )?;
        base.reject_foreign_inputs(&["inject"], "service constructors")?;
        Ok(Self { base })
    }
}

crate::components::builder::delegate_builder!(ServiceBuilder, gates, prelude, mod_body, middle);
