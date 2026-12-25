//! Layered loading assembly: precedence, sole source, absent files and
//! explicit-file errors.

mod common;

use coconsole_config::{LoadError, Loader, SourceDocument, Value};
use common::{document, table, test_dir};

fn defaults() -> SourceDocument {
    document(
        "defaults",
        &[(
            "server",
            table(&[
                ("port", Value::Int(1)),
                ("host", Value::String("defaults".to_string())),
            ]),
        )],
    )
}

#[test]
fn loads_layers_in_precedence_order() {
    let dir = test_dir("verification-loader");
    let user = dir.write("user.toml", "[server]\nport=2\nhost='user'\n");
    let project = dir.write("project.toml", "[server]\nport=3\n");

    let merged = Loader::new()
        .defaults(defaults())
        .user_file(&user)
        .project_file(&project)
        .overrides(document(
            "overrides",
            &[("server", table(&[("port", Value::Int(4))]))],
        ))
        .load()
        .expect("layers load");

    assert_eq!(merged.value_at("server.port"), Some(&Value::Int(4)));
    assert_eq!(
        merged.value_at("server.host"),
        Some(&Value::String("user".to_string()))
    );
    assert_eq!(
        merged.source_of("server.port").map(|origin| origin.label()),
        Some("overrides")
    );
    assert_eq!(
        merged.source_of("server.host").map(|origin| origin.label()),
        Some("user")
    );
}

#[test]
fn skips_absent_optional_files() {
    let dir = test_dir("verification-loader-missing");

    let merged = Loader::new()
        .user_file(dir.path().join("absent.toml"))
        .project_file(dir.path().join("absent-project.toml"))
        .load()
        .expect("absent optional files are skipped");

    assert!(merged.root().is_empty());
}

#[test]
fn explicit_config_must_exist() {
    let dir = test_dir("verification-loader-explicit-missing");

    let error = Loader::new()
        .config_file(dir.path().join("missing.toml"))
        .load()
        .expect_err("an explicit config file must exist");

    assert!(matches!(error, LoadError::Source(_)), "{error}");
}

#[test]
fn config_file_is_the_sole_source() {
    let dir = test_dir("verification-loader-sole");
    let user = dir.write("user.toml", "[server]\nport=2\n");
    let sole = dir.write("sole.toml", "[server]\nport=9\n");

    let merged = Loader::new()
        .defaults(defaults())
        .user_file(&user)
        .config_file(&sole)
        .load()
        .expect("sole source loads");

    assert_eq!(merged.value_at("server.port"), Some(&Value::Int(9)));
    // Defaults still fill keys the sole source does not declare.
    assert_eq!(
        merged.value_at("server.host"),
        Some(&Value::String("defaults".to_string()))
    );
    assert_eq!(
        merged.source_of("server.port").map(|origin| origin.label()),
        Some("config")
    );
}

#[cfg(feature = "environment")]
#[test]
fn maps_environment_variables() {
    use coconsole_config::EnvironmentSnapshot;

    let merged = Loader::new()
        .environment(
            Box::new(EnvironmentSnapshot::from_pairs([("APP_PORT", "8080")])),
            vec![("APP_PORT".to_string(), "server.port".to_string())],
        )
        .load()
        .expect("environment layer loads");

    assert_eq!(
        merged.value_at("server.port"),
        Some(&Value::String("8080".to_string()))
    );
    assert_eq!(
        merged.source_of("server.port").map(|origin| origin.label()),
        Some("environment")
    );
}
