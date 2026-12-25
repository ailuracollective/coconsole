use ::renamed_facade::command;

// A raw identifier with the same effective positional name is still a duplicate.
#[command]
fn duplicate(#[positional] value: bool, #[positional] r#value: bool) {}

fn main() {}
