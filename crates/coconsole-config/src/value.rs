//! The format-neutral configuration value model.

use std::collections::BTreeMap;

/// A format-neutral configuration value.
///
/// This is the crate's own value model, deliberately independent of
/// any file format: an adapter that parses JSON, TOML, or anything
/// else converts into these variants and nothing else. Tables are
/// `BTreeMap`s so iteration order is deterministic and independent
/// of the source format's map. There is no datetime variant
/// TOML datetimes extract as [`Value::String`]
/// holding their TOML textual form.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    /// No value. External formats with an explicit null use this;
    /// TOML itself has no null literal.
    #[default]
    Null,
    /// A boolean.
    Bool(bool),
    /// A signed 64-bit integer.
    Int(i64),
    /// A 64-bit float. Special values (`inf`, `nan`) are preserved
    /// as parsed; note `NaN != NaN` under `PartialEq`.
    Float(f64),
    /// A string.
    String(String),
    /// An ordered sequence of values.
    Array(Vec<Value>),
    /// A named set of values, keyed as written in the source. A key
    /// containing a dot (for example a quoted TOML `"a.b"`) stays a
    /// single map segment here; canonical-path joining belongs to
    /// the merge/provenance layers, not to the document tree.
    Table(BTreeMap<String, Value>),
}

impl Value {
    /// The boolean payload, if this is a [`Value::Bool`].
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The integer payload, if this is a [`Value::Int`].
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// The float payload, if this is a [`Value::Float`].
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    /// The string payload, if this is a [`Value::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// The array payload, if this is a [`Value::Array`].
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Self::Array(value) => Some(value),
            _ => None,
        }
    }

    /// The table payload, if this is a [`Value::Table`].
    pub fn as_table(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Table(value) => Some(value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Value;

    #[test]
    fn value_should_default_to_null_and_report_payloads() {
        assert_eq!(Value::default(), Value::Null);
        assert_eq!(Value::Int(3).as_i64(), Some(3));
        assert_eq!(Value::Int(3).as_str(), None);
        assert_eq!(Value::Bool(true).as_bool(), Some(true));
        assert_eq!(Value::Float(1.5).as_f64(), Some(1.5));
        assert_eq!(Value::String("x".to_owned()).as_str(), Some("x"));
        assert_eq!(Value::Null.as_array(), None);
        assert_eq!(Value::Null.as_table(), None);
    }
}
