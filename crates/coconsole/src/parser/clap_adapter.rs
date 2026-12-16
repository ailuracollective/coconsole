//! Clap projection: declared inputs become clap arguments.

use clap::{Arg, ArgAction, Command};

#[cfg(feature = "json")]
use super::JSON_FLAG_INPUT;
use super::ValueKind;
use crate::core_contracts::metadata::{FlagMode, InputKind, PublicInput};

/// Projects flattened inputs to clap arguments for one scope node.
pub(super) fn clap_args(inputs: &[PublicInput<'static>], globals_len: usize) -> Vec<Arg> {
    inputs
        .iter()
        .enumerate()
        .map(|(index, input)| clap_arg(input, index < globals_len))
        .collect()
}

/// Builds the Clap command for one scope node from its projected arguments.
pub(super) fn clap_command(
    name: clap::builder::Str,
    aliases: &[&'static str],
    args: Vec<Arg>,
    children: Vec<Command>,
    group: bool,
) -> Command {
    let mut command = Command::new(name)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(!group)
        .arg(
            Arg::new("--help")
                .long("help")
                .short('h')
                .action(ArgAction::Help)
                .help("Print help"),
        );
    if !aliases.is_empty() {
        command = command.visible_aliases(aliases.iter().copied());
    }
    command = command.args(args);
    // Rendered styles survive into the outcome string only with
    // the `color` feature; the output pipeline strips them unless
    // the process stream is a styled terminal (ADR-31).
    #[cfg(feature = "color")]
    {
        command = command.color(clap::ColorChoice::Always);
    }
    // Framework-reserved `--json`: projected on every
    // scope like a global, but never declared as an application
    // input and never bound to a handler. Exists only with the
    // json feature. `SetTrue` mirrors an ordinary Clap boolean
    // global (ADR-31): repeated at one scope level it is a parse
    // error, while occurrences at different levels still apply.
    // The argument id keeps the `--` prefix, like the built-in
    // `--help`/`--version` args, so a positional input named
    // `json` never collides with it.
    #[cfg(feature = "json")]
    {
        command = command.arg(
            Arg::new("--json")
                .long(JSON_FLAG_INPUT.name().as_str())
                .action(ArgAction::SetTrue)
                .help("Emit machine-readable (JSON) output"),
        );
    }
    if group {
        command = command
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommands(children);
    }
    command
}

fn repeatable_from(input: &PublicInput<'_>) -> bool {
    matches!(
        input.kind(),
        InputKind::Flag(spec)
            if spec.mode() == FlagMode::Value && spec.repeatable()
    )
}

fn clap_arg(input: &PublicInput<'static>, global: bool) -> Arg {
    let name = input.name().as_str();
    let arg = Arg::new(name);
    let value_kind = ValueKind::from_shape(input.value_shape());
    let mut arg = match input.kind() {
        InputKind::Positional { .. } => with_value_parser(
            arg.value_name(name.to_ascii_uppercase()).required(true),
            value_kind,
            None,
        ),
        InputKind::Flag(spec) => {
            let mode = spec.mode();
            let short = spec.short();
            let aliases = spec.aliases();
            let required = spec.required();
            let repeatable = spec.repeatable();
            // Project each global on each node without Clap's global propagation:
            // that propagation discards the earlier explicit occurrence during a descent.
            let mut arg = arg.long(name);
            if !aliases.is_empty() {
                arg = arg.visible_aliases(aliases.iter().map(|alias| alias.as_str()));
            }
            if let Some(short) = short {
                arg = arg.short(short.get());
            }
            match mode {
                FlagMode::Switch => arg.action(ArgAction::SetTrue),
                FlagMode::Value => {
                    let arg = with_value_parser(
                        arg.value_name(name.to_ascii_uppercase())
                            .action(if repeatable {
                                ArgAction::Append
                            } else {
                                ArgAction::Set
                            }),
                        value_kind,
                        input.flag_rules().and_then(|rules| rules.default_value()),
                    );
                    match input.flag_rules().and_then(|rules| rules.default_value()) {
                        Some(default) => arg.default_value(default),
                        None if global => {
                            arg.help(if repeatable {
                                "Required when invoking a command; may appear at any level and may be repeated"
                            } else {
                                "Required when invoking a command; may appear at any level"
                            })
                        }
                        None if required => arg.required(true),
                        None => arg,
                    }
                }
            }
        }
        InputKind::Group { .. } => unreachable!("inputs are flattened"),
        _ => unreachable!("unknown input kind"),
    };
    // Clap's Append rendering does not show that occurrences repeat, so a
    // repeatable flag without any synthesized note carries one (declared
    // help below still replaces it, as with the global-option note).
    if repeatable_from(input) && arg.get_help().is_none() {
        arg = arg.help("May be repeated; values are collected in invocation order");
    }
    // Declared help text replaces any synthesized note for this input.
    if let Some(help) = input.help() {
        arg = arg.help(help);
    }
    arg
}

/// Validates a primitive token through its `FromStr` impl while
/// keeping the original string for the generated binders, so Clap
/// diagnostics match the typed derive behavior (ADR-31 follow-up).
/// Only validation matters here (the value is discarded), so
/// integers funnel through the widest type per family and floats
/// through `f64`: one parse instantiation per family instead of
/// one per primitive kind in the binary. Range checks reproduce
/// the target type's overflow errors; core's `ParseIntError`
/// display depends only on the error kind, so funneling through
/// `u128`/`i128` keeps every message byte-identical.
pub(super) fn parse_typed(kind: ValueKind, value: &str) -> Result<String, String> {
    match kind {
        ValueKind::Bool => value
            .parse::<bool>()
            .map(|_| value.to_string())
            .map_err(|error| error.to_string()),
        ValueKind::Custom | ValueKind::String => Ok(value.to_string()),
        ValueKind::F32 | ValueKind::F64 => value
            .parse::<f64>()
            .map(|_| value.to_string())
            .map_err(|error| error.to_string()),
        ValueKind::U8
        | ValueKind::U16
        | ValueKind::U32
        | ValueKind::U64
        | ValueKind::U128
        | ValueKind::Usize => {
            let parsed: u128 = value.parse::<u128>().map_err(|error| error.to_string())?;
            let max = match kind {
                ValueKind::U8 => u128::from(u8::MAX),
                ValueKind::U16 => u128::from(u16::MAX),
                ValueKind::U32 => u128::from(u32::MAX),
                ValueKind::U64 => u128::from(u64::MAX),
                ValueKind::Usize => usize::MAX as u128,
                _ => u128::MAX,
            };
            if parsed > max {
                return Err("number too large to fit in target type".to_string());
            }
            Ok(value.to_string())
        }
        ValueKind::I8
        | ValueKind::I16
        | ValueKind::I32
        | ValueKind::I64
        | ValueKind::I128
        | ValueKind::Isize => {
            let parsed: i128 = value.parse::<i128>().map_err(|error| error.to_string())?;
            let (min, max) = match kind {
                ValueKind::I8 => (i128::from(i8::MIN), i128::from(i8::MAX)),
                ValueKind::I16 => (i128::from(i16::MIN), i128::from(i16::MAX)),
                ValueKind::I32 => (i128::from(i32::MIN), i128::from(i32::MAX)),
                ValueKind::I64 => (i128::from(i64::MIN), i128::from(i64::MAX)),
                ValueKind::Isize => (isize::MIN as i128, isize::MAX as i128),
                _ => (i128::MIN, i128::MAX),
            };
            if parsed > max {
                return Err("number too large to fit in target type".to_string());
            }
            if parsed < min {
                return Err("number too small to fit in target type".to_string());
            }
            Ok(value.to_string())
        }
    }
}

macro_rules! typed_parser {
    ($name:ident, $kind:ident) => {
        fn $name(value: &str) -> Result<String, String> {
            parse_typed(ValueKind::$kind, value)
        }
    };
}

typed_parser!(parse_bool, Bool);
typed_parser!(parse_u8, U8);
typed_parser!(parse_u16, U16);
typed_parser!(parse_u32, U32);
typed_parser!(parse_u64, U64);
typed_parser!(parse_u128, U128);
typed_parser!(parse_usize, Usize);
typed_parser!(parse_i8, I8);
typed_parser!(parse_i16, I16);
typed_parser!(parse_i32, I32);
typed_parser!(parse_i64, I64);
typed_parser!(parse_i128, I128);
typed_parser!(parse_isize, Isize);
typed_parser!(parse_f32, F32);
typed_parser!(parse_f64, F64);

fn with_value_parser(arg: Arg, kind: ValueKind, default: Option<&str>) -> Arg {
    // A declared default that does not parse for the kind is a
    // declaration error the binder reports as general failure;
    // applying the parser would surface it as a usage error instead.
    if let Some(default) = default
        && !default_parses(kind, default)
    {
        return arg;
    }
    match kind {
        ValueKind::Custom | ValueKind::String => arg,
        ValueKind::Bool => arg.value_parser(parse_bool),
        ValueKind::U8 => arg.value_parser(parse_u8),
        ValueKind::U16 => arg.value_parser(parse_u16),
        ValueKind::U32 => arg.value_parser(parse_u32),
        ValueKind::U64 => arg.value_parser(parse_u64),
        ValueKind::U128 => arg.value_parser(parse_u128),
        ValueKind::Usize => arg.value_parser(parse_usize),
        ValueKind::I8 => arg.value_parser(parse_i8),
        ValueKind::I16 => arg.value_parser(parse_i16),
        ValueKind::I32 => arg.value_parser(parse_i32),
        ValueKind::I64 => arg.value_parser(parse_i64),
        ValueKind::I128 => arg.value_parser(parse_i128),
        ValueKind::Isize => arg.value_parser(parse_isize),
        ValueKind::F32 => arg.value_parser(parse_f32),
        ValueKind::F64 => arg.value_parser(parse_f64),
    }
}

fn default_parses(kind: ValueKind, value: &str) -> bool {
    parse_typed(kind, value).is_ok()
}
