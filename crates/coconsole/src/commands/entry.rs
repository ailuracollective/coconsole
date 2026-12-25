//! Command-scope entries: leaf commands and named groups.

use crate::core_contracts::metadata::{CommandIdentity, CommandMetadata, CommandName};
use crate::execution::{AsyncAdapter, GlobalFlags, SyncAdapter};
use crate::hooks::{HookRegistrationError, HookSet};

use super::set::CommandSet;

/// Declared application globals for one scope: absent, one group, or a
/// duplicate group (rejected when the set is published).
#[derive(Debug, Default)]
pub(crate) enum DeclaredGlobals {
    #[default]
    Absent,
    One(GlobalFlags),
    Duplicate,
}

/// One immediate entry of a command scope: a leaf command or a named
/// group with its own child scope.
#[derive(Debug)]
pub(crate) enum Entry {
    Command(RegisteredCommand),
    Group {
        identity: CommandIdentity<'static>,
        /// Group aliases owned by this entry, freed with the command set.
        /// The identity carries no aliases slice; consumers read these.
        aliases: Vec<CommandName<'static>>,
        children: CommandSet,
    },
}

/// A validated leaf command: canonical metadata plus its erased
/// sync/async adapters.
#[derive(Debug)]
pub(crate) struct RegisteredCommand {
    pub(crate) metadata: CommandMetadata<'static>,
    /// Facade-owned refusal of machine output mode for this leaf.
    pub(crate) machine_disabled: bool,
    pub(crate) adapter: Option<SyncAdapter>,
    pub(crate) async_adapter: Option<AsyncAdapter>,
    /// Command-scoped hooks declared on `#[command(hooks = [...])]`.
    /// An invalid declaration is retained here and rejected when the
    /// command set validates, so `register` stays infallible.
    pub(crate) command_hooks: Option<Result<HookSet, HookRegistrationError>>,
}

impl Entry {
    pub(crate) fn identity(&self) -> &CommandIdentity<'static> {
        match self {
            Self::Command(command) => command.metadata.identity(),
            Self::Group { identity, .. } => identity,
        }
    }

    pub(crate) fn aliases(&self) -> &[CommandName<'static>] {
        match self {
            Self::Command(command) => command.metadata.identity().aliases(),
            Self::Group { aliases, .. } => aliases,
        }
    }
}
