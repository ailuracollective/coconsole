//! Translates validated declarations into Clap and normalizes invocation input.

use std::ffi::OsString;
use std::sync::{Mutex, OnceLock};

use clap::{Arg, ArgAction, Command, builder::Str, error::ErrorKind};

use crate::core_contracts::error::{CommandError, CommandErrorKind};
use crate::core_contracts::metadata::{CommandName, FlagMode, InputKind, PublicInput};
#[cfg(feature = "json")]
use crate::core_contracts::metadata::{FlagSpec, ValidationRepresentability};
use crate::input::flag_rules::validate_flag_definitions;
use crate::{
    __internal::root_descriptor,
    RootApplication,
    commands::{CommandSet, Entry, project_global_options},
};

use clap_adapter::{clap_args, clap_command};
pub use collect::Invocation;

mod value_kind;
pub use value_kind::ValueKind;

/// Descriptor of the framework-reserved machine-output flag (`--json`).
///
/// Plain facade-owned data: this parser projects the built-in switch
/// onto every scope when the `json` feature is enabled, collects its
/// presence on the normalized invocation, and reserves the spelling
/// against application inputs. It binds to no handler parameter and
/// never enters the bindable options map.
#[cfg(feature = "json")]
pub(crate) const JSON_FLAG_INPUT: PublicInput<'static> = PublicInput::new(
    CommandName::new("json"),
    InputKind::Flag(FlagSpec::new(FlagMode::Switch, None, &[], false, false)),
    ValidationRepresentability::None,
);

/// Internal parser built from a declared root or a frozen command tree.
#[doc(hidden)]
pub struct Parser {
    nodes: Vec<NodeSpec>,
    version: Option<String>,
    /// The clap command tree, materialized on first parse (see
    /// `assemble_command`): building a parser validates and stores
    /// node specs only, so a parser that is never used for parsing
    /// never pays for the clap projection.
    command: OnceLock<Mutex<Command>>,
}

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
        Ok(mutex) => Ok(mutex.lock().unwrap_or_else(|poison| poison.into_inner())),
        Err((kind, message)) => Err(CommandError::from_parts_for_facade(*kind, message.clone())),
    }
}

/// One built scope node: the flattened inputs a level's matches are
/// collected against, with the leading globals counted separately
/// for the once-only check in `collect`. `children` indexes this
/// node's child specs by every segment that selects them (effective
/// name and aliases), built once so descent follows indices instead
/// of rescanning every node by path equality. `parent`/`position`
/// reconstruct the leaf's entry-index route for dispatch without
/// rescanning spellings again.
struct NodeSpec {
    name: Str,
    /// Visible aliases declared for this node, for the deferred
    /// clap assembly; borrowed from the declaration identities.
    aliases: Vec<&'static str>,
    /// Child selectors in registration order: (segment, node index).
    /// Segments are `&'static str` from the declared identities, so
    /// descent compares without allocating; fanout stays linear.
    children: Vec<(&'static str, usize)>,
    parent: Option<usize>,
    position: usize,
    inputs: Vec<PublicInput<'static>>,
    globals_len: usize,
    leaf: bool,
}

impl Parser {
    /// Builds a standalone root parser, without adding a subcommand prefix.
    pub fn root<D>(app: &RootApplication<D>) -> Result<Self, CommandError> {
        Self::root_with_inputs(app.name(), root_descriptor(app).metadata().inputs(), None)
    }

    /// Builds a standalone root parser from the concrete name and inputs
    /// it needs, without reference to the owning application type. The
    /// execution paths construct roots this way; [`Parser::root`] remains
    /// the `__internal` compatibility entry point.
    pub(crate) fn root_with_inputs(
        name: &str,
        inputs: &'static [PublicInput<'static>],
        version: Option<&str>,
    ) -> Result<Self, CommandError> {
        Self::with_globals(name, &[], inputs, version)
    }

