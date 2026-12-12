//! Command handlers. CLI parameters are annotated; unannotated parameters
//! are services resolved from the frozen registry.

use std::sync::Arc;

use coconsole::{CommandError, command};

use crate::{format::Formatter, store::Store};

fn check_field(value: &str, what: &str) -> Result<(), CommandError> {
    if value.is_empty() || value.chars().any(|c| c == '\t' || c == '\n' || c == '\r') {
        return Err(CommandError::invalid_usage(format!(
            "{what} must be non-empty and contain no tab or newline"
        )));
    }
    Ok(())
}

#[command]
pub(crate) fn add(
    #[arg] title: String,
    #[flag(short = 't')] tag: Vec<String>,
    #[flag(default = 2)] priority: u32,
    store: Arc<Store>,
    formatter: Formatter,
) -> Result<String, CommandError> {
    check_field(&title, "title")?;
    for tag in &tag {
        check_field(tag, "tag")?;
        if tag.contains(',') {
            return Err(CommandError::invalid_usage("tag must not contain ','"));
        }
    }
    if priority > 5 {
        return Err(CommandError::invalid_usage(
            "priority must be between 0 and 5",
        ));
    }
    let task = store.add(title, tag, priority)?;
    Ok(formatter.task_line(&task))
}

#[command]
pub(crate) fn list(
    #[flag] all: bool,
    #[flag(short = 't')] tag: Vec<String>,
    store: Arc<Store>,
    formatter: Formatter,
) -> Result<String, CommandError> {
    let tasks = store.load()?;
    let shown: Vec<String> = tasks
        .iter()
        .filter(|t| (all || !t.done) && tag.iter().all(|want| t.tags.contains(want)))
        .map(|t| formatter.task_line(t))
        .collect();
    if shown.is_empty() {
        Ok("(no tasks)".to_string())
    } else {
        Ok(shown.join("\n"))
    }
}

#[command]
pub(crate) fn done(
    #[arg] id: u64,
    store: Arc<Store>,
    formatter: Formatter,
) -> Result<String, CommandError> {
    let task = store.set_done(id)?;
    Ok(formatter.task_line(&task))
}

#[command]
pub(crate) fn remove(#[arg] id: u64, store: Arc<Store>) -> Result<String, CommandError> {
    let task = store.remove(id)?;
    Ok(format!("removed #{} {}", task.id, task.title))
}

#[command]
pub(crate) fn summary(store: Arc<Store>) -> Result<String, CommandError> {
    let tasks = store.load()?;
    let done = tasks.iter().filter(|t| t.done).count();
    let total = tasks.len();
    Ok(format!("open={} done={done} total={total}", total - done))
}

#[command]
pub(crate) async fn tick(#[arg] label: String) -> String {
    format!("tock:{label}")
}
