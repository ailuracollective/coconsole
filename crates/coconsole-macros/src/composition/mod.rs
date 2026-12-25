//! Composition attributes that generate a module's `register_all` from
//! the item attributes already declared inside it.

mod app;
mod compose;
mod expand;

pub use self::app::app;
pub use self::compose::{compose_hooks, compose_services};
pub(crate) use self::expand::{commands, finish, hooks, parse_comma_paths, services};
