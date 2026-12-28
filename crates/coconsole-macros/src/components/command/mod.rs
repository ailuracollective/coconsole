//! Wires the analyzed signature and typed descriptor behind the public attribute.

mod builder;
mod expand;
mod options;

pub(crate) use builder::CommandBuilder;
pub(crate) use expand::expand;
