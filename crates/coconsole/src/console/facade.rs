//! The composed `Console` facade: stream/capability/terminal snapshots
//! owned behind per-role locks, plus message and stream I/O.

use std::io::{self, Write};
use std::sync::Arc;

use crate::CommandErrorKind;
use crate::core_contracts::capability::{Availability, Capability, CapabilityBoundary};
use crate::core_contracts::error::CommandError;

use super::diagnostic_capture::{machine_invocation_active, record_diagnostic};
use super::styling::{ColorChoice, MessageLevel, styling_decision};
use super::terminal_capabilities::TerminalCapabilities;
use super::vt_activation::VtRestore;
#[cfg(feature = "prompter")]
use super::{
    AutocompleteOptions, CliclackPrompter, InputOptions, LinePrompter, PasswordOptions,
    ProgressHandle, PromptError, PromptTerminal, Prompter, SelectOption, SpinnerHandle,
};
use super::{ConsoleInput, Streams};
use crate::sync::lock;

/// Fixed message of the classified unavailable-input outcome.
pub(super) const INPUT_UNAVAILABLE_MESSAGE: &str = "input unavailable: noninteractive mode";

/// VT guard for a composed facade: only styled, owned handles.
fn vt_restore_for(inner: &ConsoleInner) -> VtRestore {
    let styled =
        |terminal| styling_decision(&inner.terminal_capabilities, inner.color_choice, terminal);
    VtRestore::enable(
        inner.streams.is_process_owned(),
        styled(inner.terminal_capabilities.stdout_is_terminal()),
        styled(inner.terminal_capabilities.stderr_is_terminal()),
    )
}

#[cfg(feature = "prompter")]
fn default_prompter(process_owned: bool) -> Arc<dyn Prompter> {
    if process_owned {
        return Arc::new(CliclackPrompter);
    }
    Arc::new(LinePrompter)
}

#[cfg(feature = "prompter")]
fn map_prompt_error(err: PromptError) -> CommandError {
    match err {
        PromptError::Unavailable => CommandError::confirmation_required(),
        PromptError::Cancelled => CommandError::confirmation_declined(),
        PromptError::Other(msg) => CommandError::general(msg),
    }
}

#[cfg(feature = "prompter")]
impl PromptTerminal for Console {
    fn write_stderr(&self, buf: &[u8]) -> io::Result<()> {
        Console::write_stderr(self, buf)
    }

    fn read_line(&self, buf: &mut String) -> io::Result<usize> {
        Console::read_line(self, buf)
    }

    fn is_cancelled(&self) -> bool {
        Console::is_cancelled(self)
    }
}

/// Composed console facade: the handler-facing owner of the
/// framework's terminal streams, capability snapshot and terminal
/// snapshot.
///
/// `Console` is concrete rather than generic over its streams so
/// handler signatures name one type no matter which sources and
/// sinks were injected; they are boxed at the construction boundary
/// behind [`Streams`]. Each stream role sits behind its own lock
///: a call holds only its role's lock, only for the brief
/// synchronous operation inside the call, so no lock is ever held
/// across an `await` point — the methods are synchronous and their
/// guards drop before they return. Rendering and exit-status mapping
/// stay with the single text pipeline and the core error contract
/// behind this facade; redaction attaches at that pipeline's
/// normalization stage.
///
/// # Examples
///
/// ```rust
/// use std::io::Cursor;
///
/// use coconsole::Console;
///
/// let console = Console::builder().input(Cursor::new(b"hello\n".to_vec())).build();
/// let mut line = String::new();
/// assert_eq!(console.read_line(&mut line).unwrap(), 6);
/// assert_eq!(line, "hello\n");
/// ```
///
/// Cloning shares the same locked streams and capability snapshot,
/// so a handler may receive the facade by value and share it across
/// tasks (`Console` is `Send + Sync`).
#[derive(Clone)]
pub struct Console {
    inner: Arc<ConsoleInner>,
}

