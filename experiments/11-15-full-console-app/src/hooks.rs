//! Lifecycle hooks: file preparation before handling, silent finalization.

use std::sync::Arc;

use coconsole::{CommandError, before, finally};

use crate::store::Store;

#[before]
pub(crate) fn ensure_file(store: Arc<Store>) -> Result<(), CommandError> {
    store.ensure()
}

#[finally]
pub(crate) fn quiet() -> Result<(), CommandError> {
    Ok(())
}
