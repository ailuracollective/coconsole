//! The `new` command.

#[coconsole::commands]
pub mod commands {
    use coconsole::prelude::*;

    use crate::scaffold::{self, CreateError, NewProject};

    /// Inputs accepted by `new`.
    #[derive(Args)]
    pub struct NewArgs {
        /// Project name, used as the package and application name.
        #[positional(help = "Project name and generated package name")]
        #[validate(function = crate::validators::package_name)]
        pub name: String,
        /// Parent directory of the generated project.
        #[option(help = "Parent directory for the project (default: .)")]
        pub directory: Option<String>,
        /// Project template: `minimal` (default), `standard`, `advanced` or
        /// `custom`.
        #[option(help = "Project template: minimal (default), standard, advanced or custom")]
        #[validate(function = crate::validators::template_name)]
        pub template: Option<String>,
        /// Extra template parts, repeatable.
        #[option(
            help = "Add a template part (repeatable): command, group, service, singleton, hook, test, agents, config, json"
        )]
        #[validate(inner = crate::validators::TemplatePart)]
        pub with: Vec<String>,
        /// Local facade crate used instead of the published version.
        #[option(help = "Depend on a local coconsole facade crate")]
        pub facade_path: Option<String>,
        /// Render the file set without writing it.
        #[option(help = "List the files that would be created without writing")]
        pub dry_run: bool,
    }

    /// Creates a new Coconsole application.
    #[command]
    pub fn new(#[args] args: NewArgs) -> Result<String, CommandError> {
        let request = NewProject {
            name: &args.name,
            directory: args.directory.as_deref().unwrap_or("."),
            template: args.template.as_deref().unwrap_or("minimal"),
            parts: &args.with,
            facade_path: args.facade_path.as_deref(),
        };
        if args.dry_run {
            let rendered: scaffold::Rendered = scaffold::render(&request).map_err(create_error)?;
            return Ok(rendered.summary());
        }
        scaffold::create(&request).map_err(create_error)
    }

    /// Maps a scaffolding failure to the framework's classified error.
    fn create_error(error: CreateError) -> CommandError {
        match error {
            CreateError::InvalidName { .. }
            | CreateError::InvalidTemplate { .. }
            | CreateError::InvalidPart { .. } => CommandError::invalid_usage(error.to_string()),
            CreateError::TargetOccupied { .. } | CreateError::InvalidFacadePath { .. } => {
                CommandError::general(error.to_string())
            }
            CreateError::Io { path, source } => crate::commands::filesystem_error(&path, source),
        }
    }
}