struct ConsoleInner {
    streams: Arc<Streams>,
    capabilities: Vec<CapabilityBoundary>,
    terminal_capabilities: TerminalCapabilities,
    color_choice: ColorChoice,
    interactive: bool,
    /// Optional cancellation source consulted by [`Console::is_cancelled`]
    /// when no token is registered on the current thread's dispatch
    /// stack. Lets a facade handed to a spawned task observe the
    /// invocation's cancellation.
    cancellation_token: Option<Arc<dyn crate::execution::CancellationSource>>,
    #[cfg(feature = "prompter")]
    prompter: Arc<dyn Prompter>,
    // Held only for its Drop: releases this facade's Windows VT
    // registrations; a handle's saved mode restores when its last
    // holder drops.
    _vt_restore: Arc<VtRestore>,
}

impl Console {
    /// Creates a `Console` over the process streams
    /// ([`Streams::process`]), with the terminal snapshot detected
    /// once from them ([`TerminalCapabilities::process`]).
    ///
    /// Construction does not read: no input is consumed (and nothing
    /// can block) until [`read_line`](Console::read_line) is called;
    /// detection inspects stream kinds and the environment, never
    /// stream contents.
    pub fn new() -> Self {
        Self::compose(
            Streams::process(),
            Vec::new(),
            TerminalCapabilities::process(),
            ColorChoice::Auto,
            None,
            #[cfg(feature = "prompter")]
            None,
        )
    }

    /// Starts a builder for an injected `Console`.
    ///
    /// Production code uses [`new`](Console::new); tests and embedders that
    /// inject streams, capabilities or snapshots configure them through the
    /// builder and finish with [`ConsoleBuilder::build`]. Unset fields keep
    /// the production defaults, except that injected streams without an
    /// explicit terminal snapshot get the nonterminal default, because
    /// detection cannot inspect boxed streams.
    pub fn builder() -> ConsoleBuilder {
        ConsoleBuilder::default()
    }

    /// Derives a facade sharing this one's streams and snapshots,
    /// with the given styling policy ([`ColorChoice`]) instead.
    ///
    /// This is the explicit-override composition point:
    /// the choice takes its styling precedence slot here — below the
    /// force variables, above `NO_COLOR`. [`ColorChoice::Machine`]
    /// never styles, whatever the environment says; it is a styling
    /// gate only and does not select the output mode.
    /// Streams and snapshots are shared, not rebound; clones of
    /// the original keep the original choice.
    #[must_use]
    pub fn with_color_choice(self, color_choice: ColorChoice) -> Self {
        if color_choice == self.inner.color_choice {
            return self;
        }
        self.derive(|inner| {
            inner.color_choice = color_choice;
        })
    }

    /// Derives a facade sharing this one's streams/snapshots with the
    /// given cancellation source instead. Passing `None` clears any
    /// injected source. The source is consulted by
    /// [`is_cancelled`](Console::is_cancelled) when no token is
    /// registered on the current thread's dispatch stack, so a facade
    /// handed to a spawned task can observe the invocation's
    /// cancellation.
    #[must_use]
    pub fn with_cancellation_token(self, token: impl IntoCancellationSource) -> Self {
        let token = token.into_cancellation_source();
        if token.is_none() && self.inner.cancellation_token.is_none() {
            return self;
        }
        if let (Some(a), Some(b)) = (&token, &self.inner.cancellation_token)
            && Arc::ptr_eq(a, b)
        {
            return self;
        }
        self.derive(|inner| {
            inner.cancellation_token = token;
        })
    }

    /// Derives a facade sharing streams/snapshots, registering styled
    /// handles with the VT registry so they activate now.
    fn derive(self, change: impl FnOnce(&mut ConsoleInner)) -> Self {
        let mut inner = ConsoleInner {
            streams: Arc::clone(&self.inner.streams),
            capabilities: self.inner.capabilities.clone(),
            terminal_capabilities: self.inner.terminal_capabilities.clone(),
            color_choice: self.inner.color_choice,
            interactive: self.inner.interactive,
            cancellation_token: self.inner.cancellation_token.clone(),
            #[cfg(feature = "prompter")]
            prompter: Arc::clone(&self.inner.prompter),
            _vt_restore: Arc::new(VtRestore::enable(
                self.inner.streams.is_process_owned(),
                false,
                false,
            )),
        };
        change(&mut inner);
        inner._vt_restore = Arc::new(vt_restore_for(&inner));
        Self {
            inner: Arc::new(inner),
        }
    }

