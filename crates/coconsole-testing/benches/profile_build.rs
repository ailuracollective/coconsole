#![cfg(unix)]
//! Build-only sampling profile: where does `Parser::nested` spend
//! its time (validation vs flatten/clones vs clap projection)?
//!
//! Run with `cargo bench -p coconsole-testing --bench profile_build --locked`.
//! Uses `pprof` (perf_event, per-process) over a pure build loop on
//! the complex example tree, writes collapsed stacks to the
//! system temp directory, and prints the top
//! sampled leaf frames by self samples.

#[allow(dead_code, unused_imports)]
#[path = "common/complex_cli.rs"]
mod complex_cli;

/// The example macros resolve the facade as this crate.
pub use coconsole::__internal;
pub use coconsole::services::Registry;

use std::hint::black_box;
use std::time::Instant;

use coconsole::__internal::Parser;
use pprof::ProfilerGuardBuilder;

mod common;
use common::{GLOBALS, top_self_frames, total_samples, write_collapsed};

fn main() {
    let set = complex_cli::command_set().expect("compose");
    const ITERATIONS: u32 = 60_000;

    let guard = ProfilerGuardBuilder::default()
        .frequency(9999)
        .build()
        .expect("profiler starts");
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        black_box(Parser::nested("tool", &set, GLOBALS).expect("parser builds"));
    }
    let elapsed = start.elapsed();
    let report = guard.report().build().expect("report builds");

    let path = std::env::temp_dir().join("flamegraph-buildonly.collapsed");
    write_collapsed(&report, &path);
    println!("flamegraph[buildonly]: {}", path.display());
    println!(
        "build loop: {} ns/op over {ITERATIONS} iterations",
        elapsed.as_nanos() / u128::from(ITERATIONS)
    );

    let total = total_samples(&report);
    println!("== build-only top self frames (total samples: {total}) ==");
    for (name, n) in top_self_frames(&report).into_iter().take(20) {
        println!("{n:6}  {name}");
    }
}
