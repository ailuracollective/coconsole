//! Macro-emitted trait bindings and constructor-failure capture.
//!
//! [`GeneratedBinding`] carries the alias declaration and erased resolvers
//! emitted for a trait binding; [`ConstructorFailure`] preserves constructor
//! errors across the erased binding boundary.

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::error::Error;
use std::fmt;

use crate::descriptor::ConstructorMode;
use crate::erased_error::GENERIC_CONSTRUCTOR_MESSAGE;
use crate::registry::errors::ResolveError;

/// Constructor failure with its original error retained behind a trait object.
///
/// `Send + Sync` captures stay inspectable as a source after erasure;
/// other forms keep only their message (see [`crate::ErasedConstructorError`]).
pub struct ConstructorFailure(ConstructorFailureInner);

enum ConstructorFailureInner {
    /// `Send + Sync` box: remains a source after erasure.
    SendSync(Box<dyn Error + Send + Sync>),
    /// Plain box: message only after erasure.
    Plain(Box<dyn Error>),
}

impl ConstructorFailure {
    /// Captures the error in `Send + Sync` form, retaining it as a source.
    pub(crate) fn from_send_sync(error: Box<dyn Error + Send + Sync>) -> Self {
        Self(ConstructorFailureInner::SendSync(error))
    }

    /// Captures a plain (possibly non-`Send`) error; only its message survives erasure.
    pub(crate) fn from_plain(error: Box<dyn Error>) -> Self {
        Self(ConstructorFailureInner::Plain(error))
    }

    /// Consumes the failure for erasure: the retained `Send + Sync`
    /// source, or its formatted message when only a plain error was
    /// captured. Formatting happens only on the message-only path,
    /// never for a source that will be retained separately.
    pub(crate) fn into_erased(self) -> Result<Box<dyn Error + Send + Sync>, String> {
        match self.0 {
            ConstructorFailureInner::SendSync(error) => Ok(error),
            ConstructorFailureInner::Plain(error) => {
                Err(format!("{}", Self(ConstructorFailureInner::Plain(error))))
            }
        }
    }

    /// A generic constructor failure with no retained error.
    fn generic() -> Self {
        Self::from_plain(Box::new(std::io::Error::other(GENERIC_CONSTRUCTOR_MESSAGE)))
    }

    fn as_error(&self) -> &(dyn Error + 'static) {
        match &self.0 {
            ConstructorFailureInner::SendSync(error) => error.as_ref(),
            ConstructorFailureInner::Plain(error) => error.as_ref(),
        }
    }
}

impl fmt::Debug for ConstructorFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ConstructorFailure({:?})", self.as_error())
    }
}

impl fmt::Display for ConstructorFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_error(), formatter)
    }
}

impl Error for ConstructorFailure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.as_error())
    }
}

/// A constructor error awaiting capture as a [`ConstructorFailure`].
///
/// Generated binding resolvers wrap the concrete error in this value at
/// a concrete call site and call `capture_constructor_failure`.
/// Resolution selects the strongest available capture: the by-value
/// [`CaptureConstructorFailure`] method stores errors that convert into
/// `Box<dyn Error + Send + Sync>` in that form, and the inherent method
/// below stores any other error that converts into `Box<dyn Error>`
/// as-is, so trait bindings keep accepting every error type they
/// accepted. Errors converting into neither form do not compile
/// at the binding declaration.
#[doc(hidden)]
pub struct ConstructorFailureValue<E>(Cell<Option<E>>);

impl<E> ConstructorFailureValue<E> {
    /// Wraps a constructor error for capture as a [`ConstructorFailure`].
    #[doc(hidden)]
    pub fn new(error: E) -> Self {
        Self(Cell::new(Some(error)))
    }
}

impl<E: Into<Box<dyn Error>>> ConstructorFailureValue<E> {
    /// Captures the wrapped error as a plain boxed standard error.
    #[doc(hidden)]
    pub fn capture_constructor_failure(&self) -> ConstructorFailure {
        match self.0.take() {
            Some(error) => ConstructorFailure::from_plain(error.into()),
            None => ConstructorFailure::generic(),
        }
    }
}

/// Captures a constructor error that converts into
/// `Box<dyn Error + Send + Sync>` as a [`ConstructorFailure`].
#[doc(hidden)]
pub trait CaptureConstructorFailure {
    /// Captures the wrapped error, preserving its `Send + Sync` form.
    fn capture_constructor_failure(self) -> ConstructorFailure;
}

