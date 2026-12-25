//! RAII bound on nested resolution depth for one chain on this thread.

use std::future::Future;
use std::task::Poll;

thread_local! {
    /// Depth of the live resolution chain on this thread. Bounds
    /// self-reentrant transient construction, which no declared
    /// dependency (hence no static validation) reveals.
    static RESOLUTION_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Maximum nested resolution depth before resolution fails as a cycle.
pub(crate) const MAX_RESOLUTION_DEPTH: u32 = 256;

/// RAII depth guard for one resolution step.
///
/// Entering increments the thread-local depth; dropping decrements it
/// (including during unwinding), so a failed or panicking resolution frame
/// never leaks depth into later resolutions on the same thread.
pub struct ResolutionDepthGuard;

impl ResolutionDepthGuard {
    /// Enters one resolution step. Returns `None` when the chain already sits
    /// at `MAX_RESOLUTION_DEPTH`; callers map that to a reentrancy error
    /// instead of recursing further.
    pub fn enter() -> Option<Self> {
        RESOLUTION_DEPTH.with(|cell| {
            let depth = cell.get();
            if depth >= MAX_RESOLUTION_DEPTH {
                None
            } else {
                cell.set(depth + 1);
                Some(Self)
            }
        })
    }
}

impl Drop for ResolutionDepthGuard {
    fn drop(&mut self) {
        RESOLUTION_DEPTH.with(|cell| cell.set(cell.get().saturating_sub(1)));
    }
}

/// Poll-scoped depth accounting for asynchronous resolution: the guard is
/// entered on each poll and dropped when the poll returns, so thread-local
/// depth never leaks across awaits or thread migration. Nested polls made
/// while an outer guard is installed still accumulate.
pub fn poll_depth_guarded<'a, T, E, F, M>(
    fut: F,
    on_exceeded: M,
) -> impl Future<Output = Result<T, E>> + Send + 'a
where
    F: Future<Output = Result<T, E>> + Send + 'a,
    M: FnOnce() -> E + Send + 'a,
{
    let mut fut = Box::pin(fut);
    let mut on_exceeded = Some(on_exceeded);
    std::future::poll_fn(move |cx| {
        let Some(_guard) = ResolutionDepthGuard::enter() else {
            let on_exceeded = on_exceeded
                .take()
                .expect("resolution depth overflow is reported only once");
            return Poll::Ready(Err(on_exceeded()));
        };
        fut.as_mut().poll(cx)
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn poll_depth_guard_returns_overflow_as_mapped_error() {
        use std::task::{Context, Waker};

        use super::{MAX_RESOLUTION_DEPTH, ResolutionDepthGuard, poll_depth_guarded};

        let mut ready = Box::pin(poll_depth_guarded(
            async { Ok::<u32, &'static str>(7) },
            || "depth exceeded",
        ));
        let context = &mut Context::from_waker(Waker::noop());
        assert!(matches!(
            std::future::Future::poll(ready.as_mut(), context),
            std::task::Poll::Ready(Ok(7))
        ));

        let mut guards = Vec::new();
        for _ in 0..MAX_RESOLUTION_DEPTH {
            guards.push(ResolutionDepthGuard::enter());
        }
        let mut overflow = Box::pin(poll_depth_guarded(
            async { Ok::<u32, &'static str>(7) },
            || "depth exceeded",
        ));
        assert!(matches!(
            std::future::Future::poll(overflow.as_mut(), context),
            std::task::Poll::Ready(Err("depth exceeded"))
        ));
    }

    #[test]
    fn resolution_depth_guard_drop_restores_capacity() {
        use super::{MAX_RESOLUTION_DEPTH, ResolutionDepthGuard};

        drop(ResolutionDepthGuard::enter().expect("first guard"));
        let mut guards = Vec::new();
        for _ in 0..MAX_RESOLUTION_DEPTH {
            guards.push(ResolutionDepthGuard::enter());
        }
        assert!(
            guards.iter().all(Option::is_some),
            "a dropped guard must restore the full depth budget"
        );
    }
}
