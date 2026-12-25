use super::entry::{DeclaredGlobals, RegisteredCommand};
use super::*;
use crate::core_contracts::metadata::CommandMetadata;
use crate::core_contracts::metadata::{
    CommandIdentity, CommandName, InputKind, PublicInput, SchemaVersion, ValidationRepresentability,
};

use crate::execution::GlobalFlags;

fn register_aliased(commands: &mut Commands) {
    // Technical metadata fixture: public alias declaration syntax is separate.
    commands.register(generated_command(
        (),
        |_| {
            const ALIASES: &[CommandName<'static>] = &[CommandName::new("b")];
            CommandMetadata::new(
                CommandIdentity::new(
                    CommandName::new("build"),
                    CommandName::new("build"),
                    ALIASES,
                ),
                SchemaVersion::new(1),
                &[],
            )
        },
        None,
        None,
        false,
    ));
}

#[test]
fn aliases_are_local_and_resolve_to_canonical_ancestry() {
    // The alias can be reused in separate scopes, but does not appear in help names.
    let scope = Commands::compose(|commands| {
        commands.group("project", register_aliased);
        commands.group("ci", register_aliased);
    })
    .unwrap();
    assert_eq!(
        scope.resolve_path(&["project", "b"]),
        Some(vec!["project", "build"])
    );
    assert_eq!(scope.resolve_path(&["ci", "b"]), Some(vec!["ci", "build"]));
    assert!(scope.resolve_path(&["b"]).is_none());
    assert_eq!(
        scope
            .subcommands("project")
            .unwrap()
            .names()
            .collect::<Vec<_>>(),
        ["build"]
    );
}

#[test]
fn a_command_alias_participates_in_the_same_scope_as_group_names() {
    // Test both registration orders: neither type of node wins a collision.
    for group_first in [false, true] {
        let error = Commands::compose(|commands| {
            if group_first {
                commands.group("b", |_| {});
                register_aliased(commands);
            } else {
                register_aliased(commands);
                commands.group("b", |_| {});
            }
        })
        .unwrap_err();
        assert_eq!(
            error,
            RegistrationError::DuplicateSpelling {
                spelling: "b",
                first: if group_first { "b" } else { "build" },
                second: if group_first { "build" } else { "b" },
            }
        );
    }
}

#[test]
fn invalid_input_metadata_prevents_composition() {
    // Exercise the internal guard with malformed metadata without making
    // raw metadata a supported registration surface.
    const INPUT: PublicInput<'static> = PublicInput::new(
        CommandName::new("target"),
        InputKind::Positional {
            help: None,
            value_shape: None,
        },
        ValidationRepresentability::None,
    );
    const INPUTS: &[PublicInput<'static>] = &[INPUT, INPUT];
    const BAD: CommandMetadata<'static> = CommandMetadata::new(
        CommandIdentity::new(CommandName::new("build"), CommandName::new("build"), &[]),
        SchemaVersion::new(1),
        INPUTS,
    );
    let error = Commands::compose(|commands| {
        commands
            .scope
            .entries
            .push(Entry::Command(RegisteredCommand {
                metadata: BAD,
                machine_disabled: false,
                adapter: None,
                async_adapter: None,
                command_hooks: None,
            }))
    })
    .unwrap_err();
    assert_eq!(
        error,
        RegistrationError::DuplicateInput {
            command: "build",
            input: "target"
        }
    );
}

#[test]
fn declared_globals_install_once_and_validate_duplicates_and_nesting() {
    fn flags() -> GlobalFlags {
        crate::execution::generated_globals(&[], |_| Ok(Box::new(())))
    }

    let mut commands = Commands::new();
    assert!(commands.scope.global_flags().is_none());
    declare_console_globals(&mut commands, flags());
    let installed = commands
        .scope
        .global_flags()
        .expect("one declared global group");
    assert!(installed.inputs.is_empty());
    assert!(commands.scope.validate(true).is_ok());

    declare_console_globals(&mut commands, flags());
    assert_eq!(
        commands.scope.validate(true),
        Err(RegistrationError::DuplicateGlobalGroup)
    );

    let nested = CommandSet {
        entries: Vec::new(),
        globals: DeclaredGlobals::One(flags()),
    };
    assert_eq!(
        nested.validate(false),
        Err(RegistrationError::NestedGlobalGroup)
    );
}

#[test]
fn registration_error_source_only_exists_for_group_errors() {
    use std::error::Error as _;

    let grouped = RegistrationError::InGroup {
        group: "project",
        source: Box::new(RegistrationError::DuplicateGlobalGroup),
    };
    let source = grouped.source().expect("grouped error source");
    assert_eq!(
        format!("{source}"),
        format!("{}", RegistrationError::DuplicateGlobalGroup)
    );

    assert!(RegistrationError::DuplicateGlobalGroup.source().is_none());
}
