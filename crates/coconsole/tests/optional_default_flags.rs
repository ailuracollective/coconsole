//! Optional and defaulted value flags bind through `#[option]`.

mod common;
use crate::common::execute_root;
use coconsole::{Application, command};

#[command]
fn greet(
    #[option] name: Option<String>,
    #[option(default = "human")] output: String,
    #[option(default = 4)] jobs: u32,
) -> String {
    format!("name={name:?} output={output} jobs={jobs}")
}

#[command]
fn seeded_optional(#[option(default = "seed")] nickname: Option<String>) -> String {
    format!("nickname={nickname:?}")
}

fn run(args: &[&str]) -> String {
    let app = Application::new("tool").root(greet::COMMAND).unwrap();
    let outcome = execute_root(&app, None, args).unwrap();
    common::returned(outcome)
}

#[test]
fn absent_optional_and_defaulted_flags_use_none_and_defaults() {
    assert_eq!(run(&["tool"]), "name=None output=human jobs=4");
}

#[test]
fn explicit_values_override_defaults_and_fill_optionals() {
    assert_eq!(
        run(&["tool", "--name", "ada", "--output", "json", "--jobs", "8"]),
        "name=Some(\"ada\") output=json jobs=8"
    );
}

#[test]
fn optional_flag_with_default_binds_some_of_the_default() {
    let app = Application::new("tool")
        .root(seeded_optional::COMMAND)
        .unwrap();
    let absent = execute_root(&app, None, ["tool"]).unwrap();
    assert_eq!(common::returned(absent), "nickname=Some(\"seed\")");

    let present = execute_root(&app, None, ["tool", "--nickname", "ada"]).unwrap();
    assert_eq!(common::returned(present), "nickname=Some(\"ada\")");
}

#[test]
fn optional_flag_alone_does_not_block_defaults() {
    assert_eq!(
        run(&["tool", "--name", "ada"]),
        "name=Some(\"ada\") output=human jobs=4"
    );
}
