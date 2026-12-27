//! Shared helpers for this crate's inline unit tests.
//!
//! Generic harness utilities are shared with integration tests via
//! `tests/common/support.rs` (the same source is included there).

#![allow(dead_code)]

include!("test_harness.rs");

use std::any::Any;

use coconsole_container::Registry;

use crate::core_contracts::error::CommandError;
use crate::execution::CancellationSource;
use crate::output::OutputMode;
use crate::parser::Invocation;

/// A synchronous handler that returns `"ok"`.
pub(crate) fn ok_sync(
    _input: &Invocation,
    _bound: Option<Box<dyn Any>>,
    _services: Option<&Registry>,
    _cancellation: Arc<dyn CancellationSource>,
    _context: &crate::execution::ExecutionContext,
    _output_mode: OutputMode,
) -> Result<Box<dyn Any>, CommandError> {
    Ok(Box::new("ok"))
}

/// A binder that always fails.
pub(crate) fn bind_fails(_input: &Invocation) -> Result<Box<dyn Any>, CommandError> {
    Err(CommandError::general("bind failed"))
}
