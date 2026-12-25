//! Typed extraction from the neutral tree through the engine's uniform
//! retrieval.

use std::collections::BTreeMap;

use serde_core::de::DeserializeOwned;

use crate::document::SourceDocument;
use crate::engine::{table_with_keys, value_with_keys};
use crate::merge::MergedConfiguration;
use crate::value::Value;

use super::DeserializeError;

fn deserialize_root<T>(root: config::Value, origin: Option<String>) -> Result<T, DeserializeError>
where
    T: DeserializeOwned,
{
    root.try_deserialize::<T>()
        .map_err(|_| DeserializeError::type_error::<T>(origin))
}

/// Extracts a plain serde value from a neutral value, through
/// the engine's uniform typed retrieval.
pub fn from_value<T>(value: Value) -> Result<T, DeserializeError>
where
    T: DeserializeOwned,
{
    let root = engine_from_neutral(&value, None);
    deserialize_root(root, None)
}

/// Extracts a typed config struct from a loaded source document.
///
/// The document is borrowed and left untouched, unknown fields and
/// all: the preserved document is the store's editing surface
///, and extraction is only a typed view over it.
/// Each converted value is stamped with the document's origin
/// which the rebuilt diagnostic may name.
pub fn from_document<T>(document: &SourceDocument) -> Result<T, DeserializeError>
where
    T: DeserializeOwned,
{
    let origin = document.origin().to_string();
    let root = engine_from_table(document.root(), Some(&origin));
    deserialize_root(root, Some(origin))
}

/// Extracts a typed config struct from a merged configuration.
///
/// The merged root is converted directly for the engine's uniform
/// typed retrieval; per-leaf origins stay available through the merged
/// view and are not part of the typed result. Use
/// [`from_document`] when you hold one source document.
pub fn from_merged<T>(merged: &MergedConfiguration) -> Result<T, DeserializeError>
where
    T: DeserializeOwned,
{
    let root = engine_from_table(merged.root(), None);
    deserialize_root(root, None)
}

/// Converts a neutral value to an engine value stamped with
/// `origin` when given. Keys stay as written: retrieval runs
/// directly on the converted value, so no engine path grammar
/// ever parses them (canonicalization is the merge layer's duty, not extraction's).
fn literal_key(key: &str) -> String {
    key.to_owned()
}

fn engine_from_neutral(value: &Value, origin: Option<&String>) -> config::Value {
    value_with_keys(value, origin, literal_key)
}

/// Converts a neutral table directly, avoiding a temporary cloned
/// `Value::Table` before the engine values are built.
fn engine_from_table(table: &BTreeMap<String, Value>, origin: Option<&String>) -> config::Value {
    let kind = config::ValueKind::Table(table_with_keys(table, origin, literal_key));
    config::Value::new(origin, kind)
}
