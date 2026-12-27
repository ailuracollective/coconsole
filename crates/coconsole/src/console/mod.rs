//! The composed `Console` facade and the stream roles behind it.
//!
//! A [`Streams`] value holds one injectable source/sink per role,
//! composed into `Console` at the construction boundary. Each role
//! sits behind its own lock; the capability and terminal snapshots are
//! captured once at composition and carried beside the streams.
//! Noninteractive reads fail closed with the classified outcome before
//! reading; interactive reads may block.

mod diagnostic_capture;

pub(crate) use diagnostic_capture::{
    DiagnosticCapture, DiagnosticCaptureFuture, surface_dropped_diagnostics,
};

pub(crate) mod active_cancellation;
mod facade;
mod streams;
mod styling;
mod terminal_capabilities;

#[cfg(feature = "prompter")]
pub use coconsole_prompter::{
    AutocompleteOptions, CliclackPrompter, InputOptions, LinePrompter, PasswordOptions,
    ProgressHandle, PromptError, PromptTerminal, Prompter, SelectOption, SpinnerHandle,
};
pub use facade::{Console, ConsoleBuilder, IntoCancellationSource, default_console};
pub use streams::{ConsoleInput, Streams};
pub(crate) use styling::styling_decision;
pub use styling::{ColorChoice, MessageLevel};
pub use terminal_capabilities::TerminalCapabilities;

mod terminal_environment;

pub use terminal_environment::TerminalEnvironment;

mod vt_activation;

#[cfg(test)]
mod tests;
