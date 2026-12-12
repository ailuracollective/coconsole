//! The task record and its TSV row encoding (identical format to the
//! coconsole experiment, so both binaries share one data file).

#[derive(Clone, Debug)]
pub(crate) struct Task {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) tags: Vec<String>,
    pub(crate) priority: u32,
    pub(crate) done: bool,
}

impl Task {
    pub(crate) fn to_tsv_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\n",
            self.id,
            self.priority,
            u8::from(self.done),
            self.tags.join(","),
            self.title
        )
    }
}

pub(crate) fn parse_line(line: &str) -> Option<Task> {
    let mut fields = line.splitn(5, '\t');
    let id: u64 = fields.next()?.parse().ok()?;
    let priority: u32 = fields.next()?.parse().ok()?;
    let done = match fields.next()? {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    let tags_field = fields.next()?;
    let tags = if tags_field.is_empty() {
        Vec::new()
    } else {
        tags_field.split(',').map(str::to_string).collect()
    };
    let title = fields.next()?.to_string();
    Some(Task {
        id,
        title,
        tags,
        priority,
        done,
    })
}
