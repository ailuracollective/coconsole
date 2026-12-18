//! Explicit command registration, separate from terminal I/O and execution.
//!
//! Split by responsibility: `descriptor` (macro-emitted companions and their
//! validation), `set` (the collecting builder and validated scope), `globals`
//! (parser-facing global-option projection), `command_output` (the
//! `CommandOutput` return contract), and `error` (`RegistrationError`).

pub(crate) mod command_output;

mod descriptor;
mod error;
mod globals;
mod invoker;
mod set;

pub use descriptor::{CommandDescriptor, generated_command, generated_registration};
pub use error::RegistrationError;
pub use globals::{ProjectedOptions, project_global_options};
pub use invoker::{AsyncInvoker, Command, ExecutionMode, Invoker, SyncInvoker};
pub use set::{CommandSet, Commands, declare_console_globals};

pub(crate) use descriptor::validate_single_command;
pub(crate) use set::Entry;

#[cfg(test)]
mod tests;
