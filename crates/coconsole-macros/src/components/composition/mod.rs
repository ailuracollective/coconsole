//! Composition attributes that generate a module's `register_all` from
//! the item attributes already declared inside it.

mod app;
mod compose;
mod expand;
mod options;

pub use self::app::app;
pub use self::compose::{compose_commands, compose_hooks, compose_services};
pub(crate) use self::expand::{commands, finish, hooks, services};
