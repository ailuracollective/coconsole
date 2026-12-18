//! Translates validated declarations into Clap and normalizes invocation input.

mod clap_adapter;
mod collect;
mod engine;
mod value_kind;

pub use collect::Invocation;
#[cfg(feature = "json")]
pub(crate) use engine::JSON_FLAG_INPUT;
#[cfg(test)]
pub(crate) use engine::check_long;
pub use engine::{ParseOutcome, Parser};
pub(crate) use engine::{ParserCache, cached_parser_lock};
pub use value_kind::ValueKind;

#[cfg(test)]
mod tests;
