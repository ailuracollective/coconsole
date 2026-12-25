//! Assertions over captured process outcomes.

use coconsole::ProcessOutcome;

mod private {
    pub trait Sealed {}
}

impl private::Sealed for ProcessOutcome {}

fn summary(outcome: &ProcessOutcome) -> String {
    format!(
        "exit: {:?}\nstdout:\n{}\nstderr:\n{}",
        outcome.exit_code, outcome.stdout, outcome.stderr
    )
}

/// Chained assertions over the result of an in-process invocation.
/// This trait is sealed: the facade owns its assertion surface.
pub trait OutcomeAssertions: private::Sealed {
    /// Asserts that the invocation succeeded.
    fn assert_success(&self) -> &Self;

    /// Asserts the process exit status equals `code`.
    fn assert_exit(&self, code: u8) -> &Self;

    /// Asserts the captured stdout is exactly `expected`.
    fn assert_stdout(&self, expected: &str) -> &Self;

    /// Asserts the captured stdout contains `expected`.
    fn assert_stdout_contains(&self, expected: &str) -> &Self;

    /// Asserts the captured stdout is empty.
    fn assert_stdout_empty(&self) -> &Self;

    /// Asserts the captured stderr is exactly `expected`.
    fn assert_stderr(&self, expected: &str) -> &Self;

    /// Asserts the captured stderr contains `expected`.
    fn assert_stderr_contains(&self, expected: &str) -> &Self;

    /// Asserts the captured stderr is empty.
    fn assert_stderr_empty(&self) -> &Self;
}

macro_rules! stream_assertions {
    ($stream:ident, $name:ident, $contains:ident, $empty:ident, $label:literal) => {
        #[track_caller]
        fn $name(&self, expected: &str) -> &Self {
            assert_eq!(
                self.$stream,
                expected,
                "unexpected {}\n{}",
                $label,
                summary(self)
            );
            self
        }

        #[track_caller]
        fn $contains(&self, expected: &str) -> &Self {
            assert!(
                self.$stream.contains(expected),
                "expected {} to contain {:?}\n{}",
                $label,
                expected,
                summary(self)
            );
            self
        }

        #[track_caller]
        fn $empty(&self) -> &Self {
            assert!(
                self.$stream.is_empty(),
                "expected empty {}\n{}",
                $label,
                summary(self)
            );
            self
        }
    };
}

impl OutcomeAssertions for ProcessOutcome {
    #[track_caller]
    fn assert_success(&self) -> &Self {
        assert_eq!(
            self.exit_code,
            std::process::ExitCode::SUCCESS,
            "expected success\n{}",
            summary(self)
        );
        self
    }

    #[track_caller]
    fn assert_exit(&self, code: u8) -> &Self {
        let expected = std::process::ExitCode::from(code);
        assert_eq!(
            self.exit_code,
            expected,
            "expected exit code {code}\n{}",
            summary(self)
        );
        self
    }

    stream_assertions!(
        stdout,
        assert_stdout,
        assert_stdout_contains,
        assert_stdout_empty,
        "stdout"
    );
    stream_assertions!(
        stderr,
        assert_stderr,
        assert_stderr_contains,
        assert_stderr_empty,
        "stderr"
    );
}
