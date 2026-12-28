//! Lifecycle boundaries for command dispatch.
//!
//! These contracts name the dispatch phases and preserve the distinction
//! between a primary command outcome and secondary finalization failures.
//! They do not schedule or invoke hooks, start a runtime, convert panics to
//! ordinary results, or decide output/finalization ordering.
//!
//! Panics retain natural Rust behavior and are not represented as command
//! errors here.

use crate::builder::Builder;

/// Dispatch phase boundaries.
///
/// Ordering rules are defined by the runtime contract (before hooks in
/// registration order; after/finally in reverse). This enum names the phases
/// without implementing dispatch.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum LifecyclePhase {
    /// Before hooks run before the handler.
    Before,
    /// The command handler executes.
    Handler,
    /// After hooks run once the handler outcome exists.
    After,
    /// Finalization runs cleanup/finally work.
    Finally,
}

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
/// are registered. The execution mode is carried by the hook's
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

/// A plan of lifecycle phases to run.
///
/// Generic over `P` so that any component can define its own phase enum.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LifecyclePlan<P> {
    /// The ordered phases to run.
    pub phases: Vec<P>,
}

impl<P: PartialEq> LifecyclePlan<P> {
    /// Whether the given phase is enabled.
    pub fn contains(&self, phase: &P) -> bool {
        self.phases.contains(phase)
    }
}

/// A generic builder for a [`LifecyclePlan`].
pub struct LifecycleBuilder<P> {
    phases: Vec<P>,
}

impl<P: Clone + PartialEq> LifecycleBuilder<P> {
    /// Creates an empty builder.
    pub fn new() -> Self {
        Self { phases: Vec::new() }
    }

    /// Enables a phase.
    pub fn enable(mut self, phase: P) -> Self {
        if !self.phases.contains(&phase) {
            self.phases.push(phase);
        }
        self
    }

    /// Disables a phase.
    pub fn disable(mut self, phase: P) -> Self {
        self.phases.retain(|p| p != &phase);
        self
    }

    /// Builds the plan.
    pub fn build(self) -> LifecyclePlan<P> {
        LifecyclePlan {
            phases: self.phases,
        }
    }
}

impl<P: Clone + PartialEq> Default for LifecycleBuilder<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P: Clone + PartialEq> Builder for LifecycleBuilder<P> {
    type Output = LifecyclePlan<P>;
    type Error = std::convert::Infallible;

    fn build(self) -> Result<Self::Output, Self::Error> {
        Ok(LifecycleBuilder::build(self))
    }
}

/// Generates the per-phase convenience methods of a lifecycle
/// specialization from one `(Variant, toggle, accessor)` table:
/// `toggle(enabled)` on the builder, delegating to
/// `enable`/`disable`, and `accessor()` on the plan, delegating to
/// `contains`. Every lifecycle specialization (command,
/// application, ...) declares its table here instead of
/// hand-writing both method sets.
macro_rules! lifecycle_phases {
    (
        phase: $phase:ty;
        $( $variant:ident => ($toggle:ident, $accessor:ident) ),+ $(,)?
    ) => {
        impl $crate::lifecycle::LifecyclePlan<$phase> {
            $(
                #[doc = concat!("Whether the `", stringify!($variant), "` phase runs.")]
                pub fn $accessor(&self) -> bool {
                    self.contains(&<$phase>::$variant)
                }
            )+
        }

        impl $crate::lifecycle::LifecycleBuilder<$phase> {
            $(
                #[doc = concat!(
                    "Enables or disables the `",
                    stringify!($variant),
                    "` phase."
                )]
                pub fn $toggle(self, enabled: bool) -> Self {
                    if enabled {
                        self.enable(<$phase>::$variant)
                    } else {
                        self.disable(<$phase>::$variant)
                    }
                }
            )+
        }
    };
}

// Per-phase toggles/accessors for the command dispatch phases,
// from the generic base above: one table drives both method sets.
lifecycle_phases! {
    phase: LifecyclePhase;
    Before => (before, run_before),
    Handler => (handler, run_handler),
    After => (after, run_after),
    Finally => (finally, run_finally),
}

/// Lifecycle phases for an application (not command dispatch).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ApplicationLifecyclePhase {
    /// Initialization.
    Init,
    /// Main run.
    Run,
    /// Shutdown / cleanup.
    Shutdown,
}

/// Type alias for an application lifecycle plan.
pub type ApplicationLifecyclePlan = LifecyclePlan<ApplicationLifecyclePhase>;

/// Type alias for an application lifecycle builder.
pub type ApplicationLifecycleBuilder = LifecycleBuilder<ApplicationLifecyclePhase>;

// Per-phase toggles/accessors for the application phases, from the
// same generic base.
lifecycle_phases! {
    phase: ApplicationLifecyclePhase;
    Init => (init, run_init),
    Run => (run, run_run),
    Shutdown => (shutdown, run_shutdown),
}
