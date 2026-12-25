//! Structured machine error document.
//!
//! The facade owns the document type and its mapping from core
//! `CommandError`: `coconsole-core` stays serialization-free and
//! this module builds the whole document from the core contracts. In
//! machine mode a failure emits exactly one versioned JSON document as
//! the whole stderr payload, diagnostics and secondary failures fold
//! into it, and the `version` field is a semver string.
//!
//! Mode *activation* (how an invocation resolves to machine rendering)
//! lives with the pipeline; this module only defines the document, the
//! mapping, and the payload rendering.
//!
//! Rendering is hand-written and feature-independent, so the document
//! is byte-identical with and without the `json` feature, pinned by
//! exact-string tests in both configurations.

use std::borrow::Cow;

use crate::core_contracts::{
    error::{CommandError, CommandErrorKind},
    lifecycle::LifecyclePhase,
    outcome::SecondaryFailure,
};

use crate::console::MessageLevel;
use crate::output::{phase_label, strip_ansi};

/// Facade-owned wording for a typed confirmation-required failure
/// carrying no text of its own.
pub(crate) const CONFIRMATION_REQUIRED_TEXT: &str =
    "confirmation required: re-run with --yes in non-interactive mode";

/// Facade-owned wording for a typed confirmation-declined failure
/// carrying no text of its own.
pub(crate) const CONFIRMATION_DECLINED_TEXT: &str = "operation cancelled: confirmation declined";

/// Facade-owned wording for a required confirmation with no confirmer
/// wired into the invocation.
pub(crate) const CONFIRMATION_UNAVAILABLE_TEXT: &str =
    "confirmation required but no confirmer is available";

/// The message to present for one core failure.
///
/// Typed confirmation kinds carry no text in core, so the facade
/// supplies its canonical wording when the carried message is empty;
/// every other failure presents its own message verbatim.
pub(crate) fn rendered_message(error: &CommandError) -> String {
    if !error.message().is_empty() {
        return error.message().to_string();
    }
    match error.kind() {
        CommandErrorKind::ConfirmationRequired => CONFIRMATION_REQUIRED_TEXT.to_string(),
        CommandErrorKind::ConfirmationDeclined => CONFIRMATION_DECLINED_TEXT.to_string(),
        _ => String::new(),
    }
}

/// One mapped failure entry: the primary error slot of the document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MachineError {
    kind: &'static str,
    message: String,
    exit_code: u16,
    source: Option<String>,
}

fn mapped_error_parts(error: &CommandError) -> (&'static str, String, u16) {
    (
        error.kind().machine_spelling(),
        rendered_message(error),
        crate::exit_policy::exit_code(error),
    )
}

impl MachineError {
    fn from_command_error(error: &CommandError) -> Self {
        let (kind, message, exit_code) = mapped_error_parts(error);
        Self {
            kind,
            message,
            exit_code,
            // The decision carries `source` when the error has one: the
            // immediate source's display text, omitted entirely when
            // core holds no source.
            source: error.source().map(|source| source.to_string()),
        }
    }

    /// The failure category, spelled on the wire by its machine
    /// spelling.
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// The human-readable failure message.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The exit code this failure maps to.
    pub fn exit_code(&self) -> u16 {
        self.exit_code
    }

    /// The immediate source's display text, when core carries a source.
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }
}

/// One folded secondary failure: a failed after/finally hook (or a
/// failed phase advance) reported alongside the primary outcome.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MachineSecondaryFailure {
    phase: LifecyclePhase,
    failure: MachineError,
}

impl MachineSecondaryFailure {
    fn from_secondary_failure(failure: &SecondaryFailure) -> Self {
        let error = failure.error();
        let (kind, message, exit_code) = mapped_error_parts(error);
        Self {
            phase: failure.phase(),
            failure: MachineError {
                kind,
                message,
                exit_code,
                source: None,
            },
        }
    }

    /// The lifecycle phase that reported this secondary failure.
    pub fn phase(&self) -> LifecyclePhase {
        self.phase
    }

    /// The failure category, spelled on the wire by its machine
    /// spelling.
    pub fn kind(&self) -> &'static str {
        self.failure.kind
    }

    /// The human-readable failure message.
    pub fn message(&self) -> &str {
        &self.failure.message
    }

    /// The exit code this failure maps to.
    pub fn exit_code(&self) -> u16 {
        self.failure.exit_code
    }
}

/// One folded diagnostic: an auxiliary message carried into the
/// document instead of mixing into the machine stream.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MachineDiagnostic {
    level: MessageLevel,
    message: String,
}

impl MachineDiagnostic {
    /// Records one diagnostic at the given level.
    pub fn new(level: MessageLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
        }
    }

    /// The diagnostics level (info, warning, or error on the wire).
    pub fn level(&self) -> MessageLevel {
        self.level
    }

    /// The diagnostic text.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// The versioned structured error document emitted on stderr in
