use ::renamed_facade::prelude::*;

#[before]
fn observe() -> Result<(), CommandError> {
    Ok(())
}

#[after]
fn note(#[context] _context: ExecutionContext) -> Result<(), CommandError> {
    Ok(())
}

#[command(hooks = [observe, note])]
fn run() -> String {
    "ok".to_string()
}

#[command(hooks = [])]
fn bare() {}

fn main() {
    let commands = Commands::compose(|commands| {
        commands.register(run::COMMAND);
        commands.register(bare::COMMAND);
    })
    .expect("command hooks compose");
    let _ = Application::new("tool").commands(commands).expect("app");
}
