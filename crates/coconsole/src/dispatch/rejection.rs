//! The synchronous-path rejection wording, shared by its callers.

/// The synchronous-path rejection naming one leaf that has no sync
/// adapter, so callers cannot drift on its wording.
pub(crate) fn sync_rejection(leaf: &str, async_handler: bool) -> String {
    let handler_part = if async_handler {
        " (async handler)"
    } else {
        ""
    };
    format!(
        "command `{leaf}`{handler_part} requires an async execution path beyond the minimal sync executor"
    )
}
