//! Constructor contracts shared by the registry: typed/erased constructor
//! invocation traits and the generated typed invoker contracts.

use thiserror::Error;

use crate::binding::ConstructorFailure;
use crate::erased_error::ErasedConstructorError;
use crate::invocation::BoxFuture;
use crate::registry::frozen::Registry;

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

macro_rules! sync_constructor_impls {
    (plain, ($($arg:tt)*), $param:ident, ($($call:tt)*)) => {
        impl<T> SyncTransientConstructor<T> for fn($($arg)*) -> T {
            type Error = core::convert::Infallible;

            fn call(&self, $param: &Registry) -> Result<T, Self::Error> {
                Ok((*self)($($call)*))
            }
        }
    };
    (result, ($($arg:tt)*), $param:ident, ($($call:tt)*)) => {
        impl<T, E> SyncTransientConstructor<T> for fn($($arg)*) -> Result<T, E> {
            type Error = E;

            fn call(&self, $param: &Registry) -> Result<T, Self::Error> {
                (*self)($($call)*)
            }
        }
    };
}

sync_constructor_impls!(plain, (), _services, ());
sync_constructor_impls!(result, (), _services, ());
sync_constructor_impls!(plain, (&Registry), services, (services));
sync_constructor_impls!(result, (&Registry), services, (services));

/// Calls an asynchronous constructor and returns its owned output when polled.
pub trait AsyncTransientConstructor<T> {
    /// The constructor failure type.
    type Error;

    /// Invokes the constructor, resolving declared dependencies through `services`.
    fn call<'a>(&'a self, services: &'a Registry) -> BoxFuture<'a, Result<T, Self::Error>>;

    /// Maps a failure to its resolution error (default: `Constructor`).
    fn into_resolve_error(error: Self::Error) -> ResolveError<Self::Error> {
        ResolveError::Constructor(error)
    }
}

macro_rules! async_constructor_impls {
    (plain, ($($arg:tt)*), $param:ident, ($($call:tt)*)) => {
        impl<T> AsyncTransientConstructor<T> for fn($($arg)*) -> T
        where
            T: Send + 'static,
        {
            type Error = core::convert::Infallible;
            fn call<'a>(&'a self, $param: &'a Registry) -> BoxFuture<'a, Result<T, Self::Error>> {
                // Invoke inside the async block: a future dropped without polling
                // must not have run the constructor.
                Box::pin(async move { Ok(self($($call)*)) })
            }
        }
    };
    (result, ($($arg:tt)*), $param:ident, ($($call:tt)*)) => {
        impl<T, E> AsyncTransientConstructor<T> for fn($($arg)*) -> Result<T, E>
        where
            T: Send + 'static,
        {
            type Error = E;
            fn call<'a>(&'a self, $param: &'a Registry) -> BoxFuture<'a, Result<T, Self::Error>> {
                // Invoke inside the async block: the future captures only the
                // function pointer, so a non-`Send` error type stays usable.
                Box::pin(async move { self($($call)*) })
            }
        }
    };
}

async_constructor_impls!(plain, (), _s, ());
async_constructor_impls!(result, (), _s, ());
async_constructor_impls!(plain, (&Registry), s, (s));
async_constructor_impls!(result, (&Registry), s, (s));