impl<E: Into<Box<dyn Error + Send + Sync>>> CaptureConstructorFailure
    for ConstructorFailureValue<E>
{
    fn capture_constructor_failure(self) -> ConstructorFailure {
        match self.0.into_inner() {
            Some(error) => ConstructorFailure::from_send_sync(error.into()),
            None => ConstructorFailure::generic(),
        }
    }
}

/// Trait bindings share the same error variants as concrete resolutions.
pub type TraitResolveError = ResolveError<ConstructorFailure>;

/// Erased resolver placeholder for bindings without a resolver of this mode.
#[doc(hidden)]
pub fn erase_binding_none() -> Box<dyn Any + Send + Sync> {
    Box::new(()) as Box<dyn Any + Send + Sync>
}

/// Macro-emitted trait alias declaration carried by a descriptor.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct GeneratedBinding {
    /// Trait or alias key this binding answers to.
    pub(crate) name: &'static str,
    /// Concrete service the binding resolves to.
    pub(crate) target: &'static str,
    /// Type identity of the trait view.
    pub(crate) type_id: TypeId,
    /// Resolution mode of the targeted concrete service.
    mode: ConstructorMode,
    /// Runs the stored sync resolver into a boxed payload.
    pub(crate) erase: fn() -> Box<dyn Any + Send + Sync>,
    /// Runs the stored async resolver into a boxed payload.
    pub(crate) erase_async: fn() -> Box<dyn Any + Send + Sync>,
}

impl GeneratedBinding {
    /// Trait or alias key this binding answers to.
    pub(crate) const fn name(&self) -> &'static str {
        self.name
    }

    /// Concrete service the binding resolves to.
    pub(crate) const fn target(&self) -> &'static str {
        self.target
    }

    /// Type identity of the trait view.
    pub(crate) const fn type_id(&self) -> TypeId {
        self.type_id
    }

    /// Resolution mode of the targeted concrete service.
    pub(crate) const fn constructor_mode(&self) -> ConstructorMode {
        self.mode
    }
}

/// ABI for generated registrations only; not a user-defined factory protocol.
#[doc(hidden)]
pub const fn generated_binding(
    name: &'static str,
    target: &'static str,
    type_id: TypeId,
    erase: fn() -> Box<dyn Any + Send + Sync>,
) -> GeneratedBinding {
    generated_binding_with_async(
        name,
        target,
        type_id,
        ConstructorMode::Sync,
        erase,
        erase_binding_none,
    )
}

/// ABI for generated registrations carrying both resolution modes; not a
/// user-defined factory protocol.
#[doc(hidden)]
pub const fn generated_binding_with_async(
    name: &'static str,
    target: &'static str,
    type_id: TypeId,
    mode: ConstructorMode,
    erase: fn() -> Box<dyn Any + Send + Sync>,
    erase_async: fn() -> Box<dyn Any + Send + Sync>,
) -> GeneratedBinding {
    GeneratedBinding {
        name,
        target,
        type_id,
        mode,
        erase,
        erase_async,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_failure_preserves_message_source_and_send_sync_form() {
        let send_sync = ConstructorFailure::from_send_sync(Box::new(std::io::Error::other("boom")));
        assert_eq!(format!("{send_sync}"), "boom");
        let debug = format!("{send_sync:?}");
        assert!(debug.contains("ConstructorFailure"), "{debug}");
        assert!(debug.contains("boom"), "{debug}");
        let source = <ConstructorFailure as std::error::Error>::source(&send_sync)
            .expect("send-sync source retained");
        assert_eq!(format!("{source}"), "boom");
        let boxed = send_sync.into_erased().expect("send-sync form converts");
        assert_eq!(boxed.to_string(), "boom");

        let plain = ConstructorFailure::from_plain(Box::new(std::io::Error::other("plain")));
        assert_eq!(format!("{plain}"), "plain");
        let source = <ConstructorFailure as std::error::Error>::source(&plain)
            .expect("plain source retained");
        assert_eq!(format!("{source}"), "plain");
        assert_eq!(plain.into_erased().unwrap_err(), "plain");
    }

    #[test]
    fn generated_binding_exposes_metadata_fields() {
        let binding = generated_binding("reader", "svc", TypeId::of::<u32>(), erase_binding_none);
        assert_eq!(binding.name(), "reader");
        assert_eq!(binding.target(), "svc");
        assert_eq!(binding.type_id(), TypeId::of::<u32>());
        assert_eq!(binding.constructor_mode(), ConstructorMode::Sync);
    }
}
