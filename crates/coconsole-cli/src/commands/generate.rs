//! The `generate` command.
//!
//! One command selects the item kind instead of a nested command group: a
//! declarative group must live inside its parent's inline module, which would
//! put every generator back into one file.

#[coconsole::commands]
pub mod commands {
    use coconsole::prelude::*;

    use crate::codegen::{self, GenerateError, Item};

    /// Inputs accepted by `generate`.
    #[derive(Args)]
    pub struct GenerateArgs {
        /// Item kind to generate.
        #[positional(help = "Item kind: command, service, singleton or hook")]
        #[validate(function = crate::validators::item_kind)]
        pub kind: String,
        /// Item name, a Rust identifier fragment.
        #[positional(help = "Item name")]
        #[validate(function = crate::validators::item_name)]
        pub name: String,
        /// Hook phase to generate.
        #[option(help = "Hook phase for `hook`: before (default), after or finally")]
        #[validate(function = crate::validators::hook_phase)]
        pub phase: Option<String>,
        /// Render the change without writing it.
        #[option(help = "Show the change that would be written without writing")]
        pub dry_run: bool,
    }

    /// Adds one declarative item to the current project.
    #[command]
    pub fn generate(#[args] args: GenerateArgs) -> Result<String, CommandError> {
        let item = Item::parse_kind(&args.kind, args.phase.as_deref())
            .map_err(CommandError::invalid_usage)?;
        run_generator(item, &args.name, args.dry_run)
    }

    /// Runs one generator from the current directory.
    fn run_generator(item: Item, name: &str, dry_run: bool) -> Result<String, CommandError> {
        let root = crate::commands::current_dir()?;
        if dry_run {
            return codegen::render(&root, item, name)
                .map(|rendered| rendered.summary())
                .map_err(generate_error);
        }
        codegen::generate(&root, item, name).map_err(generate_error)
    }

    /// Maps a generation failure to the framework's classified error.
    fn generate_error(error: GenerateError) -> CommandError {
        match error {
            GenerateError::InvalidName { .. } => CommandError::invalid_usage(error.to_string()),
            GenerateError::ProjectNotFound { .. }
            | GenerateError::MissingMarker { .. }
            | GenerateError::AlreadyExists { .. } => CommandError::general(error.to_string()),
            GenerateError::Io { path, source } => crate::commands::filesystem_error(&path, source),
        }
    }
}
