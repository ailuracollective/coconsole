/// Formats task lines.
#[derive(Clone, Copy, Debug)]
pub struct Formatter;

impl Formatter {
    /// Renders one task.
    pub fn task(self, title: &str) -> String {
        format!("- {title}")
    }
}

/// Builds the formatter.
#[service]
pub fn formatter() -> Formatter {
    Formatter
}
