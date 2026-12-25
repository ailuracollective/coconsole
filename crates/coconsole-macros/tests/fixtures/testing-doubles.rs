use ::renamed_facade::{service, singleton};

mod production {
    use ::renamed_facade::{service, singleton};

    #[singleton]
    pub fn clock() -> u32 {
        1
    }

    #[service]
    pub fn counter() -> u32 {
        1
    }
}

mod doubles {
    use ::renamed_facade::{service, singleton, test_service, test_singleton};

    #[test_singleton(replaces = crate::production::clock::SERVICE)]
    #[singleton]
    pub fn clock() -> u32 {
        2
    }

    #[test_service(replaces = crate::production::counter::SERVICE)]
    #[service]
    pub fn counter() -> u32 {
        2
    }
}

fn main() {
    let _ = doubles::clock::register;
    let _ = doubles::counter::register;
}
