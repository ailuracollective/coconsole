//! Pending in-process execution: the builder returned by `capture`.
//!
//! One captured call runs with the framework's own output collected; the
//! only per-call setting today is the output mode. [`Captured::run`] drives
//! the synchronous path and [`Captured::run_async`] the asynchronous one on
//! the caller's executor.

use std::ffi::OsString;

use crate::application::{App, ProcessOutcome};
use crate::output::OutputMode;

/// A pending captured invocation.
///
/// Created by `capture(args)` on either composed application type. The
/// application is borrowed until the value runs, so one composed application
/// serves many invocations.
pub struct Captured<'a> {
    app: &'a App,
    args: Vec<OsString>,
    mode: Option<OutputMode>,
}

impl<'a> Captured<'a> {
    pub(super) fn new(app: &'a App, args: Vec<OsString>) -> Self {
        Self {
            app,
            args,
            mode: None,
        }
    }

    /// Sets the per-call output mode.
    ///
    /// Precedence: the selected leaf's `machine = false` refusal, then this
    /// mode, then the reserved `--json` global flag, then text.
    #[must_use]
    pub fn output_mode(mut self, mode: OutputMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// Executes the captured invocation on the synchronous path.
    pub fn run(self) -> ProcessOutcome {
        self.app.captured(self.args, self.mode)
    }

    /// Executes the captured invocation on the asynchronous path.
    ///
    /// The framework owns no runtime: the caller's executor polls the
    /// returned future, exactly as it does for [`App::run`] awaited.
    pub async fn run_async(self) -> ProcessOutcome {
        self.app.captured_async(self.args, self.mode).await
    }
}
