//! The one composed application type.
//!
//! `Application` is the draft; [`App`] is the validated result of either
//! terminal selection (`root` or `commands`). The two shapes stay separate
//! internally and are erased behind [`Entry`], so callers see one type and one
//! `run`/`capture` pair.

use std::ffi::OsString;
use std::future::Future;
use std::pin::Pin;
use std::process::ExitCode;

use super::{Captured, CommandApplication, ProcessOutcome, RootApplication, Run, root_descriptor};
use crate::core_contracts::metadata::CommandMetadata;
use crate::execution::ExecOutcome;
#[cfg(feature = "json")]
use crate::metadata::CommandDeclaration;
use crate::output::OutputMode;

/// Expands one execution call for the erased entry drivers.
macro_rules! entry_exec {
    ($receiver:expr, $method:ident, $mode:expr, $args:expr, version) => {
        $receiver.$method($receiver.application.version.as_deref(), $mode, $args)
    };
    ($receiver:expr, $method:ident, $mode:expr, $args:expr, plain) => {
        $receiver.$method($mode, $args)
    };
    ($receiver:expr, $method:ident, $mode:expr, $args:expr, version, version = $version:expr) => {
        $receiver.$method($version, $mode, $args)
    };
    ($receiver:expr, $method:ident, $mode:expr, $args:expr, plain, version = $_version:expr) => {
        $receiver.$method($mode, $args)
    };
}

/// A validated application, ready to run.
///
/// Produced by [`Application::root`](crate::Application::root) or
/// [`Application::commands`](crate::Application::commands): one type
/// for a standalone root command and for a command tree, with the same
/// `run` and `capture` on both.
pub struct App {
    entry: Box<dyn Entry>,
}

/// Erased execution over the two composition shapes.
pub(super) trait Entry: Send + Sync {
    fn name(&self) -> &str;
    fn metadata(&self) -> Option<CommandMetadata<'static>>;

    fn drive_sync(&self, mode: Option<OutputMode>) -> ExitCode;
    fn drive_async<'a>(
        &'a self,
        mode: Option<OutputMode>,
    ) -> Pin<Box<dyn Future<Output = ExitCode> + 'a>>;
    fn capture(&self, args: Vec<OsString>, mode: Option<OutputMode>) -> ProcessOutcome;
    fn capture_async<'a>(
        &'a self,
        args: Vec<OsString>,
        mode: Option<OutputMode>,
    ) -> Pin<Box<dyn Future<Output = ProcessOutcome> + 'a>>;

    fn execute(
        &self,
        version: Option<&str>,
        mode: Option<OutputMode>,
        args: Vec<OsString>,
    ) -> ExecOutcome;
    fn execute_async<'a>(
        &'a self,
        version: Option<&'a str>,
        mode: Option<OutputMode>,
        args: Vec<OsString>,
    ) -> Pin<Box<dyn Future<Output = ExecOutcome> + 'a>>;
    #[cfg(feature = "tokio")]
    fn execute_tokio(
        &self,
        version: Option<&str>,
        mode: Option<OutputMode>,
        args: Vec<OsString>,
    ) -> ExecOutcome;

    #[cfg(feature = "json")]
    fn declarations(&self) -> Vec<CommandDeclaration>;

    #[cfg(all(test, feature = "tokio"))]
    fn tokio_flavor(&self) -> crate::execution::TokioFlavor;
}

fn collect_args<I, T>(args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    args.into_iter().map(Into::into).collect()
}

impl App {
    pub(super) fn new(entry: impl Entry + 'static) -> Self {
        Self {
            entry: Box::new(entry),
        }
    }

    /// Name of the executable invocation, independent of handler names.
    pub fn name(&self) -> &str {
        self.entry.name()
    }

    /// Runs one command from process arguments.
    ///
    /// The returned [`Run`] is both a `main` return value and an awaitable
    /// future; see [`Run`].
    pub fn run(self) -> Run {
        Run::app(self, None)
    }

    /// Starts one in-process invocation with explicit arguments and captured
    /// output.
    ///
    /// Returns a [`Captured`] builder: [`Captured::output_mode`] selects the
    /// per-call mode, [`Captured::run`] executes the synchronous path and
    /// [`Captured::run_async`] the asynchronous one. The application is
    /// borrowed, so one composed application serves many invocations.
    pub fn capture<I, T>(&self, args: I) -> Captured<'_>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        Captured::new(self, collect_args(args))
    }

    /// The canonical command metadata as one versioned JSON document.
    ///
    /// Requires the `json` feature. The document carries its own `version`
    /// and one entry per declared command with the metadata
    /// `schema_version`, canonical `path`, `name`, `aliases` and flattened
    /// leaf `inputs`. A secret input is classified (`secret: true`) but its
    /// default is omitted; service parameters and secret values never appear.
    ///
    /// ```json
    /// {"version":"1.0.0","commands":[{"schema_version":2,"path":["tool"],
    /// "name":"tool","aliases":[],"inputs":[]}]}
    /// ```
    #[cfg(feature = "json")]
    pub fn metadata_json(&self) -> String {
        crate::metadata::render_json(&self.entry.declarations())
    }

    pub(super) fn drive_sync(&self, mode: Option<OutputMode>) -> ExitCode {
        self.entry.drive_sync(mode)
    }

    pub(super) fn drive_async<'a>(
        &'a self,
        mode: Option<OutputMode>,
    ) -> Pin<Box<dyn Future<Output = ExitCode> + 'a>> {
        self.entry.drive_async(mode)
    }

    pub(super) fn captured(&self, args: Vec<OsString>, mode: Option<OutputMode>) -> ProcessOutcome {
        self.entry.capture(args, mode)
    }

    pub(super) fn captured_async<'a>(
        &'a self,
        args: Vec<OsString>,
        mode: Option<OutputMode>,
    ) -> Pin<Box<dyn Future<Output = ProcessOutcome> + 'a>> {
        self.entry.capture_async(args, mode)
    }

    pub(crate) fn metadata(&self) -> Option<CommandMetadata<'static>> {
        self.entry.metadata()
    }

    pub(crate) fn execute<I, T>(
        &self,
        version: Option<&str>,
        mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        self.entry.execute(version, mode, collect_args(args))
    }

    pub(crate) async fn execute_async<I, T>(
        &self,
        version: Option<&str>,
        mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        self.entry
            .execute_async(version, mode, collect_args(args))
            .await
    }

    #[cfg(feature = "tokio")]
    pub(crate) fn execute_tokio<I, T>(
        &self,
        version: Option<&str>,
        mode: Option<OutputMode>,
        args: I,
    ) -> ExecOutcome
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        self.entry.execute_tokio(version, mode, collect_args(args))
    }

    #[cfg(all(test, feature = "tokio"))]
    pub(crate) fn tokio_flavor(&self) -> crate::execution::TokioFlavor {
        self.entry.tokio_flavor()
    }
}

