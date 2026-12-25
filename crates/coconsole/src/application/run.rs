//! One pending process entry: the dual `Run` value returned by `run`.
//!
//! `Run` is both a [`Termination`] value (a synchronous `main` drives the sync
//! path) and an [`IntoFuture`] (an async `main` awaits the async path on the
//! executor the application already declared). The facade owns no runtime on
//! this path.

use std::future::{Future, IntoFuture};
use std::pin::Pin;
use std::process::{ExitCode, Termination};

use super::App;
use crate::commands::Commands;
use crate::composition_error::CompositionError;
use crate::output::OutputMode;

/// Composes and runs a synchronous application from one registration
/// closure.
///
/// This is the one-call entry point: it registers the commands, validates
/// the application name and the command tree, and returns the pending
/// [`Run`]. A composition failure is reported by the returned value instead
/// of panicking.
pub fn run(name: &str, register: impl FnOnce(&mut Commands)) -> Run {
    let composed = Commands::compose(register)
        .map_err(CompositionError::from)
        .and_then(|commands| {
            super::Application::new(name)
                .commands(commands)
                .map_err(CompositionError::from)
        });
    match composed {
        Ok(application) => application.run(),
        Err(error) => Run::failed(error),
    }
}

/// The pending result of [`App::run`].
///
/// ```no_run
/// use coconsole::prelude::*;
/// use coconsole::run;
///
/// fn main() -> Run {
///     // A composition failure is reported by the returned value.
///     run("tool", |_commands| {})
/// }
/// ```
///
/// Awaiting it instead runs the asynchronous path on the caller's executor:
///
/// ```no_run
/// # async fn example(app: coconsole::App) -> std::process::ExitCode {
/// app.run().await
/// # }
/// ```
pub struct Run {
    state: RunState,
    mode: Option<OutputMode>,
}

enum RunState {
    App(App),
    Failed(CompositionError),
}

impl Run {
    pub(super) fn app(app: App, mode: Option<OutputMode>) -> Self {
        Self {
            state: RunState::App(app),
            mode,
        }
    }

    /// A pending run that reports an already-failed composition.
    #[doc(hidden)]
    pub fn failed(error: CompositionError) -> Self {
        Self {
            state: RunState::Failed(error),
            mode: None,
        }
    }

    /// Sets the per-call output mode.
    ///
    /// Precedence: the selected leaf's `machine = false` refusal, then this
    /// mode, then the reserved `--json` global flag, then text.
    #[must_use]
    pub fn with_output_mode(mut self, mode: OutputMode) -> Self {
        self.mode = Some(mode);
        self
    }
}

impl Termination for Run {
    fn report(self) -> ExitCode {
        match self.state {
            RunState::App(app) => app.drive_sync(self.mode),
            RunState::Failed(error) => error.render_and_exit(),
        }
    }
}

impl IntoFuture for Run {
    type Output = ExitCode;
    type IntoFuture = Pin<Box<dyn Future<Output = ExitCode>>>;

    fn into_future(self) -> Self::IntoFuture {
        match self.state {
            RunState::App(app) => Box::pin(async move { app.drive_async(self.mode).await }),
            RunState::Failed(error) => Box::pin(async move { error.render_and_exit() }),
        }
    }
}
