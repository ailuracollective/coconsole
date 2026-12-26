//! Interactive prompt abstraction for console UIs.
//!
//! This crate defines a backend-agnostic [`Prompter`] interface and
//! built-in adapters. It is intentionally independent from the rest of
//! coconsole so applications can choose whether to include interactive
//! prompt support.
//!
//! The [`CliclackPrompter`] adapter (feature `cliclack`) uses the
//! `cliclack` crate to render prompts on a real terminal.

use std::io;

/// Error returned by prompt backends.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PromptError {
    /// Interaction is unavailable (non-interactive terminal/mode).
    Unavailable,
    /// The user cancelled/declined the interaction.
    Cancelled,
    /// Backend failure.
    Other(String),
}

impl PromptError {
    /// Creates a backend failure.
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }
}

impl std::fmt::Display for PromptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => f.write_str("prompt unavailable"),
            Self::Cancelled => f.write_str("prompt cancelled"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PromptError {}

/// Minimal terminal I/O used by line-based prompt backends.
pub trait PromptTerminal: Send + Sync {
    /// Writes prompt bytes to the diagnostic/output stream.
    fn write_stderr(&self, buf: &[u8]) -> io::Result<()>;
    /// Reads one line from input.
    fn read_line(&self, buf: &mut String) -> io::Result<usize>;
    /// Whether the current invocation has been cancelled.
    ///
    /// Defaults to `false` so existing terminals and backends keep
    /// compiling. Terminals that can observe an invocation's
    /// cancellation token (for example the `coconsole` `Console`)
    /// override this; backends consult it before and after a blocking
    /// call to map cancellation to [`PromptError::Cancelled`].
    ///
    /// Note that `CliclackPrompter` ignores the supplied terminal and
    /// cannot consult this method; it relies on its caller's pre-call
    /// check (for example `Console::ensure_not_cancelled`).
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// One option for select/multiselect prompts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelectOption {
    /// Returned value when selected.
    pub value: String,
    /// Label shown to the user.
    pub label: String,
    /// Optional hint shown next to the label.
    pub hint: String,
}

impl SelectOption {
    /// Creates an option with value and label.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            hint: String::new(),
        }
    }

    /// Sets the hint.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
}

/// Options for text input prompts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InputOptions {
    /// Placeholder shown when empty.
    pub placeholder: String,
    /// Default value used when the user submits empty input.
    pub default: String,
}

impl InputOptions {
    /// Sets a placeholder.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets a default value.
    #[must_use]
    pub fn default_value(mut self, default: impl Into<String>) -> Self {
        self.default = default.into();
        self
    }
}

/// Options for password prompts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PasswordOptions {
    /// Mask character (backend may ignore).
    pub mask: Option<char>,
}

impl PasswordOptions {
    /// Sets the mask character.
    #[must_use]
    pub fn mask(mut self, mask: char) -> Self {
        self.mask = Some(mask);
        self
    }
}

/// Options for autocomplete prompts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AutocompleteOptions {
    /// Placeholder shown when empty.
    pub placeholder: String,
    /// Default value.
    pub default: String,
    /// Static suggestions.
    pub suggestions: Vec<String>,
}

impl AutocompleteOptions {
    /// Sets a placeholder.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets a default value.
    #[must_use]
    pub fn default_value(mut self, default: impl Into<String>) -> Self {
        self.default = default.into();
        self
    }

    /// Sets static suggestions.
    #[must_use]
    pub fn suggestions(mut self, suggestions: Vec<String>) -> Self {
        self.suggestions = suggestions;
        self
    }
}

/// Handle for a spinner-style progress indicator.
pub trait SpinnerHandle: Send {
    /// Starts the spinner with a message.
    fn start(&self, message: &str);
    /// Stops with a success/completion message.
    fn stop(&self, message: &str);
    /// Stops with an error message.
    fn error(&self, message: &str);
    /// Updates the current message.
    fn message(&self, message: &str);
}

/// Handle for a progress bar.
pub trait ProgressHandle: Send {
    /// Starts the progress bar with a message.
    fn start(&self, message: &str);
    /// Increments progress by `delta`.
    fn inc(&self, delta: u64);
    /// Stops with a completion message.
    fn stop(&self, message: &str);
    /// Stops with an error message.
    fn error(&self, message: &str);
    /// Updates the current message.
    fn message(&self, message: &str);
}

