//! Service registry: mutable composition (`Services`), the immutable
//! registry (`Registry`), and its borrowed resolution view (`Resolver`).
//!
//! Responsibilities live in submodules: [`builder`] composes and freezes,
//! [`storage`] owns entries, lookup, and declared-graph validation,
//! [`frozen`] owns the registry's resolution state and erased invokers,
//! [`resolver`]/[`async_resolution`]/[`trait_resolution`] resolve against a
//! borrowed registry, [`index`] holds the shared name index, [`entries`]
//! owns frozen payloads, [`traits`] defines constructor contracts, and
//! [`errors`] defines failures. [`graph`] projects and validates the declared
//! dependency graph, and [`singleton_slot`] administers singleton instances.
//! Wait-edge coordination lives in `coconsole-runtime`.

pub(crate) mod async_resolution;
pub(crate) mod builder;
pub(crate) mod entries;
pub(crate) mod errors;
pub(crate) mod frozen;
pub(crate) mod graph;
pub(crate) mod index;
pub(crate) mod registration;
pub(crate) mod resolver;
pub(crate) mod singleton_slot;
pub(crate) mod storage;
pub(crate) mod trait_resolution;
pub(crate) mod traits;

pub use builder::Services;
pub use entries::EntryKind;
pub use errors::{RegistryError, ResolveError, ServiceCompositionError, ServiceRegistrationError};
pub use frozen::Registry;
pub use resolver::Resolver;
pub use traits::{AsyncTransientConstructor, SyncTransientConstructor};
