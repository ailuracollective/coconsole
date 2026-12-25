//! Poison-tolerant locking for shared process state.
//!
//! A poisoned lock only means a previous holder panicked; the guarded
//! state stays usable, so framework code recovers the guard instead of
//! wedging later work.

use std::sync::{Mutex, MutexGuard};

/// Locks `mutex`, recovering the guard if a holder panicked.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
