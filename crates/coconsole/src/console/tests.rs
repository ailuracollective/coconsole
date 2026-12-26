use super::styling::styling_decision;
use super::vt_activation::VtRestore;
use super::*;
use std::io;

fn capabilities(
    terminal: bool,
    no_color: Option<&str>,
    term: Option<&str>,
    clicolor: Option<&str>,
    clicolor_force: Option<&str>,
    force_color: Option<&str>,
) -> TerminalCapabilities {
    TerminalCapabilities::new(
        terminal,
        terminal,
        terminal,
        TerminalEnvironment::new(
            no_color.map(str::to_owned),
            term.map(str::to_owned),
            clicolor.map(str::to_owned),
            clicolor_force.map(str::to_owned),
            force_color.map(str::to_owned),
        ),
    )
}

fn decide(capabilities: &TerminalCapabilities, choice: ColorChoice, terminal: bool) -> bool {
    styling_decision(capabilities, choice, terminal)
}

#[test]
fn machine_mode_never_styles_even_with_every_force_variable_set() {
    let caps = capabilities(
        true,
        Some(""),
        Some("xterm-256color"),
        Some("1"),
        Some("1"),
        Some("3"),
    );
    assert!(!decide(&caps, ColorChoice::Machine, true));
    assert!(!decide(&caps, ColorChoice::Machine, false));
}

#[test]
fn force_variables_beat_override_no_color_and_a_pipe() {
    // CLICOLOR_FORCE non-"0" forces on above Never, NO_COLOR
    // and a non-terminal stream.
    let caps = capabilities(false, Some(""), None, None, Some("1"), None);
    assert!(decide(&caps, ColorChoice::Never, false));
    // FORCE_COLOR non-"0" likewise.
    let caps = capabilities(false, Some("1"), None, None, None, Some("2"));
    assert!(decide(&caps, ColorChoice::Never, false));
}

#[test]
fn clicolor_force_zero_falls_through_to_force_color() {
    // "0" forces nothing from CLICOLOR_FORCE; FORCE_COLOR then
    // decides the slot.
    let caps = capabilities(false, None, None, None, Some("0"), Some("1"));
    assert!(decide(&caps, ColorChoice::Auto, false));
    let caps = capabilities(false, None, None, None, Some("0"), Some("0"));
    assert!(!decide(&caps, ColorChoice::Always, false));
}

#[test]
fn force_color_zero_forces_off_above_an_explicit_always() {
    let caps = capabilities(true, None, None, None, None, Some("0"));
    assert!(!decide(&caps, ColorChoice::Always, true));
}

#[test]
fn explicit_override_beats_no_color_clicolor_term_and_pipe_state() {
    let caps = capabilities(false, Some(""), Some("dumb"), Some("0"), None, None);
    assert!(decide(&caps, ColorChoice::Always, false));
    let caps = capabilities(true, None, None, None, None, None);
    assert!(!decide(&caps, ColorChoice::Never, true));
}

#[test]
fn no_color_presence_alone_forces_off() {
    // Present-but-empty NO_COLOR is still present.
    let caps = capabilities(true, Some(""), None, None, None, None);
    assert!(!decide(&caps, ColorChoice::Auto, true));
}

#[test]
fn clicolor_zero_and_term_dumb_force_off_below_no_color() {
    let caps = capabilities(true, None, None, Some("0"), None, None);
    assert!(!decide(&caps, ColorChoice::Auto, true));
    let caps = capabilities(true, None, Some("dumb"), None, None, None);
    assert!(!decide(&caps, ColorChoice::Auto, true));
}

#[test]
fn the_stream_terminal_flag_is_the_last_signal() {
    let caps = capabilities(true, None, Some("xterm"), Some("1"), None, None);
    assert!(decide(&caps, ColorChoice::Auto, true));
    // CLICOLOR="1" does not force onto a pipe: capability wins.
    assert!(!decide(&caps, ColorChoice::Auto, false));
}

#[test]
fn injected_streams_are_not_process_owned() {
    let injected = Streams::new(
        io::Cursor::new(Vec::new()),
        io::Cursor::new(Vec::new()),
        io::Cursor::new(Vec::new()),
    );
    assert!(!injected.is_process_owned());
    assert!(Streams::process().is_process_owned());
}

#[test]
fn vt_activation_never_fires_for_injected_streams() {
    // The ownership gate: without composition ownership there is no
    // activation on any platform, so injected-stream tests can
    // never mutate a real console mode.
    let restore = VtRestore::enable(false, true, true);
    assert!(!restore.is_active());
}

#[cfg(feature = "prompter")]
#[test]
fn confirmer_prompts_reads_and_accepts_yes() {
    let console = Console::builder()
        .streams(Streams::new(
            io::Cursor::new(b"yes\n".to_vec()),
            io::Cursor::new(Vec::new()),
            io::Cursor::new(Vec::new()),
        ))
        .build();
    let mut confirmer = console.confirmer::<u32>("Apply?");
    assert!(confirmer(&1).unwrap());
    // EOF is not approval.
    assert!(!confirmer(&2).unwrap());
}

