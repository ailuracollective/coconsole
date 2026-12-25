#![allow(dead_code, unused_imports)]

use std::future::Future;
use std::task::{Context, Poll, Waker};

/// Drives a future to completion on the current thread without a runtime.
///
/// Doc-example tests use this to exercise caller-polled `run_async`
/// execution without pulling Tokio into the testing crate.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
