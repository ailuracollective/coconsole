//! Constructor contracts shared by the registry.

use std::future::Future;
use std::pin::Pin;

use crate::registry::Registry;

use super::errors::ResolveError;

/// Calls a synchronous constructor and returns its owned output.
pub trait SyncTransientConstructor<T> {
    /// The constructor failure type.
    type Error;

    /// Invokes the constructor, resolving declared dependencies through `services`.
    fn call(&self, services: &Registry) -> Result<T, Self::Error>;

    /// Maps a failure to its resolution error (default: `Constructor`).
    fn into_resolve_error(error: Self::Error) -> ResolveError<Self::Error> {
        ResolveError::Constructor(error)
    }
}

impl<T> SyncTransientConstructor<T> for fn() -> T {
    type Error = core::convert::Infallible;

    fn call(&self, _services: &Registry) -> Result<T, Self::Error> {
        Ok((*self)())
    }
}

impl<T, E> SyncTransientConstructor<T> for fn() -> Result<T, E> {
    type Error = E;

    fn call(&self, _services: &Registry) -> Result<T, Self::Error> {
        (*self)()
    }
}

impl<T> SyncTransientConstructor<T> for fn(&Registry) -> T {
    type Error = core::convert::Infallible;

    fn call(&self, services: &Registry) -> Result<T, Self::Error> {
        Ok((*self)(services))
    }
}

impl<T, E> SyncTransientConstructor<T> for fn(&Registry) -> Result<T, E> {
    type Error = E;

    fn call(&self, services: &Registry) -> Result<T, Self::Error> {
        (*self)(services)
    }
}

/// Calls an asynchronous constructor and returns its owned output when polled.
pub trait AsyncTransientConstructor<T> {
    /// The constructor failure type.
    type Error;

    /// Invokes the constructor, resolving declared dependencies through `services`.
    fn call<'a>(
        &'a self,
        services: &'a Registry,
    ) -> Pin<Box<dyn Future<Output = Result<T, Self::Error>> + Send + 'a>>;

    /// Maps a failure to its resolution error (default: `Constructor`).
    fn into_resolve_error(error: Self::Error) -> ResolveError<Self::Error> {
        ResolveError::Constructor(error)
    }
}

impl<T> AsyncTransientConstructor<T> for fn() -> T
where
    T: Send + 'static,
{
    type Error = core::convert::Infallible;
    fn call<'a>(
        &'a self,
        _s: &'a Registry,
    ) -> Pin<Box<dyn Future<Output = Result<T, Self::Error>> + Send + 'a>> {
        let v = self();
        Box::pin(async move { Ok(v) })
    }
}

impl<T, E> AsyncTransientConstructor<T> for fn() -> Result<T, E>
where
    T: Send + 'static,
{
    type Error = E;
    fn call<'a>(
        &'a self,
        _s: &'a Registry,
    ) -> Pin<Box<dyn Future<Output = Result<T, Self::Error>> + Send + 'a>> {
        // Invoke inside the async block: the future captures only the
        // function pointer, so a non-`Send` error type stays usable.
        Box::pin(async move { self() })
    }
}

impl<T> AsyncTransientConstructor<T> for fn(&Registry) -> T
where
    T: Send + 'static,
{
    type Error = core::convert::Infallible;
    fn call<'a>(
        &'a self,
        s: &'a Registry,
    ) -> Pin<Box<dyn Future<Output = Result<T, Self::Error>> + Send + 'a>> {
        let v = self(s);
        Box::pin(async move { Ok(v) })
    }
}

impl<T, E> AsyncTransientConstructor<T> for fn(&Registry) -> Result<T, E>
where
    T: Send + 'static,
{
    type Error = E;
    fn call<'a>(
        &'a self,
        s: &'a Registry,
    ) -> Pin<Box<dyn Future<Output = Result<T, Self::Error>> + Send + 'a>> {
        Box::pin(async move { self(s) })
    }
}