#[cfg(feature = "prompter")]
#[test]
fn confirmer_reports_a_noninteractive_console() {
    use crate::core_contracts::error::CommandErrorKind;

    let console = Console::builder()
        .streams(Streams::new(
            io::Cursor::new(Vec::new()),
            io::Cursor::new(Vec::new()),
            io::Cursor::new(Vec::new()),
        ))
        .build()
        .with_interactive(false);
    let mut confirmer = console.confirmer::<u32>("Apply?");
    let error = confirmer(&1).unwrap_err();
    assert_eq!(error.kind(), CommandErrorKind::ConfirmationRequired);
}

#[cfg(feature = "prompter")]
#[test]
fn custom_prompter_can_drive_confirmation() {
    struct AlwaysYes;
    struct NoopSpin;
    impl SpinnerHandle for NoopSpin {
        fn start(&self, _: &str) {}
        fn stop(&self, _: &str) {}
        fn error(&self, _: &str) {}
        fn message(&self, _: &str) {}
    }
    struct NoopProgress;
    impl ProgressHandle for NoopProgress {
        fn start(&self, _: &str) {}
        fn inc(&self, _: u64) {}
        fn stop(&self, _: &str) {}
        fn error(&self, _: &str) {}
        fn message(&self, _: &str) {}
    }

    impl Prompter for AlwaysYes {
        fn confirm(&self, _t: &dyn PromptTerminal, _p: &str) -> Result<bool, PromptError> {
            Ok(true)
        }
        fn input(
            &self,
            _t: &dyn PromptTerminal,
            _p: &str,
            _o: &InputOptions,
        ) -> Result<String, PromptError> {
            Ok(String::new())
        }
        fn password(
            &self,
            _t: &dyn PromptTerminal,
            _p: &str,
            _o: &PasswordOptions,
        ) -> Result<String, PromptError> {
            Ok(String::new())
        }
        fn select(
            &self,
            _t: &dyn PromptTerminal,
            _p: &str,
            o: &[SelectOption],
        ) -> Result<String, PromptError> {
            o.first()
                .map(|x| x.value.clone())
                .ok_or_else(|| PromptError::other("no options"))
        }
        fn multiselect(
            &self,
            _t: &dyn PromptTerminal,
            _p: &str,
            _o: &[SelectOption],
            _r: bool,
        ) -> Result<Vec<String>, PromptError> {
            Ok(Vec::new())
        }
        fn autocomplete(
            &self,
            _t: &dyn PromptTerminal,
            _p: &str,
            o: &AutocompleteOptions,
        ) -> Result<String, PromptError> {
            Ok(o.default.clone())
        }
        fn spinner(&self, _t: &dyn PromptTerminal) -> Box<dyn SpinnerHandle> {
            Box::new(NoopSpin)
        }
        fn progress_bar(&self, _t: &dyn PromptTerminal, _total: u64) -> Box<dyn ProgressHandle> {
            Box::new(NoopProgress)
        }
    }

    let console = Console::builder()
        .streams(Streams::new(
            io::Cursor::new(Vec::new()),
            io::Cursor::new(Vec::new()),
            io::Cursor::new(Vec::new()),
        ))
        .prompter(AlwaysYes)
        .build();
    let mut confirmer = console.confirmer::<u32>("Apply?");
    assert!(confirmer(&1).unwrap());
}

#[cfg(test)]
mod cancellation_console_tests {
    use super::super::Console;
    use crate::{Availability, Capability};

    #[test]
    fn is_cancelled_is_false_outside_dispatch() {
        let console = Console::new();
        assert!(!console.is_cancelled());
    }

    #[test]
    fn interactive_capability_reflects_feature_and_state() {
        let console = Console::new();
        #[cfg(feature = "prompter")]
        assert_eq!(
            console.capability(Capability::Interactive),
            Some(Availability::Available)
        );
        #[cfg(not(feature = "prompter"))]
        assert_eq!(
            console.capability(Capability::Interactive),
            Some(Availability::Unavailable)
        );
    }

    #[test]
    fn injected_cancellation_token_is_observed() {
        use crate::CancellationToken;
        use std::sync::Arc;
        let token = CancellationToken::new();
        let console = Console::builder()
            .cancellation_token(Arc::new(token.clone()))
            .build();
        assert!(!console.is_cancelled());
        token.cancel();
        assert!(console.is_cancelled());
    }

    #[test]
    fn empty_snapshot_reports_interactive_not_none() {
        use crate::Streams;
        use std::io::Cursor;
        let console = Console::builder()
            .streams(Streams::new(
                Cursor::new(Vec::new()),
                Vec::<u8>::new(),
                Vec::<u8>::new(),
            ))
            .build();
        assert!(console.capabilities().is_empty());
        #[cfg(feature = "prompter")]
        assert_eq!(
            console.capability(Capability::Interactive),
            Some(Availability::Available)
        );
        #[cfg(not(feature = "prompter"))]
        assert_eq!(
            console.capability(Capability::Interactive),
            Some(Availability::Unavailable)
        );
    }
}
