//! Resolved output mode and its rendering selection.

/// Output mode selected for one invocation at the execution boundary
/// Text unless a layer selects machine.
///
/// Resolution precedence, highest first: the command layer
/// (`#[command(machine = false)]`), then per-call `OutputMode`, then
/// the global `--json` flag, then the text default. The type's
/// default is [`Text`](OutputMode::Text); absence of a per-call
/// layer is not `Text` -- the existing entry points pass no layer
/// at all, so the `--json` flag still decides on those paths, while
/// an explicit sibling call with `Text` overrides the flag back to
/// text and `Machine` selects machine mode without any flag.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutputMode {
    /// Human-readable text output (the default).
    #[default]
    Text,
    /// Machine-readable output: success payloads follow the
    /// return-shape truth table (no payload for
    /// `()`/`ExitCode`, verbatim native `String`, JSON payload for a
    /// JSON-capable custom [`CommandOutput`](crate::CommandOutput));
    /// failures emit the one versioned structured error document.
    Machine,
}

impl OutputMode {
    /// Whether this mode selects the machine stage of the pipeline.
    pub fn is_machine(self) -> bool {
        matches!(self, Self::Machine)
    }
}

/// Whether each process stream may carry ANSI styling.
///
/// Only the process entry points compute `true` values (terminal
/// streams in text rendering); captured rendering and machine
/// rendering always pass the plain default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StyledStreams {
    /// Stdout may carry styles (display text).
    pub stdout: bool,
    /// Stderr may carry styles (failure and secondary messages).
    pub stderr: bool,
}

impl StyledStreams {
    /// Whether stderr text may carry ANSI: styled by the facade, or nothing
    /// to strip when the `color` feature is off.
    pub(crate) fn stderr_keeps_ansi(self) -> bool {
        self.stderr || !cfg!(feature = "color")
    }
}
