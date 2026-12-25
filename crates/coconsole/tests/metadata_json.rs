//! Machine metadata document: every command, flattened leaf inputs, the
//! secret classification and never a secret value.

#![cfg(feature = "json")]

use coconsole::{App, Application, Args, Commands, command};

#[derive(Args)]
struct ServeArgs {
    #[positional(help = "Host to bind")]
    host: String,
    #[secret]
    #[option(default = "sentinel-default")]
    token: String,
    #[option(short = 'j')]
    jobs: u16,
    #[option(
        default = "text",
        requires = ["jobs"],
        conflicts = ["verbose"],
        help = "Output format"
    )]
    format: String,
    #[option]
    verbose: bool,
}

#[command]
fn serve(#[args] args: ServeArgs) -> String {
    let _ = &args.token;
    format!(
        "{} {} {} {}",
        args.host, args.jobs, args.format, args.verbose
    )
}

#[command(aliases = ["a"])]
fn add(#[positional] title: String) -> String {
    title
}

fn app() -> App {
    let commands = Commands::compose(|commands| {
        commands.register(serve::COMMAND);
        commands.group("task", |commands| {
            commands.register(add::COMMAND);
        });
    })
    .unwrap();
    Application::new("tool").commands(commands).unwrap()
}

#[test]
fn metadata_document_lists_every_command_with_flattened_inputs() {
    let document: serde_json::Value = serde_json::from_str(&app().metadata_json()).unwrap();
    assert_eq!(document["version"], "1.0.0");
    let commands = document["commands"].as_array().unwrap();
    assert_eq!(commands.len(), 2);

    assert_eq!(commands[0]["path"], serde_json::json!(["serve"]));
    assert_eq!(commands[0]["name"], "serve");
    assert_eq!(commands[0]["schema_version"], 2);
    let inputs = commands[0]["inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 5);

    assert_eq!(inputs[0]["name"], "host");
    assert_eq!(inputs[0]["kind"], "positional");
    assert_eq!(inputs[0]["help"], "Host to bind");
    assert_eq!(inputs[0]["validation"], "none");

    // The secret option is classified, its default is not published, and a
    // custom validator is disclosed as unrepresentable.
    assert_eq!(inputs[1]["name"], "token");
    assert_eq!(inputs[1]["secret"], true);
    assert!(inputs[1].get("default").is_none());

    assert_eq!(inputs[2]["name"], "jobs");
    assert_eq!(inputs[2]["short"], "j");
    assert_eq!(inputs[2]["validation"], "none");

    assert_eq!(inputs[3]["name"], "format");
    assert_eq!(inputs[3]["default"], "text");
    assert_eq!(inputs[3]["requires"], serde_json::json!(["jobs"]));
    assert_eq!(inputs[3]["conflicts"], serde_json::json!(["verbose"]));

    assert_eq!(inputs[4]["name"], "verbose");
    assert_eq!(inputs[4]["mode"], "switch");

    assert_eq!(commands[1]["path"], serde_json::json!(["task", "add"]));
    assert_eq!(commands[1]["aliases"], serde_json::json!(["a"]));
}

#[test]
fn metadata_document_is_deterministic_and_hides_secret_values() {
    let app = app();
    let first = app.metadata_json();
    assert_eq!(first, app.metadata_json());
    assert!(!first.contains("sentinel-default"), "{first}");
}

#[cfg(feature = "validation")]
#[test]
fn metadata_document_discloses_custom_validators() {
    #[derive(Args)]
    struct Validated {
        #[validate(int(min = 1))]
        #[option]
        jobs: u16,
    }

    #[command]
    fn validated(#[args] args: Validated) -> String {
        args.jobs.to_string()
    }

    let application = Application::new("tool").root(validated::COMMAND).unwrap();
    let document: serde_json::Value = serde_json::from_str(&application.metadata_json()).unwrap();
    assert_eq!(
        document["commands"][0]["inputs"][0]["validation"],
        "custom_unrepresentable"
    );
}
