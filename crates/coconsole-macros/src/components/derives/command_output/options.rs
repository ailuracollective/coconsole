//! `#[coconsole(...)]` helper attribute parsing for `CommandOutput`.

use syn::{Attribute, Meta, Result};

use crate::domain::support;
use crate::error::MacroResult;

/// Parsed `#[coconsole(...)]` helper attribute.
#[derive(Default)]
pub(super) struct Options {
    pub(super) json: bool,
}

/// Builds [`Options`] by routing the single `#[coconsole(...)]`
/// helper attribute, if present, through the shared base parser.
pub(super) struct OutputOptionsBuilder<'a> {
    attrs: &'a [Attribute],
}

impl<'a> OutputOptionsBuilder<'a> {
    pub(super) fn new(attrs: &'a [Attribute]) -> Self {
        Self { attrs }
    }

    /// The only option is `json`: bare, `json = true`, or `json = false`
    /// for the explicit text-only spelling. Unknown, duplicate and
    /// non-boolean uses are spanned diagnostics on the offending tokens.
    pub(super) fn build(self) -> MacroResult<Options> {
        const BOOL_MSG: &str =
            "coconsole option `json` needs a boolean value; use bare `json` or `json = true`";
        let mut json = false;
        let mut seen_attribute = false;
        for attr in self
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("coconsole"))
        {
            support::claim_once(
                &mut seen_attribute,
                &attr.meta,
                "duplicate #[coconsole] attribute; keep only one",
            )?;
            // Validates the list shape and its diagnostics; the builder
            // below then routes each parsed option.
            let _validated = support::list_options(attr, "coconsole", "#[coconsole(json)]")?;
            let Meta::List(list) = &attr.meta else {
                return Err(support::unsupported(
                    &attr.meta,
                    "coconsole attribute needs an option; use #[coconsole(json)]",
                )
                .into());
            };
            let parsed = support::OptionsParser::new()
                .unknown_msg("unknown coconsole option; use `json`")
                .opt_flag("json", BOOL_MSG, "duplicate coconsole option `json`")
                .parse(list.tokens.clone(), "unknown coconsole option; use `json`")?;
            json = parsed.get::<bool>("json").copied().unwrap_or_default();
        }
        Ok(Options { json })
    }
}

crate::components::builder::options_builder!(OutputOptionsBuilder<'_>, Options);

#[cfg(test)]
mod tests {
    use syn::{Attribute, DeriveInput};

    use super::super::options::OutputOptionsBuilder;

    fn attrs(source: &str) -> Vec<Attribute> {
        syn::parse_str::<DeriveInput>(source)
            .expect("fixture struct")
            .attrs
    }

    fn option(source: &str) -> Result<bool, String> {
        OutputOptionsBuilder::new(&attrs(source))
            .build()
            .map(|options| options.json)
            .map_err(|error| error.to_string())
    }

    #[test]
    fn json_option_spellings() {
        assert_eq!(option("struct S;"), Ok(false));
        assert_eq!(option("#[other] struct S;"), Ok(false));
        assert_eq!(option("#[coconsole(json)] struct S;"), Ok(true));
        assert_eq!(option("#[coconsole(json = true)] struct S;"), Ok(true));
        assert_eq!(option("#[coconsole(json = false)] struct S;"), Ok(false));
    }

    #[test]
    fn json_option_rejections() {
        let cases: &[(&str, &str)] = &[
            (
                "#[coconsole(bogus)] struct S;",
                "unknown coconsole option; use `json`",
            ),
            (
                "#[coconsole(json, json)] struct S;",
                "duplicate coconsole option `json`",
            ),
            (
                "#[coconsole(json = \"yes\")] struct S;",
                "coconsole option `json` needs a boolean value",
            ),
            (
                "#[coconsole(json = 1)] struct S;",
                "coconsole option `json` needs a boolean value",
            ),
            (
                "#[coconsole(json(x))] struct S;",
                "coconsole option `json` needs a boolean value",
            ),
            (
                "#[coconsole] struct S;",
                "coconsole attribute needs an option; use #[coconsole(json)]",
            ),
            (
                "#[coconsole()] struct S;",
                "coconsole attribute needs an option; use #[coconsole(json)]",
            ),
            (
                "#[coconsole(json)] #[coconsole(json)] struct S;",
                "duplicate #[coconsole] attribute; keep only one",
            ),
        ];
        for (source, expected) in cases {
            let err = option(source).expect_err("rejected option");
            assert!(err.contains(expected), "{source}: {err}");
        }
    }
}
