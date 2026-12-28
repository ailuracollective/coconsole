pub struct Database;

#[::renamed_facade::commands]
mod commands {
    use ::renamed_facade::command;

    #[command]
    #[cfg(any())]
    pub fn disabled() {}

    #[command]
    #[cfg(all())]
    pub fn enabled() {}
}

#[::renamed_facade::services]
mod svc {
    use ::renamed_facade::service;

    #[service]
    #[cfg(any())]
    pub fn disabled() -> super::Database {
        super::Database
    }

    #[service]
    #[cfg(all())]
    pub fn enabled() -> super::Database {
        super::Database
    }
}

#[::renamed_facade::hooks]
mod hooks {
    use ::renamed_facade::before;

    #[before]
    #[cfg(any())]
    pub fn disabled() -> Result<(), ::renamed_facade::CommandError> {
        Ok(())
    }

    #[before]
    #[cfg(all())]
    pub fn enabled() -> Result<(), ::renamed_facade::CommandError> {
        Ok(())
    }
}

fn main() {
    let mut commands = ::renamed_facade::Commands::new();
    let _ = commands::register_all(&mut commands);
    let mut services = ::renamed_facade::services::Services::new();
    svc::register_all(&mut services).unwrap();
    let mut hooks = ::renamed_facade::Hooks::default();
    let _ = hooks::register_all(&mut hooks);
}
