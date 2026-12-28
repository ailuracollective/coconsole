//! Expands a lifecycle hook attribute into a preserved function and descriptor.
//!
//! The supported signature is the subset shared with commands and services:
//! a sync or async function taking no parameters, or owned dependency
//! parameters only (no CLI markers, no borrowed parameters) plus at most one
//! `#[cancellation]` token parameter, returning `Result<(), CommandError>`.

mod builder;
mod expand;

pub(crate) use builder::HookBuilder;
pub(crate) use expand::expand_item;
