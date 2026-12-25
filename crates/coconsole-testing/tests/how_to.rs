//! Examples from `crates/coconsole/docs/how-to.md` exercised through the
//! consumer testing API.

mod common;

use coconsole::prelude::*;
use coconsole_testing::prelude::*;

mod options {
    use super::*;

    #[derive(Args)]
    struct GreetArgs {
        #[positional]
        name: String,
        #[option(short = 's', help = "Uppercase the greeting")]
        shout: bool,
    }

    #[command]
    fn greet(#[args] args: GreetArgs) -> String {
        if args.shout {
            format!("HELLO, {}", args.name.to_uppercase())
        } else {
            format!("hello, {}", args.name)
        }
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(greet::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn arguments_and_options_recipe(app: TestApp) {
        app.invoke(["tool", "world"])
            .run()
            .assert_success()
            .assert_stdout("hello, world\n");
        app.invoke(["tool", "-s", "world"])
            .run()
            .assert_success()
            .assert_stdout("HELLO, WORLD\n");
    }
}

mod combinations {
    use super::*;

    #[derive(Args)]
    struct PublishArgs {
        #[option(conflicts = ["format"])]
        publish: bool,
        #[option]
        format: String,
        #[option(requires = ["download"])]
        refresh: bool,
        #[option]
        download: bool,
    }

    #[command]
    fn publish(#[args] args: PublishArgs) -> String {
        format!(
            "publish={} format={} refresh={} download={}",
            args.publish, args.format, args.refresh, args.download
        )
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(publish::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn restrict_option_combinations(app: TestApp) {
        app.invoke(["tool", "--publish", "--format", "json"])
            .run()
            .assert_exit(2)
            .assert_stderr_contains("conflicts with");
        app.invoke(["tool", "--format", "text", "--refresh"])
            .run()
            .assert_exit(2)
            .assert_stderr_contains("requires");
        app.invoke(["tool", "--format", "json", "--download"])
            .run()
            .assert_success()
            .assert_stdout_contains("format=json");
    }
}

mod validation {
    use super::*;

    #[derive(Args)]
    struct ServeArgs {
        #[validate(int(min = 1, max = 65535))]
        #[positional]
        port: u16,
    }

    #[command]
    fn serve(#[args] args: ServeArgs) -> Result<String, CommandError> {
        Ok(format!("listening on {}", args.port))
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(serve::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn validate_arguments(app: TestApp) {
        app.invoke(["tool", "8080"])
            .run()
            .assert_success()
            .assert_stdout("listening on 8080\n");
        app.invoke(["tool", "0"])
            .run()
            .assert_exit(2)
            .assert_stderr_contains("port");
    }
}

mod names {
    use super::*;

    #[derive(Args)]
    struct ShipArgs {
        #[positional]
        target: String,
    }

    #[command(name = "ship", aliases = ["send", "s"])]
    fn ship(#[args] args: ShipArgs) -> String {
        format!("shipped {}", args.target)
    }

    #[command(machine = false)]
    fn guarded() -> String {
        "guarded".to_string()
    }

    #[command(reuse = guarded, name = "plain-off", machine = false)]
    struct PlainOff;

    fn app() -> TestApp {
        let commands = Commands::compose(|commands| {
            commands.register(ship::COMMAND);
            commands.register(guarded::COMMAND);
            commands.register(PlainOff::COMMAND);
        })
        .expect("commands compose");
        TestApp::new(
            Application::new("tool")
                .commands(commands)
                .expect("app composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn names_aliases_and_reuse(app: TestApp) {
        app.invoke(["tool", "send", "alpha"])
            .run()
            .assert_success()
            .assert_stdout("shipped alpha\n");
        app.invoke(["tool", "plain-off"])
            .run()
            .assert_success()
            .assert_stdout("guarded\n");
        app.invoke(["tool", "plain-off"])
            .output_mode(OutputMode::Machine)
            .run()
            .assert_success()
            .assert_stdout("guarded\n");
    }
}

mod custom_json {
    use super::*;

    #[derive(CommandOutput, serde::Serialize)]
    #[coconsole(json)]
    struct Status {
        running: bool,
    }

    impl std::fmt::Display for Status {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(formatter, "running: {}", self.running)
        }
    }

    #[command]
    fn status() -> Status {
        Status { running: true }
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(status::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn custom_output_renders_text_or_json(app: TestApp) {
        app.invoke(["tool"])
            .run()
            .assert_success()
            .assert_stdout("running: true\n");
        app.invoke(["tool"])
            .output_mode(OutputMode::Machine)
            .run()
            .assert_success()
            .assert_stdout("{\"running\":true}\n");
    }
}

mod classified_error {
    use super::*;

    #[command]
    fn reject() -> Result<String, CommandError> {
        Err(CommandError::invalid_usage("policy rejected"))
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(reject::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn classified_errors_keep_exit_status(app: TestApp) {
        app.invoke(["tool"])
            .run()
            .assert_exit(2)
            .assert_stdout_empty()
            .assert_stderr_contains("policy rejected");
    }

    #[coconsole::test]
    fn custom_exit_code_example() {
        let error = coconsole::custom_error(23, "policy rejected")
            .expect("23 is a valid custom code on this platform");
        assert_eq!(coconsole::exit_code(&error), 23);
    }
}

mod subcommands {
    use super::*;

    #[derive(Args)]
    struct ShipArgs {
        #[positional]
        target: String,
    }

    #[command]
    fn ship(#[args] args: ShipArgs) -> String {
        format!("shipped {}", args.target)
    }

    fn app() -> TestApp {
        let commands = Commands::compose(|commands| {
            commands.register(greet::COMMAND);
            commands.group("task", |commands| {
                commands.register(ship::COMMAND);
            });
        })
        .expect("commands compose");
        TestApp::new(
            Application::new("tool")
                .commands(commands)
                .expect("app composes"),
        )
    }

    #[command]
    fn greet() -> String {
        "hi".to_string()
    }

    #[coconsole::test(app = app)]
    fn group_subcommands(app: TestApp) {
        app.invoke(["tool", "task", "ship", "alpha"])
            .run()
            .assert_success()
            .assert_stdout("shipped alpha\n");
    }
}

mod globals {
    use super::*;

    #[derive(Args)]
    struct Shared {
        #[option(short = 'v')]
        verbose: bool,
    }

    #[command]
    fn show(#[globals] flags: Shared) -> String {
        flags.verbose.to_string()
    }

    #[cli(globals = Shared)]
    fn register(commands: &mut Commands) {
        commands.register(show::COMMAND);
    }

    fn app() -> TestApp {
        let commands = Commands::compose(register).expect("commands compose");
        TestApp::new(
            Application::new("tool")
                .commands(commands)
                .expect("app composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn read_global_flags(app: TestApp) {
        app.invoke(["tool", "--verbose", "show"])
            .run()
            .assert_success()
            .assert_stdout("true\n");
        app.invoke(["tool", "show", "-v"])
            .run()
            .assert_success()
            .assert_stdout("true\n");
    }
}

mod async_command {
    use super::*;

    #[derive(Args)]
    struct FetchArgs {
        #[positional]
        url: String,
    }

    #[command]
    async fn fetch(#[args] args: FetchArgs) -> String {
        args.url
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(fetch::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn async_command_without_tokio(app: TestApp) {
        let outcome = common::block_on(app.invoke(["tool", "https://example.com"]).run_async());
        outcome
            .assert_success()
            .assert_stdout("https://example.com\n");
    }
}

mod signals {
    use super::*;

    #[command]
    async fn wait(#[cancellation] token: CancellationToken) -> Result<(), CommandError> {
        token.cancelled().await;
        Err(CommandError::general("cancelled"))
    }

    #[coconsole::test]
    fn signal_bridge_composes() {
        let app = TestApp::new(
            Application::new("tool")
                .signals()
                .root(wait::COMMAND)
                .expect("root composes"),
        );
        app.invoke(["tool", "--help"])
            .run()
            .assert_success()
            .assert_stdout_contains("Usage");
    }
}

mod services {
    use super::*;

    pub struct Label(pub &'static str);

    #[service]
    fn label() -> Label {
        Label("from-registry")
    }

    #[command]
    fn show(label: Label) -> String {
        label.0.to_string()
    }

    fn app() -> TestApp {
        let mut services = Services::new();
        services.register(label::SERVICE).expect("register label");
        TestApp::new(
            Application::new("tool")
                .services(services.freeze().expect("freeze services"))
                .root(show::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn inject_a_service(app: TestApp) {
        app.invoke(["tool"])
            .run()
            .assert_success()
            .assert_stdout("from-registry\n");
    }
}

mod singletons {
    use std::sync::Arc;

    use super::*;

    pub struct Settings {
        pub verbose: bool,
    }

    pub trait View: std::fmt::Display + Send + Sync {}

    pub struct Report;

    impl std::fmt::Display for Report {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("report")
        }
    }

    impl View for Report {}

    #[singleton]
    fn settings() -> Settings {
        Settings { verbose: true }
    }

    #[singleton(bind(view = dyn View + Send + Sync))]
    fn report() -> Report {
        Report
    }

    #[command]
    fn show(settings: Arc<Settings>, view: Arc<dyn View + Send + Sync>) -> String {
        format!("{} {}", settings.verbose, view)
    }

    fn app() -> TestApp {
        let mut services = Services::new();
        services
            .register(settings::SERVICE)
            .expect("register settings");
        services.register(report::SERVICE).expect("register report");
        TestApp::new(
            Application::new("tool")
                .services(services.freeze().expect("freeze services"))
                .root(show::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn share_singleton_and_bind_trait(app: TestApp) {
        app.invoke(["tool"])
            .run()
            .assert_success()
            .assert_stdout("true report\n");
    }
}

mod middleware {
    use super::*;

    #[middleware]
    fn logging<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
        next.run()
    }

    #[middleware]
    fn refuse<T>(#[next] _next: Next<'_, T>) -> Outcome<T> {
        Err(CommandError::invalid_usage("blocked"))
    }

    #[command(middleware = [logging])]
    fn greet(#[positional] name: String) -> String {
        format!("hello, {name}")
    }

    #[command(middleware = [refuse])]
    fn blocked() -> String {
        "never".to_string()
    }

    fn app() -> TestApp {
        let commands = Commands::compose(|commands| {
            commands.register(greet::COMMAND);
            commands.register(blocked::COMMAND);
        })
        .expect("commands compose");
        TestApp::new(
            Application::new("tool")
                .commands(commands)
                .expect("app composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn middleware_wraps_and_short_circuits(app: TestApp) {
        app.invoke(["tool", "greet", "world"])
            .run()
            .assert_success()
            .assert_stdout("hello, world\n");
        app.invoke(["tool", "blocked"])
            .run()
            .assert_exit(2)
            .assert_stdout_empty()
            .assert_stderr_contains("blocked");
    }
}

mod hooks {
    use super::*;

    #[before]
    fn prepare() -> Result<(), CommandError> {
        Ok(())
    }

    #[after]
    fn summarize() -> Result<(), CommandError> {
        Ok(())
    }

    #[finally]
    fn cleanup() -> Result<(), CommandError> {
        Ok(())
    }

    #[command]
    fn guarded() -> String {
        "ok".to_string()
    }

    fn app() -> TestApp {
        let hooks = Hooks::compose(|hooks| {
            hooks.register(prepare::HOOK);
            hooks.register(summarize::HOOK);
            hooks.register(cleanup::HOOK);
        })
        .expect("hooks compose");
        TestApp::new(
            Application::new("tool")
                .hooks(hooks)
                .root(guarded::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn lifecycle_hooks_wrap_the_handler(app: TestApp) {
        app.invoke(["tool"])
            .run()
            .assert_success()
            .assert_stdout("ok\n");
    }
}

mod planned {
    use std::sync::Arc;

    use super::*;
    use coconsole::{Authorization, ExecutablePlan, Plan, ProtectionBlocked};

    struct Apply {
        target: String,
        protected: bool,
    }

    impl Plan for Apply {
        fn requires_confirmation(&self) -> bool {
            true
        }

        fn protection_error(&self) -> Option<ProtectionBlocked> {
            self.protected
                .then(|| ProtectionBlocked::new("target is protected"))
        }
    }

    impl ExecutablePlan for Apply {
        type Applied = String;
        type Simulated = String;

        fn simulate(&self) -> Result<String, CommandError> {
            Ok(format!("would-sync:{}", self.target))
        }

        fn apply(self, authorization: Authorization) -> Result<String, CommandError> {
            Ok(format!(
                "synced:{}:force={}",
                self.target,
                authorization.force()
            ))
        }
    }

    #[derive(Args)]
    struct SyncArgs {
        #[positional]
        target: String,
        #[planned]
        authorization: Authorization,
    }

    #[command]
    fn sync(#[args] args: SyncArgs, console: Arc<Console>) -> Result<String, CommandError> {
        let authorization = args.authorization.with_interactive(console.interactive());
        let mut confirm = console.confirmer("Apply these changes?");
        let outcome = coconsole::run_plan(
            authorization,
            Apply {
                target: args.target.clone(),
                protected: args.target == "protected",
            },
            Some(&mut confirm),
        )?;
        Ok(outcome.fold(
            |applied| format!("applied:{applied}"),
            |simulated| format!("simulated:{simulated}"),
        ))
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(sync::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn plan_destructive_command(app: TestApp) {
        app.invoke(["tool", "alpha", "--dry-run"])
            .run()
            .assert_success()
            .assert_stdout("simulated:would-sync:alpha\n");
        app.invoke(["tool", "alpha", "--yes", "--force"])
            .run()
            .assert_success()
            .assert_stdout("applied:synced:alpha:force=true\n");
        app.invoke(["tool", "protected", "--yes", "--force"])
            .run()
            .assert_exit(77)
            .assert_stderr_contains("target is protected");
    }
}

mod planned_middleware {
    use std::sync::Arc;

    use super::*;
    use coconsole::{Authorization, ExecutablePlan, Plan};

    struct Apply {
        target: String,
    }

    impl Plan for Apply {
        fn requires_confirmation(&self) -> bool {
            true
        }
    }

    impl ExecutablePlan for Apply {
        type Applied = String;
        type Simulated = String;

        fn simulate(&self) -> Result<String, CommandError> {
            Ok(format!("would-sync:{}", self.target))
        }

        fn apply(self, authorization: Authorization) -> Result<String, CommandError> {
            Ok(format!(
                "synced:{}:force={}",
                self.target,
                authorization.force()
            ))
        }
    }

    #[middleware]
    fn guard<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
        if next.positionals().any(|target| target == "protected") {
            return Err(CommandError::protection_blocked("target is protected"));
        }
        next.run()
    }

    #[derive(Args)]
    struct SyncArgs {
        #[positional]
        target: String,
        #[planned]
        authorization: Authorization,
    }

    #[command(middleware = [guard])]
    fn sync(#[args] args: SyncArgs, console: Arc<Console>) -> Result<String, CommandError> {
        let authorization = args.authorization.with_interactive(console.interactive());
        let mut confirm = console.confirmer("Apply these changes?");
        let outcome = coconsole::run_plan(
            authorization,
            Apply {
                target: args.target.clone(),
            },
            Some(&mut confirm),
        )?;
        Ok(outcome.fold(
            |applied| format!("applied:{applied}"),
            |simulated| format!("simulated:{simulated}"),
        ))
    }

    fn app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(sync::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = app)]
    fn destructive_planning_behind_middleware(app: TestApp) {
        app.invoke(["tool", "protected"])
            .run()
            .assert_exit(77)
            .assert_stderr_contains("target is protected");
        app.invoke(["tool", "alpha", "--dry-run"])
            .run()
            .assert_success()
            .assert_stdout("simulated:would-sync:alpha\n");
        app.invoke(["tool", "alpha", "--yes"])
            .run()
            .assert_success()
            .assert_stdout("applied:synced:alpha:force=false\n");
    }
}

mod console {
    use std::sync::Arc;

    use super::*;

    #[command]
    fn display(console: Arc<Console>) -> String {
        console.write_stdout(b"hello\n").expect("write stdout");
        "done".to_string()
    }

    #[coconsole::test]
    fn write_through_an_injected_console() {
        let console = TestConsole::builder()
            .stdin("yes\n")
            .interactive(true)
            .build();
        let result = display(console.console());
        assert_eq!(result, "done");
        assert_eq!(console.stdout().text(), "hello\n");
    }
}

mod secrets {
    use super::*;

    #[derive(Args)]
    struct ApiKeyArgs {
        #[secret]
        #[positional]
        api_key: String,
    }

    #[command]
    fn audit(#[args] args: ApiKeyArgs) -> String {
        format!("api key has {} bytes", args.api_key.len())
    }

    #[derive(Args)]
    struct LoginArgs {
        #[positional]
        token: String,
    }

    #[command]
    fn login(#[args] args: LoginArgs) -> Secret<String> {
        Secret::new(args.token)
    }

    fn audit_app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(audit::COMMAND)
                .expect("root composes"),
        )
    }

    fn login_app() -> TestApp {
        TestApp::new(
            Application::new("tool")
                .root(login::COMMAND)
                .expect("root composes"),
        )
    }

    #[coconsole::test(app = audit_app)]
    fn classify_a_secret_input(app: TestApp) {
        app.invoke(["tool", "abcdef"])
            .run()
            .assert_success()
            .assert_stdout("api key has 6 bytes\n");
    }

    #[coconsole::test(app = login_app)]
    fn keep_a_secret_out_of_output(app: TestApp) {
        app.invoke(["tool", "hunter2"])
            .run()
            .assert_exit(1)
            .assert_stdout_empty()
            .assert_stderr_contains("typed secret reached command output");
    }
}

mod daemon {
    use super::*;

    #[command]
    fn tick() -> String {
        "tick".to_string()
    }

    #[coconsole::test]
    fn daemon_loop_helper_runs_iterations() {
        let commands = Commands::compose(|commands| {
            commands.register(tick::COMMAND);
        })
        .expect("commands compose");
        let app = TestApp::new(
            Application::new("daemon")
                .commands(commands)
                .expect("app composes"),
        );
        let code = common::block_on(
            app.app()
                .daemon()
                .args(["daemon", "tick"])
                .max_iterations(1)
                .stop_on_failure(true)
                .run(),
        );
        assert_eq!(code, std::process::ExitCode::SUCCESS);
    }
}
