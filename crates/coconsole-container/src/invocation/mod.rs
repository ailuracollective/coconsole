//! Typed invocation contract for generated dependent service constructors.

mod contract;
mod erased;
mod typed;

pub use contract::Invocation;
pub use erased::{
    ErasedAsyncFuture, ErasedAsyncServiceInvoker, ErasedInvokeError, ErasedServiceInvoker,
};
pub use typed::{
    TypedAsyncServiceInvoker, TypedInvokeError, TypedServiceInvoker, erase_trait_resolution_error,
};
