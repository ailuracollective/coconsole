//! Project scaffolding: validated names, rendered templates and safe writes.
//!
//! Split by responsibility: `request` holds the inputs and failures,
//! `template` renders the file set, and `create` validates and writes it.

mod create;
mod request;
mod template;

pub use create::{Rendered, create, render};
pub use request::{CreateError, NewProject};

pub(crate) use create::validate_name;
pub(crate) use template::{validate_part, validate_template};
