//! The imports most tests need.
//!
//! ```rust
//! use coconsole_testing::prelude::*;
//! ```

pub use crate::app::{TestApp, TestAppBuilder, TestAppError, TestInvocation};
pub use coconsole::{test_service, test_singleton};

pub use crate::assertions::OutcomeAssertions;
pub use crate::config::TestConfig;
pub use crate::console::{TestBuffer, TestConsole, TestConsoleBuilder};
pub use crate::dir::TestDir;
pub use crate::fixture::TestFixture;
pub use crate::recorder::Recorder;