    fn compose(
        streams: Streams,
        capabilities: Vec<CapabilityBoundary>,
        terminal_capabilities: TerminalCapabilities,
        color_choice: ColorChoice,
        cancellation_token: Option<Arc<dyn crate::execution::CancellationSource>>,
        #[cfg(feature = "prompter")] prompter: Option<Arc<dyn Prompter>>,
    ) -> Self {
        let streams = Arc::new(streams);
        // VT activates only for a styled, composition-owned terminal
        //; injected streams never mutate console mode.
        let styled =
            |terminal: bool| styling_decision(&terminal_capabilities, color_choice, terminal);
        let vt_restore = Arc::new(VtRestore::enable(
            streams.is_process_owned(),
            styled(terminal_capabilities.stdout_is_terminal()),
            styled(terminal_capabilities.stderr_is_terminal()),
        ));
        #[cfg(feature = "prompter")]
        let prompter = prompter.unwrap_or_else(|| default_prompter(streams.is_process_owned()));
        Self {
            inner: Arc::new(ConsoleInner {
                streams,
                capabilities,
                terminal_capabilities,
                color_choice,
                // Interactive by default; the caller opts out
                // explicitly at composition.
                interactive: true,
                cancellation_token,
                #[cfg(feature = "prompter")]
                prompter,
                _vt_restore: vt_restore,
            }),
        }
    }

    /// The capability boundaries in effect behind this facade, in
    /// the order they were supplied at composition.
    pub fn capabilities(&self) -> &[CapabilityBoundary] {
        &self.inner.capabilities
    }

    /// Availability of one capability in the facade's snapshot.
    ///
    /// When the snapshot repeats a capability, the first boundary
    /// wins. A facade
    /// composed with `with_streams` has an empty snapshot, so every
    /// capability resolves to `None` there, except `Capability::Interactive`,
    /// which is derived from the feature flag and the invocation's
    /// interactive/machine state.
    pub fn capability(&self, capability: Capability) -> Option<Availability> {
        // `Interactive` is derived from the feature flag and the
        // invocation's interactive/machine state rather than from the
        // caller-supplied capability snapshot, so it is reported even
        // when `capabilities()` is empty.
        if capability == Capability::Interactive {
            #[cfg(feature = "prompter")]
            {
                if self.inner.interactive && !machine_invocation_active() {
                    return Some(Availability::Available);
                }
                return Some(Availability::Unavailable);
            }
            #[cfg(not(feature = "prompter"))]
            {
                return Some(Availability::Unavailable);
            }
        }
        self.inner
            .capabilities
            .iter()
            .find(|boundary| boundary.capability() == capability)
            .map(CapabilityBoundary::availability)
    }

    /// The terminal snapshot carried behind this facade: the
    /// stdin/stdout/stderr terminal flags and the styling
    /// environment captured at composition. A facade built with
    /// `Console::builder()` without an explicit terminal snapshot
    /// carries the nonterminal default; see
    /// [`ConsoleBuilder::terminal`](ConsoleBuilder::terminal).
    pub fn terminal_capabilities(&self) -> &TerminalCapabilities {
        &self.inner.terminal_capabilities
    }

    /// The styling policy this facade was composed with
    /// ([`ColorChoice::Auto`] unless derived via
    /// [`with_color_choice`](Console::with_color_choice)).
    pub fn color_choice(&self) -> ColorChoice {
        self.inner.color_choice
    }

    /// Derives a facade sharing this one's streams/snapshots with the
    /// given interactivity instead. Caller interactivity wins over
    /// detection; the source facade is unchanged.
    #[must_use]
    pub fn with_interactive(self, interactive: bool) -> Self {
        if interactive == self.inner.interactive {
            return self;
        }
        self.derive(|inner| {
            inner.interactive = interactive;
        })
    }

