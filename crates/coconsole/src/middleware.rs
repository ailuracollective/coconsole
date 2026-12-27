//! Typed middleware around the handler call.
//!
//! Middleware is declared per command (`#[command(middleware = [...])]`) and
//! composes at compile time, so the outcome type stays the handler's own:
//!
//! ```rust
//! # use coconsole::{Next, Outcome};
//! fn logging<T>(next: Next<'_, T>) -> Outcome<T> {
//!     next.run()
//! }
//! ```

use crate::core_contracts::error::CommandError;
use crate::parser::Invocation;
use std::future::Future;
use std::pin::Pin;

/// The result of one invocation at the middleware boundary.
pub type Outcome<T> = Result<T, CommandError>;

/// Boxed asynchronous continuation used by [`AsyncNext`].
pub type AsyncContinuation<'a, T> = Box<
    dyn FnOnce(&Invocation) -> Pin<Box<dyn Future<Output = Outcome<T>> + Send + 'a>> + Send + 'a,
>;

/// One boxed continuation: the rest of the chain for a concrete output.
type Continuation<'a, T> = Box<dyn FnOnce(&Invocation) -> Outcome<T> + 'a>;

/// The rest of the middleware chain, handed to one middleware.
///
/// Constructed by generated code; a middleware reads the invocation through
/// [`path`](Self::path) and [`positionals`](Self::positionals) and continues
/// with [`run`](Self::run).
pub struct Next<'a, T> {
    input: &'a Invocation,
    run: Continuation<'a, T>,
}

impl<'a, T> Next<'a, T> {
    /// Wraps the remaining chain. Generated code only.
    #[doc(hidden)]
    pub fn new(input: &'a Invocation, run: impl FnOnce(&Invocation) -> Outcome<T> + 'a) -> Self {
        Self {
            input,
            run: Box::new(run),
        }
    }

    /// Canonical subcommand segments; empty for a standalone root.
    pub fn path(&self) -> &[String] {
        self.input.path()
    }

    /// Explicit positional values in metadata order.
    pub fn positionals(&self) -> impl Iterator<Item = &str> {
        self.input.positionals()
    }

    /// Runs the rest of the chain.
    pub fn run(self) -> Outcome<T> {
        let Self { input, run } = self;
        run(input)
    }
}

/// The rest of an asynchronous middleware chain, handed to one async
/// middleware. `run` is awaitable because the continuation may await an
/// asynchronous handler.
pub struct AsyncNext<'a, T> {
    input: &'a Invocation,
    run: AsyncContinuation<'a, T>,
}

impl<'a, T> AsyncNext<'a, T> {
    /// Wraps the remaining chain. Generated code only.
    #[doc(hidden)]
    #[allow(clippy::type_complexity)]
    pub fn new(
        input: &'a Invocation,
        run: impl FnOnce(&Invocation) -> Pin<Box<dyn Future<Output = Outcome<T>> + Send + 'a>>
        + Send
        + 'a,
    ) -> Self {
        Self {
            input,
            run: Box::new(run),
        }
    }

    /// Canonical subcommand segments; empty for a standalone root.
    pub fn path(&self) -> &[String] {
        self.input.path()
    }

    /// Explicit positional values in metadata order.
    pub fn positionals(&self) -> impl Iterator<Item = &str> {
        self.input.positionals()
    }

    /// Runs the rest of the chain.
    pub async fn run(self) -> Outcome<T> {
        let Self { input, run } = self;
        run(input).await
    }
}
