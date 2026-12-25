use ::renamed_facade::prelude::*;

#[before]
fn observe() -> Result<(), CommandError> {
    Ok(())
}

#[command(hooks = 1)]
fn not_an_array() {}

#[command(hooks = [1])]
fn not_a_path() {}

#[command(hooks = [observe], hooks = [observe])]
fn duplicate_option() {}

fn main() {}
