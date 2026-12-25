//! Erased constructor error capture.
//!
//! [`ErasedConstructorError`] is the failure erased resolution reports:
//! generated erased invokers capture concrete constructor errors through
//! [`ErasedErrorValue`], dependency failures through
//! [`erase_dependency_error`], and the registry converts each boxed
//! payload back into this type preserving the original error as its
//! source where the error type supports it.

use std::sync::Arc;

use thiserror::Error;

use crate::binding::ConstructorFailure;
use crate::registry::errors::ResolveError;

/// Fallback message when a constructor error carries no usable text.
pub(crate) const GENERIC_CONSTRUCTOR_MESSAGE: &str = "constructor returned an error";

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
    message: String,
    /// Original error retained when it converted to a `Send + Sync` box.
    source: Option<Arc<dyn std::error::Error + Send + Sync>>,
    /// Source-chain messages captured at construction (source may be gone).
    source_messages: Vec<String>,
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

/// Rendered messages along an error's source chain, outermost first.
fn source_chain_messages(source: Option<&(dyn std::error::Error + 'static)>) -> Vec<String> {
    let mut messages = Vec::new();
    let mut current = source;
    while let Some(cause) = current {
        messages.push(format!("{cause}"));
        current = cause.source();
    }
    messages
}

impl ErasedConstructorError {
    /// Builds the erased error from a boxed constructor/dependency payload.
    pub(crate) fn new(payload: Box<dyn core::any::Any>) -> Self {
        if let Some(message) = payload.downcast_ref::<String>() {
            return Self::from_message(message.clone());
        }
        if let Some(message) = payload.downcast_ref::<&'static str>() {
            return Self::from_message((*message).to_owned());
        }
        // Sequential downcasts: each `Err` returns the payload for the next
        // candidate, in the original priority order.
        let payload = match payload.downcast::<Self>() {
            Ok(erased) => return *erased,
            Err(payload) => payload,
        };
        let payload = match payload.downcast::<ErasedDependencyFailure>() {
            Ok(wrapper) => return Self::from_source(Box::new(*wrapper)),
            Err(payload) => payload,
        };
        let payload = match payload.downcast::<ConstructorFailure>() {
            Ok(failure) => return Self::from_constructor_failure(*failure),
            Err(payload) => payload,
        };
        let payload = match payload.downcast::<Box<dyn std::error::Error + Send + Sync>>() {
            Ok(error) => return Self::from_source(*error),
            Err(payload) => payload,
        };
        // A constructor may itself return `Box<dyn Error + Send + Sync>` as
        // its error type; the erased invoker boxes that value once more,
        // so unwrap both layers to reach the error.
        let payload = match payload.downcast::<Box<Box<dyn std::error::Error + Send + Sync>>>() {
            Ok(error) => return Self::from_source(**error),
            Err(payload) => payload,
        };
        if let Some(error) = payload.downcast_ref::<Box<dyn std::error::Error>>() {
            return Self::from_message(format!("{error}"));
        }
        if let Some(error) = payload.downcast_ref::<Box<Box<dyn std::error::Error>>>() {
            return Self::from_message(format!("{error}"));
        }
        Self::generic()
    }

    /// Generic fallback when a payload carries no usable message.
    fn generic() -> Self {
        Self::from_message(GENERIC_CONSTRUCTOR_MESSAGE.to_owned())
    }

    /// Message-only erased error (no retained source).
    pub(crate) fn from_message(message: String) -> Self {
        Self {
            message,
            source: None,
            source_messages: Vec::new(),
        }
    }

    /// Erased error retaining the boxed source and its rendered chain.
    pub(crate) fn from_source(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        let source: Arc<dyn std::error::Error + Send + Sync> = Arc::from(source);
        let source_messages = source_chain_messages(Some(&*source));
        // The chain's first entry renders the outermost source — the
        // message — so it is formatted once, not twice.
        let message = source_messages.first().cloned().unwrap_or_default();
        Self {
            message,
            source: Some(source),
            source_messages,
        }
    }

    /// Erased error from a captured constructor failure.
    pub(crate) fn from_constructor_failure(failure: ConstructorFailure) -> Self {
        match failure.into_erased() {
            Ok(source) => Self::from_source(source),
            // The retained error is not `Send + Sync`, so it cannot cross
            // the erased boundary as a source; keep only its message.
            Err(message) => Self::from_message(message),
        }
    }
}

