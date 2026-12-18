//! Declarative application composition with synchronous and asynchronous
//! entry points.

mod command;
mod draft;
mod drive;
mod outcome;
mod root;

pub use command::CommandApplication;
pub use draft::{Application, root_descriptor};
pub use outcome::ProcessOutcome;
pub use root::RootApplication;
#[cfg(feature = "tokio")]
pub use root::execute_root_tokio;
pub use root::{execute_root, execute_root_async};

#[cfg(test)]
mod tests;
