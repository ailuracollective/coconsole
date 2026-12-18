//! Owned runtime wait-edge protocol for dependency resolution: one
//! outbound wait edge per blocked chain, so walking the wait-for graph
//! detects cross-task cycles before they can deadlock.
//!
//! Module direction: [`shared`] is the leaf state; [`attempt`] and
//! [`edge`] build on it; [`coordinator`] owns the graph; [`scope`] installs
//! the per-thread ancestry; [`depth_guard`] is independent.

mod attempt;
mod coordinator;
mod depth_guard;
mod edge;
mod scope;
mod shared;

pub use attempt::{Attempt, AttemptIdentity};
pub use coordinator::{Coordinator, WaitError};
pub use depth_guard::ResolutionDepthGuard;
pub use edge::WaitEdge;
pub use scope::{
    AttemptScope, ConstructorFrame, InstalledAttempt, current_attempt, enter_constructor,
    in_constructor,
};
pub use shared::LeaseKey;
