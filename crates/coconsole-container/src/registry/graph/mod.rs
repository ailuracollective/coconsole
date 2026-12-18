//! Static projection and validation of frozen service descriptors.

pub(crate) mod analysis;
pub(crate) mod error;
pub(crate) mod node;
pub(crate) mod validation;

pub use error::DependencyGraphError;
pub use node::{DependencyGraph, DependencyNode};

pub(crate) use analysis::GraphAnalysis;
