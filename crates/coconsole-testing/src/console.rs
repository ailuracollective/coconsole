//! In-memory console fixture for tests that exercise stdin/stdout/stderr.

use std::io::{self, Cursor, Write};
use std::sync::{Arc, Mutex};

use coconsole::{
    CapabilityBoundary, ColorChoice, Console, ConsoleBuilder, Streams, TerminalCapabilities,
    singleton,
};

/// The declared `console` service [`TestApp`](crate::TestApp) overrides.
///
/// A registry resolves an injected `Arc<Console>` by the parameter name
/// `console`; declaring the service here keeps the instance key validated at
/// freeze while the builder always installs the test console in its place.
pub(crate) mod injected {
    use super::*;

    #[singleton]
    pub fn console() -> Console {
        // Never reached through the testing builder: it overrides the
        // declaration with the isolated `TestConsole` before freezing.
        Console::new()
    }
}

/// A shared in-memory byte buffer used by [`TestConsole`].
#[derive(Clone, Default)]
pub struct TestBuffer {
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl TestBuffer {
    /// Creates an empty buffer.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<u8>> {
        self.bytes
            .lock()
            .expect("test buffer mutex poisoned by a panicked writer")
    }

    /// Returns a snapshot of the buffered bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.lock().clone()
    }

    /// Returns the buffered bytes as UTF-8 text.
    pub fn text(&self) -> String {
        String::from_utf8(self.bytes()).expect("test buffer output must be valid UTF-8")
    }
}

impl Write for TestBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// An isolated console with scripted stdin and captured stdout/stderr.
///
/// Build it with [`TestConsole::builder`] and hand [`console`](Self::console)
/// to code that expects `Arc<Console>`:
///
/// ```
/// use coconsole_testing::TestConsole;
///
/// let console = TestConsole::builder()
///     .stdin("yes\n")
///     .interactive(true)
///     .build();
///
/// let mut line = String::new();
/// console.console().read_line(&mut line).unwrap();
/// assert_eq!(line, "yes\n");
/// ```
pub struct TestConsole {
    console: Console,
    stdout: TestBuffer,
    stderr: TestBuffer,
}

impl TestConsole {
    /// Starts building an isolated console.
    pub fn builder() -> TestConsoleBuilder {
        TestConsoleBuilder::default()
    }

    /// Returns a shared console handle for handlers, hooks and middleware.
    pub fn console(&self) -> Arc<Console> {
        Arc::new(self.console.clone())
    }

    /// The captured stdout buffer.
    pub fn stdout(&self) -> TestBuffer {
        self.stdout.clone()
    }

    /// The captured stderr buffer.
    pub fn stderr(&self) -> TestBuffer {
        self.stderr.clone()
    }
}

/// Builder for [`TestConsole`].
#[derive(Default)]
pub struct TestConsoleBuilder {
    stdin: Vec<u8>,
    interactive: bool,
    terminal: Option<TerminalCapabilities>,
    color_choice: Option<ColorChoice>,
    capabilities: Vec<CapabilityBoundary>,
}

impl TestConsoleBuilder {
    /// Scripts the bytes available on stdin.
    #[must_use]
    pub fn stdin(mut self, input: impl AsRef<[u8]>) -> Self {
        self.stdin = input.as_ref().to_vec();
        self
    }

    /// Enables or disables input reads.
    ///
    /// Disabled by default so accidental prompt reads fail closed instead
    /// of hanging a test.
    #[must_use]
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Fixes the terminal capability snapshot instead of using the
    /// nonterminal default.
    #[must_use]
    pub fn terminal(mut self, terminal: TerminalCapabilities) -> Self {
        self.terminal = Some(terminal);
        self
    }

    /// Overrides the styling policy.
    #[must_use]
    pub fn color_choice(mut self, choice: ColorChoice) -> Self {
        self.color_choice = Some(choice);
        self
    }

    /// Declares the capability boundaries carried by this console.
    #[must_use]
    pub fn capabilities(mut self, capabilities: Vec<CapabilityBoundary>) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Builds the console and its captured output buffers.
    pub fn build(self) -> TestConsole {
        let stdout = TestBuffer::new();
        let stderr = TestBuffer::new();
        let streams = Streams::new(Cursor::new(self.stdin), stdout.clone(), stderr.clone());
        let mut builder: ConsoleBuilder = Console::builder()
            .streams(streams)
            .interactive(self.interactive)
            .capabilities(self.capabilities);
        if let Some(terminal) = self.terminal {
            builder = builder.terminal(terminal);
        }
        if let Some(choice) = self.color_choice {
            builder = builder.color_choice(choice);
        }
        let console = builder.build();
        TestConsole {
            console,
            stdout,
            stderr,
        }
    }
}
