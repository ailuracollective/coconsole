use renamed_facade::test;

fn app() -> u32 {
    7
}

#[test]
fn plain_sync_test() {
    assert_eq!(2 + 2, 4);
}

#[test(app = app)]
fn fixture_test(app: u32) {
    assert_eq!(app, 7);
}

#[test(app = app)]
fn fixture_test_without_argument() {
    assert!(true);
}

#[test(app = app)]
fn fixture_test_with_marker(#[app] app: u32) {
    assert_eq!(app, 7);
}

fn main() {}
