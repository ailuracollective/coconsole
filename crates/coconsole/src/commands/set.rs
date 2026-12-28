//! Explicit command registration: the collecting `Commands` builder
//! and the validated `CommandSet` scope it publishes.

use crate::core_contracts::metadata::{CommandIdentity, CommandName};
#[cfg(feature = "json")]
use crate::metadata::CommandDeclaration;

use super::RegistrationError;
use super::descriptor::CommandDescriptor;
use super::entry::{DeclaredGlobals, Entry, RegisteredCommand};
use super::globals::project_global_options;
use crate::execution::GlobalFlags;

/// Collects command declarations explicitly during application composition.
pub struct Commands {
    pub(crate) scope: CommandSet,
}

impl crate::compose::Composable for Commands {
    type Output = CommandSet;
    type Error = RegistrationError;

    fn empty() -> Self {
        Self::new()
    }

    fn validate(&self) -> Result<(), RegistrationError> {
        self.scope.validate(true)?;
        if let Some(flags) = self.scope.global_flags() {
            project_global_options(&self.scope, flags.inputs)?;
        }
        Ok(())
    }

    fn into_output(self) -> CommandSet {
        self.scope
    }
}

/// Installs the global group emitted by the root console annotation.
#[doc(hidden)]
pub fn declare_console_globals(commands: &mut Commands, flags: GlobalFlags) {
    commands.scope.globals = match commands.scope.globals {
        DeclaredGlobals::Absent => DeclaredGlobals::One(flags),
        _ => DeclaredGlobals::Duplicate,
    };
}

impl Default for Commands {
    fn default() -> Self {
        Self::new()
    }
}

impl Commands {
    /// Creates an empty command composition.
    ///
    /// Use [`register`](Self::register) and [`group`](Self::group) to add
    /// declarations, then [`compose`](Self::compose) to publish a validated
    /// `CommandSet`. Declarative `#[commands]` and `app!` remain the canonical
    /// composition path; this builder is the assembly layer for dynamic trees.
    pub fn new() -> Self {
        Self {
            scope: CommandSet {
                entries: Vec::new(),
                globals: DeclaredGlobals::Absent,
            },
        }
    }

    /// Runs an explicit registration function and publishes only a valid tree.
    pub fn compose(register: impl FnOnce(&mut Self)) -> Result<CommandSet, RegistrationError> {
        crate::compose::compose_registry(register)
    }

    /// Composes a named group using an ordinary registration function.
    ///
    /// The name is one CLI token, not an option or a path. The group's children
    /// share a scope distinct from their parent's scope.
    pub fn group(&mut self, name: &'static str, register: impl FnOnce(&mut Self)) {
        self.group_with_aliases(name, &[], register);
    }

    /// Composes a named group that also answers to explicit aliases.
    ///
    /// Aliases are single CLI tokens in the parent scope, validated against
    /// every sibling spelling at composition. The aliases are owned by
    /// the resulting command set and freed with it.
    pub fn group_with_aliases(
        &mut self,
        name: &'static str,
        aliases: &'static [&'static str],
        register: impl FnOnce(&mut Self),
    ) {
        let mut children = Self::new();
        register(&mut children);
        let name = CommandName::new(name);
        let aliases: Vec<CommandName<'static>> = aliases
            .iter()
            .map(|alias| CommandName::new(alias))
            .collect();
        self.scope.entries.push(Entry::Group {
            identity: CommandIdentity::new(name, name, &[]),
            aliases,
            children: children.scope,
        });
    }

    /// Includes the companion declaration emitted by `#[command]`.
    ///
    /// An ordinary function is not a registration descriptor:
    ///
    /// ```compile_fail
    /// use coconsole::Commands;
    ///
    /// fn raw_handler() {}
    /// let _ = Commands::compose(|commands| commands.register(raw_handler));
    /// ```
    ///
    /// A handwritten provider with the same metadata method is not a descriptor:
    ///
    /// ```compile_fail,E0308
    /// use coconsole::{Commands, __internal::CommandMetadata};
    ///
    /// struct Handwritten;
    /// impl Handwritten {
    ///     fn __metadata(&self) -> CommandMetadata<'static> { unreachable!() }
    /// }
    /// let _ = Commands::compose(|commands| commands.register(Handwritten));
    /// ```
    pub fn register<D>(&mut self, descriptor: CommandDescriptor<D>) {
        let metadata = descriptor.metadata();
        self.scope.entries.push(Entry::Command(RegisteredCommand {
            metadata,
            machine_disabled: descriptor.machine_disabled(),
            adapter: descriptor.sync_adapter(),
            async_adapter: descriptor.async_adapter(),
            command_hooks: descriptor.build_hooks(),
        }));
    }
}

