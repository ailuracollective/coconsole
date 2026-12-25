//! The `doctor` command.

#[coconsole::commands]
pub mod commands {
    use coconsole::prelude::*;

    /// Inputs accepted by `doctor`.
    #[derive(Args)]
    pub struct DoctorArgs {
        /// Project directory.
        #[option(help = "Project directory (default: .)")]
        pub directory: Option<String>,
    }

    /// Checks the project's files and generator markers.
    #[command]
    pub fn doctor(#[args] args: DoctorArgs) -> Result<String, CommandError> {
        use crate::doctor as diagnostics;

        let root = match args.directory {
            Some(directory) => std::path::PathBuf::from(directory),
            None => crate::commands::current_dir()?,
        };
        let report = diagnostics::diagnose(&root);
        let rendered = report.render();
        if report.healthy() {
            Ok(rendered)
        } else {
            Err(CommandError::general(rendered))
        }
    }
}
