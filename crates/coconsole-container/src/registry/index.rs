//! Shared name-to-position index over ordered entries.
//!
//! One deterministic policy serves both the frozen registry and the
//! projected dependency graph: entries are sorted by name once, and when a
//! name repeats the first declaration in input order wins.

/// Sorted name lookup over an ordered slice; first occurrence wins.
#[derive(Clone, Debug)]
pub(crate) struct NameIndex {
    /// Sorted `(name, position)` pairs with unique names.
    entries: Vec<(&'static str, usize)>,
}

impl NameIndex {
    /// Builds the index from `(name, position)` pairs in declaration order.
    pub(crate) fn from_entries(entries: impl IntoIterator<Item = (&'static str, usize)>) -> Self {
        let mut entries: Vec<(&'static str, usize)> = entries.into_iter().collect();
        // Stable sort preserves declaration order among equal names, so the
        // first declaration wins when duplicates are present.
        entries.sort_by(|left, right| left.0.cmp(right.0));
        let mut unique: Vec<(&'static str, usize)> = Vec::with_capacity(entries.len());
        for entry in entries {
            if unique.last().is_none_or(|last| last.0 != entry.0) {
                unique.push(entry);
            }
        }
        Self { entries: unique }
    }

    /// Position registered under `name`, if any.
    pub(crate) fn get(&self, name: &str) -> Option<usize> {
        self.entries
            .binary_search_by(|entry| entry.0.cmp(name))
            .ok()
            .map(|found| self.entries[found].1)
    }

    /// Unique names in sorted order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &'static str> {
        self.entries.iter().map(|entry| entry.0)
    }
}

#[cfg(test)]
mod tests {
    use super::NameIndex;

    #[test]
    fn first_occurrence_wins_for_duplicate_names() {
        let index = NameIndex::from_entries([("b", 0), ("a", 1), ("b", 2), ("a", 3)]);
        assert_eq!(index.get("a"), Some(1));
        assert_eq!(index.get("b"), Some(0));
        assert_eq!(index.get("missing"), None);
    }

    #[test]
    fn keys_are_sorted_and_unique() {
        let index = NameIndex::from_entries([("b", 0), ("a", 1), ("b", 2)]);
        let keys: Vec<&str> = index.keys().collect();
        assert_eq!(keys, ["a", "b"]);
    }
}
