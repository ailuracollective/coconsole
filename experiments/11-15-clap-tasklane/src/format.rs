//! Rendering of tasks as single display lines.

use crate::task::Task;

pub(crate) fn task_line(task: &Task) -> String {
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
