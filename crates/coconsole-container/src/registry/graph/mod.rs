//! Static projection and validation of frozen service descriptors.

mod analysis;
mod error;
mod node;
mod projection;
mod validation;

pub use error::DependencyGraphError;
pub use node::DependencyNode;
pub use projection::DependencyGraph;

pub(crate) use analysis::GraphAnalysis;
