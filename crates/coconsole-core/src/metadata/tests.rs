use super::{CommandIdentity, CommandMetadata, CommandName};
use super::{
    validate_command_identities, validate_command_identities_all, validate_command_spellings,
};
use crate::test_support::SCHEMA_V1;

#[test]
fn validate_identities_rejects_self_and_cross_identity_collisions() {
    let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
    let self_colliding = CommandIdentity::new(
        CommandName::new("deploy"),
        CommandName::new("deploy"),
        &dup_aliases,
    );
    let err = validate_command_identities(std::iter::once(&self_colliding))
        .expect_err("duplicate alias within one identity");
    assert_eq!(err.spelling.as_str(), "ship");
    assert_eq!(err.first.as_str(), "deploy");
    assert_eq!(err.second.as_str(), "deploy");

    let aliases = [CommandName::new("ship")];
    let first = CommandIdentity::new(
        CommandName::new("deploy-src"),
        CommandName::new("deploy"),
        &aliases,
    );
    let second = CommandIdentity::new(CommandName::new("ship-src"), CommandName::new("ship"), &[]);
    let err = validate_command_identities([&first, &second].iter().copied())
        .expect_err("alias of first collides with effective name of second");
    assert_eq!(err.spelling.as_str(), "ship");
    assert_eq!(err.first.as_str(), "deploy-src");
    assert_eq!(err.second.as_str(), "ship-src");

    let a = CommandIdentity::new(CommandName::new("build"), CommandName::new("build"), &[]);
    let b = CommandIdentity::new(CommandName::new("test"), CommandName::new("test"), &[]);
    assert!(validate_command_identities([&a, &b].iter().copied()).is_ok());
}

#[test]
fn validate_command_spellings_rejects_duplicate_effective_names() {
    let meta = |declared: &'static str, effective: &'static str| {
        CommandMetadata::new(
            CommandIdentity::new(CommandName::new(declared), CommandName::new(effective), &[]),
            SCHEMA_V1,
            &[],
        )
    };
    let first = meta("deploy-src", "deploy");
    let second = meta("ship-src", "deploy");
    let err = validate_command_spellings(&[first, second]).expect_err("duplicate effective name");
    assert_eq!(err.spelling.as_str(), "deploy");
    assert_eq!(err.first.as_str(), "deploy-src");
    assert_eq!(err.second.as_str(), "ship-src");

    let a = meta("build", "build");
    let b = meta("test", "test");
    assert!(validate_command_spellings(&[a, b]).is_ok());
}

#[test]
fn validate_all_collects_self_and_cross_identity_collisions() {
    let dup_aliases = [CommandName::new("ship"), CommandName::new("ship")];
    let self_dup = CommandIdentity::new(
        CommandName::new("deploy-src"),
        CommandName::new("deploy"),
        &dup_aliases,
    );
    let second = CommandIdentity::new(CommandName::new("ship-src"), CommandName::new("ship"), &[]);
    let third = CommandIdentity::new(
        CommandName::new("deploy-2-src"),
        CommandName::new("deploy"),
        &[],
    );
    let collisions = validate_command_identities_all([&self_dup, &second, &third].iter().copied());
    let found: Vec<_> = collisions
        .iter()
        .map(|collision| {
            (
                collision.spelling.as_str(),
                collision.first.as_str(),
                collision.second.as_str(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("ship", "deploy-src", "deploy-src"),
            ("ship", "deploy-src", "ship-src"),
            ("deploy", "deploy-src", "deploy-2-src"),
        ]
    );

    let clean = CommandIdentity::new(CommandName::new("build"), CommandName::new("build"), &[]);
    assert!(validate_command_identities_all([&clean].iter().copied()).is_empty());
}
