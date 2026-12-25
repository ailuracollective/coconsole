//! Opaque companions emitted by the command attribute and their
//! validation against declared metadata.

use crate::core_contracts::metadata::{
    CommandMetadata, CommandName, command_identity_collisions, first_input_collision,
};

use super::RegistrationError;
use crate::execution::{AsyncAdapter, SyncAdapter};
use crate::hooks::{HookRegistrationError, HookSet};

/// Opaque companion emitted by the command attribute.
///
/// Its fields are not available to consumer code.
///
/// ```compile_fail,E0451
/// use coconsole::CommandDescriptor;
/// use coconsole::__internal::CommandMetadata;
///
/// fn read(_: &()) -> CommandMetadata<'static> { unreachable!() }
/// let _ = CommandDescriptor { declaration: (), read_metadata: read, adapter: None };
/// ```
pub struct CommandDescriptor<D> {
    declaration: D,
    read_metadata: fn(&D) -> CommandMetadata<'static>,
    adapter: Option<SyncAdapter>,
    async_adapter: Option<AsyncAdapter>,
    registration_name: Option<CommandName<'static>>,
    /// Per-registration machine-mode refusal from the named-reuse form
    /// (`#[command(machine = false)]` on the registration struct);
    /// `None` keeps the reused handler's own declaration unchanged.
    registration_machine_disabled: Option<bool>,
    /// The handler declaration's own machine-mode refusal
    /// (`#[command(machine = false)]` on the handler function).
    declaration_machine_disabled: bool,
    /// Builds the hooks declared on this command
    /// (`#[command(hooks = [...])]`), when any.
    command_hooks: Option<fn() -> Result<HookSet, HookRegistrationError>>,
}

impl<D> CommandDescriptor<D> {
    pub(crate) fn sync_adapter(&self) -> Option<SyncAdapter> {
        self.adapter
    }

    pub(crate) fn async_adapter(&self) -> Option<AsyncAdapter> {
        self.async_adapter
    }

    pub(crate) fn metadata(&self) -> CommandMetadata<'static> {
        (self.read_metadata)(&self.declaration).resolve_names(None, self.registration_name, None)
    }

    /// Whether this leaf refuses machine output mode: the
    /// registration's own `machine` choice when declared, otherwise
    /// the handler declaration's.
    pub fn machine_disabled(&self) -> bool {
        self.registration_machine_disabled
            .unwrap_or(self.declaration_machine_disabled)
    }

    /// Builds the command-scoped hook set, when the declaration attached one.
    pub(crate) fn build_hooks(&self) -> Option<Result<HookSet, HookRegistrationError>> {
        self.command_hooks.map(|build| build())
    }
}

/// Reject declared inputs whose names, aliases, or short flags collide.
pub(crate) fn validate_inputs(
    metadata: &CommandMetadata<'static>,
) -> Result<(), RegistrationError> {
    if let Some(collision) = first_input_collision(metadata.inputs()) {
        return Err(RegistrationError::DuplicateInput {
            command: metadata.identity().effective_name().as_str(),
            input: collision.name(),
        });
    }
    Ok(())
}

/// Validates one declaration's spellings and inputs, without scope context.
///
/// This is the per-command part of [`CommandSet::validate`], shared with the
/// standalone root path so a generated declaration is held to the same rules
/// whether it is registered in a tree or selected as the root.
pub(crate) fn validate_command(
    metadata: &CommandMetadata<'static>,
) -> Result<(), RegistrationError> {
    let identity = metadata.identity();
    for spelling in
        core::iter::once(identity.effective_name()).chain(identity.aliases().iter().copied())
    {
        if !spelling.is_cli_token() {
            return Err(RegistrationError::InvalidCommandSpelling {
                command: identity.declared_name().as_str(),
                spelling: spelling.as_str(),
            });
        }
    }
    validate_inputs(metadata)
}

/// Validates a single declaration selected as the standalone root.
///
/// Mirrors the scope checks of [`CommandSet::validate`] for a one-command
/// scope: spellings within the declaration must not collide, every spelling
/// must be a CLI token, and inputs must not conflict.
pub(crate) fn validate_single_command(
    metadata: &CommandMetadata<'static>,
) -> Result<(), RegistrationError> {
    if let Some(collision) = command_identity_collisions(core::iter::once(metadata.identity()))
        .into_iter()
        .next()
    {
        return Err(RegistrationError::DuplicateSpelling {
            spelling: collision.spelling.as_str(),
            first: collision.first.as_str(),
            second: collision.second.as_str(),
        });
    }
    validate_command(metadata)
}

impl<D> core::ops::Deref for CommandDescriptor<D> {
    type Target = D;

    fn deref(&self) -> &D {
        &self.declaration
    }
}

/// Constructor for macro expansions; not a supported manual registration API.
#[doc(hidden)]
pub const fn generated_command<D>(
    declaration: D,
    read_metadata: fn(&D) -> CommandMetadata<'static>,
    adapter: Option<SyncAdapter>,
    async_adapter: Option<AsyncAdapter>,
    machine_disabled: bool,
) -> CommandDescriptor<D> {
    CommandDescriptor {
        declaration,
        read_metadata,
        adapter,
        async_adapter,
        registration_name: None,
        registration_machine_disabled: None,
        declaration_machine_disabled: machine_disabled,
        command_hooks: None,
    }
}

/// Attaches command-scoped hooks to a generated declaration for macro
/// expansions; not a supported manual registration API.
#[doc(hidden)]
pub const fn generated_command_hooks<D>(
    mut descriptor: CommandDescriptor<D>,
    hooks: fn() -> Result<HookSet, HookRegistrationError>,
) -> CommandDescriptor<D> {
    descriptor.command_hooks = Some(hooks);
    descriptor
}

/// Applies a naming declaration emitted for composition, not a manual API.
///
/// `machine_disabled` carries the registration's own
/// `#[command(machine = false)]` choice (`Some(true)` when declared,
/// `None` when absent, leaving the reused handler's declaration
/// unchanged for this registration).
#[doc(hidden)]
pub const fn generated_registration<D>(
    mut descriptor: CommandDescriptor<D>,
    name: &'static str,
    machine_disabled: Option<bool>,
) -> CommandDescriptor<D> {
    descriptor.registration_name = Some(CommandName::new(name));
    descriptor.registration_machine_disabled = machine_disabled;
    descriptor
}
