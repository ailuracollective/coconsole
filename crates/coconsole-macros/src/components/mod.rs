//! Macro entry-point components: the attribute, derive and
//! function-like macros exposed from the crate root. Shared
//! infrastructure (support, signature, inputs, validation, the
//! generic macro helpers in `macro/`) stays outside this module.

mod builder;

pub(crate) use builder::BaseBuilder;

pub(crate) mod cli;
pub(crate) mod command;
pub(crate) mod composition;
pub(crate) mod derives;
pub(crate) mod hook;
pub(crate) mod middleware;
pub(crate) mod service;
pub(crate) mod test;

pub(crate) use cli::CliBuilder;
pub(crate) use command::CommandBuilder;
pub(crate) use hook::HookBuilder;
pub(crate) use middleware::MiddlewareBuilder;
pub(crate) use service::ServiceBuilder;
