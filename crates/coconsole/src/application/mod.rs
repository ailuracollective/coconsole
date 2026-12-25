//! Declarative application composition with synchronous and asynchronous
//! entry points.

mod app;
mod captured;
mod command;
mod draft;
mod drive;
mod outcome;
mod root;
mod run;

pub use app::App;
pub use captured::Captured;
pub(crate) use command::CommandApplication;
pub use draft::Application;
pub(crate) use draft::root_descriptor;
pub use outcome::ProcessOutcome;
pub(crate) use root::RootApplication;
#[cfg(feature = "tokio")]
pub use root::execute_root_tokio;
pub use root::{execute_root, execute_root_async};
pub use run::{Run, run};

#[cfg(test)]
mod tests;
