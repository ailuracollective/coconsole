//! `#[cli]` option parsing.

use proc_macro2::TokenStream;
use syn::{Path, Result};

use crate::domain::support;
use crate::error::MacroResult;

#[derive(Default)]
pub(super) struct Options {
    pub(super) globals: Option<Path>,
}

/// Builds [`Options`] on the shared base parser: registers the
/// single `globals` path option, then extracts it.
pub(super) struct CliOptionsBuilder {
    parser: support::OptionsParser<'static>,
}

impl CliOptionsBuilder {
    pub(super) fn new(args: TokenStream) -> Self {
        const EXACTLY_ONE: &str = "declare exactly one cli globals option";
        Self {
            parser: support::OptionsParser::new()
                .unknown_msg(EXACTLY_ONE)
                .opt_with::<Path>(
                    "globals",
                    "globals must be a flag group type path",
                    EXACTLY_ONE,
                )
                .args(args)
                .malformed(EXACTLY_ONE),
        }
    }

    pub(super) fn build(self) -> MacroResult<Options> {
        let parsed = self.parser.build()?;
        Ok(Options {
            globals: parsed.get::<Path>("globals").cloned(),
        })
    }
}

crate::components::builder::options_builder!(CliOptionsBuilder, Options);
