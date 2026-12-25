//! Translates validated declarations into Clap and normalizes invocation input.

mod build;
mod cache;
mod clap_adapter;
mod collect;
mod engine;
mod input;
mod value_kind;

#[cfg(test)]
pub(crate) use build::check_long;
pub(crate) use cache::{ParserCache, cached_parser_lock};
pub use collect::Invocation;
#[cfg(feature = "json")]
pub(crate) use engine::JSON_FLAG_INPUT;
pub use engine::{ParseOutcome, Parser};
pub(crate) use input::is_repeatable;
pub use value_kind::ValueKind;

#[cfg(test)]
mod tests;
