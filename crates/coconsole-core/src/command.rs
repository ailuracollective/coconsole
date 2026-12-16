//! Parser-neutral command contracts.
//!
//! These types preserve static declaration information and keep typed invoker
//! construction separate from parsing, execution, I/O and registration.

use crate::capability::Availability;

/// Execution mode represented at the typed boundary.
///
/// This distinguishes synchronous and asynchronous execution contracts without
/// selecting a runner or requiring an async runtime.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ExecutionMode {
    /// Synchronous execution: the handler runs directly and produces a value.
    Sync,
    /// Asynchronous execution: the handler produces a future.
    Async,
}

impl ExecutionMode {
    /// Availability of asynchronous execution for an invocation selected
    /// on this path: available exactly on the asynchronous path.
    ///
    /// This is the single source for the mode-to-capability rule that
    /// invocation contexts snapshot at dispatch.
    pub const fn async_availability(self) -> Availability {
        match self {
            ExecutionMode::Sync => Availability::Unavailable,
            ExecutionMode::Async => Availability::Available,
        }
    }
}

/// Static declaration information for a command.
///
/// The metadata type is caller-owned; this contract preserves the declaration
/// metadata without fixing its concrete type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandDeclaration<M> {
    /// The author-declared metadata payload.
    meta: M,
}

impl<M> CommandDeclaration<M> {
    /// Wraps static declaration metadata.
    pub const fn new(meta: M) -> Self {
        Self { meta }
    }

    /// The preserved declaration metadata.
    pub const fn meta(&self) -> &M {
        &self.meta
    }
}

/// A typed synchronous command invoker.
///
/// Construction is separate from parsing, execution, I/O and registration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyncInvoker<H> {
    /// The synchronous handler function.
    handler: H,
}

impl<H> SyncInvoker<H> {
    /// Wraps a typed synchronous handler.
    pub const fn new(handler: H) -> Self {
        Self { handler }
    }

    /// The typed synchronous handler.
    pub const fn handler(&self) -> &H {
        &self.handler
    }

    /// The execution mode represented by this invoker.
    pub const fn execution_mode(&self) -> ExecutionMode {
        ExecutionMode::Sync
    }
}

/// A typed asynchronous command invoker.
///
/// Construction is separate from parsing, execution, I/O and registration.
/// The handler may return a future; this contract does not poll it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AsyncInvoker<H> {
    /// The asynchronous handler function.
    handler: H,
}

impl<H> AsyncInvoker<H> {
    /// Wraps a typed asynchronous handler.
    pub const fn new(handler: H) -> Self {
        Self { handler }
    }

    /// The typed asynchronous handler.
    pub const fn handler(&self) -> &H {
        &self.handler
    }

    /// The execution mode represented by this invoker.
    pub const fn execution_mode(&self) -> ExecutionMode {
        ExecutionMode::Async
    }
}

/// A typed command invoker: synchronous or asynchronous.
///
/// The variant carries the mode; this contract does not select a
/// runner or poll asynchronous handlers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Invoker<H> {
    /// The synchronous handler function.
    Sync(SyncInvoker<H>),
    /// The asynchronous handler function.
    Async(AsyncInvoker<H>),
}

impl<H> Invoker<H> {
    /// The execution mode represented by this invoker.
    pub const fn execution_mode(&self) -> ExecutionMode {
        match self {
            Self::Sync(_) => ExecutionMode::Sync,
            Self::Async(_) => ExecutionMode::Async,
        }
    }

    /// The synchronous invoker, when this invoker is synchronous.
    pub const fn sync_invoker(&self) -> Option<&SyncInvoker<H>> {
        match self {
            Self::Sync(invoker) => Some(invoker),
            Self::Async(_) => None,
        }
    }

    /// The asynchronous invoker, when this invoker is asynchronous.
    pub const fn async_invoker(&self) -> Option<&AsyncInvoker<H>> {
        match self {
            Self::Sync(_) => None,
            Self::Async(invoker) => Some(invoker),
        }
    }
}

/// A command contract: static declaration plus typed invoker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Command<M, H> {
    /// The command declaration (metadata).
    declaration: CommandDeclaration<M>,
    /// The typed invoker for the handler.
    invoker: Invoker<H>,
}

impl<M, H> Command<M, H> {
    /// Creates a command from declaration metadata and a typed invoker.
    pub const fn new(declaration: CommandDeclaration<M>, invoker: Invoker<H>) -> Self {
        Self {
            declaration,
            invoker,
        }
    }

    /// The static declaration information.
    pub const fn declaration(&self) -> &CommandDeclaration<M> {
        &self.declaration
    }

    /// The typed invoker.
    pub const fn invoker(&self) -> &Invoker<H> {
        &self.invoker
    }

    /// The execution mode represented by this command contract.
    pub const fn execution_mode(&self) -> ExecutionMode {
        self.invoker.execution_mode()
    }
}

#[cfg(test)]
mod tests {
    use super::{AsyncInvoker, Command, CommandDeclaration, ExecutionMode, Invoker, SyncInvoker};
    use core::future::{Future, Ready, ready};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct Meta {
        name: &'static str,
    }

    fn greet(name: &str) -> String {
        format!("Hello, {name}!")
    }

    fn greet_async(name: &str) -> Ready<String> {
        ready(format!("Hello, {name}!"))
    }

    #[test]
    fn sync_command_constructs_statically_and_preserves_declaration() {
        static DECLARATION: CommandDeclaration<Meta> =
            CommandDeclaration::new(Meta { name: "greet" });
        static COMMAND: Command<Meta, fn(&str) -> String> =
            Command::new(DECLARATION, Invoker::Sync(SyncInvoker::new(greet)));

        assert_eq!(COMMAND.declaration().meta().name, "greet");
        assert_eq!(COMMAND.execution_mode(), ExecutionMode::Sync);
        let Invoker::Sync(invoker) = COMMAND.invoker() else {
            panic!("expected synchronous invoker");
        };
        assert_eq!((invoker.handler())("World"), "Hello, World!");
    }

    #[test]
    fn async_command_constructs_statically_and_keeps_future_unpolled() {
        static DECLARATION: CommandDeclaration<Meta> =
            CommandDeclaration::new(Meta { name: "greet" });
        static COMMAND: Command<Meta, fn(&str) -> Ready<String>> =
            Command::new(DECLARATION, Invoker::Async(AsyncInvoker::new(greet_async)));

        assert_eq!(COMMAND.declaration().meta().name, "greet");
        assert_eq!(COMMAND.execution_mode(), ExecutionMode::Async);
        let Invoker::Async(invoker) = COMMAND.invoker() else {
            panic!("expected asynchronous invoker");
        };
        let future = (invoker.handler())("World");
        fn assert_future<F: Future<Output = String>>(_: &F) {}
        assert_future(&future);
        drop(future);
    }
}