macro_rules! impl_entry {
    (
        $self_id:ident,
        generics = ($($gen:tt)*),
        $ty:ty,
        name = $name:expr,
        metadata = $metadata:expr,
        declarations = $declarations:expr,
        flavor = $flavor:expr,
        version = $version_mode:ident,
        sync = $sync:ident,
        async = $async:ident,
        tokio = $tokio:ident
    ) => {
        impl $($gen)* Entry for $ty {
            fn name(&$self_id) -> &str {
                $name
            }

            fn metadata(&$self_id) -> Option<CommandMetadata<'static>> {
                $metadata
            }

            #[cfg(feature = "json")]
            fn declarations(&$self_id) -> Vec<CommandDeclaration> {
                $declarations
            }

            fn drive_sync(&$self_id, mode: Option<OutputMode>) -> ExitCode {
                $self_id.application
                    .drive(|| entry_exec!($self_id, $sync, mode, std::env::args_os(), $version_mode))
            }

            fn drive_async<'a>(
                &'a $self_id,
                mode: Option<OutputMode>,
            ) -> Pin<Box<dyn Future<Output = ExitCode> + 'a>> {
                Box::pin(async move {
                    // Materialize argv first: `ArgsOs` is not `Send`, and holding it
                    // across the await would make this future unspawnable.
                    let args: Vec<OsString> = std::env::args_os().collect();
                    $self_id.application
                        .drive_async(|| entry_exec!($self_id, $async, mode, args, $version_mode))
                        .await
                })
            }

            fn capture(&$self_id, args: Vec<OsString>, mode: Option<OutputMode>) -> ProcessOutcome {
                $self_id.application.drive_captured(|| {
                    #[cfg(feature = "tokio")]
                    if matches!($flavor, crate::execution::TokioFlavor::MultiThread) {
                        entry_exec!($self_id, $tokio, mode, args, $version_mode)
                    } else {
                        entry_exec!($self_id, $sync, mode, args, $version_mode)
                    }
                    #[cfg(not(feature = "tokio"))]
                    entry_exec!($self_id, $sync, mode, args, $version_mode)
                })
            }

            fn capture_async<'a>(
                &'a $self_id,
                args: Vec<OsString>,
                mode: Option<OutputMode>,
            ) -> Pin<Box<dyn Future<Output = ProcessOutcome> + 'a>> {
                Box::pin($self_id.application.drive_captured_async(move || {
                    entry_exec!($self_id, $async, mode, args, $version_mode)
                }))
            }

            fn execute(
                &$self_id,
                _version: Option<&str>,
                mode: Option<OutputMode>,
                args: Vec<OsString>,
            ) -> ExecOutcome {
                entry_exec!($self_id, $sync, mode, args, $version_mode, version = _version)
            }

            fn execute_async<'a>(
                &'a $self_id,
                _version: Option<&'a str>,
                mode: Option<OutputMode>,
                args: Vec<OsString>,
            ) -> Pin<Box<dyn Future<Output = ExecOutcome> + 'a>> {
                Box::pin(entry_exec!(
                    $self_id,
                    $async,
                    mode,
                    args,
                    $version_mode,
                    version = _version
                ))
            }

            #[cfg(feature = "tokio")]
            fn execute_tokio(
                &$self_id,
                _version: Option<&str>,
                mode: Option<OutputMode>,
                args: Vec<OsString>,
            ) -> ExecOutcome {
                entry_exec!($self_id, $tokio, mode, args, $version_mode, version = _version)
            }

            #[cfg(all(test, feature = "tokio"))]
            fn tokio_flavor(&$self_id) -> crate::execution::TokioFlavor {
                $flavor
            }
        }
    };
}

impl_entry!(
    self,
    generics = (<D: 'static + Send + Sync>),
    RootApplication<D>,
    name = self.name(),
    metadata = Some(root_descriptor(self).metadata()),
    declarations = {
        let metadata = root_descriptor(self).metadata();
        let path = vec![metadata.identity().effective_name().as_str()];
        vec![CommandDeclaration::new(path, metadata)]
    },
    flavor = self.tokio_flavor(),
    version = version,
    sync = execute_full,
    async = execute_async_full,
    tokio = execute_tokio_full
);

impl_entry!(
    self,
    generics = (),
    CommandApplication,
    name = self.application.name(),
    metadata = None,
    declarations = self.commands.declarations(),
    flavor = self.application.tokio_flavor,
    version = plain,
    sync = execute_sync,
    async = execute_async,
    tokio = execute_tokio
);