    /// Whether [`read_line`](Console::read_line) attempts reads.
    /// Interactive by default; the terminal snapshot never decides
    /// this. This reports the composed choice only: an active
    /// machine-mode invocation additionally refuses reads
    /// regardless of it (see [`read_line`](Console::read_line)).
    pub fn interactive(&self) -> bool {
        self.inner.interactive
    }

    /// Whether the stdout role would be styled under the styling
    /// precedence: for callers deciding whether to emit their own
    /// ANSI on [`write_stdout`](Console::write_stdout). The facade
    /// itself styles no stdout writes — raw writes stay verbatim
    /// and framed messages go to stderr (see
    /// [`stderr_styled`](Console::stderr_styled)).
    pub fn stdout_styled(&self) -> bool {
        self.stream_styled(self.inner.terminal_capabilities.stdout_is_terminal())
    }

    /// The styling decision for one stream's terminal flag.
    fn stream_styled(&self, is_terminal: bool) -> bool {
        styling_decision(
            &self.inner.terminal_capabilities,
            self.inner.color_choice,
            is_terminal,
        )
    }

    /// Whether text the facade writes to stderr is styled (ANSI
    /// emitted) under the styling precedence for the stderr role.
    /// [`message`](Console::message) consults exactly this.
    pub fn stderr_styled(&self) -> bool {
        self.stream_styled(self.inner.terminal_capabilities.stderr_is_terminal())
    }

