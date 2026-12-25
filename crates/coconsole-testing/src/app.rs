//! Isolated application fixtures and in-process invocation.

use std::ffi::OsString;
use std::fmt;
use std::sync::Arc;

use coconsole::services::{RegistrationFailure, ServiceCompositionError, ServiceKey, Services};
use coconsole::{
    App, Application, Captured, Commands, HookSet, OutputMode, ProcessOutcome, RegistrationError,
};

use crate::console::TestConsole;

/// A composed application prepared for in-process testing.
///
/// Construct it from a facade `App` produced by `Application::root`,
/// `Application::commands`, `app!`, or `TestFixture`. Each `invoke` borrows
/// the app so one instance can serve several calls with isolated invocation
/// state.
pub struct TestApp {
    app: App,
}

impl TestApp {
    /// Wraps a composed application for testing.
    pub fn new(app: App) -> Self {
        Self { app }
    }

    /// The underlying composed application.
    pub fn app(&self) -> &App {
        &self.app
    }

    /// Starts an isolated application builder.
    ///
    /// The builder composes a fresh `Application` with its own service
    /// registry, so singletons never leak between tests. Register the command
    /// tree with [`TestAppBuilder::commands`], then add service instances,
    /// hooks or an injected [`TestConsole`].
    pub fn builder(name: impl Into<String>) -> TestAppBuilder {
        TestAppBuilder {
            name: name.into(),
            configure_services: None,
            overrides: Vec::new(),
            configure_commands: None,
            hooks: None,
        }
    }

    /// Starts one in-process invocation with explicit arguments.
    pub fn invoke<I, T>(&self, args: I) -> TestInvocation<'_>
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        TestInvocation {
            captured: self.app.capture(args),
        }
    }
}

impl fmt::Debug for TestApp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TestApp")
            .field("name", &self.app.name())
            .finish_non_exhaustive()
    }
}

impl From<App> for TestApp {
    fn from(app: App) -> Self {
        Self::new(app)
    }
}

/// A pending test invocation, analogous to `Captured`.
#[must_use = "a test invocation does nothing unless run"]
pub struct TestInvocation<'a> {
    captured: Captured<'a>,
}

impl TestInvocation<'_> {
    /// Sets the per-call output mode.
    pub fn output_mode(mut self, mode: OutputMode) -> Self {
        self.captured = self.captured.output_mode(mode);
        self
    }

    /// Runs the invocation synchronously and captures its output.
    pub fn run(self) -> ProcessOutcome {
        self.captured.run()
    }

    /// Runs the invocation on the caller's executor and captures its output.
    pub async fn run_async(self) -> ProcessOutcome {
        self.captured.run_async().await
    }
}

/// Builder for an isolated [`TestApp`].
///
/// ```rust
/// use coconsole::prelude::*;
/// use coconsole_testing::prelude::*;
///
/// #[command]
/// fn greet() -> String {
///     "hi".to_string()
/// }
///
/// let app = TestApp::builder("tool")
///     .commands(|commands| commands.register(greet::COMMAND))
///     .build()
///     .unwrap();
///
/// app.invoke(["tool", "greet"])
///     .run()
///     .assert_success()
///     .assert_stdout("hi\n");
/// ```
pub struct TestAppBuilder {
    name: String,
    configure_services: Option<ServiceSetup>,
    overrides: Vec<ServiceOverride>,
    configure_commands: Option<CommandSetup>,
    hooks: Option<HookSet>,
}

/// One deferred service-registration step.
type ServiceSetup = Box<dyn FnOnce(&mut Services)>;

/// One deferred service-instance override.
type ServiceOverride = Box<dyn FnOnce(&mut Services) -> Result<(), RegistrationFailure>>;

/// One deferred command-registration step.
type CommandSetup = Box<dyn FnOnce(&mut Commands)>;

impl fmt::Debug for TestAppBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TestAppBuilder")
            .field("name", &self.name)
            .field("overrides", &self.overrides.len())
            .finish_non_exhaustive()
    }
}

impl TestAppBuilder {
    /// Registers declarations in this test's own service registry.
    #[must_use]
    pub fn services(mut self, register: impl FnOnce(&mut Services) + 'static) -> Self {
        self.configure_services = Some(Box::new(register));
        self
    }

    /// Overrides one declared service or trait view with a shared instance.
    ///
    /// The key comes from the service companion (`SERVICE_KEY` or a binding
    /// key); the type check happens when the application builds.
    #[must_use]
    pub fn service<T: ?Sized + Send + Sync + 'static>(
        self,
        key: ServiceKey<T>,
        value: Arc<T>,
    ) -> Self {
        self.override_with(move |services| services.instance(key, value))
    }

    /// Injects this console as the application's `Console` under the
    /// conventional `console` key.
    ///
    /// Handlers receive it when their `Arc<Console>` parameter is named
    /// `console`, exactly like an explicitly registered console.
    #[must_use]
    pub fn console(self, console: TestConsole) -> Self {
        let console = console.console();
        self.override_with(move |services| {
            services.register(crate::console::injected::console::SERVICE)?;
            services.instance(crate::console::injected::console::SERVICE_KEY, console)
        })
    }

    /// Registers the command tree of this test application.
    #[must_use]
    pub fn commands(mut self, register: impl FnOnce(&mut Commands) + 'static) -> Self {
        self.configure_commands = Some(Box::new(register));
        self
    }

    /// Supplies application-wide lifecycle hooks.
    #[must_use]
    pub fn hooks(mut self, hooks: HookSet) -> Self {
        self.hooks = Some(hooks);
        self
    }

    fn override_with(
        mut self,
        apply: impl FnOnce(&mut Services) -> Result<(), RegistrationFailure> + 'static,
    ) -> Self {
        self.overrides.push(Box::new(apply));
        self
    }

    /// Composes and validates the application.
    ///
    /// # Errors
    ///
    /// Returns [`TestAppError::MissingCommands`] when no command tree was
    /// registered, or the first registration/composition failure.
    pub fn build(self) -> Result<TestApp, TestAppError> {
        let TestAppBuilder {
            name,
            configure_services,
            overrides,
            configure_commands,
            hooks,
        } = self;
        let mut services = Services::new();
        if let Some(register) = configure_services {
            register(&mut services);
        }
        for apply in overrides {
            apply(&mut services)?;
        }
        let registry = services.freeze()?;
        let register = configure_commands.ok_or(TestAppError::MissingCommands)?;
        let commands = Commands::compose(register)?;
        let mut draft = Application::new(name).services(registry);
        if let Some(hooks) = hooks {
            draft = draft.hooks(hooks);
        }
        Ok(TestApp::new(draft.commands(commands)?))
    }
}

/// Failure while building an isolated [`TestApp`].
#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum TestAppError {
    /// No command tree was registered on the builder.
    #[error("test application needs a command tree: call `commands(..)`")]
    MissingCommands,
    /// A service instance override was rejected.
    #[error("service override failed: {0}")]
    Service(#[from] RegistrationFailure),
    /// Service declarations did not compose into a registry.
    #[error("service composition failed: {0}")]
    Composition(#[from] ServiceCompositionError),
    /// Command declarations or the application name did not compose.
    #[error("command registration failed: {0}")]
    Registration(#[from] RegistrationError),
}
