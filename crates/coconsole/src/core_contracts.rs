//! Private intermediary for internal contracts.
//!
//! Internal facade modules import contract types through this module instead
//! of deep crate paths, so a reorganisation inside `coconsole-core` or the
//! facade-owned contract modules touches this file rather than every facade
//! module. The public surface in `lib.rs` is unchanged: public re-exports and
//! the hidden generated-code ABI stay there, while internal organisation stays
//! here.
//!
//! The architecture checker enforces the core boundary: outside `lib.rs`, this
//! module is the only facade file allowed to name `coconsole_core::`.

pub(crate) use coconsole_core::ApplicationIdentity;

pub(crate) use coconsole_core::{error, metadata, outcome};

pub(crate) mod capability {
    pub(crate) use crate::capability::{Availability, Capability, CapabilityBoundary};
}

pub(crate) mod command {
    pub(crate) use crate::commands::ExecutionMode;
}

pub(crate) mod lifecycle {
    pub(crate) use crate::execution::{CommandPath, ExecutionContext};
    pub(crate) use coconsole_core::lifecycle::{HookKind, HookMetadata, LifecyclePhase};
}