/// Failure of a generated typed service invocation: dependency resolution
/// kept distinct from the constructor's own error, mirroring erased semantics.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum TypedInvokeError<E> {
    /// A declared dependency failed to resolve. The key names the failing
    /// dependency as declared by the constructor parameter; the carried
    /// error is that resolution failure with its constructor errors erased
    /// (preserving their sources where the error type supports it),
    /// matching what erased resolution reports for the same failure.
    #[error("dependency '{0}': {1}")]
    Dependency(&'static str, #[source] ResolveError<ErasedConstructorError>),
    /// The constructor ran and returned its own error.
    #[error("{0}")]
    Constructor(#[source] E),
}

/// Erases a trait dependency failure's constructor errors, keeping the
/// requested service's own error concrete (see [`ErasedConstructorError`]).
#[doc(hidden)]
pub fn erase_trait_resolution_error(
    error: ResolveError<ConstructorFailure>,
) -> ResolveError<ErasedConstructorError> {
    error.map_constructor(ErasedConstructorError::from_constructor_failure)
}

/// Maps a typed invocation failure to the resolution error shape both
/// trait implementations report.
fn typed_into_resolve_error<E>(error: TypedInvokeError<E>) -> ResolveError<TypedInvokeError<E>> {
    match error {
        TypedInvokeError::Dependency(name, error) => {
            ResolveError::Dependency(TypedInvokeError::Dependency(name, error))
        }
        TypedInvokeError::Constructor(error) => {
            ResolveError::Constructor(TypedInvokeError::Constructor(error))
        }
    }
}

/// Typed invocation contract emitted for a dependent synchronous constructor.
///
/// The wrapped function resolves the declared dependencies through the
/// frozen registry and returns the constructor's output or a
/// [`TypedInvokeError`]; resolution failures never panic. This is the typed
/// counterpart of [`crate::__macro_support::ErasedServiceInvoker`]: it lets
/// consumers resolve a dependent service while keeping the constructor's
/// concrete error type.
#[doc(hidden)]
pub struct TypedServiceInvoker<T, E>(pub fn(&Registry) -> Result<T, TypedInvokeError<E>>);

// Manual `Clone`/`Copy`/`PartialEq`/`Eq`: the wrapped function pointer has
// these traits without bounds on `T` or `E`, and descriptors inherit the
// conditional implementations from the invocation type. Deriving would
// impose `T`/`E` bounds the fn-pointer contract never had.
macro_rules! invoker_fn_traits {
    ($name:ident) => {
        #[allow(clippy::non_canonical_clone_impl)]
        impl<T, E> Clone for $name<T, E> {
            fn clone(&self) -> Self {
                Self(self.0)
            }
        }

        impl<T, E> Copy for $name<T, E> {}

        impl<T, E> PartialEq for $name<T, E> {
            fn eq(&self, other: &Self) -> bool {
                ::std::ptr::fn_addr_eq(self.0, other.0)
            }
        }

        impl<T, E> Eq for $name<T, E> {}
    };
}

invoker_fn_traits!(TypedServiceInvoker);

impl<T, E> core::fmt::Debug for TypedServiceInvoker<T, E> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_tuple("TypedServiceInvoker")
            .field(&self.0)
            .finish()
    }
}

/// Typed invocation contract emitted for an asynchronous service constructor.
///
/// The wrapped function resolves the declared dependencies through the
/// frozen registry when polled and returns the constructor's output or a
/// [`TypedInvokeError`]; polling it adds no blocking wait for async
/// singleton coordination. This is the asynchronous
/// counterpart of [`TypedServiceInvoker`]: it lets consumers resolve an
/// async service while keeping the constructor's concrete error type.
type TypedAsyncFuture<'a, T, E> = BoxFuture<'a, Result<T, TypedInvokeError<E>>>;

/// Asynchronous counterpart of [`TypedServiceInvoker`].
#[doc(hidden)]
pub struct TypedAsyncServiceInvoker<T, E>(
    pub for<'a> fn(&'a Registry) -> TypedAsyncFuture<'a, T, E>,
);

invoker_fn_traits!(TypedAsyncServiceInvoker);

impl<T, E> core::fmt::Debug for TypedAsyncServiceInvoker<T, E> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_tuple("TypedAsyncServiceInvoker").finish()
    }
}

impl<T, E> AsyncTransientConstructor<T> for TypedAsyncServiceInvoker<T, E> {
    type Error = TypedInvokeError<E>;

    fn call<'a>(&'a self, services: &'a Registry) -> TypedAsyncFuture<'a, T, E> {
        (self.0)(services)
    }

