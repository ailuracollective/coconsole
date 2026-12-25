//! Layer merging on the selected engine.
//!
//! Layers enter the `config` 0.15.27 engine as stamped
//! sources owned by this crate: each neutral [`SourceDocument`] is
//! converted to engine values whose every node carries a layer stamp
//! (built-in conveniences stamp nothing, so they never
//! carry a layer here), the engine performs the recursive merge, and
//! the result is converted back to the neutral tree. No engine type
//! appears in this module's public surface.
//!
//! Pinned engine semantics (the fixture suite in
//! `tests/merge.rs` is the executable record):
//!
//! - Tables merge recursively; arrays replace, never concatenate —
//!   including arrays of tables. A scalar replaces a table (dropping
//!   its leaves) and a table replaces a scalar, in both directions.
//! - Keys are canonicalized by this wrapper at every level: a
//!   segment containing a dot (a quoted TOML `"server.host"`) splits
//!   into nested canonical path segments. That is the dotted-path
//!   joining the neutral contract assigns to this layer, applied at
//!   merge time; the neutral document itself keeps keys as written.
//! - Bounded path corrector: the engine parses only top-level keys
//!   as path expressions, and that grammar would also read `a[0]` as
//!   an array index — fabricating arrays, padding Nulls, and stale
//!   origins for literal keys. The wrapper therefore hex-encodes
//!   every segment into a setter-safe token before the engine sees
//!   it and decodes the merged tree back, so bracketed, spaced,
//!   non-ASCII, and empty segments stay literal data at every level.
//!   Splitting happens on `.` only, before encoding; canonical
//!   segments never contain a dot, so dotted leaf paths and
//!   `value_at` stay unambiguous.
//! - Key case is preserved as written and lookup is case-sensitive,
//!   so `Server.Host` and `server.host` stay parallel branches.
//!   Enforcing canonical declared case needs declared field paths
//!   At this layer it is recorded, not guessed.
//! - TOML datetimes arrive already stringified by the adapter
//!   and the engine would stringify them anyway.
//! - Table nodes carry no winning origin after a merge: leaf origins are exact, per leaf.
//!
//! Provenance input comes from two agreeing sources,
//! cross-checked by the fixtures: the stamped leaf origins, and
//! per-layer cumulative snapshot diffs (each layer rebuilt on top of
//! the previous snapshot and diffed leaf by leaf). A pure value diff
//! is blind when a higher layer repeats the winning value, so a leaf
//! counts as set by a layer when its value changed *or* its stamped
//! winning layer changed — the bounded correction for that divergence.

mod layers;
mod stack;

pub use layers::{
    Explanation, LayerChange, LayerDiff, MergeError, MergedConfiguration, merge_layers,
};
pub use stack::LayerStack;
