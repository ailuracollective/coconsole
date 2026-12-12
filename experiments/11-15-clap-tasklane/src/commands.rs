//! Command handlers: parsed arguments in, rendered text out.

use crate::{
    cli::{AddArgs, ListArgs},
    error::AppError,
    format::task_line,
    store::Store,
};

fn check_field(value: &str, what: &str) -> Result<(), AppError> {
    if value.is_empty() || value.chars().any(|c| c == '\t' || c == '\n' || c == '\r') {
        return Err(AppError::invalid_usage(format!(
            "{what} must be non-empty and contain no tab or newline"
        )));
    }
    Ok(())
}

pub(crate) fn add(store: &Store, args: AddArgs) -> Result<String, AppError> {
    check_field(&args.title, "title")?;
    for tag in &args.tag {
        check_field(tag, "tag")?;
        if tag.contains(',') {
            return Err(AppError::invalid_usage("tag must not contain ','"));
        }
    }
    if args.priority > 5 {
        return Err(AppError::invalid_usage("priority must be between 0 and 5"));
    }
    let task = store.add(args.title, args.tag, args.priority)?;
    Ok(task_line(&task))
}

pub(crate) fn list(store: &Store, args: ListArgs) -> Result<String, AppError> {
    let tasks = store.load()?;
    let shown: Vec<String> = tasks
        .iter()
        .filter(|t| (args.all || !t.done) && args.tag.iter().all(|want| t.tags.contains(want)))
        .map(task_line)
        .collect();
    if shown.is_empty() {
        Ok("(no tasks)".to_string())
    } else {
        Ok(shown.join("\n"))
    }
}

pub(crate) fn done(store: &Store, id: u64) -> Result<String, AppError> {
    let task = store.set_done(id)?;
    Ok(task_line(&task))
}

pub(crate) fn remove(store: &Store, id: u64) -> Result<String, AppError> {
    let task = store.remove(id)?;
    Ok(format!("removed #{} {}", task.id, task.title))
}

pub(crate) fn summary(store: &Store) -> Result<String, AppError> {
    let tasks = store.load()?;
    let done = tasks.iter().filter(|t| t.done).count();
    let total = tasks.len();
    Ok(format!("open={} done={done} total={total}", total - done))
}

pub(crate) fn tick(label: String) -> String {
    format!("tock:{label}")
}
