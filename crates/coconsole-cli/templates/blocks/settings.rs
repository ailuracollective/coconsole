/// Shows the configured greeting.
#[command]
pub fn settings() -> Result<String, CommandError> {
    let settings = crate::config::load()?;
    Ok(format!("greeting: {}", settings.greeting))
}
