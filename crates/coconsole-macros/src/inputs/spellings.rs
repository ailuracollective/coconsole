//! Flag spelling and marker-value parsing for input attributes.

use syn::{Attribute, Expr, Lit, LitChar, LitStr, Meta, Result, spanned::Spanned};

use crate::support;

/// Whether a long-flag name is lowercase kebab-case segments.
pub(crate) fn valid_long_flag(name: &str) -> bool {
    name.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

/// Parsed flag spellings and rules from one `#[option]` marker.
#[derive(Default)]
pub(crate) struct FlagSpellings {
    pub(crate) short: Option<LitChar>,
    pub(crate) aliases: Vec<LitStr>,
    pub(crate) conflicts: Vec<LitStr>,
    pub(crate) requires: Vec<LitStr>,
    pub(crate) default: Option<LitStr>,
    pub(crate) help: Option<LitStr>,
}

/// Claims one option key, rejecting a second declaration at its path.
fn claim(seen: &mut bool, pair: &syn::MetaNameValue, message: &str) -> Result<()> {
    if *seen {
        return Err(support::unsupported(&pair.path, message));
    }
    *seen = true;
    Ok(())
}

/// Parse short, aliases, conflicts, requires, default and help from a marker.
pub(crate) fn flag_spellings(marker: &Attribute) -> Result<FlagSpellings> {
    let mut spellings = FlagSpellings::default();
    let Some(options) = support::marker_options(
        marker,
        "use #[option] or #[option(short = 'x')]",
        "malformed #[option] arguments; use #[option(short = 'x')]",
    )?
    else {
        return Ok(spellings);
    };
    let mut short_seen = false;
    let mut aliases_seen = false;
    let mut conflicts_seen = false;
    let mut requires_seen = false;
    let mut default_seen = false;
    let mut help_seen = false;
    for option in options {
        let Meta::NameValue(pair) = &option else {
            return Err(support::unsupported(
                &option,
                "use an explicit short option: short = 'x'",
            ));
        };
        if pair.path.is_ident("short") {
            claim(
                &mut short_seen,
                pair,
                "short option declared more than once",
            )?;
            let Expr::Lit(syn::ExprLit {
                lit: Lit::Char(value),
                ..
            }) = &pair.value
            else {
                return Err(support::unsupported(
                    &pair.value,
                    "short option must be one ASCII letter or digit in single quotes",
                ));
            };
            if !value.value().is_ascii_alphanumeric() {
                return Err(support::unsupported(
                    value,
                    "short option must be one ASCII letter or digit",
                ));
            }
            spellings.short = Some(value.clone());
        } else if pair.path.is_ident("aliases") {
            claim(
                &mut aliases_seen,
                pair,
                "option aliases declared more than once",
            )?;
            spellings.aliases = lit_string_list(pair, "alias", "aliases")?;
        } else if pair.path.is_ident("conflicts") {
            claim(
                &mut conflicts_seen,
                pair,
                "option conflicts declared more than once",
            )?;
            spellings.conflicts = lit_string_list(pair, "conflict", "conflicts")?;
        } else if pair.path.is_ident("requires") {
            claim(
                &mut requires_seen,
                pair,
                "option requirements declared more than once",
            )?;
            spellings.requires = lit_string_list(pair, "requirement", "requirements")?;
        } else if pair.path.is_ident("default") {
            claim(
                &mut default_seen,
                pair,
                "option default declared more than once",
            )?;
            spellings.default = Some(default_literal(pair)?);
        } else if pair.path.is_ident("help") {
            claim(&mut help_seen, pair, "help option declared more than once")?;
            spellings.help = Some(support::string_literal(
                &pair.value,
                "help text must be a string literal",
            )?);
        } else {
            return Err(support::unsupported(
                &pair.path,
                "only 'short', 'aliases', 'conflicts', 'requires', 'default' and 'help' are supported on #[option]",
            ));
        }
    }
    Ok(spellings)
}

/// Extract the string-literal `default = "..."` value from a marker pair.
fn default_literal(pair: &syn::MetaNameValue) -> Result<LitStr> {
    let Expr::Lit(syn::ExprLit { lit, .. }) = &pair.value else {
        return Err(support::unsupported(
            &pair.value,
            "option default must be a string, integer, float or boolean literal",
        ));
    };
    let raw = match lit {
        Lit::Str(value) => value.value(),
        Lit::Int(value) => value.base10_digits().to_owned(),
        Lit::Float(value) => value.base10_digits().to_owned(),
        Lit::Bool(value) => value.value.to_string(),
        _ => {
            return Err(support::unsupported(
                &pair.value,
                "option default must be a string, integer, float or boolean literal",
            ));
        }
    };
    Ok(LitStr::new(&raw, pair.value.span()))
}

/// Parse a string-list marker value given singular/plural key names.
fn lit_string_list(pair: &syn::MetaNameValue, singular: &str, plural: &str) -> Result<Vec<LitStr>> {
    let Expr::Array(items) = &pair.value else {
        return Err(support::unsupported(
            &pair.value,
            &format!("option {plural} must be an array of strings"),
        ));
    };
    let mut values = Vec::new();
    for item in &items.elems {
        let value =
            support::string_literal(item, &format!("option {singular} must be a string literal"))?;
        if !valid_long_flag(&value.value()) {
            return Err(support::unsupported(
                &value,
                &format!("option {singular} must be lowercase kebab-case without leading dashes"),
            ));
        }
        values.push(value);
    }
    Ok(values)
}

/// Extracts the optional `help = "..."` option from a positional marker.
pub(super) fn positional_help(marker: &Attribute) -> Result<Option<LitStr>> {
    let Some(options) = support::marker_options(
        marker,
        "use #[positional(help = \"...\")] for a positional",
        "malformed positional options; use #[positional(help = \"...\")]",
    )?
    else {
        return Ok(None);
    };
    let mut help = None;
    let mut help_seen = false;
    for option in options {
        let Meta::NameValue(pair) = &option else {
            return Err(support::unsupported(
                &option,
                "only 'help' is supported on #[positional]",
            ));
        };
        if !pair.path.is_ident("help") {
            return Err(support::unsupported(
                &pair.path,
                "only 'help' is supported on #[positional]",
            ));
        }
        claim(&mut help_seen, pair, "help option declared more than once")?;
        help = Some(support::string_literal(
            &pair.value,
            "help text must be a string literal",
        )?);
    }
    Ok(help)
}

#[cfg(test)]
mod tests {

    #[test]
    fn valid_long_flag_requires_lowercase_kebab_segments() {
        for source in ["verbose", "dry-run", "v2", "a-b-c"] {
            assert!(super::valid_long_flag(source), "{source}");
        }
        for source in ["", "-x", "x-", "x--y", "Upper", "a_b", "a b"] {
            assert!(!super::valid_long_flag(source), "{source:?}");
        }
    }

    fn attribute(source: &str) -> syn::Attribute {
        use syn::parse::Parser as _;

        let tokens: proc_macro2::TokenStream = source.parse().expect("fixture tokens");
        syn::Attribute::parse_outer
            .parse2(tokens)
            .expect("fixture attribute")[0]
            .clone()
    }

    fn flag(source: &str) -> Result<super::FlagSpellings, String> {
        let attr = attribute(source);
        super::flag_spellings(&attr).map_err(|error| error.to_string())
    }

    fn flag_err(source: &str) -> String {
        match flag(source) {
            Ok(_) => panic!("expected rejection for {source}"),
            Err(error) => error,
        }
    }

    #[test]
    fn flag_spellings_parse_every_option() {
        let bare = flag("#[option]").expect("bare flag");
        assert!(bare.short.is_none());
        assert!(bare.aliases.is_empty() && bare.conflicts.is_empty() && bare.requires.is_empty());
        assert!(bare.default.is_none() && bare.help.is_none());

        let full = flag(
            "#[option(short = 'x', aliases = [\"a\", \"b-c\"], conflicts = [\"c\"], requires = [\"d\"], default = \"hi\", help = \"text\")]",
        )
        .expect("full flag");
        assert_eq!(full.short.expect("short").value(), 'x');
        let lists: Vec<Vec<String>> = [&full.aliases, &full.conflicts, &full.requires]
            .iter()
            .map(|list| list.iter().map(|value| value.value()).collect())
            .collect();
        assert_eq!(
            lists,
            [
                vec!["a".to_string(), "b-c".to_string()],
                vec!["c".to_string()],
                vec!["d".to_string()]
            ]
        );
        assert_eq!(full.default.expect("default").value(), "hi");
        assert_eq!(full.help.expect("help").value(), "text");
    }

    #[test]
    fn flag_default_accepts_scalar_literals() {
        for (source, expected) in [
            ("#[option(default = \"hi\")]", "hi"),
            ("#[option(default = 42)]", "42"),
            ("#[option(default = true)]", "true"),
            ("#[option(default = 1.5)]", "1.5"),
        ] {
            let spellings = flag(source).expect("flag");
            assert_eq!(
                spellings.default.expect("default").value(),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn flag_spellings_rejections() {
        let cases: &[(&str, &str)] = &[
            ("#[option = 1]", "use #[option] or #[option(short = 'x')]"),
            (
                "#[option(short = 'x', short = 'y')]",
                "short option declared more than once",
            ),
            (
                "#[option(short = \"x\")]",
                "short option must be one ASCII letter or digit in single quotes",
            ),
            (
                "#[option(short = '-')]",
                "short option must be one ASCII letter or digit",
            ),
            (
                "#[option(short)]",
                "use an explicit short option: short = 'x'",
            ),
            (
                "#[option(aliases = [\"a\"], aliases = [\"b\"])]",
                "option aliases declared more than once",
            ),
            (
                "#[option(conflicts = [\"a\"], conflicts = [\"b\"])]",
                "option conflicts declared more than once",
            ),
            (
                "#[option(requires = [\"a\"], requires = [\"b\"])]",
                "option requirements declared more than once",
            ),
            (
                "#[option(default = \"a\", default = \"b\")]",
                "option default declared more than once",
            ),
            (
                "#[option(help = \"a\", help = \"b\")]",
                "help option declared more than once",
            ),
            (
                "#[option(aliases = \"a\")]",
                "option aliases must be an array of strings",
            ),
            (
                "#[option(aliases = [1])]",
                "option alias must be a string literal",
            ),
            (
                "#[option(aliases = [\"Bad\"])]",
                "option alias must be lowercase kebab-case without leading dashes",
            ),
            (
                "#[option(default = some_path)]",
                "option default must be a string, integer, float or boolean literal",
            ),
            ("#[option(help = 1)]", "help text must be a string literal"),
            (
                "#[option(bogus = 1)]",
                "only 'short', 'aliases', 'conflicts', 'requires', 'default' and 'help' are supported on #[option]",
            ),
        ];
        for (source, expected) in cases {
            let err = flag_err(source);
            assert!(err.contains(expected), "{source}: {err}");
        }
    }

    fn positional(source: &str) -> Result<Option<String>, String> {
        let attr = attribute(source);
        super::positional_help(&attr)
            .map(|help| help.map(|value| value.value()))
            .map_err(|error| error.to_string())
    }

    #[test]
    fn positional_help_cases() {
        assert_eq!(positional("#[positional]"), Ok(None));
        assert_eq!(
            positional("#[positional(help = \"hi\")]"),
            Ok(Some("hi".to_string()))
        );

        let cases: &[(&str, &str)] = &[
            (
                "#[positional(help = 1)]",
                "help text must be a string literal",
            ),
            (
                "#[positional(help = \"a\", help = \"b\")]",
                "help option declared more than once",
            ),
            (
                "#[positional(short = 'x')]",
                "only 'help' is supported on #[positional]",
            ),
            (
                "#[arg = 1]",
                "use #[positional(help = \"...\")] for a positional",
            ),
        ];
        for (source, expected) in cases {
            let err = positional(source).expect_err("rejected positional");
            assert!(err.contains(expected), "{source}: {err}");
        }
    }
}
