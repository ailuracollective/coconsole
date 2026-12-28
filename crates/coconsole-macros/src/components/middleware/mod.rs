//! `#[middleware]` expansion: preserved fn plus companion `invoke` entry.

mod builder;
mod expand;

pub(crate) use builder::MiddlewareBuilder;
pub(crate) use expand::expand_item;
