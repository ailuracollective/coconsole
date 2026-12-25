//! One loaded configuration source: origin plus neutral document tree.

use std::collections::BTreeMap;

use crate::origin::SourceOrigin;
use crate::value::Value;

/// One loaded configuration source: its [`SourceOrigin`] plus the
/// neutral document tree it produced.
///
/// The root is a table by construction (it is a
/// `BTreeMap<String, Value>`, not a [`Value`] an adapter could fill
/// with a scalar), so every document is a set of key paths to
/// values. Wrap it in [`Value::Table`] when a merge consumer needs
/// the whole tree as a single value.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceDocument {
    origin: SourceOrigin,
    root: BTreeMap<String, Value>,
}

impl SourceDocument {
    /// A document from `origin` with the given root table.
    pub fn new(origin: SourceOrigin, root: BTreeMap<String, Value>) -> Self {
        Self { origin, root }
    }

    /// The source that produced this document.
    pub fn origin(&self) -> &SourceOrigin {
        &self.origin
    }

    /// The root table: top-level keys as written in the source.
    pub fn root(&self) -> &BTreeMap<String, Value> {
        &self.root
    }

    /// Consumes the document, returning only its root table.
    pub fn into_root(self) -> BTreeMap<String, Value> {
        self.root
    }
}