/// Backend for interactive prompts and indicators.
///
/// Implement this trait to adapt an interactive prompt library (for
/// example `inquire`, `dialoguer`, or a custom TUI).
pub trait Prompter: Send + Sync {
    /// Asks for confirmation.
    fn confirm(&self, terminal: &dyn PromptTerminal, prompt: &str) -> Result<bool, PromptError>;
    /// Asks for text input.
    fn input(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &InputOptions,
    ) -> Result<String, PromptError>;
    /// Asks for password input.
    fn password(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &PasswordOptions,
    ) -> Result<String, PromptError>;
    /// Asks the user to select one option.
    fn select(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &[SelectOption],
    ) -> Result<String, PromptError>;
    /// Asks the user to select zero or more options.
    fn multiselect(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &[SelectOption],
        required: bool,
    ) -> Result<Vec<String>, PromptError>;
    /// Asks for text input with suggestions.
    fn autocomplete(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &AutocompleteOptions,
    ) -> Result<String, PromptError>;
    /// Creates a spinner indicator.
    fn spinner(&self, terminal: &dyn PromptTerminal) -> Box<dyn SpinnerHandle>;
    /// Creates a progress bar.
    fn progress_bar(&self, terminal: &dyn PromptTerminal, total: u64) -> Box<dyn ProgressHandle>;
}

fn ensure_options(options: &[SelectOption]) -> Result<(), PromptError> {
    if options.is_empty() {
        return Err(PromptError::other("no options available"));
    }
    Ok(())
}

fn map_io(err: io::Error) -> PromptError {
    match err.kind() {
        io::ErrorKind::Unsupported | io::ErrorKind::NotConnected => PromptError::Unavailable,
        io::ErrorKind::Interrupted => PromptError::Cancelled,
        _ => PromptError::Other(err.to_string()),
    }
}

fn read_line_string(terminal: &dyn PromptTerminal) -> Result<String, PromptError> {
    let mut line = String::new();
    terminal.read_line(&mut line).map_err(map_io)?;
    Ok(line)
}

/// Line-based prompter that uses the provided [`PromptTerminal`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LinePrompter;

impl LinePrompter {
    fn prompt_line(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        suffix: &str,
    ) -> Result<String, PromptError> {
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        terminal
            .write_stderr(format!("{prompt}{suffix}").as_bytes())
            .map_err(map_io)?;
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        let line = read_line_string(terminal)?;
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        Ok(line)
    }
}

struct LineSpinner;
impl SpinnerHandle for LineSpinner {
    fn start(&self, _message: &str) {}
    fn stop(&self, _message: &str) {}
    fn error(&self, _message: &str) {}
    fn message(&self, _message: &str) {}
}

struct LineProgress;
impl ProgressHandle for LineProgress {
    fn start(&self, _message: &str) {}
    fn inc(&self, _delta: u64) {}
    fn stop(&self, _message: &str) {}
    fn error(&self, _message: &str) {}
    fn message(&self, _message: &str) {}
}

impl Prompter for LinePrompter {
    fn confirm(&self, terminal: &dyn PromptTerminal, prompt: &str) -> Result<bool, PromptError> {
        let line = self.prompt_line(terminal, prompt, " [y/N] ")?;
        Ok(matches!(
            line.trim().to_ascii_lowercase().as_str(),
            "y" | "yes"
        ))
    }

    fn input(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &InputOptions,
    ) -> Result<String, PromptError> {
        let suffix = if options.default.is_empty() {
            ": ".to_string()
        } else {
            format!(" ({}) : ", options.default)
        };
        let line = self.prompt_line(terminal, prompt, &suffix)?;
        let value = line.trim_end_matches(['\n', '\r']).to_string();
        if value.is_empty() {
            Ok(options.default.clone())
        } else {
            Ok(value)
        }
    }

    fn password(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        _options: &PasswordOptions,
    ) -> Result<String, PromptError> {
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        let line = self.prompt_line(terminal, prompt, ": ")?;
        Ok(line.trim_end_matches(['\n', '\r']).to_string())
    }

