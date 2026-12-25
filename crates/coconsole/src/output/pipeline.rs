//! The single output pipeline: normalization, rendering, secondary
//! reporting, and process-status mapping for both entry points.

use std::io::{self, Write};
use std::process::ExitCode;

use crate::console::{ColorChoice, TerminalCapabilities, styling_decision};
use crate::core_contracts::error::CommandError;
use crate::core_contracts::outcome::SecondaryFailure;
use crate::execution::SyncOutcome;
use crate::machine_error::MachineDiagnostic;

use super::mode::{OutputMode, StyledStreams};
use super::normalize::normalize_sync_outcome;
use super::render::render_with_secondary_and_styling;

/// The single output pipeline: normalization first, then
/// rendering and stream write (including secondary-failure reporting),
/// yielding the process status those stages decide. Entry points differ
/// only in sink binding; no other code renders a native outcome.
/// Write and flush failures classify at the rendering stage (see
/// `render`): stdout failures fix their mapped status and report
/// on stderr where it accepts writes, and a stderr failure keeps
/// the decided status without any retry. Mode activation
/// selects machine rendering through `rendering` (with folded
/// diagnostics passed through), without a second pipeline; the text
/// entry points below delegate here with `OutputMode::Text`
/// and no diagnostics, preserving their exact previous behavior.
pub(crate) fn run_pipeline_with_rendering(
    result: Result<SyncOutcome, CommandError>,
    secondary: &[SecondaryFailure],
    diagnostics: &[MachineDiagnostic],
    rendering: OutputMode,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> ExitCode {
    run_pipeline_with_styling(
        result,
        secondary,
        diagnostics,
        rendering,
        StyledStreams::default(),
        stdout,
        stderr,
    )
}

fn run_pipeline_with_styling(
    result: Result<SyncOutcome, CommandError>,
    secondary: &[SecondaryFailure],
    diagnostics: &[MachineDiagnostic],
    rendering: OutputMode,
    styled: StyledStreams,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> ExitCode {
    render_with_secondary_and_styling(
        normalize_sync_outcome(result, rendering, styled),
        secondary,
        diagnostics,
        rendering,
        styled,
        stdout,
        stderr,
    )
}

/// Applies the process result policy including secondary after/finally
/// failures under an explicit rendering and folded diagnostics (the
/// mode activation wiring): the primary outcome is rendered
/// first, secondaries follow on stderr in deterministic order, and
/// the exit status follows the secondary-failure precedence rule
/// (see [`render_text_with_secondary`]).
pub(crate) fn write_process_result_full_with_rendering(
    result: Result<SyncOutcome, CommandError>,
    secondary: &[SecondaryFailure],
    diagnostics: &[MachineDiagnostic],
    rendering: OutputMode,
) -> ExitCode {
    // Styled output is a process-entry decision: terminal
    // streams in text rendering only; machine rendering stays plain.
    let styled = if rendering == OutputMode::Machine {
        StyledStreams::default()
    } else {
        // One styling policy for the whole facade: the same captured
        // snapshot and precedence the console uses.
        let capabilities = TerminalCapabilities::process();
        StyledStreams {
            stdout: styling_decision(
                &capabilities,
                ColorChoice::Auto,
                capabilities.stdout_is_terminal(),
            ),
            stderr: styling_decision(
                &capabilities,
                ColorChoice::Auto,
                capabilities.stderr_is_terminal(),
            ),
        }
    };
    // Secondary-failure precedence. The pipeline flushes every
    // framework write it performs and classifies failures itself;
    // this boundary only binds the locked process streams — it
    // never retries a failed stream.
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    run_pipeline_with_styling(
        result,
        secondary,
        diagnostics,
        rendering,
        styled,
        &mut stdout,
        &mut stderr,
    )
}

/// Renders a process result into captured buffers instead of process
/// streams, for in-process execution, under an explicit rendering
/// and folded diagnostics (the mode activation wiring).
pub(crate) fn render_captured_with_rendering(
    result: Result<SyncOutcome, CommandError>,
    secondary: &[SecondaryFailure],
    diagnostics: &[MachineDiagnostic],
    rendering: OutputMode,
    stdout: &mut Vec<u8>,
    stderr: &mut Vec<u8>,
) -> ExitCode {
    run_pipeline_with_rendering(result, secondary, diagnostics, rendering, stdout, stderr)
}