    pub(crate) fn with_globals(
        name: &str,
        globals: &'static [PublicInput<'static>],
        locals: &'static [PublicInput<'static>],
        version: Option<&str>,
    ) -> Result<Self, CommandError> {
        let mut nodes = Vec::new();
        build_node(
            Str::from(name.to_owned()),
            &[],
            globals,
            locals,
            None,
            None,
            0,
            &mut nodes,
            true,
        )?;
        Ok(Self {
            nodes,
            version: version.map(str::to_owned),
            command: OnceLock::new(),
        })
    }

    /// Adds the version value and, when absent, the `--version`/`-V`
    /// display flag. The single version-application site: applied
    /// when the clap command is materialized (`assemble_command`),
    /// or retroactively by [`with_version`](Self::with_version) on
    /// an already-assembled parser. Constructors only store the
    /// version.
    fn apply_version(command: &mut Command, version: &str) {
        let taken = std::mem::take(command);
        let taken = if taken.get_version().is_none() {
            taken.arg(
                Arg::new("--version")
                    .long("version")
                    .short('V')
                    .action(ArgAction::Version)
                    .help("Print version"),
            )
        } else {
            taken
        };
        *command = taken.version(version.to_string());
    }

    /// Builds a nested parser from descriptors and declared global metadata.
    pub fn nested(
        name: &str,
        commands: &CommandSet,
        globals: &'static [PublicInput<'static>],
    ) -> Result<Self, CommandError> {
        Self::nested_with_version(name, commands, globals, None)
    }

    /// Builds a nested parser storing application version metadata
    /// for materialization on first parse, for the cached
    /// application executors.
    pub(crate) fn nested_with_version(
        name: &str,
        commands: &CommandSet,
        globals: &'static [PublicInput<'static>],
        version: Option<&str>,
    ) -> Result<Self, CommandError> {
        project_global_options(commands, globals)
            .map_err(|error| CommandError::general(error.to_string()))?;
        let mut nodes = Vec::new();
        build_node(
            Str::from(name.to_owned()),
            &[],
            globals,
            &[],
            Some(commands),
            None,
            0,
            &mut nodes,
            true,
        )?;
        Ok(Self {
            nodes,
            version: version.map(str::to_owned),
            command: OnceLock::new(),
        })
    }

    /// Supplies application version metadata and enables the root version flag.
    ///
    /// When the clap command was already materialized (a parse ran),
    /// the version is applied to the assembled command as well.
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        let version = version.into();
        if let Some(cell) = self.command.get() {
            let mut guard = cell.lock().unwrap_or_else(|poison| poison.into_inner());
            Self::apply_version(&mut guard, &version);
        }
        self.version = Some(version);
        self
    }

    /// Parses argv including argv[0]; display requests return before binding.
    ///
    /// Clones the clap command per call (clap's borrowing entry
    /// point needs exclusive access); prefer
    /// [`parse_mut`](Self::parse_mut) when exclusive access is
    /// available — the application executors do, through the cached
    /// parser lock.
    pub fn parse<I, T>(&self, args: I) -> Result<ParseOutcome, CommandError>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let command = self.command_lock().clone();
        self.parse_inner(command.try_get_matches_from(args))
    }

    /// Parses argv in place, without cloning the clap command.
    pub fn parse_mut<I, T>(&mut self, args: I) -> Result<ParseOutcome, CommandError>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        let matches = {
            let mut guard = self.command_lock();
            guard.try_get_matches_from_mut(args)
        };
        self.parse_inner(matches)
    }

    /// The materialized clap command, assembled on first use and
    /// locked for the duration of one parse.
    fn command_lock(&self) -> std::sync::MutexGuard<'_, Command> {
        self.command
            .get_or_init(|| Mutex::new(self.assemble_command()))
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// Materializes the clap command tree from the stored node
    /// specs (root is node 0 by construction), applying the stored
    /// version metadata at the root.
    fn assemble_command(&self) -> Command {
        fn build(nodes: &[NodeSpec], index: usize) -> Command {
            let node = &nodes[index];
            let args = clap_args(&node.inputs, node.globals_len);
            let mut seen: Vec<usize> = Vec::new();
            let mut children = Vec::with_capacity(node.children.len());
            for (_, child) in &node.children {
                if !seen.contains(child) {
                    seen.push(*child);
                    children.push(build(nodes, *child));
                }
            }
            clap_command(node.name.clone(), &node.aliases, args, children, !node.leaf)
        }

        let mut command = build(&self.nodes, 0);
        if let Some(version) = &self.version {
            Self::apply_version(&mut command, version);
        }
        command
    }

    fn parse_inner(
        &self,
        matches: Result<clap::ArgMatches, clap::Error>,
    ) -> Result<ParseOutcome, CommandError> {
        let matches = match matches {
            Ok(matches) => matches,
            Err(output) => {
                #[cfg(feature = "color")]
                let text = output.render().ansi().to_string();
                #[cfg(not(feature = "color"))]
                let text = output.to_string();
                return match output.kind() {
                    ErrorKind::DisplayHelp => Ok(ParseOutcome::Help(text)),
                    ErrorKind::DisplayVersion => Ok(ParseOutcome::Version(text)),
                    _ => Err(CommandError::invalid_usage(text)),
                };
            }
        };
        let mut invocation = Invocation::default();
        self.collect(&matches, &mut invocation)?;
        Ok(ParseOutcome::Invoke(invocation))
    }
}

