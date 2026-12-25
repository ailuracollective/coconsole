use ::renamed_facade::{test_service, test_singleton};

mod production {
    use ::renamed_facade::singleton;

    #[singleton]
    pub fn target() -> u32 {
        0
    }
}

#[test_service]
#[::renamed_facade::service]
fn missing_replaces() -> u32 {
    1
}

#[test_service(replaces = crate::production::target::SERVICE, replaces = crate::production::target::SERVICE)]
#[::renamed_facade::service]
fn duplicate_replaces() -> u32 {
    1
}

#[test_service(replaces = crate::production::target::SERVICE)]
fn missing_activation() -> u32 {
    1
}

#[test_service(replaces = crate::production::target::SERVICE)]
#[::renamed_facade::command]
fn combined_activation() -> u32 {
    1
}

#[test_singleton(replaces = crate::production::target::SERVICE)]
#[::renamed_facade::service]
fn wrong_lifetime() -> u32 {
    1
}

#[test_service(bogus = crate::production::target::SERVICE)]
#[::renamed_facade::service]
fn unknown_option() -> u32 {
    1
}

fn main() {}
