use std::io::{self, BufRead, Cursor};
use std::sync::Mutex;

use coconsole_prompter::{
    InputOptions, LinePrompter, PasswordOptions, PromptError, PromptTerminal, Prompter,
    SelectOption,
};

struct Term {
    input: Mutex<Cursor<Vec<u8>>>,
    output: Mutex<Vec<u8>>,
}

impl Term {
    fn new(input: &[u8]) -> Self {
        Self {
            input: Mutex::new(Cursor::new(input.to_vec())),
            output: Mutex::new(Vec::new()),
        }
    }
}

impl PromptTerminal for Term {
    fn write_stderr(&self, buf: &[u8]) -> io::Result<()> {
        self.output.lock().unwrap().extend_from_slice(buf);
        Ok(())
    }
    fn read_line(&self, buf: &mut String) -> io::Result<usize> {
        self.input.lock().unwrap().read_line(buf)
    }
}

struct FailingReadTerm {
    kind: io::ErrorKind,
}

impl PromptTerminal for FailingReadTerm {
    fn write_stderr(&self, _buf: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn read_line(&self, _buf: &mut String) -> io::Result<usize> {
        Err(io::Error::new(self.kind, "boom"))
    }
}

#[test]
fn confirm_accepts_yes_and_no() {
    let term = Term::new(b"yes\n");
    let lp = LinePrompter;
    assert!(lp.confirm(&term, "ok?").unwrap());
    let term = Term::new(b"n\n");
    assert!(!lp.confirm(&term, "ok?").unwrap());
    let term = Term::new(b"\n");
    assert!(!lp.confirm(&term, "ok?").unwrap());
}

#[test]
fn input_uses_default_on_empty() {
    let term = Term::new(b"\n");
    let lp = LinePrompter;
    let opts = InputOptions::default().default_value("fallback");
    assert_eq!(lp.input(&term, "name", &opts).unwrap(), "fallback");
    let term = Term::new(b"  value  \n");
    assert_eq!(lp.input(&term, "name", &opts).unwrap(), "  value  ");
}

#[test]
fn select_and_multiselect_indexing() {
    let opts = [
        SelectOption::new("a", "A"),
        SelectOption::new("b", "B").hint("hint"),
    ];
    let term = Term::new(b"2\n");
    let lp = LinePrompter;
    assert_eq!(lp.select(&term, "pick", &opts).unwrap(), "b");
    let term = Term::new(b"2,1,2\n");
    assert_eq!(
        lp.multiselect(&term, "pick", &opts, true).unwrap(),
        vec!["b".to_string(), "a".to_string()]
    );
    let term = Term::new(b"\n");
    assert!(lp.multiselect(&term, "pick", &opts, true).is_err());
    assert!(
        lp.multiselect(&term, "pick", &opts, false)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn empty_options_error() {
    let term = Term::new(b"1\n");
    let lp = LinePrompter;
    assert!(matches!(
        lp.select(&term, "pick", &[]),
        Err(PromptError::Other(_))
    ));
    assert!(matches!(
        lp.multiselect(&term, "pick", &[], false),
        Err(PromptError::Other(_))
    ));
}

#[test]
fn password_reads_unmasked_line() {
    let term = Term::new(b"secret\n");
    let lp = LinePrompter;
    let opts = PasswordOptions::default().mask('*');
    assert_eq!(lp.password(&term, "pw", &opts).unwrap(), "secret");
}

#[test]
fn io_error_mapping() {
    let term = FailingReadTerm {
        kind: io::ErrorKind::Interrupted,
    };
    let lp = LinePrompter;
    assert!(matches!(
        lp.confirm(&term, "p"),
        Err(PromptError::Cancelled)
    ));
    let term = FailingReadTerm {
        kind: io::ErrorKind::Unsupported,
    };
    assert!(matches!(
        lp.confirm(&term, "p"),
        Err(PromptError::Unavailable)
    ));
    let term = FailingReadTerm {
        kind: io::ErrorKind::Other,
    };
    assert!(matches!(lp.confirm(&term, "p"), Err(PromptError::Other(_))));
}

#[test]
fn zero_index_saturates_to_first() {
    let opts = [SelectOption::new("a", "A")];
    let term = Term::new(b"0\n");
    let lp = LinePrompter;
    assert_eq!(lp.select(&term, "pick", &opts).unwrap(), "a");
}

#[test]
fn is_cancelled_defaults_false() {
    let term = Term::new(b"y\n");
    assert!(!term.is_cancelled());
    let lp = LinePrompter;
    assert!(lp.confirm(&term, "ok?").unwrap());
}

#[test]
fn autocomplete_prints_suggestions_and_placeholder() {
    let term = Term::new(b"rust\n");
    let lp = LinePrompter;
    let opts = coconsole_prompter::AutocompleteOptions::default()
        .suggestions(vec!["Rust".into(), "Go".into()])
        .placeholder("lang")
        .default_value("Rust");
    assert_eq!(lp.autocomplete(&term, "lang", &opts).unwrap(), "rust");
    let out = String::from_utf8_lossy(&term.output.lock().unwrap()).to_string();
    assert!(out.contains("Suggestions: Rust"));
    assert!(out.contains("Placeholder: lang"));
}

struct CancelledTerm;

impl PromptTerminal for CancelledTerm {
    fn write_stderr(&self, _buf: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn read_line(&self, _buf: &mut String) -> io::Result<usize> {
        panic!("read_line must not be called when cancelled");
    }
    fn is_cancelled(&self) -> bool {
        true
    }
}

#[test]
fn cancelled_terminal_short_circuits_without_reading() {
    let term = CancelledTerm;
    let lp = LinePrompter;
    assert!(matches!(
        lp.confirm(&term, "ok?"),
        Err(PromptError::Cancelled)
    ));
    assert!(matches!(
        lp.input(&term, "name", &InputOptions::default()),
        Err(PromptError::Cancelled)
    ));
    assert!(matches!(
        lp.password(&term, "pw", &PasswordOptions::default()),
        Err(PromptError::Cancelled)
    ));
    assert!(matches!(
        lp.select(&term, "pick", &[SelectOption::new("a", "A")]),
        Err(PromptError::Cancelled)
    ));
    assert!(matches!(
        lp.multiselect(&term, "pick", &[SelectOption::new("a", "A")], true),
        Err(PromptError::Cancelled)
    ));
    assert!(matches!(
        lp.autocomplete(
            &term,
            "ac",
            &coconsole_prompter::AutocompleteOptions::default()
        ),
        Err(PromptError::Cancelled)
    ));
}

#[test]
fn spinner_and_progress_are_noop() {
    let term = Term::new(b"");
    let lp = LinePrompter;
    let spinner = lp.spinner(&term);
    spinner.start("s");
    spinner.message("m");
    spinner.stop("done");
    spinner.error("e");
    let progress = lp.progress_bar(&term, 10);
    progress.start("s");
    progress.inc(1);
    progress.message("m");
    progress.stop("done");
    progress.error("e");
}
