//! Isolated `TestApp` construction: injected console, service instances and
//! per-application singleton state.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use coconsole::prelude::*;

use coconsole_testing::prelude::*;

#[command]
fn ask(console: Arc<Console>) -> Result<String, CommandError> {
    let mut line = String::new();
    console
        .read_line(&mut line)
        .map_err(|error| CommandError::general(error.to_string()))?;
    Ok(format!("read:{}", line.trim()))
}

#[coconsole::test]
fn injected_console_reaches_the_handler() {
    let console = TestConsole::builder()
        .stdin("yes\n")
        .interactive(true)
        .build();
    let app = TestApp::builder("tool")
        .commands(|commands| commands.register(ask::COMMAND))
        .console(console)
        .build()
        .expect("test app builds");
    app.invoke(["tool", "ask"])
        .run()
        .assert_success()
        .assert_stdout("read:yes\n");
}

#[singleton]
fn label() -> String {
    "real".to_string()
}

#[command]
fn show_label(label: Arc<String>) -> String {
    label.to_string()
}

#[coconsole::test]
fn service_instance_override_reaches_the_handler() {
    let app = TestApp::builder("tool")
        .services(|services| services.register(label::SERVICE).expect("register label"))
        .service(label::SERVICE_KEY, Arc::new("fake".to_string()))
        .commands(|commands| commands.register(show_label::COMMAND))
        .build()
        .expect("test app builds");
    app.invoke(["tool", "show-label"])
        .run()
        .assert_success()
        .assert_stdout("fake\n");
}

static BUILDS: AtomicUsize = AtomicUsize::new(0);

pub struct Counted(usize);

#[singleton]
fn counted() -> Counted {
    Counted(BUILDS.fetch_add(1, Ordering::SeqCst) + 1)
}

#[command]
fn show_counted(counted: Arc<Counted>) -> String {
    counted.0.to_string()
}

fn counted_app() -> TestApp {
    TestApp::builder("tool")
        .services(|services| {
            services
                .register(counted::SERVICE)
                .expect("register counted")
        })
        .commands(|commands| commands.register(show_counted::COMMAND))
        .build()
        .expect("test app builds")
}

#[coconsole::test]
fn each_test_application_has_its_own_singletons() {
    let first = counted_app();
    let first_id = first.invoke(["tool", "show-counted"]).run().stdout;
    // The singleton is cached inside one application...
    assert_eq!(
        first.invoke(["tool", "show-counted"]).run().stdout,
        first_id
    );
    // ...and a second application starts from a fresh registry.
    let second_id = counted_app().invoke(["tool", "show-counted"]).run().stdout;
    assert_ne!(second_id, first_id);
}

#[coconsole::test]
fn missing_command_tree_is_a_build_error() {
    let error = TestApp::builder("tool").build().expect_err("no commands");
    assert!(
        error.to_string().contains("needs a command tree"),
        "{error}"
    );
}
