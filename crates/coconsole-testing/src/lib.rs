//! Testing support for Coconsole applications.
//!
//! This crate sits downstream of the public facade and provides consumer-
//! facing testing fixtures: isolated applications, in-process invocation,
//! captured output assertions, consoles, temporary directories and recorders.
//! It uses only the facade's supported public surface; internal workspace
//! test infrastructure lives in per-crate test support modules.
//!
//! ```rust
//! use coconsole::prelude::*;
//! use coconsole_testing::prelude::*;
//!
//! #[command]
//! fn greet() -> String {
//!     "hello".to_string()
//! }
//!
//! let app = TestApp::new(Application::new("tool").root(greet::COMMAND).unwrap());
//! let outcome = app.invoke(["tool"]).run();
//! outcome.assert_success().assert_stdout("hello\n");
//! ```

// Lets doc tests and integration tests inside this package refer to the
// crate by its external name through generated testing code.
extern crate self as coconsole_testing;

mod app;
mod assertions;
mod config;
mod console;
mod dir;
mod fixture;
mod recorder;

pub mod prelude;

pub use app::{TestApp, TestAppBuilder, TestAppError, TestInvocation};
pub use assertions::OutcomeAssertions;
pub use config::TestConfig;
pub use console::{TestBuffer, TestConsole, TestConsoleBuilder};
pub use dir::TestDir;
pub use fixture::TestFixture;
pub use recorder::Recorder;
