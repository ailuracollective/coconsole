//! Captured result of one in-process execution.

use std::process::ExitCode;

/// Captured result of one in-process execution.
///
/// Produced by `capture(args).run()` on either composed application
/// type ([`App::capture`](crate::App::capture)): the framework's own
/// rendered stdout/stderr (hook `eprintln!` output is process stderr
/// and is NOT captured) plus the process status the same invocation
/// would have reported through `run`.
#[non_exhaustive]
pub struct ProcessOutcome {
    /// The process status for this invocation.
    pub exit_code: ExitCode,
    /// Everything the framework itself wrote to stdout.
    pub stdout: String,
    /// Everything the framework itself wrote to stderr.
    pub stderr: String,
}

impl ProcessOutcome {
    /// Creates a captured process outcome from its three parts.
    pub const fn new(exit_code: ExitCode, stdout: String, stderr: String) -> Self {
        Self {
            exit_code,
            stdout,
            stderr,
        }
    }
}