/// Builds one scope node and, for groups, its children recursively,
/// validating each node before descending (depth-first, as the old
/// scope validation walked the tree).
#[allow(clippy::too_many_arguments)]
fn build_node(
    name: Str,
    aliases: &[CommandName<'static>],
    globals: &'static [PublicInput<'static>],
    locals: &[PublicInput<'static>],
    entries: Option<&CommandSet>,
    parent: Option<usize>,
    position: usize,
    nodes: &mut Vec<NodeSpec>,
    root: bool,
) -> Result<usize, CommandError> {
    check_token(&name)?;
    for alias in aliases {
        check_token(alias.as_str())?;
    }
    let mut inputs = Vec::with_capacity(globals.len() + locals.len());
    inputs.extend_from_slice(globals);
    flatten(locals, &mut inputs)?;
    validate_inputs(&inputs, root, &name)?;
    let leaf = entries.is_none();
    if leaf {
        validate_flag_definitions(&inputs)?;
    }
    let self_index = nodes.len();
    nodes.push(NodeSpec {
        name: name.clone(),
        aliases: aliases.iter().map(|alias| alias.as_str()).collect(),
        children: Vec::new(),
        parent,
        position,
        inputs,
        globals_len: globals.len(),
        leaf,
    });
    if let Some(set) = entries {
        for (position, entry) in set.entries.iter().enumerate() {
            let identity = entry.identity();
            let child_name = identity.effective_name().as_str();
            let child_aliases = entry.aliases();
            if child_name == "help" || child_aliases.iter().any(|alias| alias.as_str() == "help") {
                return Err(CommandError::general(format!(
                    "reserved subcommand 'help' in scope '{name}'"
                )));
            }
            let (child_locals, child_entries) = match entry {
                Entry::Command(command) => (command.metadata.inputs(), None),
                Entry::Group { children, .. } => (&[] as &[PublicInput<'static>], Some(children)),
            };
            let child_index = build_node(
                Str::from(child_name),
                child_aliases,
                globals,
                child_locals,
                child_entries,
                Some(self_index),
                position,
                nodes,
                false,
            )?;
            // First registration wins on a segment collision, matching
            // the registration-order lookup this index replaces.
            for segment in
                std::iter::once(child_name).chain(child_aliases.iter().map(|alias| alias.as_str()))
            {
                let siblings = &mut nodes[self_index].children;
                if !siblings
                    .iter()
                    .any(|(registered, _)| *registered == segment)
                {
                    siblings.push((segment, child_index));
                }
            }
        }
    }
    Ok(self_index)
}

fn validate_inputs(
    inputs: &[PublicInput<'static>],
    root: bool,
    scope_name: &str,
) -> Result<(), CommandError> {
    for input in inputs {
        check_token(input.name().as_str())?;
        if let InputKind::Flag(spec) = input.kind() {
            let mode = spec.mode();
            let repeatable = spec.repeatable();
            let short = spec.short();
            let aliases = spec.aliases();
            if repeatable && mode == FlagMode::Switch {
                return Err(CommandError::general(format!(
                    "switch '--{}' cannot be repeatable",
                    input.name().as_str()
                )));
            }
            let longs = core::iter::once(input.name()).chain(aliases.iter().copied());
            for spelling in longs {
                let spelling = spelling.as_str();
                check_long(spelling)?;
                // The reserved `--json` spelling exists only with
                // the json feature; with it off, an application
                // may declare its own `--json` flag.
                #[cfg(feature = "json")]
                let reserved_json = spelling == JSON_FLAG_INPUT.name().as_str();
                #[cfg(not(feature = "json"))]
                let reserved_json = false;
                if spelling == "help" || (root && spelling == "version") || reserved_json {
                    return Err(CommandError::general(format!(
                        "reserved option '--{spelling}' in scope '{scope_name}'"
                    )));
                }
            }
            if let Some(short) = short {
                let spelling = short.get();
                if spelling == 'h' || (root && spelling == 'V') {
                    return Err(CommandError::general(format!(
                        "reserved option '-{spelling}' in scope '{scope_name}'"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn flatten(
    inputs: &[PublicInput<'static>],
    scope: &mut Vec<PublicInput<'static>>,
) -> Result<(), CommandError> {
    for &input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => {
                if input.flag_rules().is_some() {
                    return Err(CommandError::general(format!(
                        "input '{}' is not a named option",
                        input.name().as_str()
                    )));
                }
                flatten(members, scope)?;
            }
            _ => scope.push(input),
        }
    }
    Ok(())
}

fn check_token(name: &str) -> Result<(), CommandError> {
    if !CommandName::new(name).is_cli_token() {
        Err(CommandError::general(format!(
            "invalid CLI spelling {name:?}"
        )))
    } else {
        Ok(())
    }
}

fn check_long(name: &str) -> Result<(), CommandError> {
    check_token(name)?;
    if name.contains('=') {
        return Err(CommandError::general(format!(
            "invalid long option spelling '--{name}'"
        )));
    }
    Ok(())
}

/// A display fast path or normalized input eligible for binding.
#[doc(hidden)]
#[derive(Debug)]
pub enum ParseOutcome {
    /// Rendered help; the command does not execute.
    Help(String),
    /// Explicit CLI input ready for binding.
    Invoke(Invocation),
    /// The application version; the command does not execute.
    Version(String),
}

mod clap_adapter;
mod collect;

#[cfg(test)]
mod tests;