    /// Reads one line from stdin, appending it to `buf`.
    ///
    /// Mirrors `BufRead::read_line` interactively: appends the line,
    /// returns bytes appended, `Ok(0)` at EOF. Synchronous, may block
    ///; no polling; the terminal snapshot never gates it.
    /// A noninteractive facade refuses before touching the source
    ///: nothing appended, nothing consumed. EOF is not that
    /// refusal — interactive at-EOF still returns `Ok(0)`.
    ///
    /// Active machine mode refuses the same way, without any
    /// caller flag: a read attempted while a machine-mode
    /// invocation executes (the handler and hook bodies, inside
    /// the dispatch span or poll segment) fails with the
    /// classified outcome before the source is touched, whatever
    /// this facade's composed interactivity — an explicitly
    /// interactive derivation does not re-enable reads during
    /// that invocation. Reads from work spawned outside an
    /// invocation's own dispatch segments keep only the composed
    /// policy, and outside any invocation the composed choice
    /// alone decides.
    ///
    /// # Errors
    ///
    /// Classified unavailable-input error ([`io::ErrorKind::Unsupported`],
    /// fixed message `input unavailable: noninteractive mode`) when
    /// noninteractive or under active machine mode; otherwise the
    /// source's `io` error unchanged.
    pub fn read_line(&self, buf: &mut String) -> io::Result<usize> {
        if !self.inner.interactive || machine_invocation_active() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                INPUT_UNAVAILABLE_MESSAGE,
            ));
        }
        if self.is_cancelled() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "invocation cancelled",
            ));
        }

        // A blocking read cannot be interrupted by the OS from another
        // thread, so run it on a helper thread and poll the cancellation
        // token. On cancellation the helper thread is detached (it
        // finishes when the read returns or reaches EOF); `Console` is
        // `Clone` (Arc-backed), so the captured handle stays valid.
        let console = self.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut local = String::new();
            let result = console.read_line_once(&mut local);
            // Always forward whatever was appended, even on error, so a
            // failed read keeps the partial bytes the underlying source
            // produced (matching `BufRead::read_line` semantics).
            let _ = sender.send((result, local));
        });

        loop {
            match receiver.recv_timeout(std::time::Duration::from_millis(25)) {
                Ok((Ok(read), local)) => {
                    buf.push_str(&local);
                    if self.is_cancelled() {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "invocation cancelled",
                        ));
                    }
                    return Ok(read);
                }
                Ok((Err(error), local)) => {
                    buf.push_str(&local);
                    return Err(error);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if self.is_cancelled() {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "invocation cancelled",
                        ));
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(io::Error::other("prompt input thread disconnected"));
                }
            }
        }
    }

    /// Reads one line without cancellation polling. Used by the
    /// cancellable wrapper above.
    fn read_line_once(&self, buf: &mut String) -> io::Result<usize> {
        lock(&self.inner.streams.input).read_line(buf)
    }

    /// Whether the current invocation's cancellation token has been
    /// cancelled.
    ///
    /// Reads the token registered for this thread's invocation; returns
    /// `false` when no token is registered (for example in tests or
    /// outside dispatch). The token is registered on the dispatch thread
    /// for synchronous dispatch and entered around every poll for
    /// asynchronous dispatch, mirroring `DiagnosticCapture`: a prompt
    /// invoked from a thread that did not run the dispatch (such as a
    /// `tokio::spawn`ed task) or between poll segments observes
    /// `false` even when the invocation is cancelled.
    pub fn is_cancelled(&self) -> bool {
        if crate::console::active_cancellation::is_cancelled() {
            return true;
        }
        self.inner
            .cancellation_token
            .as_ref()
            .is_some_and(|token| token.is_cancelled())
    }

    /// The canonical `CommandError` for an invocation that has been
    /// cancelled: a declined confirmation (exit 130) carrying the
    /// message `"invocation cancelled"`. Exposed so callers that observe
    /// [`Self::is_cancelled`] can report the same failure the facade
    /// uses internally.
    pub fn cancelled_error() -> CommandError {
        CommandError::from_parts_for_facade(
            CommandErrorKind::ConfirmationDeclined,
            "invocation cancelled",
        )
    }

    #[cfg(feature = "prompter")]
    fn ensure_not_cancelled(&self) -> Result<(), CommandError> {
        if self.is_cancelled() {
            return Err(CommandError::from_parts_for_facade(
                CommandErrorKind::ConfirmationDeclined,
                "invocation cancelled",
            ));
        }
        Ok(())
    }

    #[cfg(feature = "prompter")]
    fn ensure_interactive(&self) -> Result<(), CommandError> {
        if !self.inner.interactive || machine_invocation_active() {
            return Err(CommandError::confirmation_required());
        }
        Ok(())
    }

    /// Builds a planned-execution confirmer that asks `prompt` and
    /// returns whether the user approved.
    ///
    /// The actual prompt UI is delegated to the configured
    /// [`Prompter`](super::Prompter). Process consoles default to the
    /// built-in cliclack adapter (when enabled); injected/test consoles
    /// default to [`LinePrompter`](super::LinePrompter).
    ///
    /// A noninteractive console or an active machine invocation fails
    /// closed with [`CommandError::confirmation_required`] before any
    /// prompt is shown.
    #[cfg(feature = "prompter")]
    pub fn confirmer<'a, P>(
        &'a self,
        prompt: &'a str,
    ) -> impl FnMut(&P) -> Result<bool, CommandError> + 'a {
        move |_plan: &P| self.confirm(prompt)
    }

    /// Asks for confirmation.
    ///
    /// Returns `Ok(true)` when approved, `Ok(false)` when declined.
    #[cfg(feature = "prompter")]
    pub fn confirm(&self, prompt: &str) -> Result<bool, CommandError> {
        self.ensure_not_cancelled()?;
        self.ensure_interactive()?;
        self.inner
            .prompter
            .confirm(self as &dyn PromptTerminal, prompt)
            .map_err(map_prompt_error)
    }

    /// Asks for a text value.
    #[cfg(feature = "prompter")]
    pub fn input(&self, prompt: &str, options: &InputOptions) -> Result<String, CommandError> {
        self.ensure_not_cancelled()?;
        self.ensure_interactive()?;
        self.inner
            .prompter
            .input(self as &dyn PromptTerminal, prompt, options)
            .map_err(map_prompt_error)
    }

    /// Asks for a password/secret value.
    #[cfg(feature = "prompter")]
    pub fn password(
        &self,
        prompt: &str,
        options: &PasswordOptions,
    ) -> Result<String, CommandError> {
        self.ensure_not_cancelled()?;
        self.ensure_interactive()?;
        self.inner
            .prompter
            .password(self as &dyn PromptTerminal, prompt, options)
            .map_err(map_prompt_error)
    }

    /// Asks the user to select one option.
    #[cfg(feature = "prompter")]
    pub fn select(&self, prompt: &str, options: &[SelectOption]) -> Result<String, CommandError> {
        self.ensure_not_cancelled()?;
        self.ensure_interactive()?;
        self.inner
            .prompter
            .select(self as &dyn PromptTerminal, prompt, options)
            .map_err(map_prompt_error)
    }

    /// Asks the user to select zero or more options.
    #[cfg(feature = "prompter")]
    pub fn multiselect(
        &self,
        prompt: &str,
        options: &[SelectOption],
        required: bool,
    ) -> Result<Vec<String>, CommandError> {
        self.ensure_not_cancelled()?;
        self.ensure_interactive()?;
        self.inner
            .prompter
            .multiselect(self as &dyn PromptTerminal, prompt, options, required)
            .map_err(map_prompt_error)
    }

    /// Asks for a text value with autocomplete suggestions.
    #[cfg(feature = "prompter")]
    pub fn autocomplete(
        &self,
        prompt: &str,
        options: &AutocompleteOptions,
    ) -> Result<String, CommandError> {
        self.ensure_not_cancelled()?;
        self.ensure_interactive()?;
        self.inner
            .prompter
            .autocomplete(self as &dyn PromptTerminal, prompt, options)
            .map_err(map_prompt_error)
    }

    /// Creates a spinner indicator.
    #[cfg(feature = "prompter")]
    pub fn spinner(&self) -> Box<dyn SpinnerHandle> {
        if !self.inner.interactive || machine_invocation_active() || self.is_cancelled() {
            return Box::new(NoopSpinnerHandle);
        }
        self.inner.prompter.spinner(self as &dyn PromptTerminal)
    }

    /// Creates a progress bar.
    #[cfg(feature = "prompter")]
    pub fn progress_bar(&self, total: u64) -> Box<dyn ProgressHandle> {
        if !self.inner.interactive || machine_invocation_active() || self.is_cancelled() {
            return Box::new(NoopProgressHandle { _total: total });
        }
        self.inner
            .prompter
            .progress_bar(self as &dyn PromptTerminal, total)
    }

    /// Writes all of `buf` to stdout (the primary-results role) and
    /// flushes the sink, so a returned write is a delivered write.
    ///
    /// # Errors
    ///
    /// Propagates the injected sink's `io` error unchanged, whether
    /// it fails while writing or while flushing.
    pub fn write_stdout(&self, buf: &[u8]) -> io::Result<()> {
        write_and_flush(&self.inner.streams.stdout, buf)
    }

    /// Writes all of `buf` to stderr (the diagnostics role) and
    /// flushes the sink, so a returned write is a delivered write.
    ///
    /// The bytes are written exactly as given: no termination or
    /// routing policy is applied. Framed diagnostics go through
    /// [`message`](Console::message) instead.
    ///
    /// # Errors
    ///
    /// Propagates the injected sink's `io` error unchanged, whether
    /// it fails while writing or while flushing.
    pub fn write_stderr(&self, buf: &[u8]) -> io::Result<()> {
        write_and_flush(&self.inner.streams.stderr, buf)
    }

    /// Emits one text message at `level`, routed and terminated by
    /// the single output pipeline.
    ///
    /// In text mode every level — info, warning and error — is a
    /// diagnostic and goes to stderr; stdout is reserved for primary
    /// results and stays untouched, whatever the invocation result.
    /// During a machine-mode invocation the message is
    /// instead captured into that invocation's folded diagnostics —
    /// suppressed on success, folded into the versioned error
    /// document on failure — and nothing is
    /// written to any sink. The folded text is the message without
    /// its stream terminator (exactly one trailing `\n` removed
    /// when present): termination is framing of the written form,
    /// while the document carries message content. Capture follows
    /// the invocation's own execution flow — per poll segment on
    /// asynchronous paths — so concurrent invocations never mix.
    /// Messages issued outside that flow (for example from tasks
    /// or threads the handler spawns itself, which execute outside
    /// the invocation's poll segments) are not captured and write
    /// through here exactly as in text mode.
    /// The message is terminated with exactly one `\n`: added when
    /// missing, never doubled when present; an empty message is a
    /// single blank line. This termination policy covers messages
    /// only; native-return termination is a separate policy.
    ///
    /// When the stderr role is styled under the styling precedence
    /// ([`stderr_styled`](Console::stderr_styled)), the
    /// message text is wrapped in the level's ANSI color (info
    /// cyan, warning yellow, error red) and reset before the
    /// terminator; otherwise the text passes through plain, exactly
    /// as before styling. Raw [`write_stderr`](Console::write_stderr)
    /// is never styled or stripped: it stays verbatim.
    ///
    /// # Errors
    ///
    /// Propagates the injected stderr sink's `io` error unchanged,
    /// whether it fails while writing or while flushing.
    pub fn message(&self, level: MessageLevel, text: &str) -> io::Result<()> {
        // Machine-mode capture: inside a machine-mode
        // invocation this message is recorded into that
        // invocation's folded diagnostics instead of reaching any
        // sink, so a failing invocation's stderr stays the one
        // parseable document and a successful one's stays clean.
        if record_diagnostic(level, text) {
            return Ok(());
        }
        let styled = self.stderr_styled();
        let mut stderr = lock(&self.inner.streams.stderr);
        crate::output::write_text_message(&mut *stderr, level, text, styled)?;
        stderr.flush()
    }
}

