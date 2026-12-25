//! Group-scope collision validation at registration time: collisions are
//! diagnosed when the descriptor is composed, not in a compile-time const.

use coconsole::{Args, Commands, RegistrationError, command};

#[derive(Args)]
struct Options {
    #[option(short = 'j')]
    jobs: u16,
}

#[command]
fn long(#[args] options: Options, #[option] jobs: u32) {
    let _ = (options.jobs, jobs);
}

#[command]
fn short(#[option(short = 'j')] join: bool, #[args] options: Options) {
    let _ = (join, options.jobs);
}

#[test]
fn group_member_collision_with_later_direct_name_fails_at_composition() {
    let error = Commands::compose(|commands| {
        commands.register(long::COMMAND);
    })
    .unwrap_err();
    assert_eq!(
        error,
        RegistrationError::DuplicateInput {
            command: "long",
            input: "jobs",
        }
    );
}

#[test]
fn group_member_collision_with_earlier_direct_short_fails_at_composition() {
    let error = Commands::compose(|commands| {
        commands.register(short::COMMAND);
    })
    .unwrap_err();
    assert_eq!(
        error,
        RegistrationError::DuplicateInput {
            command: "short",
            input: "jobs",
        }
    );
}
