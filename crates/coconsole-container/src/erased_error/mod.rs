//! Erased constructor error capture.
//!
//! [`ErasedConstructorError`] is the failure erased resolution reports:
//! generated erased invokers capture concrete constructor errors through
//! [`ErasedErrorValue`], dependency failures through
//! [`erase_dependency_error`], and the registry converts each boxed
//! payload back into this type preserving the original error as its
//! source where the error type supports it.

mod construct;
mod erase;
mod error;

pub use erase::{
    EraseErrorMessage, EraseErrorPayload, ErasedErrorValue, erase_dependency_error, erase_error,
};
pub use error::ErasedConstructorError;
