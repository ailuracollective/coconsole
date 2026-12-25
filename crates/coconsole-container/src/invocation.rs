//! Invocation contracts: the opaque typed invocation value and the erased
//! invocation error/future boundary.

use std::any::Any;
use std::future::Future;
use std::pin::Pin;

/// Opaque invocation contract carried by a service descriptor.
///
/// Generated code constructs this value; consumers inspect the descriptor
/// without calling it. The wrapped value is intentionally not executable
/// through this contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Invocation<I> {
    /// The opaque generated invocation value.
    inner: I,
}

impl<I> Invocation<I> {
    /// Wraps a generated invocation contract.
    pub const fn new(inner: I) -> Self {
        Self { inner }
    }

    /// Borrows the opaque invocation contract.
    pub const fn as_inner(&self) -> &I {
        &self.inner
    }
}

/// Boxed `Send` future with an erased lifetime: the shared plumbing
/// behind asynchronous invocation contracts.
#[doc(hidden)]
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Boxed future returned by an erased asynchronous invoker. Polling it is
/// the executor's job; sync constructors inside may block the polling thread.
#[doc(hidden)]
pub type ErasedAsyncFuture<'a> = BoxFuture<'a, Result<Box<dyn Any>, ErasedInvokeError>>;

/// Failure mode of an erased invocation.
#[doc(hidden)]
#[non_exhaustive]
pub enum ErasedInvokeError {
    /// The descriptor carries no erased invoker for the requested mode (for
    /// example a descriptor registered without one).
    Unsupported,
    /// A dependency of the requested service failed to resolve. The payload
    /// carries that resolution failure (with the failing dependency key),
    /// kept distinct from the requested constructor's own error.
    Dependency(Box<dyn Any>),
    /// The constructor ran and returned its error. The payload preserves
    /// the error as its source where the error type supports it, and its
    /// message otherwise.
    Constructor(Box<dyn Any>),
}

impl core::fmt::Debug for ErasedInvokeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unsupported => write!(formatter, "Unsupported"),
            Self::Dependency(_) => write!(formatter, "Dependency(..)"),
            Self::Constructor(_) => write!(formatter, "Constructor(..)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erased_invoke_error_debug_names_every_variant() {
        assert_eq!(
            format!("{:?}", ErasedInvokeError::Unsupported),
            "Unsupported"
        );
        assert_eq!(
            format!("{:?}", ErasedInvokeError::Dependency(Box::new(1u32))),
            "Dependency(..)"
        );
        assert_eq!(
            format!("{:?}", ErasedInvokeError::Constructor(Box::new(1u32))),
            "Constructor(..)"
        );
    }
}