impl Default for Console {
    /// Equivalent to [`Console::new`]: the process streams.
    fn default() -> Self {
        Self::new()
    }
}

fn write_and_flush(stream: &std::sync::Mutex<Box<dyn Write + Send>>, buf: &[u8]) -> io::Result<()> {
    let mut out = lock(stream);
    out.write_all(buf)?;
    out.flush()
}

#[cfg(feature = "prompter")]
struct NoopSpinnerHandle;
#[cfg(feature = "prompter")]
impl SpinnerHandle for NoopSpinnerHandle {
    fn start(&self, _message: &str) {}
    fn stop(&self, _message: &str) {}
    fn error(&self, _message: &str) {}
    fn message(&self, _message: &str) {}
}

#[cfg(feature = "prompter")]
struct NoopProgressHandle {
    _total: u64,
}
#[cfg(feature = "prompter")]
impl ProgressHandle for NoopProgressHandle {
    fn start(&self, _message: &str) {}
    fn inc(&self, _delta: u64) {}
    fn stop(&self, _message: &str) {}
    fn error(&self, _message: &str) {}
    fn message(&self, _message: &str) {}
}

/// Converts a value into an optional cancellation source for
/// [`Console`] composition.
pub trait IntoCancellationSource {
    /// Performs the conversion.
    fn into_cancellation_source(self) -> Option<Arc<dyn crate::execution::CancellationSource>>;
}

