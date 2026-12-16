//! Invocation-scoped execution context: identity, execution mode,
//! and the cooperative cancellation source. Execution availability
//! is derived from the mode at validation time
//! (`ExecutionMode::async_availability`); no capability snapshot is stored.
//! Dispatch phase state is not stored here: the dispatcher owns it
//! for the duration of the invocation.

use core::fmt;

use std::sync::Arc;

use crate::ApplicationIdentity;
use crate::command::ExecutionMode;

use super::cancellation::{CancellationSource, NoopCancellationSource};

/// Dispatch phase boundaries.
///
/// Ordering rules are defined by the runtime contract (before hooks in
/// registration order; after/finally in reverse). This enum names the phases
/// without implementing dispatch.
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

/// Invocation-scoped execution context for one selected command.
///
/// An owned value created per invocation and released when it ends.
/// It is immutable after construction (the cancellation source is
/// supplied once, at build time, through
/// [`with_cancellation_source`](Self::with_cancellation_source)).
///
/// Execution-mode availability is not stored on the context: validation
/// derives it from [`mode`](Self::mode) via
/// [`ExecutionMode::async_availability`](crate::command::ExecutionMode::async_availability).
///
/// The context is not a service locator: it holds no registry and does
/// no lookup by type or name — injected services resolve through the
/// application's frozen registry, passed to adapters separately. There
/// is no global or thread-local context, so concurrent invocations
/// cannot observe or mutate each other. The cancellation source
/// deliberately breaks clone independence: clones of one context share
/// its source, while distinct contexts own distinct sources.
#[derive(Clone)]
pub struct ExecutionContext {
    /// The application identity selected at composition.
    identity: ApplicationIdentity,
    /// Canonical subcommand segments selected for this invocation.
    command_path: Vec<String>,
    /// The execution mode selected for this invocation.
    mode: ExecutionMode,
    /// The cooperative cancellation source for this invocation.
    /// Runtime-supplied behind the core contract; a context built
    /// without one holds the never-cancelling default.
    cancellation: Arc<dyn CancellationSource>,
}

impl ExecutionContext {
    /// Creates the context for one invocation with the
    /// never-cancelling default cancellation source.
    pub fn new(
        identity: ApplicationIdentity,
        command_path: Vec<String>,
        mode: ExecutionMode,
    ) -> Self {
        Self {
            identity,
            command_path,
            mode,
            cancellation: Arc::new(NoopCancellationSource),
        }
    }

    /// The application identity selected at composition.
    pub fn identity(&self) -> &ApplicationIdentity {
        &self.identity
    }

    /// Canonical subcommand segments selected for this invocation; empty
    /// for a standalone root.
    pub fn command_path(&self) -> &[String] {
        &self.command_path
    }

    /// The execution mode selected for this invocation.
    pub const fn mode(&self) -> ExecutionMode {
        self.mode
    }

    /// Supplies the runtime-owned cancellation source for this
    /// invocation, replacing the never-cancelling default.
    pub fn with_cancellation_source(mut self, source: Arc<dyn CancellationSource>) -> Self {
        self.cancellation = source;
        self
    }

    /// The cooperative cancellation source for this invocation.
    ///
    /// The returned handle shares its state with this context's
    /// source: cancelling through any handle is observable through
    /// all of them. Distinct contexts own distinct sources, so
    /// concurrent invocations cannot cancel each other.
    pub fn cancellation_source(&self) -> Arc<dyn CancellationSource> {
        self.cancellation.clone()
    }
}

impl PartialEq for ExecutionContext {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity
            && self.command_path == other.command_path
            && self.mode == other.mode
            && Arc::ptr_eq(&self.cancellation, &other.cancellation)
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
            .field("cancellation", &self.cancellation.is_cancelled())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use crate::ApplicationIdentity;
    use crate::capability::Availability;
    use crate::command::ExecutionMode;

    use crate::lifecycle::{CancellationSource, ExecutionContext};

    struct TestSource {
        cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl CancellationSource for TestSource {
        fn is_cancelled(&self) -> bool {
            self.cancelled.load(std::sync::atomic::Ordering::SeqCst)
        }

        fn cancel(&self) {
            self.cancelled
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }

        fn cancelled(
            &self,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
            Box::pin(std::future::pending())
        }
    }

    fn make_context(name: &str, path: &[&str], mode: ExecutionMode) -> ExecutionContext {
        let source = std::sync::Arc::new(TestSource {
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        });
        ExecutionContext::new(
            ApplicationIdentity::new(name),
            path.iter().map(|segment| (*segment).to_owned()).collect(),
            mode,
        )
        .with_cancellation_source(source)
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
    fn context_clones_share_the_cancelled_source() {
        fn assert_send_sync<T: Send + Sync + ?Sized>() {}
        assert_send_sync::<ExecutionContext>();
        assert_send_sync::<dyn CancellationSource>();
        let original = make_context("app", &["leaf"], ExecutionMode::Sync);
        let clone = original.clone();
        assert_eq!(original, clone);
        assert!(!clone.cancellation_source().is_cancelled());

        original.cancellation_source().cancel();

        assert!(clone.cancellation_source().is_cancelled());
    }

    #[test]
    fn distinct_contexts_own_distinct_unrelated_tokens() {
        let first = make_context("app", &["leaf"], ExecutionMode::Sync);
        let second = make_context("app", &["leaf"], ExecutionMode::Sync);
        assert_ne!(first, second);

        first.cancellation_source().cancel();

        assert!(first.cancellation_source().is_cancelled());
        assert!(!second.cancellation_source().is_cancelled());
    }
}