    fn into_resolve_error(error: Self::Error) -> ResolveError<Self::Error> {
        typed_into_resolve_error(error)
    }
}

impl<T, E> SyncTransientConstructor<T> for TypedServiceInvoker<T, E> {
    type Error = TypedInvokeError<E>;

    fn call(&self, services: &Registry) -> Result<T, Self::Error> {
        (self.0)(services)
    }

    fn into_resolve_error(error: Self::Error) -> ResolveError<Self::Error> {
        typed_into_resolve_error(error)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;
    use std::future::Future;
    use std::pin::Pin;

    use crate::registry::errors::RegistryError;

    use super::*;

    fn invoke_one(_services: &Registry) -> Result<u32, TypedInvokeError<std::io::Error>> {
        Ok(1)
    }

    fn invoke_two(_services: &Registry) -> Result<u32, TypedInvokeError<std::io::Error>> {
        Ok(2)
    }

    #[test]
    fn async_transient_constructor_runs_only_when_polled() {
        use std::collections::BTreeMap;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static CALLS: AtomicUsize = AtomicUsize::new(0);
        fn construct() -> u8 {
            CALLS.fetch_add(1, Ordering::SeqCst);
            7
        }

        let registry =
            Registry::new(Vec::new(), BTreeMap::new(), BTreeMap::new()).expect("empty registry");
        let constructor: fn() -> u8 = construct;
        let future = AsyncTransientConstructor::call(&constructor, &registry);
        assert_eq!(
            CALLS.load(Ordering::SeqCst),
            0,
            "not invoked before polling"
        );
        drop(future);
        assert_eq!(
            CALLS.load(Ordering::SeqCst),
            0,
            "a dropped future runs nothing"
        );

        let future = AsyncTransientConstructor::call(&constructor, &registry);
        assert_eq!(crate::test_support::complete(future), Ok(7));
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn typed_invoke_error_display_and_source() {
        let constructor = TypedInvokeError::Constructor(std::io::Error::other("boom"));
        assert_eq!(format!("{constructor}"), "boom");
        let source = constructor.source().expect("constructor source");
        assert_eq!(format!("{source}"), "boom");

        let dependency = TypedInvokeError::<std::io::Error>::Dependency(
            "dep",
            ResolveError::Structural(RegistryError::Missing { name: "dep" }),
        );
        assert!(format!("{dependency}").contains("dep"));
        assert!(dependency.source().is_some());
    }

    #[test]
    fn typed_invokers_compare_by_function_identity_and_debug() {
        let a = TypedServiceInvoker::<u32, std::io::Error>(invoke_one);
        let a2 = TypedServiceInvoker::<u32, std::io::Error>(invoke_one);
        let b = TypedServiceInvoker::<u32, std::io::Error>(invoke_two);
        assert_eq!(a, a2);
        assert_ne!(a, b);
        assert!(format!("{a:?}").contains("TypedServiceInvoker"), "{a:?}");

        fn invoke_async_one<'a>(
            _services: &'a Registry,
        ) -> Pin<Box<dyn Future<Output = Result<u32, TypedInvokeError<std::io::Error>>> + Send + 'a>>
        {
            Box::pin(async move { Ok(1) })
        }
        fn invoke_async_two<'a>(
            _services: &'a Registry,
        ) -> Pin<Box<dyn Future<Output = Result<u32, TypedInvokeError<std::io::Error>>> + Send + 'a>>
        {
            Box::pin(async move { Ok(2) })
        }
        let x = TypedAsyncServiceInvoker::<u32, std::io::Error>(invoke_async_one);
        let x2 = TypedAsyncServiceInvoker::<u32, std::io::Error>(invoke_async_one);
        let y = TypedAsyncServiceInvoker::<u32, std::io::Error>(invoke_async_two);
        assert_eq!(x, x2);
        assert_ne!(x, y);
        assert!(format!("{x:?}").contains("TypedAsyncServiceInvoker"));
    }
}
