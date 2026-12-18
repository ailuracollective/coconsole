//! Generates metadata and typed binders from the same analyzed input list.

mod bind;
mod collect;
mod model;

pub(crate) mod adapter;
pub(crate) mod classify;
pub(crate) mod metadata_gen;
pub(crate) mod spellings;

pub(crate) use crate::support::fresh_local;
pub(crate) use adapter::{async_adapter, sync_adapter};
pub(crate) use bind::{bind_value, flag_binder, group_binder, has_group, positional_binder};
pub(crate) use classify::{is_bool, option_argument, repeatable_element};
pub(crate) use collect::collect;
pub(crate) use metadata_gen::metadata;
pub(crate) use model::{Input, Kind, strip_markers};
pub(crate) use spellings::{FlagSpellings, flag_spellings, valid_long_flag};
