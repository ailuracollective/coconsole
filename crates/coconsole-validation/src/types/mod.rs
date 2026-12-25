//! Derivations by primitive subtype.
//!
//! Each subtype exposes `check_*` entry points that delegate to the
//! garde rule of the same name (`range` for numeric bounds, length
//! modes for strings and collections, `simple` for collections) when
//! the `garde` feature is on, plus tests for that subtype. Each
//! subtype lives in its own file; text and cross-field rules with
//! more surface area have theirs too.
//!
//! Cross-type rules (`required`, `matches`, `inner`) apply by garde's
//! trait (`Required` for `Option`, `Matches` cross-field equality,
//! `Inner` per-element), not by subtype spelling.
//!
//! Macro descriptors for the `#[validate(...)]` grammar live in
//! `coconsole-macros` (one descriptor per rule). Recognized incompatible
//! type spellings are rejected at expansion; unknown or alias types pass
//! through to compiler inference.

#[cfg(feature = "garde")]
pub mod collections;
#[cfg(feature = "garde")]
pub mod float;
#[cfg(feature = "garde")]
pub mod inner;
#[cfg(feature = "garde")]
pub mod int;
#[cfg(feature = "garde")]
pub mod matches;
#[cfg(feature = "garde")]
pub mod required;
#[cfg(feature = "garde")]
pub mod string;
