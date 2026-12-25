//! Parser-neutral command invoker contracts.
//!
//! These types preserve static declaration information and keep typed invoker
//! construction separate from parsing, execution, I/O and registration.

use crate::capability::Availability;

/// Execution mode represented at the typed boundary.
///
/// This distinguishes synchronous and asynchronous execution contracts without
/// selecting a runner or requiring an async runtime.
#[non_exhaustive]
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

/// A declaration: static metadata payload plus typed invoker, shared by
/// commands and hooks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Declaration<M, H> {
    /// The author-declared metadata payload.
    meta: M,
    /// The typed invoker for the handler.
    invoker: Invoker<H>,
}

impl<M, H> Declaration<M, H> {
    /// Creates a declaration from metadata and a typed invoker.
    pub const fn new(meta: M, invoker: Invoker<H>) -> Self {
        Self { meta, invoker }
    }

    /// The preserved declaration metadata.
    pub const fn meta(&self) -> &M {
        &self.meta
    }

    /// The typed invoker.
    pub const fn invoker(&self) -> &Invoker<H> {
        &self.invoker
    }
}

/// A command contract: static declaration metadata plus typed invoker.
pub type Command<M, H> = Declaration<M, H>;

#[cfg(test)]
mod tests {
    use super::{AsyncInvoker, Command, Invoker, SyncInvoker};
    use crate::core_contracts::metadata::SchemaVersion;
    use crate::core_contracts::metadata::{CommandIdentity, CommandMetadata, CommandName};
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
        static COMMAND: Command<Meta, fn(&str) -> String> = Command::new(
            Meta { name: "greet" },
            Invoker::Sync(SyncInvoker::new(greet)),
        );

        assert_eq!(COMMAND.meta().name, "greet");
        assert!(matches!(COMMAND.invoker(), Invoker::Sync(_)));
        let Invoker::Sync(invoker) = COMMAND.invoker() else {
            panic!("expected synchronous invoker");
        };
        assert_eq!((invoker.handler())("World"), "Hello, World!");
    }

    #[test]
    fn async_command_constructs_statically_and_keeps_future_unpolled() {
        static COMMAND: Command<Meta, fn(&str) -> Ready<String>> = Command::new(
            Meta { name: "greet" },
            Invoker::Async(AsyncInvoker::new(greet_async)),
        );

        assert_eq!(COMMAND.meta().name, "greet");
        assert!(matches!(COMMAND.invoker(), Invoker::Async(_)));
        let Invoker::Async(invoker) = COMMAND.invoker() else {
            panic!("expected asynchronous invoker");
        };
        let future = (invoker.handler())("World");
        fn assert_future<F: Future<Output = String>>(_: &F) {}
        assert_future(&future);
        drop(future);
    }

    #[test]
    fn metadata_can_be_carried_as_command_declaration() {
        static META: CommandMetadata<'static> = CommandMetadata::new(
            CommandIdentity::new(
                CommandName::new("render-declaration"),
                CommandName::new("render"),
                &[CommandName::new("r")],
            ),
            SchemaVersion::new(1),
            &[],
        );
        fn handler() {}
        static COMMAND: Command<CommandMetadata<'static>, fn()> =
            Command::new(META, Invoker::Sync(SyncInvoker::new(handler)));

        assert_eq!(
            COMMAND.meta().identity().declared_name().as_str(),
            "render-declaration"
        );
        assert_eq!(
            COMMAND.meta().identity().effective_name().as_str(),
            "render"
        );
    }
}
