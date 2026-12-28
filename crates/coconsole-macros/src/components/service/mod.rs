//! Expands a service constructor (transient or singleton) into a callable
//! function and descriptor.

mod bindings;
mod builder;
mod descriptor;
mod expand;
mod invoker;
mod options;
mod params;
pub(crate) mod resolve;
mod result_type;

pub(crate) use builder::ServiceBuilder;
pub(crate) use expand::{expand, expand_with_module_items};
