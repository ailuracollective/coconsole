//! Per-instance call recording without process-global state.

use std::sync::{Arc, Mutex};

/// A cloneable event recorder owned by a test or fixture.
///
/// Clones share the same recording, so a test keeps one handle while the
/// handler, hook or middleware records through another.
#[derive(Clone, Default)]
pub struct Recorder {
    events: Arc<Mutex<Vec<String>>>,
}

impl Recorder {
    /// Creates an empty recorder.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.events
            .lock()
            .expect("test recorder mutex poisoned by a panicked recorder")
    }

    /// Appends one event.
    pub fn record(&self, event: impl Into<String>) {
        self.lock().push(event.into());
    }

    /// Returns a snapshot of the recorded events.
    pub fn events(&self) -> Vec<String> {
        self.lock().clone()
    }

    /// Removes all recorded events.
    pub fn clear(&self) {
        self.lock().clear();
    }

    /// Asserts the recorder contains exactly the expected events in order.
    #[track_caller]
    pub fn assert_events<I, S>(&self, expected: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let expected: Vec<String> = expected
            .into_iter()
            .map(|event| event.as_ref().to_owned())
            .collect();
        let actual = self.events();
        assert_eq!(actual, expected, "unexpected recorded events");
    }
}
