use renamed_facade::command;

#[command]
fn conditional_parameter(#[cfg(any())] value: u32) {
    let _ = value;
}

#[command]
fn conditional_option(
    #[cfg_attr(all(), option)]
    #[option]
    flag: bool,
) {
    let _ = flag;
}

fn main() {}