    fn select(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &[SelectOption],
    ) -> Result<String, PromptError> {
        ensure_options(options)?;
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        let mut text = format!("{prompt}\n");
        for (i, option) in options.iter().enumerate() {
            if option.hint.is_empty() {
                text.push_str(&format!("  {}) {}\n", i + 1, option.label));
            } else {
                text.push_str(&format!(
                    "  {}) {} ({})\n",
                    i + 1,
                    option.label,
                    option.hint
                ));
            }
        }
        terminal.write_stderr(text.as_bytes()).map_err(map_io)?;
        let line = self.prompt_line(terminal, "Select", ": ")?;
        let idx = line
            .trim()
            .parse::<usize>()
            .map_err(|_| PromptError::other("invalid selection"))?;
        options
            .get(idx.saturating_sub(1))
            .map(|o| o.value.clone())
            .ok_or_else(|| PromptError::other("selection out of range"))
    }

    fn multiselect(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &[SelectOption],
        required: bool,
    ) -> Result<Vec<String>, PromptError> {
        ensure_options(options)?;
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        let mut text = format!("{prompt}\n");
        for (i, option) in options.iter().enumerate() {
            if option.hint.is_empty() {
                text.push_str(&format!("  {}) {}\n", i + 1, option.label));
            } else {
                text.push_str(&format!(
                    "  {}) {} ({})\n",
                    i + 1,
                    option.label,
                    option.hint
                ));
            }
        }
        terminal.write_stderr(text.as_bytes()).map_err(map_io)?;
        let line = self.prompt_line(terminal, "Select (comma-separated)", ": ")?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if required {
                return Err(PromptError::other("selection required"));
            }
            return Ok(Vec::new());
        }
        let mut selected = Vec::new();
        for part in trimmed.split(',') {
            let idx = part
                .trim()
                .parse::<usize>()
                .map_err(|_| PromptError::other("invalid selection"))?;
            let value = options
                .get(idx.saturating_sub(1))
                .map(|o| o.value.clone())
                .ok_or_else(|| PromptError::other("selection out of range"))?;
            if !selected.contains(&value) {
                selected.push(value);
            }
        }
        if required && selected.is_empty() {
            return Err(PromptError::other("selection required"));
        }
        Ok(selected)
    }

    fn autocomplete(
        &self,
        terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &AutocompleteOptions,
    ) -> Result<String, PromptError> {
        if terminal.is_cancelled() {
            return Err(PromptError::Cancelled);
        }
        if !options.suggestions.is_empty() {
            let query = options.default.to_lowercase();
            let filtered: Vec<&String> = options
                .suggestions
                .iter()
                .filter(|suggestion| suggestion.to_lowercase().contains(&query))
                .collect();
            let list = filtered
                .iter()
                .map(|suggestion| suggestion.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let mut text = format!("Suggestions: {list}\n");
            if !options.placeholder.is_empty() {
                text.push_str(&format!("Placeholder: {}\n", options.placeholder));
            }
            terminal.write_stderr(text.as_bytes()).map_err(map_io)?;
        }
        let input_options = InputOptions {
            placeholder: options.placeholder.clone(),
            default: options.default.clone(),
        };
        self.input(terminal, prompt, &input_options)
    }

    fn spinner(&self, _terminal: &dyn PromptTerminal) -> Box<dyn SpinnerHandle> {
        Box::new(LineSpinner)
    }

    fn progress_bar(&self, _terminal: &dyn PromptTerminal, _total: u64) -> Box<dyn ProgressHandle> {
        Box::new(LineProgress)
    }
}

/// Adapter backed by the `cliclack` crate for real terminals.
///
/// Enabled by the `cliclack` feature. This adapter renders directly on
/// the process terminal (cliclack uses its own terminal I/O).
#[cfg(feature = "cliclack")]
#[derive(Clone, Copy, Debug, Default)]
pub struct CliclackPrompter;

#[cfg(feature = "cliclack")]
fn map_cliclack_error(err: io::Error) -> PromptError {
    match err.kind() {
        io::ErrorKind::Interrupted => PromptError::Cancelled,
        io::ErrorKind::NotConnected => PromptError::Unavailable,
        _ => PromptError::Other(err.to_string()),
    }
}

