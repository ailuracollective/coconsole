//! `RootApplication` process entry points: the dual `run`, captured
//! in-process execution, and the Tokio flavor setter for captured runs.

#[cfg(feature = "tokio")]
use crate::execution::TokioFlavor;
use std::ffi::OsString;

use super::*;
use crate::core_contracts::command::ExecutionMode;
use crate::core_contracts::error::CommandError;
use crate::execution::{
    SyncOutcome, dispatch_leaf_async, dispatch_leaf_sync, execute_full, execute_full_async,
    generated_invocation_context, parse, resolve_output_mode,
};
use crate::parser::{Invocation, Parser};
use crate::{HookSet, commands::CommandDescriptor, execution::ExecOutcome, output::OutputMode};
use coconsole_container::Registry;

#[cfg(feature = "tokio")]
use crate::execution::execute_tokio_full_with;

/// A validated standalone root, separate from hierarchical composition.
///
/// There is no operation that adds a subcommand or a second root:
///
/// ```compile_fail,E0599
/// use coconsole::{Application, command};
///
/// #[command]
/// fn greet() {}
///
/// let root = Application::new("greet").root(greet::COMMAND).unwrap();
/// let _ = root.root(greet::COMMAND);
/// ```
pub(crate) struct RootApplication<D> {
    pub(super) application: Application,
    pub(super) descriptor: CommandDescriptor<D>,
    /// Command-scoped hooks declared on the root declaration.
    pub(super) command_hooks: Option<HookSet>,
    pub(super) parser_cache: crate::parser::ParserCache,
}

/// A parser borrowed from the application cache, or built fresh for
/// one invocation whose version differs from the application's.
pub(crate) enum ParserRef<'a> {
    Cached(std::sync::MutexGuard<'a, Parser>),
    Fresh(Box<Parser>),
}

impl core::ops::Deref for ParserRef<'_> {
    type Target = Parser;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Cached(parser) => parser,
            Self::Fresh(parser) => parser,
        }
    }
}

impl core::ops::DerefMut for ParserRef<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Cached(parser) => parser,
            Self::Fresh(parser) => parser,
        }
    }
}

impl<D> RootApplication<D> {
    /// Name of the executable invocation, independent of the Rust handler name.
    pub fn name(&self) -> &str {
        self.application.name()
    }

    pub(crate) fn services(&self) -> Option<&Registry> {
        self.application.services.as_ref()
    }

    pub(crate) fn hooks(&self) -> Option<&HookSet> {
        self.application.hooks.as_ref()
    }

    /// The parser for one invocation: the application-cached parser
    /// (built once, with the application version folded in) when
    /// `version` is the application's own, otherwise a fresh parser
    /// carrying the caller's version — the `execute_root*` entry
    /// points pass their version explicitly and it may differ.
    pub(crate) fn parser_for(&self, version: Option<&str>) -> Result<ParserRef<'_>, CommandError> {
        if version == self.application.version.as_deref() {
            crate::parser::cached_parser_lock(&self.parser_cache, || {
                Parser::root_with_inputs(
                    self.name(),
                    root_descriptor(self).metadata().inputs(),
                    version,
                )
            })
            .map(ParserRef::Cached)
        } else {
            Parser::root_with_inputs(
                self.name(),
                root_descriptor(self).metadata().inputs(),
                version,
            )
            .map(|parser| ParserRef::Fresh(Box::new(parser)))
        }
    }

    #[cfg(feature = "tokio")]
    pub(crate) fn tokio_flavor(&self) -> TokioFlavor {
        self.application.tokio_flavor
    }

    pub(crate) fn execute_full<I, T>(
        &self,
        version: Option<&str>,
        per_call_mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        execute_full(
            self.parser_for(version)
                .and_then(|mut parser| parse(&mut parser, args)),
            |input| {
                let mut context =
                    generated_invocation_context(self.name(), input, ExecutionMode::Sync);
                let descriptor = root_descriptor(self);
                let output_mode =
                    resolve_output_mode(per_call_mode, input, descriptor.machine_disabled());
                dispatch_leaf_sync(
                    &mut context,
                    input,
                    None,
                    self.services(),
                    self.hooks(),
                    self.command_hooks.as_ref(),
                    descriptor.sync_adapter(),
                    None,
                    output_mode,
                )
            },
        )
    }

    pub(crate) async fn execute_async_full<I, T>(
        &self,
        version: Option<&str>,
        per_call_mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        execute_full_async(
            self.parser_for(version)
                .and_then(|mut parser| parse(&mut parser, args)),
            |input| async move { self.dispatch_async(&input, per_call_mode).await },
        )
        .await
    }

    #[cfg(feature = "tokio")]
    pub(crate) fn execute_tokio_full<I, T>(
        &self,
        version: Option<&str>,
        per_call_mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        execute_tokio_full_with(
            self.tokio_flavor(),
            self.parser_for(version)
                .and_then(|mut parser| parse(&mut parser, args)),
            per_call_mode,
            |_input| root_descriptor(self).machine_disabled(),
            |input| async move { self.dispatch_async(&input, per_call_mode).await },
        )
    }

    async fn dispatch_async(
        &self,
        input: &Invocation,
        per_call_mode: Option<OutputMode>,
    ) -> ExecOutcome {
        let descriptor = root_descriptor(self);
        let output_mode = resolve_output_mode(per_call_mode, input, descriptor.machine_disabled());
        let context = generated_invocation_context(self.name(), input, ExecutionMode::Async);
        dispatch_leaf_async(
            context,
            input,
            None,
            self.services(),
            self.hooks(),
            self.command_hooks.as_ref(),
            descriptor.sync_adapter(),
            descriptor.async_adapter(),
            output_mode,
        )
        .await
    }
}

/// Parses and executes a composed application without an async runtime.
///
/// The plain executor discards secondary after/finally failures; the
/// crate-internal full form retains them. The application process paths use
/// the full form.
#[doc(hidden)]
pub fn execute_root<I, T>(
    app: &App,
    version: Option<&str>,
    args: I,
) -> Result<SyncOutcome, CommandError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    crate::execution::plain_result(app.execute(version, None, args))
}

/// Parses and asynchronously executes a composed application.
///
/// Help and version stay display-only: no handler is polled and no service
/// is constructed for them. An asynchronous leaf runs through its generated
/// async adapter; a synchronous leaf runs inline on the polling thread and may
/// block it. The framework starts no runtime and calls no `block_on`; the
/// caller polls the returned future.
#[doc(hidden)]
pub async fn execute_root_async<I, T>(
    app: &App,
    version: Option<&str>,
    args: I,
) -> Result<SyncOutcome, CommandError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    crate::execution::plain_result(app.execute_async(version, None, args).await)
}

/// Parses and runs a composed application on a Tokio runtime.
///
/// The flavor is the one declared on the draft (see [`TokioFlavor`]); parsing
/// runs first, so help and version return display text without starting a
/// runtime or polling a handler. An invocation is driven with `block_on` on a
/// runtime built for this call and dropped when it returns; see
/// `block_on_tokio` for the nested-runtime refusal.
#[cfg(feature = "tokio")]
#[doc(hidden)]
pub fn execute_root_tokio<I, T>(
    app: &App,
    version: Option<&str>,
    args: I,
) -> Result<SyncOutcome, CommandError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    crate::execution::plain_result(app.execute_tokio(version, None, args))
}
