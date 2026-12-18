//! Lifecycle boundaries for command dispatch.
//!
//! These contracts name the dispatch phases and preserve the distinction
//! between a primary command outcome and secondary finalization failures.
//! They do not schedule or invoke hooks, start a runtime, convert panics to
//! ordinary results, or decide output/finalization ordering.
//!
//! Panics retain natural Rust behavior and are not represented as command
//! errors here.

mod hooks;
mod phase;

pub use hooks::{HookKind, HookMetadata};
pub use phase::LifecyclePhase;
