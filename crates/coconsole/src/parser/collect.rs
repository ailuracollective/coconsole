//! Match collection: clap matches folded into one [`Invocation`].

use std::collections::BTreeMap;

use clap::{ArgMatches, parser::ValueSource};

use crate::__internal::FlagInput;
use crate::core_contracts::error::CommandError;
use crate::core_contracts::metadata::{FlagMode, InputKind, PublicInput};
use crate::input::flag_rules::validate_flag_presence;

use super::Parser;

/// Normalized CLI tokens for the generated binders, excluding defaults.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Invocation {
    pub(super) path: Vec<String>,
    /// Entry-index route to the leaf command in the command set,
    /// recorded by `collect` so dispatch resolves the leaf by index
    /// instead of rescanning spellings. Empty until a leaf is reached.
    pub(super) leaf_indices: Vec<usize>,
    pub(super) positionals: Vec<String>,
    /// Explicit options by canonical name: `None` is a switch supplied
    /// without a value; `Some(values)` holds every supplied value in
    /// invocation order (exactly one for a single-value flag).
    pub(super) options: BTreeMap<&'static str, Option<Vec<String>>>,
    /// Whether the framework-reserved `--json` flag was present at any
    /// scope level. Only ever set with the facade `json` feature;
    /// the flag is never inserted into `options`. Since ADR-31 it
    /// follows ordinary Clap boolean semantics: same-level repeats
    /// fail at parse time, cross-level occurrences still apply.
    pub(super) json_present: bool,
}

impl Invocation {
    /// Canonical subcommand segments; empty for a standalone root.
    pub fn path(&self) -> &[String] {
        &self.path
    }

    /// Entry-index route to the leaf command (see the field docs).
    pub(crate) fn leaf_indices(&self) -> &[usize] {
        &self.leaf_indices
    }

    /// Explicit positional values in metadata order.
    pub fn positionals(&self) -> impl Iterator<Item = &str> {
        self.positionals.iter().map(String::as_str)
    }

    /// Whether the framework-reserved `--json` flag was supplied.
    pub fn json_present(&self) -> bool {
        self.json_present
    }

    /// Explicit option input by canonical name, regardless of argv spelling.
    pub fn option(&self, name: &str) -> Option<FlagInput<'_>> {
        self.options.get(name).map(|value| match value {
            None => FlagInput::Present,
            Some(values) if values.len() == 1 => FlagInput::Value(&values[0]),
            Some(values) => FlagInput::Values(values),
        })
    }
}

impl Parser {
    pub(super) fn collect(
        &self,
        matches: &ArgMatches,
        invocation: &mut Invocation,
    ) -> Result<(), CommandError> {
        let mut current = matches;
        // The root spec is pushed first by `build_node`; descent then
        // follows child indices, so no per-level path scan or clone.
        let mut node_index = 0;
        loop {
            let node = &self.nodes[node_index];
            // Presence at any scope level selects the global layer; it is
            // recorded as plain data and never enters the options map.
            #[cfg(feature = "json")]
            if current.value_source("--json") == Some(ValueSource::CommandLine) {
                invocation.json_present = true;
            }
            for (index, input) in node.inputs.iter().enumerate() {
                let name = input.name().as_str();
                if current.value_source(name) != Some(ValueSource::CommandLine) {
                    continue;
                }
                let repeatable = matches!(
                    input.kind(),
                    InputKind::Flag(spec)
                        if spec.mode() == FlagMode::Value && spec.repeatable()
                );
                if index < node.globals_len && !repeatable && invocation.options.contains_key(name)
                {
                    return Err(CommandError::invalid_usage(format!(
                        "global option '--{name}' may only be used once"
                    )));
                }
                match input.kind() {
                    InputKind::Flag(spec) => {
                        let mode = spec.mode();
                        if repeatable {
                            // A repeatable flag projected at several levels
                            // collects the occurrences of every level in order.
                            let entry = invocation.options.entry(name).or_insert(Some(Vec::new()));
                            match entry {
                                Some(existing) => {
                                    if let Some(values) = current.get_many::<String>(name) {
                                        existing.extend(values.cloned());
                                    }
                                }
                                None => {
                                    *entry = Some(
                                        current
                                            .get_many::<String>(name)
                                            .map(|values| values.cloned().collect())
                                            .unwrap_or_default(),
                                    );
                                }
                            }
                        } else {
                            let value = match mode {
                                FlagMode::Switch => None,
                                FlagMode::Value => current
                                    .get_one::<String>(name)
                                    .map(|value| vec![value.clone()]),
                            };
                            invocation.options.insert(name, value);
                        }
                    }
                    InputKind::Positional { .. } => invocation
                        .positionals
                        .extend(current.get_one::<String>(name).cloned()),
                    InputKind::Group { .. } => unreachable!("inputs are flattened"),
                    _ => unreachable!("unknown input kind"),
                }
            }

            if node.leaf {
                invocation.leaf_indices = {
                    let mut indices = Vec::new();
                    let mut cursor = node_index;
                    while let Some(parent) = self.nodes[cursor].parent {
                        indices.push(self.nodes[cursor].position);
                        cursor = parent;
                    }
                    indices.reverse();
                    indices
                };
                validate_flag_presence(&node.inputs, &mut |name| {
                    invocation.options.contains_key(name)
                })?;
                for input in &node.inputs {
                    let name = input.name().as_str();
                    if needs_value(input) && !invocation.options.contains_key(name) {
                        return Err(CommandError::invalid_usage(format!(
                            "missing option '--{name}'"
                        )));
                    }
                }
                return Ok(());
            }
            let (name, sub) = current.subcommand().ok_or_else(|| {
                CommandError::invalid_usage(format!("missing subcommand for '{}'", node.name))
            })?;
            let Some(&(_, child_index)) =
                node.children.iter().find(|(segment, _)| *segment == name)
            else {
                return Err(CommandError::general(format!(
                    "parser selected unknown subcommand '{name}'"
                )));
            };
            invocation.path.push(name.to_owned());
            node_index = child_index;
            current = sub;
        }
    }
}

pub(super) fn needs_value(input: &PublicInput<'_>) -> bool {
    matches!(
        input.kind(),
        InputKind::Flag(spec) if spec.mode() == FlagMode::Value && spec.required()
    ) && input
        .flag_rules()
        .and_then(|rules| rules.default_value())
        .is_none()
}
