//! Flag/positional binders emitted by derive expansions: the generated
//! code ABI for turning parser sources into typed handler arguments.

use crate::core_contracts::error::CommandError;
use crate::core_contracts::metadata::PublicInput;

type GroupBinder<T> = for<'a> fn(
    &mut dyn Iterator<Item = &'a str>,
    &mut dyn FnMut(&str) -> Option<FlagInput<'a>>,
) -> Result<T, CommandError>;

/// Opaque group metadata and binder emitted together by `#[derive(Args)]`.
pub struct ArgumentGroup<T> {
    inputs: &'static [PublicInput<'static>],
    bind: GroupBinder<T>,
}

impl<T> ArgumentGroup<T> {
    /// Canonical leaf metadata in declaration order.
    pub const fn inputs(&self) -> &'static [PublicInput<'static>] {
        self.inputs
    }

    /// Binds fields using the enclosing command's parser sources.
    pub fn bind<'a>(
        &self,
        positionals: &mut dyn Iterator<Item = &'a str>,
        flags: &mut dyn FnMut(&str) -> Option<FlagInput<'a>>,
    ) -> Result<T, CommandError> {
        (self.bind)(positionals, flags)
    }
}

/// Constructor used by derive expansions, not a manual grouping API.
pub const fn generated_args<T>(
    inputs: &'static [PublicInput<'static>],
    bind: GroupBinder<T>,
) -> ArgumentGroup<T> {
    ArgumentGroup { inputs, bind }
}

/// Binds one required positional for generated adapters.
pub fn required_positional<T: core::str::FromStr>(
    name: &str,
    input: Option<&str>,
) -> Result<T, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    parse_required(name, input, "positional argument", "")
}

/// The parser's normalized result for an option seen on the command line.
pub enum FlagInput<'a> {
    /// A switch was supplied without a value.
    Present,
    /// A named option was supplied with its raw value.
    Value(&'a str),
    /// A repeatable named option was supplied with every raw value,
    /// in invocation order.
    Values(&'a [String]),
}

/// Binds a Boolean switch without interpreting text as a Boolean value.
pub fn flag_switch(name: &str, input: Option<FlagInput<'_>>) -> Result<bool, CommandError> {
    match input {
        None => Ok(false),
        Some(FlagInput::Present) => Ok(true),
        Some(FlagInput::Value(_)) | Some(FlagInput::Values(_)) => Err(CommandError::invalid_usage(
            format!("option '--{name}' does not take a value"),
        )),
    }
}

/// Binds one required value-bearing flag for generated adapters.
pub fn required_flag<T: core::str::FromStr>(
    name: &str,
    input: Option<FlagInput<'_>>,
) -> Result<T, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    let value = match input {
        Some(FlagInput::Value(value)) => Some(value),
        Some(FlagInput::Values(_)) => return Err(multiple_occurrences(name)),
        _ => None,
    };
    parse_required(name, value, "option", "--")
}

/// Binds one optional value-bearing flag for generated adapters.
///
/// Absence binds `None`; a supplied value must parse for `T`.
pub fn optional_flag<T: core::str::FromStr>(
    name: &str,
    input: Option<FlagInput<'_>>,
) -> Result<Option<T>, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    match input {
        Some(FlagInput::Value(value)) => parse_value::<T>(name, value, "option", "--").map(Some),
        Some(FlagInput::Values(_)) => Err(multiple_occurrences(name)),
        Some(FlagInput::Present) => parse_required::<T>(name, None, "option", "--").map(Some),
        None => Ok(None),
    }
}

/// Binds one value-bearing flag with a declared default.
///
/// Absence parses the default literal; a supplied value must parse for `T`.
pub fn defaulted_flag<T: core::str::FromStr>(
    name: &str,
    default: &str,
    input: Option<FlagInput<'_>>,
) -> Result<T, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    match input {
        Some(FlagInput::Value(value)) => parse_value::<T>(name, value, "option", "--"),
        Some(FlagInput::Values(_)) => Err(multiple_occurrences(name)),
        Some(FlagInput::Present) => parse_required::<T>(name, None, "option", "--"),
        None => parse_default(name, default),
    }
}

/// Binds every occurrence of a repeatable value-bearing flag.
///
/// Absence binds an empty collection; a supplied value must parse
/// for `T`, and values keep invocation order.
pub fn repeatable_flag<T: core::str::FromStr>(
    name: &str,
    input: Option<FlagInput<'_>>,
) -> Result<Vec<T>, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    match input {
        None => Ok(Vec::new()),
        Some(FlagInput::Value(value)) => {
            parse_value::<T>(name, value, "option", "--").map(|parsed| vec![parsed])
        }
        Some(FlagInput::Values(values)) => values
            .iter()
            .map(|value| parse_value::<T>(name, value, "option", "--"))
            .collect(),
        Some(FlagInput::Present) => {
            parse_required::<T>(name, None, "option", "--").map(|parsed| vec![parsed])
        }
    }
}

/// Binds an optional repeatable value-bearing flag.
///
/// Absence binds `None`; any supplied occurrence binds `Some` of the
/// collected values in invocation order.
pub fn optional_repeatable_flag<T: core::str::FromStr>(
    name: &str,
    input: Option<FlagInput<'_>>,
) -> Result<Option<Vec<T>>, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    match input {
        None => Ok(None),
        Some(_) => repeatable_flag(name, input).map(Some),
    }
}

/// Binds a repeatable value-bearing flag with a declared default.
///
/// Absence binds a one-element collection holding the parsed default;
/// explicit occurrences replace the default entirely.
pub fn defaulted_repeatable_flag<T: core::str::FromStr>(
    name: &str,
    default: &str,
    input: Option<FlagInput<'_>>,
) -> Result<Vec<T>, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    match input {
        None => parse_default(name, default).map(|parsed| vec![parsed]),
        Some(_) => repeatable_flag(name, input),
    }
}

fn parse_value<T: core::str::FromStr>(
    name: &str,
    value: &str,
    kind: &str,
    prefix: &str,
) -> Result<T, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    value
        .parse()
        .map_err(|error| invalid_value(&value_label(kind, prefix, name), value, error))
}

fn parse_default<T: core::str::FromStr>(name: &str, default: &str) -> Result<T, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    default.parse().map_err(|_| invalid_default(name))
}

fn invalid_value(label: &str, value: &str, error: impl core::fmt::Display) -> CommandError {
    CommandError::invalid_usage(format!("invalid value '{value}' for '{label}': {error}"))
}

fn value_label(kind: &str, prefix: &str, name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    if kind == "positional argument" {
        format!("<{upper}>")
    } else {
        format!("{prefix}{name} <{upper}>")
    }
}

/// The one rejection for a repeated non-repeatable option.
pub(crate) fn multiple_occurrences(name: &str) -> CommandError {
    CommandError::invalid_usage(format!("option '--{name}' cannot be used multiple times"))
}

/// The one rejection for an authored default that does not parse as its
/// binding type.
pub(crate) fn invalid_default(name: &str) -> CommandError {
    CommandError::general(format!("invalid default for option '--{name}'"))
}

pub(crate) fn parse_required<T: core::str::FromStr>(
    name: &str,
    input: Option<&str>,
    kind: &str,
    prefix: &str,
) -> Result<T, CommandError>
where
    <T as core::str::FromStr>::Err: core::fmt::Display,
{
    let input = input
        .ok_or_else(|| CommandError::invalid_usage(format!("missing {kind} '{prefix}{name}'")))?;
    parse_value(name, input, kind, prefix)
}
