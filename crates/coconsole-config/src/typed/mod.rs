//! Typed extraction over the neutral tree, built on
//! the approved engine construction instead of a hand-rolled
//! serde bridge: `config` 0.15.27 owns deserialization correctness,
//! this module owns the wrapper duties that
//! touch the neutral tree — stamped conversion of each document
//! value, uniform `try_deserialize` retrieval,
//! and diagnostics rebuilt redacted from path, expected
//! type, and origin with engine error text discarded.
//!
//! A consumer declares a plain serializable struct and
//! derives serde's `Serialize`/`Deserialize` on it as usual. The
//! strict unknown-field mode is the consumer's own
//! `#[serde(deny_unknown_fields)]` declaration, which the engine
//! deserializer honors; by default unknown fields are ignored,
//! and extraction never mutates the [`SourceDocument`](crate::SourceDocument), so the
//! preserved document keeps them for the store substages
//! Compiled defaults interact the serde way: a
//! container `#[serde(default)]` fills missing fields from the
//! struct's `Default` impl (the one the derive generates
//! from `#[config(default = ...)]`), and `Option` fields are
//! absent-as-`None`.
//!
//! Retrieval is root-uniform: rebuilt errors name the
//! retrieval root and the expected type, never a value. The
//! reverse direction ([`to_value`]) uses a small crate-local
//! serializer: the engine's own serializer parses dotted keys
//! into nested paths and drops empty containers, both of which
//! violate the neutral-tree contract (literal keys, lossless
//! round-trip), so serialization stays a wrapper duty while deserialization correctness remains the
//! engine's.

mod deserialize;
mod serialize;

pub use deserialize::{from_document, from_merged, from_value};
pub use serialize::to_value;
mod error;

pub use error::DeserializeError;

#[cfg(test)]
mod tests;
