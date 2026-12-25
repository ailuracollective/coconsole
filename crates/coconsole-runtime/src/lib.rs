//! Runtime coordination for dependency resolution.
//!
//! The wait-for graph turns would-be cross-task deadlocks into cycle
//! errors before they block, and the scope guards bound nested resolution
//! depth and track active lease frames. This crate is runtime-neutral: it
//! uses only std threads, condvars and wakers, and starts no executor.

use std::sync::{Mutex, MutexGuard};

pub mod wait_edges;

/// Locks `mutex`, recovering the guard if a previous holder panicked.
///
/// A poisoned lock only means a holder panicked; the guarded state stays
/// usable, so runtime code recovers the guard instead of wedging later work.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    recover(mutex.lock())
}

/// Recovers the guard from a lock result (including condvar waits),
/// ignoring poisoning because the guarded state stays usable.
pub fn recover<T>(result: std::sync::LockResult<MutexGuard<'_, T>>) -> MutexGuard<'_, T> {
    result.unwrap_or_else(|poisoned| poisoned.into_inner())
}
