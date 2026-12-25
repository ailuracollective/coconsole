//! Declarative field validators for the CLI's own inputs.
//!
//! Each adapter delegates to the module that owns the grammar, so the
//! `#[validate(...)]` annotation and the handler share one rule.

use coconsole::{ValidationError, Validator};

use crate::{codegen, scaffold};

/// Validates a generated project name.
pub(crate) fn package_name(value: &str) -> Result<(), String> {
    scaffold::validate_name(value).map_err(|error| error.to_string())
}

/// Validates a template name.
pub(crate) fn template_name(value: &str) -> Result<(), String> {
    scaffold::validate_template(value).map_err(|error| error.to_string())
}

/// Validates one `--with` part.
pub(crate) fn template_part(value: &str) -> Result<(), String> {
    scaffold::validate_part(value).map_err(|error| error.to_string())
}

/// Per-element validator for repeatable `--with`.
pub(crate) struct TemplatePart;

impl Validator<String> for TemplatePart {
    fn validate(&self, value: &String, field: &str) -> Result<(), ValidationError> {
        template_part(value).map_err(|message| ValidationError::new(field, message))
    }
}

/// Validates a generated item name.
pub(crate) fn item_name(value: &str) -> Result<(), String> {
    codegen::validate_item_name(value).map_err(|error| error.to_string())
}

/// Validates the selected item kind.
pub(crate) fn item_kind(value: &str) -> Result<(), String> {
    codegen::Item::parse_kind(value, None).map(|_| ())
}

/// Validates a hook phase.
pub(crate) fn hook_phase(value: &str) -> Result<(), String> {
    codegen::Item::parse_hook(Some(value)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapters_delegate_to_the_owning_grammar() {
        assert!(package_name("demo").is_ok());
        assert!(package_name("Demo").is_err());
        assert!(template_name("minimal").is_ok());
        assert!(template_name("fancy").is_err());
        assert!(template_part("hook").is_ok());
        assert!(template_part("teleporter").is_err());
        assert!(item_name("hello").is_ok());
        assert!(item_name("Hello").is_err());
        assert!(item_kind("command").is_ok());
        assert!(item_kind("teleporter").is_err());
        assert!(hook_phase("before").is_ok());
        assert!(hook_phase("during").is_err());
    }

    #[test]
    fn shared_item_name_is_neutral_about_the_kind() {
        let error = item_name("Hello").expect_err("invalid name");
        assert!(error.contains("invalid item name"), "{error}");
    }
}
