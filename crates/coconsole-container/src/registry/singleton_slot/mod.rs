//! Singleton slot state, owner lease, waiter registration, and shared
//! singleton coordination.

mod lease;
mod resolve;
mod resolve_async;
mod slot;
mod state;
mod waiter;

pub(crate) use lease::{SingletonLease, SingletonLeaseHandoff};
pub(crate) use resolve::resolve_singleton_cached;
pub(crate) use resolve_async::resolve_singleton_async_cached;
pub(crate) use slot::SingletonSlot;
pub(crate) use state::{BuildingAttempt, SingletonState, SlotState};
pub(crate) use waiter::SingletonWaiter;
