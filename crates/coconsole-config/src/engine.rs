//! Private conversion from the neutral [`Value`] tree to the selected
//! `config` engine's values (ADR-33 wrapper duty).
//!
//! Keeping this in one module lets typed extraction and layer merging
//! share the primitive mapping while `source.rs` stays free of engine
//! types. Callers choose how table keys are transformed: literal keys
//! for extraction, encoded segments for merging.

use std::collections::BTreeMap;

use crate::source::Value;

/// Converts one neutral value to an engine value, transforming every
/// table key with `key`.
pub(crate) fn value_with_keys(
    value: &Value,
    origin: Option<&String>,
    key: fn(&str) -> String,
) -> config::Value {
    let kind = match value {
        Value::Null => config::ValueKind::Nil,
        Value::Bool(flag) => config::ValueKind::Boolean(*flag),
        Value::Int(number) => config::ValueKind::I64(*number),
        Value::Float(number) => config::ValueKind::Float(*number),
        Value::String(text) => config::ValueKind::String(text.clone()),
        Value::Array(items) => config::ValueKind::Array(
            items
                .iter()
                .map(|item| value_with_keys(item, origin, key))
                .collect(),
        ),
        Value::Table(table) => config::ValueKind::Table(table_with_keys(table, origin, key)),
    };
    config::Value::new(origin, kind)
}

/// Converts one neutral table to an engine map, transforming every key
/// with `key`.
pub(crate) fn table_with_keys(
    table: &BTreeMap<String, Value>,
    origin: Option<&String>,
    key: fn(&str) -> String,
) -> config::Map<String, config::Value> {
    table
        .iter()
        .map(|(name, item)| (key(name), value_with_keys(item, origin, key)))
        .collect()
}
