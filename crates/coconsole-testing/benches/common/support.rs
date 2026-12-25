//! Shared bench harness: timing loop, empty globals and profiling helpers.

#![allow(dead_code)]

use std::time::Instant;

use coconsole::__internal::PublicInput;

/// No global inputs in the bench CLI surfaces.
pub const GLOBALS: &[PublicInput<'static>] = &[];

/// Minimal current-thread `block_on` (std-only; the testing crate
/// deliberately does not depend on another workspace test crate).
pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll};
    let waker = std::task::Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

/// Prints mean nanoseconds per operation for `run`.
pub fn measure(label: &str, iterations: u32, mut run: impl FnMut()) {
    run();
    let start = Instant::now();
    for _ in 0..iterations {
        run();
    }
    let elapsed = start.elapsed();
    println!(
        "{label}: {} ns/op over {iterations} iterations",
        elapsed.as_nanos() / u128::from(iterations)
    );
}

/// Writes sampled stacks in collapsed-stack format (`frame;frame;… count`,
/// root first) for external flamegraph renderers.
#[cfg(unix)]
pub fn write_collapsed(report: &pprof::Report, path: &std::path::Path) {
    let mut out = String::new();
    for (frames, count) in &report.data {
        let names: Vec<String> = frames
            .frames
            .iter()
            .rev()
            .filter_map(|inner| inner.first())
            .map(|symbol| symbol.name())
            .collect();
        out.push_str(&names.join(";"));
        out.push_str(&format!(" {count}\n"));
    }
    std::fs::write(path, out).expect("collapsed stacks write");
}

/// Innermost-frame sample counts, heaviest first.
#[cfg(unix)]
pub fn top_self_frames(report: &pprof::Report) -> Vec<(String, isize)> {
    let mut counts = std::collections::HashMap::new();
    for (frames, count) in &report.data {
        if let Some(leaf) = frames.frames.first().and_then(|inner| inner.first()) {
            *counts.entry(leaf.name().to_string()).or_insert(0) += *count;
        }
    }
    sorted(counts)
}

/// Outermost-frame sample counts, heaviest first.
#[cfg(unix)]
pub fn top_root_frames(report: &pprof::Report) -> Vec<(String, isize)> {
    let mut counts = std::collections::HashMap::new();
    for (frames, count) in &report.data {
        if let Some(root) = frames.frames.last().and_then(|inner| inner.first()) {
            *counts.entry(root.name().to_string()).or_insert(0) += *count;
        }
    }
    sorted(counts)
}

/// Total samples in `report`.
#[cfg(unix)]
pub fn total_samples(report: &pprof::Report) -> isize {
    report.data.values().sum()
}

#[cfg(unix)]
fn sorted(counts: std::collections::HashMap<String, isize>) -> Vec<(String, isize)> {
    let mut top: Vec<_> = counts.into_iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    top
}
