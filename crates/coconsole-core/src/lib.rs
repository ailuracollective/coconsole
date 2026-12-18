//! Parser- and runtime-neutral application contracts.
//!
//! The validated application identity shared with configuration path
//! resolution lives here. Persistent configuration loading and storage
//! remain the responsibility of `coconsole-config`.

pub mod error;
pub mod lifecycle;
pub mod metadata;
pub mod outcome;

pub mod identity;

#[cfg(test)]
pub(crate) mod test_support;

pub use identity::{ApplicationIdentity, InvalidApplicationName};