impl<D> crate::compose::RegisterDescriptor<CommandDescriptor<D>> for Commands {
    type Error = RegistrationError;

    fn register_descriptor(
        &mut self,
        descriptor: CommandDescriptor<D>,
    ) -> Result<(), RegistrationError> {
        // Staging cannot fail; scope validation (duplicate spellings,
        // invalid names, globals projection) runs at composition.
        self.register(descriptor);
        Ok(())
    }
}

/// A validated scope of commands and groups in explicit registration order.
#[derive(Debug)]
pub struct CommandSet {
    pub(crate) entries: Vec<Entry>,
    pub(crate) globals: DeclaredGlobals,
}

impl CommandSet {
    pub(crate) fn global_flags(&self) -> Option<&GlobalFlags> {
        match &self.globals {
            DeclaredGlobals::One(flags) => Some(flags),
            _ => None,
        }
    }

    /// Canonical names of immediate commands and groups, in registration order.
    pub fn names(&self) -> impl Iterator<Item = &str> + '_ {
        self.entries
            .iter()
            .map(|entry| entry.identity().effective_name().as_str())
    }

    /// Matches an immediate command or group and returns its canonical name.
    pub fn resolve(&self, spelling: &str) -> Option<&str> {
        self.find(spelling)
            .map(|entry| entry.identity().effective_name().as_str())
    }

    /// Finds the validated child scope of an immediate group.
    pub fn subcommands(&self, spelling: &str) -> Option<&Self> {
        match self.find(spelling)? {
            Entry::Group { children, .. } => Some(children),
            Entry::Command(_) => None,
        }
    }

    /// Resolves a complete route to a command and returns its canonical segments.
    ///
    /// The input contains command/group spellings only, not arguments or flags.
    /// Missing segments, group-only paths, and extra segments after a command
    /// do not select a command.
    pub fn resolve_path(&self, path: &[&str]) -> Option<Vec<&str>> {
        let mut canonical = Vec::with_capacity(path.len());
        let metadata = self.leaf(path, |group| canonical.push(group))?;
        canonical.push(metadata.metadata.identity().effective_name().as_str());
        Some(canonical)
    }

    /// Every leaf command with its canonical route, in registration order.
    #[cfg(feature = "json")]
    pub(crate) fn declarations(&self) -> Vec<CommandDeclaration> {
        fn walk(
            scope: &CommandSet,
            parents: &mut Vec<&'static str>,
            out: &mut Vec<CommandDeclaration>,
        ) {
            for entry in &scope.entries {
                if let Entry::Group { children, .. } = entry {
                    parents.push(entry.identity().effective_name().as_str());
                    walk(children, parents, out);
                    parents.pop();
                } else if let Entry::Command(command) = entry {
                    let mut path = parents.clone();
                    path.push(command.metadata.identity().effective_name().as_str());
                    out.push(CommandDeclaration::new(path, command.metadata));
                }
            }
        }

        let mut declarations = Vec::new();
        walk(self, &mut Vec::new(), &mut declarations);
        declarations
    }

    pub(crate) fn leaf(
        &self,
        path: &[impl AsRef<str>],
        mut group: impl FnMut(&'static str),
    ) -> Option<&RegisteredCommand> {
        let (leaf, parents) = path.split_last()?;
        let mut scope = self;
        for parent in parents {
            let Entry::Group {
                identity, children, ..
            } = scope.find(parent.as_ref())?
            else {
                return None;
            };
            group(identity.effective_name().as_str());
            scope = children;
        }
        match scope.find(leaf.as_ref())? {
            Entry::Command(metadata) => Some(metadata),
            Entry::Group { .. } => None,
        }
    }

    /// Follows entry indices from the root scope to a leaf command:
    /// every index except the last selects a group, the last selects
    /// the command. This is the dispatch counterpart of the parser's
    /// built route, for invocations the parser already resolved to a
    /// leaf, so no spelling is rescanned.
    pub(crate) fn at_indices(&self, indices: &[usize]) -> Option<&RegisteredCommand> {
        let (last, parents) = indices.split_last()?;
        let mut scope = self;
        for &index in parents {
            match scope.entries.get(index)? {
                Entry::Group { children, .. } => scope = children,
                Entry::Command(_) => return None,
            }
        }
        match scope.entries.get(*last)? {
            Entry::Command(command) => Some(command),
            Entry::Group { .. } => None,
        }
    }

    fn find(&self, spelling: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| {
            entry.identity().effective_name().as_str() == spelling
                || entry
                    .aliases()
                    .iter()
                    .any(|alias| alias.as_str() == spelling)
        })
    }
}
