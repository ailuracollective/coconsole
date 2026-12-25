use ::renamed_facade::command;

#[command]
fn bad_arg_value(#[positional(help = 42)] name: String) {}

#[command]
fn bad_arg_option(#[positional(short = 'x')] name: String) {}

#[command]
fn bad_flag_duplicate(#[option(help = "one", help = "two")] shout: bool) {}

#[command]
fn bad_flag_value(#[option(help = 42)] shout: bool) {}

fn main() {}
