//! Singleton file-backed task storage.
//!
//! The path comes from `TASKLANE_FILE`, else `.tasklane.tsv` in the working
//! directory. Every mutation rewrites the whole file; atomicity and locking
//! semantics belong to POC-08, not to this spike.

use std::{
    fs::{OpenOptions, read_to_string, write},
    path::PathBuf,
};

use coconsole::{CommandError, singleton};

use crate::task::{Task, parse_line};

pub(crate) struct Store {
    path: PathBuf,
}

#[singleton]
pub(crate) fn store() -> Store {
    Store::new()
}

impl Store {
    fn new() -> Self {
        Self {
            path: std::env::var_os("TASKLANE_FILE")
                .map_or_else(|| PathBuf::from(".tasklane.tsv"), PathBuf::from),
        }
    }

    pub(crate) fn ensure(&self) -> Result<(), CommandError> {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map(|_| ())
            .map_err(|e| CommandError::general(format!("cannot open {}: {e}", self.path.display())))
    }

    pub(crate) fn load(&self) -> Result<Vec<Task>, CommandError> {
        match read_to_string(&self.path) {
            Ok(text) => text
                .lines()
                .enumerate()
                .map(|(index, line)| {
                    parse_line(line).ok_or_else(|| {
                        CommandError::general(format!(
                            "corrupt task file {} at line {}",
                            self.path.display(),
                            index + 1
                        ))
                    })
                })
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(CommandError::general(format!(
                "cannot read {}: {e}",
                self.path.display()
            ))),
        }
    }

    fn save(&self, tasks: &[Task]) -> Result<(), CommandError> {
        let mut text = String::new();
        for task in tasks {
            text.push_str(&task.to_tsv_line());
        }
        write(&self.path, text).map_err(|e| {
            CommandError::general(format!("cannot write {}: {e}", self.path.display()))
        })
    }

    pub(crate) fn add(
        &self,
        title: String,
        tags: Vec<String>,
        priority: u32,
    ) -> Result<Task, CommandError> {
        let mut tasks = self.load()?;
        let id = tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        let task = Task {
            id,
            title,
            tags,
            priority,
            done: false,
        };
        tasks.push(task.clone());
        self.save(&tasks)?;
        Ok(task)
    }

    pub(crate) fn set_done(&self, id: u64) -> Result<Task, CommandError> {
        let mut tasks = self.load()?;
        let task = tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| CommandError::invalid_usage(format!("no task #{id}")))?;
        task.done = true;
        let done = task.clone();
        self.save(&tasks)?;
        Ok(done)
    }

    pub(crate) fn remove(&self, id: u64) -> Result<Task, CommandError> {
        let mut tasks = self.load()?;
        let position = tasks
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| CommandError::invalid_usage(format!("no task #{id}")))?;
        let removed = tasks.remove(position);
        self.save(&tasks)?;
        Ok(removed)
    }
}
