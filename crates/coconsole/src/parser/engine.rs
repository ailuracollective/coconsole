use std::ffi::OsString;
use std::sync::{Mutex, OnceLock};

use clap::{Command, builder::Str, error::ErrorKind};

use crate::core_contracts::error::CommandError;
use crate::core_contracts::metadata::PublicInput;
#[cfg(feature = "json")]
use crate::core_contracts::metadata::{
    CommandName, FlagMode, FlagSpec, InputKind, ValidationRepresentability,
};
use crate::{
    App,
    commands::{CommandSet, project_global_options},
};

use super::build::build_node;
use super::clap_adapter::{clap_args, clap_command};
use super::collect::Invocation;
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
    pub(super) nodes: Vec<NodeSpec>,
    version: Option<String>,
    /// The clap command tree, materialized on first parse (see
    /// `assemble_command`): building a parser validates and stores
    /// node specs only, so a parser that is never used for parsing
    /// never pays for the clap projection.
    command: OnceLock<Mutex<Command>>,
}

/// One built scope node: the flattened inputs a level's matches are
/// collected against, with the leading globals counted separately
/// for the once-only check in `collect`. `children` indexes this
/// node's child specs by every segment that selects them (effective
/// name and aliases), built once so descent follows indices instead
/// of rescanning every node by path equality. `parent`/`position`
/// reconstruct the leaf's entry-index route for dispatch without
/// rescanning spellings again.
pub(super) struct NodeSpec {
    pub(super) name: Str,
    /// Visible aliases declared for this node, for the deferred
    /// clap assembly; borrowed from the declaration identities.
    pub(super) aliases: Vec<&'static str>,
    /// Child selectors in registration order: (segment, node index).
    /// Segments are `&'static str` from the declared identities, so
    /// descent compares without allocating; fanout stays linear.
    pub(super) children: Vec<(&'static str, usize)>,
    pub(super) parent: Option<usize>,
    pub(super) position: usize,
    pub(super) inputs: Vec<PublicInput<'static>>,
    pub(super) globals_len: usize,
    pub(super) leaf: bool,
}

impl Parser {
    /// Builds a standalone root parser, without adding a subcommand prefix.
    pub fn root(app: &App) -> Result<Self, CommandError> {
        let metadata = app
            .metadata()
            .ok_or_else(|| CommandError::general("a command tree has no single root metadata"))?;
        Self::root_with_inputs(app.name(), metadata.inputs(), None)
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
            taken.arg(super::clap_adapter::version_arg())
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
            let mut guard = crate::sync::lock(cell);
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
    pub(super) fn command_lock(&self) -> std::sync::MutexGuard<'_, Command> {
        crate::sync::lock(
            self.command
                .get_or_init(|| Mutex::new(self.assemble_command())),
        )
    }

    /// Materializes the clap command tree from the stored node
    /// specs (root is node 0 by construction), applying the stored
    /// version metadata at the root.
    fn assemble_command(&self) -> Command {
        fn build(nodes: &[NodeSpec], index: usize) -> Command {
            let node = &nodes[index];
            let args = clap_args(&node.inputs, node.globals_len);
            let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
            let mut children = Vec::with_capacity(node.children.len());
            for (_, child) in &node.children {
                if seen.insert(*child) {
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
                let text = self.redact_secret_diagnostic(&output, text);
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

    /// Replaces the offending value of a secret input in a parser
    /// diagnostic with a fixed placeholder. The input is still named;
    /// only its value is redacted.
    fn redact_secret_diagnostic(&self, error: &clap::Error, text: String) -> String {
        use clap::error::{ContextKind, ContextValue};

        fn context_text(value: &ContextValue) -> Option<String> {
            match value {
                ContextValue::String(text) => Some(text.clone()),
                ContextValue::StyledStr(text) => Some(text.to_string()),
                _ => None,
            }
        }

        // Invalid-arg contexts carry the rendered spelling, not the id:
        // `<PORT>` for a positional and `--code <CODE>` for an option.
        fn arg_name(text: &str) -> &str {
            text.trim_start_matches("--")
                .trim_start_matches('<')
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_end_matches('>')
        }

        let Some(arg) = error.get(ContextKind::InvalidArg).and_then(context_text) else {
            return text;
        };
        let Some(value) = error.get(ContextKind::InvalidValue).and_then(context_text) else {
            return text;
        };
        let arg = arg_name(&arg);
        let secret = self
            .nodes
            .iter()
            .flat_map(|node| node.inputs.iter())
            .any(|input| input.name().as_str().eq_ignore_ascii_case(arg) && input.is_secret());
        if secret && !value.is_empty() {
            text.replace(&value, "<redacted>")
        } else {
            text
        }
    }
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
