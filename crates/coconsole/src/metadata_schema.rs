//! JSON Schema for the command metadata document.
//!
//! Describes the document rendered by [`App::metadata_json`], so machine
//! consumers can validate it without reading this crate's source.

use serde_json::json;

use crate::App;

impl App {
    /// The JSON Schema (draft 2020-12) of the metadata document.
    ///
    /// Requires the `schema` feature, which implies `json`. The schema is
    /// the machine-readable companion of
    /// [`metadata_json`](Self::metadata_json).
    pub fn metadata_schema(&self) -> String {
        schema().to_string()
    }
}

fn schema() -> serde_json::Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Coconsole command metadata",
        "type": "object",
        "required": ["version", "commands"],
        "properties": {
            "version": { "const": crate::metadata::DOCUMENT_VERSION },
            "commands": {
                "type": "array",
                "items": { "$ref": "#/$defs/command" }
            }
        },
        "$defs": {
            "command": {
                "type": "object",
                "required": ["schema_version", "path", "name", "aliases", "inputs"],
                "properties": {
                    "schema_version": { "type": "integer", "minimum": 0 },
                    "path": { "type": "array", "items": { "type": "string" } },
                    "name": { "type": "string" },
                    "aliases": { "type": "array", "items": { "type": "string" } },
                    "inputs": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/input" }
                    }
                }
            },
            "input": {
                "type": "object",
                "required": ["name", "kind", "validation", "secret"],
                "properties": {
                    "name": { "type": "string" },
                    "kind": { "enum": ["positional", "option"] },
                    "mode": { "enum": ["switch", "value"] },
                    "required": { "type": "boolean" },
                    "repeatable": { "type": "boolean" },
                    "short": { "type": "string", "minLength": 1, "maxLength": 1 },
                    "aliases": { "type": "array", "items": { "type": "string" } },
                    "default": { "type": "string" },
                    "requires": { "type": "array", "items": { "type": "string" } },
                    "conflicts": { "type": "array", "items": { "type": "string" } },
                    "help": { "type": "string" },
                    "value_shape": { "type": "string" },
                    "validation": {
                        "enum": ["none", "custom_unrepresentable", "unknown"]
                    },
                    "secret": { "type": "boolean" }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::schema;

    #[test]
    fn schema_tracks_the_metadata_document_shape() {
        let schema = schema();
        assert_eq!(
            schema["$schema"],
            "https://json-schema.org/draft/2020-12/schema"
        );
        assert_eq!(
            schema["properties"]["version"]["const"],
            crate::metadata::DOCUMENT_VERSION
        );

        let command = &schema["$defs"]["command"]["properties"];
        for field in ["schema_version", "path", "name", "aliases", "inputs"] {
            assert!(
                command.get(field).is_some(),
                "missing command field {field}"
            );
        }
        let input = &schema["$defs"]["input"]["properties"];
        for field in [
            "name",
            "kind",
            "mode",
            "required",
            "repeatable",
            "short",
            "aliases",
            "default",
            "requires",
            "conflicts",
            "help",
            "value_shape",
            "validation",
            "secret",
        ] {
            assert!(input.get(field).is_some(), "missing input field {field}");
        }
    }
}
