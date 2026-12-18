//! Invocation-scoped execution context: identity, command path and
//! execution mode. Execution availability is derived from the mode at
//! validation time (`ExecutionMode::async_availability`); no capability
//! snapshot is stored. Dispatch phase state is not stored here: the
//! dispatcher owns it for the duration of the invocation.

use core::fmt;

use std::sync::Arc;

use crate::ApplicationIdentity;
use crate::command::ExecutionMode;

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
    /// After hooks observe the handler result.
    After,
    /// Finalization runs cleanup/finally work.
    Finally,
}

/// Canonical command path segments for one invocation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandPath(Arc<[String]>);

impl CommandPath {
    /// Wraps canonical subcommand segments.
    pub fn new(segments: impl Into<Arc<[String]>>) -> Self {
        Self(segments.into())
    }

    /// The canonical segments.
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

/// Invocation-scoped execution context for one selected command.
///
/// An owned value created per invocation and released when it ends.
/// It is immutable after construction.
///
/// Execution-mode availability is not stored on the context: validation
/// derives it from [`mode`](Self::mode) via
/// [`ExecutionMode::async_availability`](crate::command::ExecutionMode::async_availability).
///
/// The context is not a service locator: it holds no registry and does
/// no lookup by type or name — injected services resolve through the
/// application's frozen registry, passed to adapters separately. There
/// is no global or thread-local context, so concurrent invocations
/// cannot observe or mutate each other.
#[derive(Clone)]
pub struct ExecutionContext {
    /// The application identity selected at composition.
    identity: ApplicationIdentity,
    /// Canonical subcommand segments selected for this invocation.
    command_path: CommandPath,
    /// The execution mode selected for this invocation.
    mode: ExecutionMode,
}

impl ExecutionContext {
    /// Creates the context for one invocation.
    pub fn new(
        identity: ApplicationIdentity,
        mode: ExecutionMode,
        command_path: CommandPath,
    ) -> Self {
        Self {
            identity,
            command_path,
            mode,
        }
    }

    /// The application identity selected at composition.
    pub fn identity(&self) -> &ApplicationIdentity {
        &self.identity
    }

    /// Canonical subcommand segments selected for this invocation; empty
    /// for a standalone root.
    pub fn command_path(&self) -> &[String] {
        self.command_path.as_slice()
    }

    /// The execution mode selected for this invocation.
    pub const fn mode(&self) -> ExecutionMode {
        self.mode
    }
}

/// Equality is invocation metadata: identity, command path and mode.
impl PartialEq for ExecutionContext {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity
            && self.command_path == other.command_path
            && self.mode == other.mode
    }
}

impl Eq for ExecutionContext {}

impl fmt::Debug for ExecutionContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExecutionContext")
            .field("identity", &self.identity)
            .field("command_path", &self.command_path)
            .field("mode", &self.mode)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use crate::ApplicationIdentity;
    use crate::capability::Availability;
    use crate::command::ExecutionMode;

    use crate::lifecycle::{CommandPath, ExecutionContext};

    fn make_context(name: &str, path: &[&str], mode: ExecutionMode) -> ExecutionContext {
        ExecutionContext::new(
            ApplicationIdentity::try_new(name).expect("valid application name"),
            mode,
            CommandPath::new(
                path.iter()
                    .map(|segment| (*segment).to_owned())
                    .collect::<Vec<_>>(),
            ),
        )
    }

    #[test]
    fn context_carries_invocation_metadata_and_derived_availability() {
        let context = make_context("tool", &["project", "build"], ExecutionMode::Async);

        assert_eq!(context.identity().name(), "tool");
        assert_eq!(context.command_path(), ["project", "build"]);
        assert_eq!(context.mode(), ExecutionMode::Async);
        assert_eq!(context.mode().async_availability(), Availability::Available);
    }

    #[test]
    fn contexts_on_separate_threads_stay_isolated() {
        let handles: Vec<_> = (0..4)
            .map(|index| {
                std::thread::spawn(move || {
                    let mode = if index % 2 == 0 {
                        ExecutionMode::Sync
                    } else {
                        ExecutionMode::Async
                    };
                    let context = make_context(&format!("app-{index}"), &["leaf"], mode);
                    (
                        context.identity().name().to_owned(),
                        context.mode(),
                        context.mode().async_availability(),
                    )
                })
            })
            .collect();

        let mut observed: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        observed.sort_by(|left, right| left.0.cmp(&right.0));
        assert_eq!(
            observed,
            vec![
                (
                    "app-0".to_owned(),
                    ExecutionMode::Sync,
                    Availability::Unavailable,
                ),
                (
                    "app-1".to_owned(),
                    ExecutionMode::Async,
                    Availability::Available,
                ),
                (
                    "app-2".to_owned(),
                    ExecutionMode::Sync,
                    Availability::Unavailable,
                ),
                (
                    "app-3".to_owned(),
                    ExecutionMode::Async,
                    Availability::Available,
                ),
            ]
        );
    }

    #[test]
    fn context_clones_compare_equal_by_metadata() {
        fn assert_send_sync<T: Send + Sync + ?Sized>() {}
        assert_send_sync::<ExecutionContext>();
        let original = make_context("app", &["leaf"], ExecutionMode::Sync);
        let clone = original.clone();
        assert_eq!(original, clone);
    }
}
