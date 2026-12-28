//! Examples from `crates/coconsole/docs/tutorial.md` exercised through the
//! consumer testing API.

mod common;

use coconsole::prelude::*;
use coconsole_testing::prelude::*;

#[derive(Args)]
struct GreetArgs {
    #[positional]
    name: String,
    #[option(short = 's', help = "Uppercase the greeting")]
    shout: bool,
}

#[middleware]
fn trace<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    eprintln!("-> {}", next.path().join(" "));
    next.run()
}

#[command(middleware = [trace])]
fn greet(#[args] args: GreetArgs) -> String {
    if args.shout {
        format!("HELLO, {}", args.name.to_uppercase())
    } else {
        format!("hello, {}", args.name)
    }
}

#[derive(CommandOutput, serde::Serialize)]
#[coconsole(json)]
struct Status {
    running: bool,
    version: &'static str,
}

impl std::fmt::Display for Status {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "running: {}, version: {}",
            self.running, self.version
        )
    }
}

#[command]
fn status() -> Status {
    Status {
        running: true,
        version: "0.1.0",
    }
}

#[derive(Args)]
struct AddArgs {
    #[positional]
    title: String,
}

#[command]
fn add(#[args] args: AddArgs) -> Result<String, CommandError> {
    if args.title.trim().is_empty() {
        return Err(CommandError::invalid_usage("task title must not be empty"));
    }
    Ok(format!("added task: {}", args.title))
}

#[commands]
mod task {
    use coconsole::prelude::*;

    #[command]
    pub fn list() -> String {
        "tasks:\n1. write the tutorial\n2. run it".to_string()
    }
}

fn tutorial_app() -> TestApp {
    // The task group is registered explicitly because `Commands::compose`
    // only accepts flat registration closures.
    let commands = Commands::compose(|commands| {
        commands.register(greet::COMMAND);
        commands.register(status::COMMAND);
        commands.register(add::COMMAND);
        commands.group("task", |commands| {
            let _ = task::register_all(commands);
        });
    })
    .expect("tutorial commands compose");
    TestApp::new(
        Application::new("getting-started")
            .commands(commands)
            .expect("tutorial app composes"),
    )
}

#[coconsole::test(app = tutorial_app)]
fn joins_tutorial_steps(app: TestApp) {
    app.invoke(["getting-started", "greet", "world"])
        .run()
        .assert_success()
        .assert_stdout("hello, world\n");

    app.invoke(["getting-started", "greet", "--shout", "world"])
        .run()
        .assert_success()
        .assert_stdout("HELLO, WORLD\n");

    app.invoke(["getting-started", "status"])
        .run()
        .assert_success()
        .assert_stdout("running: true, version: 0.1.0\n");

    app.invoke(["getting-started", "--json", "status"])
        .run()
        .assert_success()
        .assert_stdout("{\"running\":true,\"version\":\"0.1.0\"}\n");

    app.invoke(["getting-started", "add", ""])
        .run()
        .assert_exit(2)
        .assert_stdout_empty()
        .assert_stderr_contains("task title must not be empty");

    app.invoke(["getting-started", "add", "write tests"])
        .run()
        .assert_success()
        .assert_stdout("added task: write tests\n");

    app.invoke(["getting-started", "task", "list"])
        .run()
        .assert_success()
        .assert_stdout("tasks:\n1. write the tutorial\n2. run it\n");
}

#[derive(Args)]
struct PlainGreetArgs {
    #[positional]
    name: String,
}

#[command]
fn plain_greet(#[args] args: PlainGreetArgs) -> String {
    format!("hello, {}", args.name)
}

#[commands]
mod composed_commands {
    use coconsole::prelude::*;

    #[command]
    pub fn greet(#[positional] name: String) -> String {
        format!("hello, {name}")
    }
}

#[services]
mod composed_services {
    use coconsole::prelude::*;

    #[service]
    pub fn label() -> String {
        "tool".to_string()
    }
}

#[hooks]
mod composed_hooks {
    use coconsole::prelude::*;

    #[before]
    pub fn guard() -> Result<(), CommandError> {
        Ok(())
    }
}

app! {
    name: "tutorial-tool",
    services: [crate::composed_services],
    commands: [crate::composed_commands],
    hooks: [crate::composed_hooks],
}

fn composed_app() -> TestApp {
    TestApp::new(app::build().expect("generated tutorial app composes"))
}

#[coconsole::test(app = composed_app)]
fn generated_app_uses_declarative_composition(app: TestApp) {
    app.invoke(["tutorial-tool", "greet", "Ada"])
        .run()
        .assert_success()
        .assert_stdout("hello, Ada\n");
}

#[test]
fn plain_greet_example_also_runs() {
    let app = TestApp::new(
        Application::new("tool")
            .root(plain_greet::COMMAND)
            .expect("root composes"),
    );
    app.invoke(["tool", "Ada"])
        .run()
        .assert_success()
        .assert_stdout("hello, Ada\n");
}
