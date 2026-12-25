//! Tree execution: parsing plus sync/async/tokio leaf dispatch over a
//! validated command set.

use std::ffi::OsString;

use crate::core_contracts::command::ExecutionMode;
use crate::core_contracts::error::CommandError;
use crate::core_contracts::metadata::PublicInput;
use crate::output::OutputMode;
use crate::parser::{Invocation, ParseOutcome, Parser, ParserCache, cached_parser_lock};
use coconsole_container::Registry;

use crate::{CommandSet, HookSet};

#[cfg(feature = "tokio")]
use super::abi::TokioFlavor;
use super::context::generated_invocation_context;
use super::fold::{ExecOutcome, execute_full, execute_full_async, missing_descriptor, parse};
use super::globals::GlobalFlags;
use super::leaf::{dispatch_leaf_async, dispatch_leaf_sync};
use super::mode::resolve_output_mode;
#[cfg(feature = "tokio")]
use super::root::execute_tokio_full_with;

/// Execution parameters shared by the registered-hierarchy executors:
/// the plain, tree, and application entry points all delegate here so
/// the parameter list exists once.
pub(crate) struct TreeExec<'a> {
    name: &'a str,
    commands: &'a CommandSet,
    inputs: &'static [PublicInput<'static>],
    globals: Option<&'a GlobalFlags>,
    services: Option<&'a Registry>,
    hooks: Option<&'a HookSet>,
    version: Option<&'a str>,
    per_call_mode: Option<OutputMode>,
    parser_cache: Option<&'a ParserCache>,
}

impl<'a> TreeExec<'a> {
    #[expect(
        clippy::too_many_arguments,
        reason = "parameter list exists once for all TreeExec entry points"
    )]
    pub(crate) fn new(
        name: &'a str,
        commands: &'a CommandSet,
        inputs: &'static [PublicInput<'static>],
        globals: Option<&'a GlobalFlags>,
        services: Option<&'a Registry>,
        hooks: Option<&'a HookSet>,
        version: Option<&'a str>,
        per_call_mode: Option<OutputMode>,
        parser_cache: Option<&'a ParserCache>,
    ) -> Self {
        Self {
            name,
            commands,
            inputs,
            globals,
            services,
            hooks,
            version,
            per_call_mode,
            parser_cache,
        }
    }

    /// Application form: declared globals derive the input list.
    #[expect(
        clippy::too_many_arguments,
        reason = "parameter list exists once for all TreeExec entry points"
    )]
    pub(crate) fn application(
        name: &'a str,
        commands: &'a CommandSet,
        globals: Option<&'a GlobalFlags>,
        services: Option<&'a Registry>,
        hooks: Option<&'a HookSet>,
        version: Option<&'a str>,
        per_call_mode: Option<OutputMode>,
        parser_cache: Option<&'a ParserCache>,
    ) -> Self {
        let inputs = globals.map_or(&[][..], |group| group.inputs);
        Self::new(
            name,
            commands,
            inputs,
            globals,
            services,
            hooks,
            version,
            per_call_mode,
            parser_cache,
        )
    }

    /// Parses with the application-cached parser when one is supplied
    /// (version already folded in at build), otherwise builds a
    /// throwaway parser for this invocation.
    fn parse_with<I, T>(&self, args: I) -> Result<ParseOutcome, CommandError>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        match self.parser_cache {
            Some(cache) => cached_parser_lock(cache, || {
                Parser::nested_with_version(self.name, self.commands, self.inputs, self.version)
            })
            .and_then(|mut parser| parse(&mut parser, args)),
            None => {
                Parser::nested_with_version(self.name, self.commands, self.inputs, self.version)
                    .and_then(|mut parser| parse(&mut parser, args))
            }
        }
    }

    pub(crate) fn exec_sync<I, T>(self, args: I) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        execute_full(self.parse_with(args), |input| {
            let Some((command, output_mode)) =
                resolve_leaf(self.commands, input, self.per_call_mode)
            else {
                return missing_descriptor();
            };
            let mut context = generated_invocation_context(self.name, input, ExecutionMode::Sync);
            // Name the leaf (and async handler) in the sync rejection
            // instead of the generic message.
            let mode_rejection = command.adapter.is_none().then(|| {
                let leaf_name = command.metadata.identity().effective_name();
                crate::dispatch::sync_rejection(leaf_name.as_ref(), command.async_adapter.is_some())
            });
            dispatch_leaf_sync(
                &mut context,
                input,
                self.globals,
                self.services,
                self.hooks,
                command_hooks(command),
                command.adapter,
                mode_rejection,
                output_mode,
            )
        })
    }

    pub(crate) async fn exec_async<I, T>(self, args: I) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        execute_full_async(self.parse_with(args), |input| async move {
            invoke_tree_async(
                self.name,
                self.commands,
                &input,
                self.globals,
                self.services,
                self.hooks,
                self.per_call_mode,
            )
            .await
        })
        .await
    }

    #[cfg(feature = "tokio")]
    pub(crate) fn exec_tokio<I, T>(self, flavor: TokioFlavor, args: I) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        execute_tokio_full_with(
            flavor,
            self.parse_with(args),
            self.per_call_mode,
            |input| {
                self.commands
                    .at_indices(input.leaf_indices())
                    .is_some_and(|command| command.machine_disabled)
            },
            |input| async move {
                invoke_tree_async(
                    self.name,
                    self.commands,
                    &input,
                    self.globals,
                    self.services,
                    self.hooks,
                    self.per_call_mode,
                )
                .await
            },
        )
    }
}

fn resolve_leaf<'a>(
    commands: &'a CommandSet,
    input: &Invocation,
    per_call_mode: Option<OutputMode>,
) -> Option<(&'a crate::commands::RegisteredCommand, OutputMode)> {
    let command = commands.at_indices(input.leaf_indices())?;
    let output_mode = resolve_output_mode(per_call_mode, input, command.machine_disabled);
    Some((command, output_mode))
}

fn command_hooks(command: &crate::commands::RegisteredCommand) -> Option<&crate::HookSet> {
    command
        .command_hooks
        .as_ref()
        .and_then(|hooks| hooks.as_ref().ok())
}

async fn invoke_tree_async(
    name: &str,
    commands: &CommandSet,
    input: &Invocation,
    globals: Option<&GlobalFlags>,
    services: Option<&Registry>,
    hooks: Option<&HookSet>,
    per_call_mode: Option<OutputMode>,
) -> ExecOutcome {
    let Some((command, output_mode)) = resolve_leaf(commands, input, per_call_mode) else {
        return missing_descriptor();
    };
    let context = generated_invocation_context(name, input, ExecutionMode::Async);
    dispatch_leaf_async(
        context,
        input,
        globals,
        services,
        hooks,
        command_hooks(command),
        command.adapter,
        command.async_adapter,
        output_mode,
    )
    .await
}