impl IntoCancellationSource for Option<Arc<dyn crate::execution::CancellationSource>> {
    fn into_cancellation_source(self) -> Option<Arc<dyn crate::execution::CancellationSource>> {
        self
    }
}

impl IntoCancellationSource for Arc<dyn crate::execution::CancellationSource> {
    fn into_cancellation_source(self) -> Option<Arc<dyn crate::execution::CancellationSource>> {
        Some(self)
    }
}

impl<T> IntoCancellationSource for T
where
    T: crate::execution::CancellationSource + Send + Sync + 'static,
{
    fn into_cancellation_source(self) -> Option<Arc<dyn crate::execution::CancellationSource>> {
        Some(Arc::new(self))
    }
}

impl<T> IntoCancellationSource for Arc<T>
where
    T: crate::execution::CancellationSource + Send + Sync + 'static,
{
    fn into_cancellation_source(self) -> Option<Arc<dyn crate::execution::CancellationSource>> {
        Some(self as Arc<dyn crate::execution::CancellationSource>)
    }
}

/// The process console used when no console service is registered.
///
/// Cached for the process: the terminal snapshot is taken once. A
/// registered `Console` singleton under the parameter's name still wins.
pub fn default_console() -> std::sync::Arc<Console> {
    static DEFAULT: std::sync::OnceLock<std::sync::Arc<Console>> = std::sync::OnceLock::new();
    std::sync::Arc::clone(DEFAULT.get_or_init(|| std::sync::Arc::new(Console::new())))
}