#[cfg(feature = "cliclack")]
struct CliclackSpinner {
    inner: cliclack::ProgressBar,
}
#[cfg(feature = "cliclack")]
impl SpinnerHandle for CliclackSpinner {
    fn start(&self, message: &str) {
        self.inner.start(message);
    }
    fn stop(&self, message: &str) {
        self.inner.stop(message);
    }
    fn error(&self, message: &str) {
        self.inner.error(message);
    }
    fn message(&self, message: &str) {
        self.inner.set_message(message);
    }
}

#[cfg(feature = "cliclack")]
struct CliclackProgress {
    inner: cliclack::ProgressBar,
}
#[cfg(feature = "cliclack")]
impl ProgressHandle for CliclackProgress {
    fn start(&self, message: &str) {
        self.inner.start(message);
    }
    fn inc(&self, delta: u64) {
        self.inner.inc(delta);
    }
    fn stop(&self, message: &str) {
        self.inner.stop(message);
    }
    fn error(&self, message: &str) {
        self.inner.error(message);
    }
    fn message(&self, message: &str) {
        self.inner.set_message(message);
    }
}

#[cfg(feature = "cliclack")]
impl Prompter for CliclackPrompter {
    fn confirm(&self, _terminal: &dyn PromptTerminal, prompt: &str) -> Result<bool, PromptError> {
        cliclack::confirm(prompt)
            .interact()
            .map_err(map_cliclack_error)
    }

    fn input(
        &self,
        _terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &InputOptions,
    ) -> Result<String, PromptError> {
        let mut input = cliclack::input(prompt);
        if !options.placeholder.is_empty() {
            input = input.placeholder(&options.placeholder);
        }
        if !options.default.is_empty() {
            input = input.default_input(&options.default);
        }
        input.interact().map_err(map_cliclack_error)
    }

    fn password(
        &self,
        _terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &PasswordOptions,
    ) -> Result<String, PromptError> {
        let mut password = cliclack::password(prompt);
        if let Some(mask) = options.mask {
            password = password.mask(mask);
        }
        password.interact().map_err(map_cliclack_error)
    }

    fn select(
        &self,
        _terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &[SelectOption],
    ) -> Result<String, PromptError> {
        ensure_options(options)?;
        let mut select = cliclack::select(prompt);
        for option in options {
            select = select.item(option.value.clone(), &option.label, &option.hint);
        }
        select.interact().map_err(map_cliclack_error)
    }

    fn multiselect(
        &self,
        _terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &[SelectOption],
        required: bool,
    ) -> Result<Vec<String>, PromptError> {
        ensure_options(options)?;
        let mut select = cliclack::multiselect(prompt).required(required);
        for option in options {
            select = select.item(option.value.clone(), &option.label, &option.hint);
        }
        select.interact().map_err(map_cliclack_error)
    }

    fn autocomplete(
        &self,
        _terminal: &dyn PromptTerminal,
        prompt: &str,
        options: &AutocompleteOptions,
    ) -> Result<String, PromptError> {
        let mut input = cliclack::input(prompt);
        if !options.placeholder.is_empty() {
            input = input.placeholder(&options.placeholder);
        }
        if !options.default.is_empty() {
            input = input.default_input(&options.default);
        }
        if !options.suggestions.is_empty() {
            let suggestions = options.suggestions.clone();
            input = input.autocomplete(move |query: &str| {
                let query = query.to_lowercase();
                suggestions
                    .iter()
                    .filter(|suggestion| suggestion.to_lowercase().contains(&query))
                    .cloned()
                    .collect()
            });
        }
        input.interact().map_err(map_cliclack_error)
    }

    fn spinner(&self, _terminal: &dyn PromptTerminal) -> Box<dyn SpinnerHandle> {
        Box::new(CliclackSpinner {
            inner: cliclack::spinner(),
        })
    }

    fn progress_bar(&self, _terminal: &dyn PromptTerminal, total: u64) -> Box<dyn ProgressHandle> {
        Box::new(CliclackProgress {
            inner: cliclack::progress_bar(total),
        })
    }
}
