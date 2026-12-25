//! Leaf invocation dispatch shared by the root and nested executors.
//!
//! The dispatcher owns the invocation context phase: before hooks run in
//! registration order, the phase advances to `Handler` only after every
//! before hook succeeds, and to `After` once the handler outcome exists.
//! After hooks then run in reverse registration order at the `After`
//! boundary, observing the invocation without replacing the primary
//! outcome. Finally hooks close every initiated invocation: once dispatch
//! is entered for a selected handler, they run in reverse registration
//! order at the `Finally` boundary on success and on every failure path.
//! A failed phase advance before the handler runs is the primary
//! failure; a failed advance once the handler outcome exists is a
//! secondary failure in execution order and never replaces that outcome.
//! Finally hooks still run on both paths.
//! Hook adapters receive the frozen service registry, a read-only
//! cancellation observer and the invocation context; hooks cannot request
//! cancellation. Dispatch observes cancellation cooperatively at entry and again
//! before the handler: an already-cancelled invocation runs no before
//! hooks or handler, still finalizes, and fails with
//! `invocation cancelled`. Work that observes cancellation while running
//! returns its own error; nothing is forcibly interrupted.

mod r#async;
mod hooks;
mod lifecycle;
mod rejection;
mod sync;
mod types;

pub(crate) use r#async::invoke_async;
pub(crate) use rejection::sync_rejection;
pub(crate) use sync::invoke;
pub(crate) use types::{AsyncDispatch, DispatchOutcome, SyncDispatch};

#[cfg(test)]
mod tests;
