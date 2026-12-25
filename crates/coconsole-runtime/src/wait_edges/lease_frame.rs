//! Thread-local lease frames: leases actively executing on this thread.
//!
//! A sibling poll runs after the first child's frame popped, so only a
//! resolution nested inside the owner's own active frame sees it: that
//! distinguishes a recursive self-wait (cycle) from a sibling branch
//! (wait).

use std::cell::RefCell;

use super::shared::LeaseKey;

thread_local! {
    /// Leases currently executing as active work frames on this thread.
    static ACTIVE_LEASE_FRAMES: RefCell<Vec<LeaseKey>> = const { RefCell::new(Vec::new()) };
}

/// Frame marking one lease as actively executing on this thread; popped on
/// drop, including during unwinding.
pub struct LeaseFrame;

/// Marks `lease` as actively executing until the returned frame drops.
pub fn enter_lease_frame(lease: LeaseKey) -> LeaseFrame {
    ACTIVE_LEASE_FRAMES.with(|cell| cell.borrow_mut().push(lease));
    LeaseFrame
}

impl Drop for LeaseFrame {
    fn drop(&mut self) {
        ACTIVE_LEASE_FRAMES.with(|cell| {
            let _ = cell.borrow_mut().pop();
        });
    }
}

/// Whether `lease` is currently active on this thread.
pub fn lease_frame_active(lease: LeaseKey) -> bool {
    ACTIVE_LEASE_FRAMES.with(|cell| cell.borrow().contains(&lease))
}

#[cfg(test)]
mod tests {
    use super::{enter_lease_frame, lease_frame_active};
    use crate::wait_edges::LeaseKey;

    #[test]
    fn lease_frames_are_scoped_and_keyed() {
        let lease = LeaseKey::new(1, 7);
        let other = LeaseKey::new(1, 8);
        assert!(!lease_frame_active(lease));
        let frame = enter_lease_frame(lease);
        assert!(lease_frame_active(lease));
        assert!(!lease_frame_active(other));
        drop(frame);
        assert!(!lease_frame_active(lease));
    }
}
