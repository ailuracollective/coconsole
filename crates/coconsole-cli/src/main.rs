//! Developer CLI for Coconsole.
//!
//! The CLI is itself a declarative Coconsole application and follows the
//! layered layout it generates: `commands` owns the command surface, and
//! `app!` composes it with the service and hook areas. It has no consumer
//! runtime role; end-user applications are built on the `coconsole` facade
//! library.

mod codegen;
mod commands;
mod doctor;
mod hooks;
mod scaffold;
mod services;
#[cfg(test)]
mod test_support;
mod validators;

use coconsole::prelude::*;

app! {
    name: "coconsole",
    services: [crate::services::services],
    commands: [
        crate::commands::doctor::commands,
        crate::commands::generate::commands,
        crate::commands::new::commands,
    ],
    hooks: [crate::hooks::hooks]
}

fn main() -> Run {
    app::run()
}