/// machine mode when an invocation fails.
///
/// ```rust
/// use coconsole::{CommandError, MachineErrorDocument};
///
/// let document =
/// MachineErrorDocument::new(Some(&CommandError::general("boom")), &[], &[]);
///
/// assert_eq!(document.version(), "1.0.0");
/// assert_eq!(
/// document.render_json(),
/// "{\"version\":\"1.0.0\",\"error\":{\"kind\":\"general_failure\",\
/// \"message\":\"boom\",\"exit_code\":1},\
/// \"secondary_failures\":[],\"diagnostics\":[]}"
/// );
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MachineErrorDocument {
    error: Option<MachineError>,
    secondary_failures: Vec<MachineSecondaryFailure>,
    diagnostics: Vec<MachineDiagnostic>,
}

impl MachineErrorDocument {
    /// The initial schema version, a semver string.
    ///
    /// Governance (P3): a major bump removes, renames, or retypes a
    /// field; a minor bump adds optional fields; a patch changes no
    /// shape. Consumers tolerate unknown fields, which is what makes
    /// additive minor changes safe within a major version.
    pub const VERSION: &'static str = "1.0.0";

    /// Builds the document from the primary failure (if any), the
    /// retained secondary failures in deterministic execution order,
    /// and the diagnostics folded into this invocation's document.
    ///
    /// Pass `None` as the primary when no primary failure exists but
    /// secondaries do: the document then carries `"error":null` and
    /// the first secondary fixes the exit status.
    pub fn new(
        primary: Option<&CommandError>,
        secondary: &[SecondaryFailure],
        diagnostics: &[MachineDiagnostic],
    ) -> Self {
        Self {
            error: primary.map(MachineError::from_command_error),
            secondary_failures: secondary
                .iter()
                .map(MachineSecondaryFailure::from_secondary_failure)
                .collect(),
            diagnostics: diagnostics.to_vec(),
        }
    }

    /// The schema version of this document (see [`Self::VERSION`]).
    pub fn version(&self) -> &'static str {
        Self::VERSION
    }

    /// The mapped primary failure, or `None` when the invocation had
    /// no primary failure (rendered as `"error":null`).
    pub fn error(&self) -> Option<&MachineError> {
        self.error.as_ref()
    }

    /// The folded secondary failures, in deterministic execution order.
    pub fn secondary_failures(&self) -> &[MachineSecondaryFailure] {
        &self.secondary_failures
    }

    /// The folded diagnostics.
    pub fn diagnostics(&self) -> &[MachineDiagnostic] {
        &self.diagnostics
    }

    /// Renders the JSON payload: exactly one compact JSON object.
    ///
    /// The payload carries no trailing newline; the single output
    /// pipeline owns framing and terminates the document once on
    /// stderr, so the whole stderr stream in machine mode is this one
    /// parseable document.
    pub fn render_json(&self) -> String {
        render_document(
            self.error.as_ref().map(|error| PrimaryView {
                kind: error.kind,
                message: Cow::Borrowed(&error.message),
                exit_code: error.exit_code,
                source: error.source.as_deref().map(Cow::Borrowed),
            }),
            self.secondary_failures.iter().map(|failure| SecondaryView {
                phase: phase_label(failure.phase()),
                kind: failure.kind(),
                message: Cow::Borrowed(failure.message()),
                exit_code: failure.exit_code(),
            }),
            self.diagnostics.iter().map(|diagnostic| DiagnosticView {
                level: level_label(diagnostic.level),
                message: &diagnostic.message,
            }),
        )
    }
}

/// Borrowed view of one primary error for [`render_document`].
struct PrimaryView<'a> {
    kind: &'a str,
    message: Cow<'a, str>,
    exit_code: u16,
    source: Option<Cow<'a, str>>,
}

/// Borrowed view of one secondary failure for [`render_document`].
struct SecondaryView<'a> {
    phase: &'a str,
    kind: &'a str,
    message: Cow<'a, str>,
    exit_code: u16,
}

/// Borrowed view of one diagnostic for [`render_document`].
struct DiagnosticView<'a> {
    level: &'a str,
    message: &'a str,
}

