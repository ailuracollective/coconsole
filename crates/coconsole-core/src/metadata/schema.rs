/// Independent version for machine-readable metadata/schema contracts.
///
/// This is not coupled to crate or workspace release versions.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SchemaVersion(u16);

impl SchemaVersion {
    /// Creates a machine-schema version.
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    /// The numeric version value.
    pub const fn get(self) -> u16 {
        self.0
    }
}
