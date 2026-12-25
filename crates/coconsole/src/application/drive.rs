//! Process-entry driving for the application draft: signal bridge
//! installation, execution, and result writing for sync/async/captured.

use std::process::ExitCode;

use crate::execution::ExecOutcome;
#[cfg(feature = "tokio-multithread")]
use crate::execution::TokioFlavor;
#[cfg(feature = "signals")]
use crate::output::OutputMode;
use crate::output::write_process_result_full_with_rendering;

use super::{Application, ProcessOutcome};

/// Detaches the signal bridge when an invocation leaves its execution scope.
#[cfg(feature = "signals")]
struct SignalBridge(bool);

#[cfg(feature = "signals")]
impl SignalBridge {
    fn begin(enabled: bool) -> Result<Self, crate::CommandError> {
        crate::input::signals::begin_signal_bridge(enabled)?;
        Ok(Self(enabled))
    }

    fn begin_captured(enabled: bool) -> Result<Self, ProcessOutcome> {
        crate::input::signals::begin_captured_signal_bridge(enabled)?;
        Ok(Self(enabled))
    }
}

#[cfg(feature = "signals")]
impl Drop for SignalBridge {
    fn drop(&mut self) {
        crate::input::signals::end_signal_bridge(self.0);
    }
}

impl Application {
    /// Declarative multithread opt-in shared by the draft builder and the
    /// composed setters.
    #[cfg(feature = "tokio-multithread")]
    pub(super) fn set_tokio_multithread(&mut self) {
        self.tokio_flavor = TokioFlavor::MultiThread;
    }

    #[cfg(feature = "signals")]
    fn signals_enabled(&self) -> bool {
        self.signals_enabled
    }

    #[cfg(feature = "signals")]
    fn begin_bridge(&self) -> Result<SignalBridge, ExitCode> {
        SignalBridge::begin(self.signals_enabled()).map_err(|error| {
            write_process_result_full_with_rendering(Err(error), &[], &[], OutputMode::Text)
        })
    }

    #[cfg(feature = "signals")]
    fn begin_captured_bridge(&self) -> Result<SignalBridge, ProcessOutcome> {
        SignalBridge::begin_captured(self.signals_enabled())
    }

    /// Drive one synchronous process entry: install the signal bridge
    /// when enabled, run `execute`, detach the bridge, and write its
    /// result with its resolved rendering.
    pub(super) fn drive(&self, execute: impl FnOnce() -> ExecOutcome) -> ExitCode {
        let outcome = {
            #[cfg(feature = "signals")]
            let _bridge = match self.begin_bridge() {
                Ok(bridge) => bridge,
                Err(code) => return code,
            };
            execute()
        };
        write_outcome(outcome)
    }

    /// Asynchronous counterpart of [`drive`](Self::drive).
    pub(super) async fn drive_async<Fut>(&self, execute: impl FnOnce() -> Fut) -> ExitCode
    where
        Fut: std::future::Future<Output = ExecOutcome>,
    {
        let outcome = {
            #[cfg(feature = "signals")]
            let _bridge = match self.begin_bridge() {
                Ok(bridge) => bridge,
                Err(code) => return code,
            };
            execute().await
        };
        write_outcome(outcome)
    }

    /// Drive one captured in-process entry: install the signal bridge
    /// (rendering an installation failure as captured output), run
    /// `execute`, detach the bridge, and render the captured result.
    pub(super) fn drive_captured(&self, execute: impl FnOnce() -> ExecOutcome) -> ProcessOutcome {
        let outcome = {
            #[cfg(feature = "signals")]
            let _bridge = match self.begin_captured_bridge() {
                Ok(bridge) => bridge,
                Err(outcome) => return outcome,
            };
            execute()
        };
        captured_outcome(outcome)
    }

    /// Asynchronous counterpart of [`drive_captured`](Self::drive_captured):
    /// the caller's executor drives the future, and the framework output is
    /// collected instead of written.
    pub(super) async fn drive_captured_async<Fut>(
        &self,
        execute: impl FnOnce() -> Fut,
    ) -> ProcessOutcome
    where
        Fut: std::future::Future<Output = ExecOutcome>,
    {
        let outcome = {
            #[cfg(feature = "signals")]
            let _bridge = match self.begin_captured_bridge() {
                Ok(bridge) => bridge,
                Err(outcome) => return outcome,
            };
            execute().await
        };
        captured_outcome(outcome)
    }
}

fn write_outcome(outcome: ExecOutcome) -> ExitCode {
    let (result, secondary, mode, diagnostics) = outcome;
    write_process_result_full_with_rendering(result, &secondary, &diagnostics, mode)
}

/// Renders one execution outcome into captured streams and status.
fn captured_outcome(outcome: ExecOutcome) -> ProcessOutcome {
    let (result, secondary, mode, diagnostics) = outcome;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let exit_code = crate::output::render_captured_with_rendering(
        result,
        &secondary,
        &diagnostics,
        mode,
        &mut stdout,
        &mut stderr,
    );
    ProcessOutcome {
        exit_code,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    }
}
