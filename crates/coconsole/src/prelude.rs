//! The everyday facade surface.
//!
//! ```rust
//! use coconsole::prelude::*;
//! ```
//!
//! This is a convenience, not a closed list: items outside it stay
//! available at the crate root or under [`mod@crate::services`].

pub use crate::services::Services;
pub use crate::{
    App, Application, Args, CancellationObserver, CancellationToken, Captured, CommandError,
    CommandErrorKind, CommandOutput, CommandSet, Commands, CompositionError, Config, Console,
    ExecutionContext, HookKind, HookRegistrationError, HookSet, Hooks, LifecyclePhase,
    MessageLevel, OutputMode, ProcessOutcome, RegistrationError, Run, Secret, Streams, after, app,
    before, cli, command, commands, compose_hooks, compose_services, finally, hooks, middleware,
    service, services, singleton, test_service, test_singleton,
};
#[cfg(feature = "middleware")]
pub use crate::{AsyncNext, Next, Outcome};
#[cfg(feature = "daemon")]
pub use crate::{Daemon, Reload, Shutdown};
