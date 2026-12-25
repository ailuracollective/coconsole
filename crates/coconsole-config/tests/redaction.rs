//! Redaction: source failures never echo configuration values.

mod common;

use coconsole_config::{ConfigSource, TomlFileSource};
use common::test_dir;

const SENTINEL: &str = "sentinel-secret-value";

#[test]
fn parse_error_never_echoes_the_offending_content() {
    let dir = test_dir("verification-parse-redaction");
    let path = dir.write("bad.toml", &format!("token = \"{SENTINEL}\"\nnot valid ["));

    let error = TomlFileSource::new(&path).load().expect_err("invalid TOML");

    for rendered in [error.to_string(), format!("{error:?}")] {
        assert!(!rendered.contains(SENTINEL), "{rendered}");
    }
}
