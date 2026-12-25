//! Output-mode policy at the execution boundary.

use crate::output::OutputMode;
use crate::parser::Invocation;

/// Resolves the output mode for one selected invocation: the command layer
/// (`machine = false` on the leaf) wins over the per-call layer, which wins
/// over the reserved `--json` global flag, which wins over the text default.
/// The command check runs before any feature gate, so a disabled leaf
/// renders text even in a build without the `json` feature.
pub(crate) fn resolve_output_mode(
    per_call_mode: Option<OutputMode>,
    input: &Invocation,
    machine_disabled: bool,
) -> OutputMode {
    if machine_disabled {
        OutputMode::Text
    } else if let Some(mode) = per_call_mode {
        mode
    } else if input.json_present() {
        OutputMode::Machine
    } else {
        OutputMode::Text
    }
}