/// The one machine error document writer: owned and borrowed inputs
/// both project into these views, so the wire format has one source.
fn render_document<'a>(
    primary: Option<PrimaryView<'a>>,
    secondary: impl Iterator<Item = SecondaryView<'a>>,
    diagnostics: impl Iterator<Item = DiagnosticView<'a>>,
) -> String {
    let mut out = String::new();
    out.push_str("{\"version\":");
    push_json_string(&mut out, MachineErrorDocument::VERSION);
    out.push_str(",\"error\":");
    match primary {
        Some(error) => push_primary(&mut out, &error),
        None => out.push_str("null"),
    }
    out.push_str(",\"secondary_failures\":[");
    for failure in secondary {
        out.push_str("{\"phase\":");
        push_json_string(&mut out, failure.phase);
        out.push_str(",\"kind\":");
        push_json_string(&mut out, failure.kind);
        out.push_str(",\"message\":");
        push_json_string(&mut out, &failure.message);
        out.push_str(",\"exit_code\":");
        out.push_str(&failure.exit_code.to_string());
        out.push('}');
        out.push(',');
    }
    if out.ends_with(',') {
        out.pop();
    }
    out.push_str("],\"diagnostics\":[");
    for diagnostic in diagnostics {
        out.push_str("{\"level\":");
        push_json_string(&mut out, diagnostic.level);
        out.push_str(",\"message\":");
        push_json_string(&mut out, diagnostic.message);
        out.push('}');
        out.push(',');
    }
    if out.ends_with(',') {
        out.pop();
    }
    out.push_str("]}");
    out
}

fn push_primary(out: &mut String, error: &PrimaryView<'_>) {
    out.push_str("{\"kind\":");
    push_json_string(out, error.kind);
    out.push_str(",\"message\":");
    push_json_string(out, &error.message);
    out.push_str(",\"exit_code\":");
    out.push_str(&error.exit_code.to_string());
    if let Some(source) = &error.source {
        out.push_str(",\"source\":");
        push_json_string(out, source);
    }
    out.push('}');
}

/// Borrowed rendering of the machine error document for the output
/// pipeline: byte-identical to building a [`MachineErrorDocument`]
/// and calling `render_json`, without cloning every message into
/// owned entries first. When `sanitize` is set, secondary messages
/// are stripped of ANSI styling through a borrowed
/// [`Cow`] — no rebuilt failure list, and no copy at all when a
/// message carries no styling. Message wording comes from
/// [`rendered_message`] for primary and secondary failures alike, so
/// typed kinds that carry no text in core render the facade wording
/// here too; the primary message arrives already sanitized by
/// normalization, so no ANSI stripping applies to it.
pub(crate) fn render_error_document_borrowed(
    primary: Option<&CommandError>,
    secondary: &[SecondaryFailure],
    diagnostics: &[MachineDiagnostic],
    sanitize: bool,
) -> String {
    render_document(
        primary.map(|error| {
            let (kind, message, exit_code) = mapped_error_parts(error);
            PrimaryView {
                kind,
                message: Cow::Owned(message),
                exit_code,
                source: error.source().map(|source| Cow::Owned(source.to_string())),
            }
        }),
        secondary.iter().map(|failure| {
            let error = failure.error();
            let (kind, message, exit_code) = mapped_error_parts(error);
            SecondaryView {
                phase: phase_label(failure.phase()),
                kind,
                message: if sanitize {
                    Cow::Owned(strip_ansi(&message).into_owned())
                } else {
                    Cow::Owned(message)
                },
                exit_code,
            }
        }),
        diagnostics.iter().map(|diagnostic| DiagnosticView {
            level: level_label(diagnostic.level),
            message: &diagnostic.message,
        }),
    )
}

/// Lowercase label naming a diagnostics level on the wire.
fn level_label(level: MessageLevel) -> &'static str {
    match level {
        MessageLevel::Info => "info",
        MessageLevel::Warning => "warning",
        MessageLevel::Error => "error",
    }
}

/// Appends `text` as one JSON string literal: quotes, backslash, and
/// the named control escapes are escaped, other control characters
/// use `\u00XX`, and all remaining characters (including non-ASCII)
/// pass through as UTF-8.
fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ch if ch < ' ' => {
                out.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrowed_machine_document_uses_facade_wording_for_typed_kinds() {
        let required = CommandError::confirmation_required();
        let declined = CommandError::confirmation_declined();
        let blocked = CommandError::protection_blocked("target is protected");

        let rendered = render_error_document_borrowed(Some(&required), &[], &[], false);
        assert!(rendered.contains(CONFIRMATION_REQUIRED_TEXT), "{rendered}");
        assert!(
            rendered.contains("\"kind\":\"confirmation_required\""),
            "{rendered}"
        );
        assert!(rendered.contains("\"exit_code\":64"), "{rendered}");

        let rendered = render_error_document_borrowed(Some(&declined), &[], &[], false);
        assert!(rendered.contains(CONFIRMATION_DECLINED_TEXT), "{rendered}");
        assert!(
            rendered.contains("\"kind\":\"confirmation_declined\""),
            "{rendered}"
        );
        assert!(rendered.contains("\"exit_code\":130"), "{rendered}");

        let rendered = render_error_document_borrowed(Some(&blocked), &[], &[], false);
        assert!(
            rendered.contains("\"kind\":\"protection_blocked\""),
            "{rendered}"
        );
        assert!(rendered.contains("\"exit_code\":77"), "{rendered}");
        assert!(rendered.contains("target is protected"), "{rendered}");
    }
}