/// Builder for an injected [`Console`].
///
/// Production code uses [`Console::new`]. Tests and embedders that need to
/// replace streams, expose capabilities or fix a terminal snapshot start
/// from [`Console::builder`]. Every option is optional; unset fields keep
/// the production defaults (process streams and detected terminal snapshot)
/// except that injected streams without an explicit terminal snapshot use
/// the nonterminal default.
#[derive(Default)]
pub struct ConsoleBuilder {
    streams: Option<Streams>,
    capabilities: Vec<CapabilityBoundary>,
    terminal_capabilities: Option<TerminalCapabilities>,
    color_choice: Option<ColorChoice>,
    interactive: Option<bool>,
    cancellation_token: Option<Arc<dyn crate::execution::CancellationSource>>,
    #[cfg(feature = "prompter")]
    prompter: Option<Arc<dyn Prompter>>,
}

impl ConsoleBuilder {
    /// Uses these stream roles.
    #[must_use]
    pub fn streams(mut self, streams: Streams) -> Self {
        self.streams = Some(streams);
        self
    }

    /// Reads from `input` and writes to the process stdout/stderr.
    #[must_use]
    pub fn input(mut self, input: impl ConsoleInput + 'static) -> Self {
        self.streams = Some(Streams::new(input, io::stdout(), io::stderr()));
        self
    }

    /// Stores the capability snapshot in effect for the invocation.
    ///
    /// Availability lookup follows the execution-context rule that the
    /// first boundary for a capability wins.
    #[must_use]
    pub fn capabilities(mut self, capabilities: Vec<CapabilityBoundary>) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Stores the terminal snapshot; a caller-supplied snapshot wins over
    /// detection.
    #[must_use]
    pub fn terminal(mut self, terminal_capabilities: TerminalCapabilities) -> Self {
        self.terminal_capabilities = Some(terminal_capabilities);
        self
    }

    /// Sets the styling policy.
    #[must_use]
    pub fn color_choice(mut self, color_choice: ColorChoice) -> Self {
        self.color_choice = Some(color_choice);
        self
    }

    /// Sets whether input reads are attempted.
    #[must_use]
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = Some(interactive);
        self
    }

    /// Sets a cancellation source consulted by
    /// [`Console::is_cancelled`] when no token is registered on the
    /// current thread's dispatch stack. Accepts a source or `None`.
    #[must_use]
    pub fn cancellation_token(mut self, token: impl IntoCancellationSource) -> Self {
        self.cancellation_token = token.into_cancellation_source();
        self
    }

    /// Sets the interactive prompt backend.
    ///
    /// Use this to adapt another interactive console/prompt library.
    /// When unset, process consoles default to the built-in cliclack
    /// adapter (when enabled) and injected consoles default to
    /// [`LinePrompter`].
    #[cfg(feature = "prompter")]
    #[must_use]
    pub fn prompter(mut self, prompter: impl Prompter + 'static) -> Self {
        self.prompter = Some(Arc::new(prompter));
        self
    }

    /// Builds the console.
    pub fn build(self) -> Console {
        let (streams, terminal_capabilities) = match (self.streams, self.terminal_capabilities) {
            (Some(streams), Some(terminal)) => (streams, terminal),
            (Some(streams), None) => (streams, TerminalCapabilities::default()),
            (None, Some(terminal)) => (Streams::process(), terminal),
            (None, None) => (Streams::process(), TerminalCapabilities::process()),
        };
        let console = Console::compose(
            streams,
            self.capabilities,
            terminal_capabilities,
            self.color_choice.unwrap_or(ColorChoice::Auto),
            self.cancellation_token,
            #[cfg(feature = "prompter")]
            self.prompter,
        );
        match self.interactive {
            Some(interactive) => console.with_interactive(interactive),
            None => console,
        }
    }
}
