//! Machine error document build + render cost (owned public path).
//!
//! Run with `cargo bench -p coconsole --bench machine_render`.
//! The pipeline renders through a borrowed internal path with the
//! same bytes; this bench prices the public owned document the item
//! targeted (per-message clones and uncapped buffer growth).
//! Mean ns/op in one process on one host; local signal only.

use std::hint::black_box;
use std::time::Instant;

use coconsole::{
    CommandError, LifecyclePhase, MachineDiagnostic, MachineErrorDocument, MessageLevel,
    SecondaryFailure,
};

fn measure(label: &str, iterations: u32, mut run: impl FnMut()) {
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

fn secondaries(count: usize) -> Vec<SecondaryFailure> {
    (0..count)
        .map(|index| {
            SecondaryFailure::new(
                LifecyclePhase::Finally,
                CommandError::general(format!("cleanup {index} failed")),
            )
        })
        .collect()
}

fn diagnostics(count: usize) -> Vec<MachineDiagnostic> {
    (0..count)
        .map(|index| MachineDiagnostic::new(MessageLevel::Warning, format!("note {index}")))
        .collect()
}

fn main() {
    let primary = CommandError::general("handler failed");
    let none: Vec<SecondaryFailure> = Vec::new();
    let sec_1 = secondaries(1);
    let sec_10 = secondaries(10);
    let sec_100 = secondaries(100);
    let diag_10 = diagnostics(10);
    let no_diag: Vec<MachineDiagnostic> = Vec::new();

    // Render-only: document built once, JSON assembly per iteration.
    let built = MachineErrorDocument::new(Some(&primary), &sec_10, &diag_10);
    measure("render_prebuilt_10s_10d", 20_000, || {
        black_box(built.render_json().len());
    });

    // Build + render: the owned mapping clones every message.
    measure("build_render_0s_0d", 20_000, || {
        let document = MachineErrorDocument::new(Some(&primary), &none, &no_diag);
        black_box(document.render_json().len());
    });
    measure("build_render_1s_0d", 20_000, || {
        let document = MachineErrorDocument::new(Some(&primary), &sec_1, &no_diag);
        black_box(document.render_json().len());
    });
    measure("build_render_10s_0d", 20_000, || {
        let document = MachineErrorDocument::new(Some(&primary), &sec_10, &no_diag);
        black_box(document.render_json().len());
    });
    measure("build_render_100s_0d", 2_000, || {
        let document = MachineErrorDocument::new(Some(&primary), &sec_100, &no_diag);
        black_box(document.render_json().len());
    });

    // One long primary message dominates escaping/copying.
    let long_primary = CommandError::general("x".repeat(8192));
    measure("build_render_long_message_8k", 2_000, || {
        let document = MachineErrorDocument::new(Some(&long_primary), &none, &no_diag);
        black_box(document.render_json().len());
    });
}
