//! `CommandApplication` process entry points: the dual `run`, captured
//! in-process execution, and the Tokio flavor setter for captured runs.

use super::*;
use crate::{
    CommandSet,
    execution::{ExecOutcome, TreeExec},
    output::OutputMode,
};

/// A validated hierarchical application, without a standalone root command.
pub(crate) struct CommandApplication {
    pub(super) application: Application,
    pub(super) commands: CommandSet,
    pub(super) parser_cache: crate::parser::ParserCache,
}

impl CommandApplication {
    fn tree_exec(&self, per_call_mode: Option<OutputMode>) -> TreeExec<'_> {
        TreeExec::application(
            self.application.name(),
            &self.commands,
            self.commands.global_flags(),
            self.application.services.as_ref(),
            self.application.hooks.as_ref(),
            self.application.version.as_deref(),
            per_call_mode,
            Some(&self.parser_cache),
        )
    }

    pub(super) fn execute_sync<I, T>(
        &self,
        per_call_mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        self.tree_exec(per_call_mode).exec_sync(args)
    }

    pub(super) async fn execute_async<I, T>(
        &self,
        per_call_mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        self.tree_exec(per_call_mode).exec_async(args).await
    }

    #[cfg(feature = "tokio")]
    pub(super) fn execute_tokio<I, T>(
        &self,
        per_call_mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        self.tree_exec(per_call_mode)
            .exec_tokio(self.application.tokio_flavor, args)
    }
}
