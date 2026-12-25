//! Per-application parser cache and its in-place lock.

use std::sync::{Mutex, OnceLock};

use crate::core_contracts::error::{CommandError, CommandErrorKind};

use super::engine::Parser;

/// Per-application parser cache: the parser is built once, on first
/// invocation, and lent to every later one under a lock, so parsing
/// runs in place (`Parser::parse_mut`) instead of deep-cloning the
/// clap command per invocation; concurrent invocations serialize
/// only for the parse itself, never across dispatch. A build
/// failure is stored by kind and message — the error type is not
/// cloneable — and reconstructed on each use, preserving kind and
/// exit code; any source chain is dropped, which parser-build
/// errors do not carry.
pub(crate) type ParserCache = OnceLock<Result<Mutex<Parser>, (CommandErrorKind, String)>>;

/// Locks the cached parser for one in-place parse, building it on
/// first use. A poisoned lock (a panic mid-parse) yields its inner
/// parser rather than failing every later invocation.
pub(crate) fn cached_parser_lock(
    cache: &ParserCache,
    build: impl FnOnce() -> Result<Parser, CommandError>,
) -> Result<std::sync::MutexGuard<'_, Parser>, CommandError> {
    match cache.get_or_init(|| {
        build()
            .map(Mutex::new)
            .map_err(|error| (error.kind(), error.message().to_string()))
    }) {
        Ok(mutex) => Ok(crate::sync::lock(mutex)),
        Err((kind, message)) => Err(CommandError::from_parts_for_facade(*kind, message.clone())),
    }
}