/// Dependency failure carried inside an erased payload; renders as
/// `dependency '<name>': <error>`, matching the typed adapter.
#[derive(Debug, Error)]
#[error("dependency '{name}': {error}")]
pub(super) struct ErasedDependencyFailure {
    /// Failing dependency name.
    name: &'static str,
    /// The resolution failure that reached the dependency.
    #[source]
    error: ResolveError<ErasedConstructorError>,
}

/// Boxes a failed dependency resolution for erased transport, preserving
/// the dependency key and the resolution failure as source.
#[doc(hidden)]
pub fn erase_dependency_error(
    name: &'static str,
    error: ResolveError<ErasedConstructorError>,
) -> Box<dyn core::any::Any> {
    Box::new(ErasedDependencyFailure { name, error })
}

/// Boxes a failure's `Display` message for erased transport (message-only
/// fallback; no source survives).
#[doc(hidden)]
pub fn erase_error<E: core::fmt::Display>(error: E) -> Box<dyn core::any::Any> {
    Box::new(format!("{error}"))
}

/// A constructor error awaiting erased message capture: its `Display`
/// message when available, else a generic message. Neither path requires
/// `Display`/`Error` bounds to compile.
#[doc(hidden)]
pub struct ErasedErrorValue<E>(pub E);

impl<E: core::fmt::Display> ErasedErrorValue<E> {
    /// Captures the `Display` message of the wrapped error as an erased
    /// payload. Inherent methods resolve before the trait fallbacks in
    /// [`EraseErrorPayload`], so an error that is not a preserved
    /// `Error + Send + Sync` falls back to this message-only payload.
    #[doc(hidden)]
    pub fn erase_error_payload(&self) -> Box<dyn core::any::Any> {
        Box::new(format!("{}", self.0))
    }
}

/// Fallback message capture for errors without `Display`.
#[doc(hidden)]
pub trait EraseErrorMessage {
    /// Captures the generic erased payload for the wrapped error.
    fn erase_error_payload(&self) -> Box<dyn core::any::Any> {
        Box::new(GENERIC_CONSTRUCTOR_MESSAGE.to_owned())
    }
}

impl<E> EraseErrorMessage for ErasedErrorValue<E> {}

/// Captures the erased payload of the wrapped constructor error.
///
/// Generated invokers call this at a concrete call site. Capture picks
/// the strongest available form, in order: boxed as
/// `Box<dyn Error + Send + Sync>` (preserving the source chain), else
/// the `Display` message-only payload, else the generic
/// [`EraseErrorMessage`] payload. No `Display`/`Error` bound is ever
/// required to compile.
#[doc(hidden)]
pub trait EraseErrorPayload {
    /// Captures the erased payload of the wrapped error.
    fn erase_error_payload(self) -> Box<dyn core::any::Any>;
}

impl<E: Into<Box<dyn std::error::Error + Send + Sync>>> EraseErrorPayload for ErasedErrorValue<E> {
    fn erase_error_payload(self) -> Box<dyn core::any::Any> {
        let boxed: Box<dyn std::error::Error + Send + Sync> = self.0.into();
        Box::new(boxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoDisplay;

    #[derive(Debug)]
    struct Inner;

    impl core::fmt::Display for Inner {
        fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            formatter.write_str("inner")
        }
    }

    impl std::error::Error for Inner {}

    #[derive(Debug)]
    struct Outer;

    impl core::fmt::Display for Outer {
        fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            formatter.write_str("outer")
        }
    }

    impl std::error::Error for Outer {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            static INNER: Inner = Inner;
            Some(&INNER)
        }
    }

    #[test]
    fn erased_error_value_message_paths_are_exact() {
        let displayed = ErasedErrorValue(std::io::Error::other("boom"));
        assert_eq!(
            displayed
                .erase_error_payload()
                .downcast::<Box<dyn std::error::Error + Send + Sync>>()
                .unwrap()
                .to_string(),
            "boom"
        );

        let nondisplayed = ErasedErrorValue(NoDisplay);
        assert_eq!(
            nondisplayed
                .erase_error_payload()
                .downcast::<String>()
                .unwrap()
                .as_str(),
            "constructor returned an error"
        );

        let erased = ErasedConstructorError::new(Box::new("boom".to_string()));
        assert_eq!(format!("{erased}"), "boom");
        assert_eq!(format!("{erased:?}"), "boom");
    }

    #[test]
    fn source_chain_messages_follow_the_whole_chain() {
        let source: Arc<dyn std::error::Error + Send + Sync> = Arc::new(Outer);
        assert_eq!(
            source_chain_messages(Some(&*source)),
            vec!["outer".to_string(), "inner".to_string()]
        );
        assert!(source_chain_messages(None).is_empty());
    }
}
