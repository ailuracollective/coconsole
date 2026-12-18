//! Lifecycle hook declaration metadata: kind and declared name.

use super::phase::LifecyclePhase;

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
