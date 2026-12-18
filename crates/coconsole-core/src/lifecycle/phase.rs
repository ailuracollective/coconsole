//! Dispatch phase boundaries.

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
