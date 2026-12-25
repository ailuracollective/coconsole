/// In-memory notes shared by every command in the process.
#[derive(Debug, Default)]
pub struct Store {
    notes: std::sync::Mutex<Vec<String>>,
}

impl Store {
    /// Records one note.
    pub fn add(&self, note: String) {
        self.notes().push(note);
    }

    /// Number of recorded notes.
    pub fn count(&self) -> usize {
        self.notes().len()
    }

    /// The notes, recovered from a poisoned lock: a panicked command must
    /// not take the store down with it.
    fn notes(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.notes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Builds the note store.
#[singleton]
pub fn store() -> Store {
    Store::default()
}
