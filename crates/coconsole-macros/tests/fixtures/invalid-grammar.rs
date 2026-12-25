use ::renamed_facade::{Args, Authorization, Config, before, command, service};

#[command]
fn empty_option(#[option()] flag: bool) {}

#[command]
fn empty_positional(#[positional()] value: String) {
    let _ = value;
}

#[command]
extern "C" fn explicit_abi() {}

#[command]
fn borrowed_input(#[positional] value: &'static str) {
    let _ = value;
}

#[command]
fn borrowed_unmarked(value: &str) {
    let _ = value;
}

#[command]
fn foreign_marker(#[context] context: ::renamed_facade::ExecutionContext) {
    let _ = context;
}

#[before]
#[service]
fn cross_activation() {}

#[service]
fn inject_typo(#[inject(kye = "x")] value: String) -> String {
    value
}

#[derive(Args)]
struct DuplicatePlanned {
    #[planned]
    first: Authorization,
    #[planned]
    second: Authorization,
}

#[derive(Args)]
struct Inner {
    #[positional]
    value: u32,
}

#[derive(Args)]
struct ValidatedGroup {
    #[args]
    #[validate(int(min = 1))]
    inner: Inner,
}

#[derive(Config)]
struct DuplicateSecret {
    #[secret]
    #[secret]
    value: String,
}

::renamed_facade::app! {
    name: "first",
    name: "second",
    hooks: []
}

fn main() {}
