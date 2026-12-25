//! Canonical command metadata for machine introspection.
//!
//! The JSON document is a facade-owned view over [`CommandMetadata`]: one
//! versioned object with every declared command and its flattened leaf
//! inputs. It never contains service parameters or secret values; a secret
//! input is only classified, and its default is omitted.

use crate::core_contracts::metadata::{CommandMetadata, PublicInput};

/// Version of the JSON document shape (semver, independent of the metadata
/// `SchemaVersion`).
pub(crate) const DOCUMENT_VERSION: &str = "1.0.0";

/// One command declaration and its canonical route.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CommandDeclaration {
    pub(crate) path: Vec<&'static str>,
    pub(crate) metadata: CommandMetadata<'static>,
}

impl CommandDeclaration {
    pub(crate) fn new(path: Vec<&'static str>, metadata: CommandMetadata<'static>) -> Self {
        Self { path, metadata }
    }
}

/// Renders the versioned JSON document for `declarations`.
#[cfg(feature = "json")]
pub(crate) fn render_json(declarations: &[CommandDeclaration]) -> String {
    use serde_json::{Value, json};

    let commands: Vec<Value> = declarations
        .iter()
        .map(|declaration| {
            let metadata = declaration.metadata;
            let mut leaves = Vec::new();
            flatten(metadata.inputs(), &mut leaves);
            let inputs: Vec<Value> = leaves.into_iter().map(input_json).collect();
            let aliases: Vec<&str> = metadata
                .identity()
                .aliases()
                .iter()
                .map(|alias| alias.as_str())
                .collect();
            json!({
                "schema_version": metadata.schema_version().get(),
                "path": &declaration.path,
                "name": metadata.identity().effective_name().as_str(),
                "aliases": aliases,
                "inputs": inputs,
            })
        })
        .collect();

    json!({
        "version": DOCUMENT_VERSION,
        "commands": commands,
    })
    .to_string()
}

/// Collects leaf inputs in declaration order; groups contribute their members.
#[cfg(feature = "json")]
fn flatten(inputs: &[PublicInput<'static>], out: &mut Vec<PublicInput<'static>>) {
    use crate::core_contracts::metadata::InputKind;

    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => flatten(members, out),
            _ => out.push(*input),
        }
    }
}

#[cfg(feature = "json")]
fn input_json(input: PublicInput<'static>) -> serde_json::Value {
    use crate::core_contracts::metadata::{FlagMode, InputKind, ValidationRepresentability};
    use serde_json::{Map, Value, json};

    let mut object = Map::new();
    object.insert("name".to_string(), json!(input.name().as_str()));
    match input.kind() {
        InputKind::Positional { .. } => {
            object.insert("kind".to_string(), json!("positional"));
        }
        InputKind::Flag(spec) => {
            object.insert("kind".to_string(), json!("option"));
            object.insert(
                "mode".to_string(),
                json!(match spec.mode() {
                    FlagMode::Switch => "switch",
                    _ => "value",
                }),
            );
            object.insert("required".to_string(), json!(spec.required()));
            object.insert("repeatable".to_string(), json!(spec.repeatable()));
            if let Some(short) = spec.short() {
                object.insert("short".to_string(), json!(short.get().to_string()));
            }
            let aliases: Vec<&str> = spec.aliases().iter().map(|alias| alias.as_str()).collect();
            object.insert("aliases".to_string(), json!(aliases));
            if let Some(rules) = input.flag_rules() {
                // A secret input never publishes its default, matching help.
                if !input.is_secret()
                    && let Some(default) = rules.default_value()
                {
                    object.insert("default".to_string(), json!(default));
                }
                let requires: Vec<&str> =
                    rules.requires().iter().map(|name| name.as_str()).collect();
                let conflicts: Vec<&str> =
                    rules.conflicts().iter().map(|name| name.as_str()).collect();
                object.insert("requires".to_string(), json!(requires));
                object.insert("conflicts".to_string(), json!(conflicts));
            }
        }
        InputKind::Group { .. } => unreachable!("groups are flattened"),
        _ => unreachable!("unknown input kind"),
    }
    if let Some(help) = input.help() {
        object.insert("help".to_string(), json!(help));
    }
    if let Some(shape) = input.value_shape() {
        object.insert("value_shape".to_string(), json!(shape.as_str()));
    }
    object.insert(
        "validation".to_string(),
        json!(match input.validation() {
            ValidationRepresentability::None => "none",
            ValidationRepresentability::CustomUnrepresentable => "custom_unrepresentable",
            _ => "unknown",
        }),
    );
    object.insert("secret".to_string(), json!(input.is_secret()));
    Value::Object(object)
}
