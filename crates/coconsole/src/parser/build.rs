//! Scope-node construction and validation for the clap projection.

use clap::builder::Str;

use crate::commands::{CommandSet, Entry};
use crate::core_contracts::error::CommandError;
use crate::core_contracts::metadata::{
    CommandName, FlagMode, InputKind, PublicInput, for_each_group, for_each_leaf,
};
use crate::input::flag_rules::validate_flag_definitions;

#[cfg(feature = "json")]
use super::engine::JSON_FLAG_INPUT;
use super::engine::NodeSpec;

/// Builds one scope node and, for groups, its children recursively,
/// validating each node before descending (depth-first, as the old
/// scope validation walked the tree).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_node(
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
    let mut invalid = None;
    for_each_group(inputs, &mut |group| {
        if invalid.is_none() && group.flag_rules().is_some() {
            invalid = Some(CommandError::general(format!(
                "input '{}' is not a named option",
                group.name().as_str()
            )));
        }
    });
    if let Some(error) = invalid {
        return Err(error);
    }
    for_each_leaf(inputs, &mut |leaf| scope.push(leaf));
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

pub(crate) fn check_long(name: &str) -> Result<(), CommandError> {
    check_token(name)?;
    if name.contains('=') {
        return Err(CommandError::general(format!(
            "invalid long option spelling '--{name}'"
        )));
    }
    Ok(())
}
