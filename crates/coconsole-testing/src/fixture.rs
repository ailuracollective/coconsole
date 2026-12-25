//! Reusable, globally nameable fixtures.

/// A reusable fixture factory that can live in a `static`.
///
/// `get` always builds a fresh value, so storing a fixture in a `static`
/// does not share mutable application state between tests.
pub struct TestFixture<T> {
    build: fn() -> T,
}

impl<T> TestFixture<T> {
    /// Creates a fixture from a factory function.
    ///
    /// The factory can be a non-capturing closure or a function item, and
    /// this constructor is `const`, so the fixture can be a `static`.
    pub const fn new(build: fn() -> T) -> Self {
        Self { build }
    }

    /// Builds a fresh value from the fixture factory.
    pub fn get(&self) -> T {
        (self.build)()
    }
}
