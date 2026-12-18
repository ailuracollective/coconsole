//! Service registry: mutable composition (`Services`), the immutable
//! registry (`Registry`), and its borrowed resolution view (`Resolver`).
//!
//! Responsibilities live in submodules: [`builder`] composes and freezes,
//! [`frozen`] owns storage, lookup, and declared-graph validation,
//! [`resolver`]/[`async_resolution`]/[`trait_resolution`] resolve against a
//! borrowed registry, [`index`] holds the shared name index, [`entries`]
//! owns frozen payloads, [`traits`] defines constructor contracts, and
//! [`errors`] defines failures. [`graph`] projects and validates the declared
//! dependency graph, [`singleton_slot`] administers singleton instances, and
//! [`wait_edges`] coordinates dependency waits between resolutions.

mod async_resolution;
mod builder;
mod entries;
mod errors;
mod frozen;
pub(crate) mod graph;
mod index;
mod resolver;
pub(crate) mod singleton_slot;
mod singleton_store;
mod trait_resolution;
mod traits;
pub(crate) mod wait_edges;

pub use builder::Services;
pub use errors::{RegistryError, ResolveError, ServiceCompositionError, ServiceRegistrationError};
pub use frozen::Registry;
pub use resolver::Resolver;
pub use traits::{AsyncTransientConstructor, SyncTransientConstructor};

pub use entries::EntryKind;
pub(crate) use entries::{BindingEntry, Entry, EntryPayload};
pub(crate) use index::NameIndex;
