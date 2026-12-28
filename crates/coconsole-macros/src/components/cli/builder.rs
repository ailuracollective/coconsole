//! Builder for the `#[cli]` component expansion.

use syn::ItemFn;

use crate::components::BaseBuilder;
use crate::error::MacroResult;

/// Builds a cli expansion on the shared base: facade resolution
/// only; its parameter shape is validated by the component itself,
/// and it emits no companion module.
pub(crate) struct CliBuilder {
    base: BaseBuilder,
}

impl CliBuilder {
    pub fn new(function: ItemFn) -> MacroResult<Self> {
        Ok(Self {
            base: BaseBuilder::new(function)?,
        })
    }
}

crate::components::builder::delegate_builder!(CliBuilder);
