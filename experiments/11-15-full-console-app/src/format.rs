//! Rendering of tasks as single display lines.

use coconsole::service;

use crate::task::Task;

pub(crate) struct Formatter;

impl Formatter {
    pub(crate) fn task_line(&self, task: &Task) -> String {
        let mark = if task.done { "x" } else { " " };
        let tags = if task.tags.is_empty() {
            String::new()
        } else {
            format!(" (tags: {})", task.tags.join(","))
        };
        format!(
            "[{mark}] #{} p{} {}{}",
            task.id, task.priority, task.title, tags
        )
    }
}

#[service]
pub(crate) fn formatter() -> Formatter {
    Formatter
}
