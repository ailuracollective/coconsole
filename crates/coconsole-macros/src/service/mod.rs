//! Expands a service constructor (transient or singleton) into a callable
//! function and descriptor.

mod bindings;
pub(crate) mod deps;
mod descriptor;
mod expand;
mod invoker;
mod params;
pub(crate) mod resolve;
mod result_type;

pub(crate) use deps::{dependency_kind, shared_assertion};
pub(crate) use expand::{expand, expand_with_module_items};
