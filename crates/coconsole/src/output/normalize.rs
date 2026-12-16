//! Normalization of synchronous outcomes into command outcomes.

use std::borrow::Cow;

use crate::core_contracts::error::CommandError;
use crate::core_contracts::outcome::CommandOutcome;
use crate::execution::SyncOutcome;

use super::mode::{PipelineRendering, StyledStreams};
use super::render::RenderOutcome;

/// Normalization stage of the single output pipeline: maps
/// the dispatch result to the core outcome. Display text is already
/// formatted and passes verbatim; a returned native value is normalized
/// by type identity; an `Err` is already classified. This is the sole
/// conversion site — the process and captured entry points below share
/// it, so their rendering cannot diverge. Typed native values are
/// preserved here before this conversion; the typed-secret
/// redaction boundary applies at the same stage, before
/// any stream write, replacing a secret-carrying failure with the
/// fixed secret failure (see `secret`).
pub(super) fn normalize_sync_outcome(
    result: Result<SyncOutcome, CommandError>,
    rendering: PipelineRendering,
    styled: StyledStreams,
) -> RenderOutcome {
    match result {
        // Display text (help/version) is the recorded exception: it
        // stays display text on stdout under every rendering
        // and never reaches machine normalization.
        Ok(SyncOutcome::Display(text)) => {
            RenderOutcome::Core(CommandOutcome::Success(if styled.stdout {
                text
            } else {
                match strip_ansi(&text) {
                    Cow::Borrowed(_) => text,
                    Cow::Owned(stripped) => stripped,
                }
            }))
        }
        Ok(SyncOutcome::Returned(value)) => {
            let preserved = super::native_return::preserve_erased_native_return(value);
            match rendering {
                PipelineRendering::Text => preserved.into_outcome(),
                PipelineRendering::Machine => preserved.into_machine_outcome(),
            }
        }
        // A classified failure whose source chain carries a typed
        // secret is replaced by the fixed secret failure
        // before any stream write, in either rendering.
        Err(error) => {
            let error = crate::input::secret::replace_secret_failure(error);
            // Only Clap-rendered texts carry ANSI, and only with the
            // `color` feature; without it, handler messages stay verbatim.
            RenderOutcome::Core(CommandOutcome::Failure(
                if styled.stderr || !cfg!(feature = "color") {
                    error
                } else {
                    sanitized_error(error)
                },
            ))
        }
    }
}

/// Removes ANSI escape sequences (CSI and OSC) from rendered text.
///
/// Copied byte-wise outside escapes, so non-ASCII text survives
/// intact; an unterminated sequence at the end of input is dropped.
pub(crate) fn strip_ansi(text: &str) -> Cow<'_, str> {
    if !text.as_bytes().contains(&0x1b) {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != 0x1b {
            out.push(bytes[index]);
            index += 1;
            continue;
        }
        index += 1;
        match bytes.get(index) {
            Some(b'[') => {
                index += 1;
                while index < bytes.len() && !(0x40..=0x7e).contains(&bytes[index]) {
                    index += 1;
                }
                index += 1;
            }
            Some(b']') => {
                index += 1;
                while index < bytes.len()
                    && bytes[index] != 0x07
                    && !(bytes[index] == 0x1b && bytes.get(index + 1) == Some(&b'\\'))
                {
                    index += 1;
                }
                if index < bytes.len() && bytes[index] == 0x07 {
                    index += 1;
                } else if index + 1 < bytes.len() {
                    index += 2;
                }
            }
            Some(_) => index += 1,
            None => {}
        }
    }
    Cow::Owned(
        String::from_utf8(out)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()),
    )
}

/// Rebuilds a failure with its message stripped of ANSI styling,
/// preserving kind and exit code. Errors without styling (the common
/// case) pass through untouched, keeping any attached source; a
/// rebuilt error drops the source, which only styled texts carry.
pub(super) fn sanitized_error(error: CommandError) -> CommandError {
    let stripped = strip_ansi(error.message());
    if &*stripped == error.message() {
        return error;
    }
    CommandError::from_parts_for_facade(error.kind(), stripped.into_owned())
}
