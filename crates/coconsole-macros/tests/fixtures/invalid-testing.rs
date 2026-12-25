use renamed_facade::test;

fn app() -> u32 {
    7
}

#[test(unknown = 1)]
fn unknown_option() {}

#[test(app = app, app = app)]
fn duplicate_app() {}

#[test(app = app)]
async fn async_rejected() {}

#[test(app = app)]
fn generic_rejected<T>() {}

#[test(app = app)]
fn two_arguments(first: u32, second: u32) {
    let _ = (first, second);
}

#[test]
fn parameter_without_factory(app: u32) {
    let _ = app;
}

#[test(app = app)]
fn unsupported_parameter_attribute(#[other] app: u32) {
    let _ = app;
}

#[test(app = app)]
unsafe fn unsafe_rejected() {}

#[test(app = app)]
const fn const_rejected() {}

fn main() {}
