use ::renamed_facade::{Application, Commands, OutputMode, command};

#[command]
fn plain() -> String {
    "plain".to_string()
}

// machine = false: this leaf refuses machine mode.
#[command(machine = false)]
fn guarded() -> String {
    "guarded".to_string()
}

// The named-reuse form accepts the same option for this registration only.
#[command(reuse = plain, name = "plain-off", machine = false)]
struct PlainOff;

fn main() {
    // The handler's own descriptor records its refusal; the reused
    // handler's declaration is unchanged.
    assert!(guarded::COMMAND.machine_disabled());
    assert!(!plain::COMMAND.machine_disabled());

    let commands = Commands::compose(|commands| {
        commands.register(plain::COMMAND);
        commands.register(guarded::COMMAND);
        commands.register(PlainOff::COMMAND);
    })
    .unwrap();
    let app = Application::new("tool").commands(commands).unwrap();

    // Per-call Machine resolves text on a machine = false leaf, with
    // or without the json feature.
    let outcome = app
        .capture(["tool", "guarded"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "guarded\n");
    assert_eq!(outcome.stderr, "");

    // The reuse registration carries its own refusal.
    let outcome = app
        .capture(["tool", "plain-off"])
        .output_mode(OutputMode::Machine)
        .run();
    assert_eq!(outcome.exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(outcome.stdout, "plain\n");
    assert_eq!(outcome.stderr, "");
}
