//! Erased constructor error type.

use std::sync::Arc;

/// Constructor failure carried across erased resolution.
///
/// The rendered message matches the concrete error's. When the error
/// converts into `Box<dyn std::error::Error + Send + Sync>`, the original
/// error is retained as [`source`](std::error::Error::source) behind an
/// `Arc` (keeping this error `Send + Sync` and cheaply `Clone`); other
/// payloads keep only their text — the generic "constructor returned an
/// error" when there is no `Display` — and report no source. Typed
/// resolution preserves the concrete error type unchanged.
#[derive(Clone)]
pub struct ErasedConstructorError {
    /// Rendered message, identical to the concrete error's.
    pub(super) message: String,
    /// Original error retained when it converted to a `Send + Sync` box.
    pub(super) source: Option<Arc<dyn std::error::Error + Send + Sync>>,
    /// Source-chain messages captured at construction (source may be gone).
    pub(super) source_messages: Vec<String>,
}

impl core::fmt::Debug for ErasedConstructorError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(self, formatter)
    }
}

impl PartialEq for ErasedConstructorError {
    fn eq(&self, other: &Self) -> bool {
        self.message == other.message && self.source_messages == other.source_messages
    }
}

impl Eq for ErasedConstructorError {}

// Manual `Display`/`Error`: `source()` must return the retained concrete
// error (downcastable by consumers), which a derived `#[source]` on
// `Option<Arc<dyn Error>>` does not preserve.
impl core::fmt::Display for ErasedConstructorError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ErasedConstructorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| &**source as &(dyn std::error::Error + 'static))
    }
}
