//! `#[cli(globals = ...)]` declaration.

mod builder;
mod expand;
mod options;

pub(crate) use builder::CliBuilder;
pub(crate) use expand::expand;
