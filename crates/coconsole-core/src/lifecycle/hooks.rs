//! Lifecycle hook contract types: metadata, declaration, and the
//! synchronous/asynchronous hook contracts.

use crate::command::Invoker;

use super::context::LifecyclePhase;

/// Kind of lifecycle hook declared by an annotated function.
///
/// Before hooks run in registration order; after and finally hooks run in
/// reverse registration order. Dispatch semantics are owned by the
/// runtime integration, not by this descriptor contract.
#[non_exhaustive]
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

/// A typed hook invoker: the single [`Invoker`] contract shared with
/// commands.
pub type HookInvoker<H> = Invoker<H>;

/// A hook contract: static declaration metadata plus typed invoker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hook<M, H> {
    /// The author-declared metadata payload.
    meta: M,
    /// The typed invoker for the hook.
    invoker: HookInvoker<H>,
}

impl<M, H> Hook<M, H> {
    /// Creates a hook from declaration metadata and a typed invoker.
    pub const fn new(meta: M, invoker: HookInvoker<H>) -> Self {
        Self { meta, invoker }
    }

    /// The preserved declaration metadata.
    pub const fn meta(&self) -> &M {
        &self.meta
    }

    /// The typed invoker.
    pub const fn invoker(&self) -> &HookInvoker<H> {
        &self.invoker
    }
}
