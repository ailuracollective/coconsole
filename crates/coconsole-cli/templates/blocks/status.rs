/// Machine-readable application status.
#[derive(CommandOutput, serde::Serialize)]
#[coconsole(json)]
pub struct Status {
    /// Whether the application is running.
    pub running: bool,
}

impl std::fmt::Display for Status {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "running: {}", self.running)
    }
}

/// Reports the application status.
#[command]
pub fn status() -> Status {
    Status { running: true }
}
