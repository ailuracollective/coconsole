//! Parser- and runtime-neutral application contracts.
//!
//! The validated application identity shared with configuration path
//! resolution lives here. Persistent configuration loading and storage
//! remain the responsibility of `coconsole-config`.

pub mod builder;
pub mod error;
pub mod lifecycle;
pub mod metadata;
pub mod outcome;

pub mod identity;

#[cfg(test)]
pub(crate) mod test_support;

pub use builder::Builder;
pub use error::CoreError;
pub use identity::{ApplicationIdentity, InvalidApplicationName};
pub use lifecycle::{
    ApplicationLifecycleBuilder, ApplicationLifecyclePhase, ApplicationLifecyclePlan,
    LifecycleBuilder, LifecyclePhase, LifecyclePlan,
};
