//! Lifecycle hook contract types: metadata, declaration, and the
//! synchronous/asynchronous hook contracts.

use crate::command::{AsyncInvoker, ExecutionMode, SyncInvoker};

use super::context::LifecyclePhase;

/// Kind of lifecycle hook declared by an annotated function.
///
/// Before hooks run in registration order; after and finally hooks run in
/// reverse registration order. Dispatch semantics are owned by the
/// runtime integration, not by this descriptor contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HookKind {
    /// Runs before the handler; a failure prevents handler invocation.
    Before,
    /// Observes the handler result without replacing or mutating it.
    After,
    /// Finalizes initiated hooks on every initiated lifecycle path.
    Finally,
}

impl core::fmt::Display for HookKind {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::Before => "before",
            Self::After => "after",
            Self::Finally => "finally",
        })
    }
}

impl HookKind {
    /// The dispatch phase this hook kind belongs to.
    pub const fn phase(self) -> LifecyclePhase {
        match self {
            Self::Before => LifecyclePhase::Before,
            Self::After => LifecyclePhase::After,
            Self::Finally => LifecyclePhase::Finally,
        }
    }
}

/// Static metadata generated for one annotated hook function.
///
/// The declared name is the Rust function name; registration order is not
/// stored here because the registry preserves the order in which descriptors
/// are registered. The execution mode is carried by [`Hook`]'s
/// invoker, mirroring the command contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct HookMetadata<'a> {
    /// The Rust name of the annotated hook function.
    declared_name: &'a str,
    /// The lifecycle kind declared for this hook.
    kind: HookKind,
}

impl<'a> HookMetadata<'a> {
    /// Creates hook metadata from the declared function name and kind.
    pub const fn new(declared_name: &'a str, kind: HookKind) -> Self {
        Self {
            declared_name,
            kind,
        }
    }

    /// The Rust name of the annotated hook function.
    pub const fn declared_name(&self) -> &'a str {
        self.declared_name
    }

    /// The lifecycle kind declared for this hook.
    pub const fn kind(&self) -> HookKind {
        self.kind
    }
}

/// Static declaration information for a hook.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HookDeclaration<M> {
    /// The author-declared metadata payload.
    meta: M,
}

impl<M> HookDeclaration<M> {
    /// Wraps static hook metadata.
    pub const fn new(meta: M) -> Self {
        Self { meta }
    }

    /// The preserved declaration metadata.
    pub const fn meta(&self) -> &M {
        &self.meta
    }
}

/// A typed hook invoker: synchronous or asynchronous.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HookInvoker<H> {
    /// The synchronous hook function.
    Sync(SyncInvoker<H>),
    /// The asynchronous hook function.
    Async(AsyncInvoker<H>),
}

impl<H> HookInvoker<H> {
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

/// A hook contract: static declaration plus typed invoker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hook<M, H> {
    /// The hook declaration (metadata).
    declaration: HookDeclaration<M>,
    /// The typed invoker for the hook.
    invoker: HookInvoker<H>,
}

impl<M, H> Hook<M, H> {
    /// Creates a hook from declaration metadata and a typed invoker.
    pub const fn new(declaration: HookDeclaration<M>, invoker: HookInvoker<H>) -> Self {
        Self {
            declaration,
            invoker,
        }
    }

    /// The static declaration information.
    pub const fn declaration(&self) -> &HookDeclaration<M> {
        &self.declaration
    }

    /// The typed invoker.
    pub const fn invoker(&self) -> &HookInvoker<H> {
        &self.invoker
    }

    /// The execution mode represented by this hook contract.
    pub const fn execution_mode(&self) -> ExecutionMode {
        self.invoker.execution_mode()
    }
}
