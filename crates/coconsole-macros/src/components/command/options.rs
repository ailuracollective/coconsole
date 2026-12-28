//! `#[command]` option grammar: handler naming.

use proc_macro2::TokenStream;
use syn::{Expr, LitStr, Meta, Path, Result};

use crate::domain::support;
use crate::error::MacroResult;

#[derive(Default)]
pub(super) struct Options {
    pub(super) name: Option<LitStr>,
    pub(super) aliases: Option<Vec<LitStr>>,
    pub(super) machine_disabled: bool,
    pub(super) middlewares: Vec<Path>,
    pub(super) hooks: Vec<Path>,
}

/// Builds [`Options`] on the shared base parser: registers the
/// command grammar, then extracts the typed values.
pub(super) struct CommandOptionsBuilder {
    parser: support::OptionsParser<'static>,
}

impl CommandOptionsBuilder {
    pub(super) fn new(args: TokenStream) -> Self {
        const MALFORMED: &str = "malformed command options; use name = \"...\", aliases = [...], machine = false, middleware = [...], or hooks = [...]";
        const EXPECTED: &str = "expected a command name or aliases assignment";

        Self {
            parser: support::OptionsParser::new()
                .unknown_msg(
                    "unknown command option; use name, aliases, machine, middleware, or hooks",
                )
                .shape_msg(EXPECTED)
                .opt_with::<LitStr>(
                    "name",
                    "command name must be a string literal",
                    "duplicate command name option",
                )
                .opt_strings(
                    "aliases",
                    "command aliases must be an array of string literals",
                    "command alias must be a string literal",
                    "duplicate command aliases option",
                )
                .on("machine", |meta, parsed| {
                    let Meta::NameValue(nv) = meta else {
                        return Err(support::unsupported(&meta, EXPECTED));
                    };
                    parsed.claim("machine", &nv.path, "duplicate command machine option")?;
                    let disabled = parse_machine_disabled(&nv.value)?;
                    parsed.insert("machine", disabled);
                    Ok(())
                })
                .opt_paths(
                    "middleware",
                    "command middleware must be an array of middleware module paths",
                    "each middleware entry must be a module path",
                    "duplicate command middleware option",
                )
                .opt_paths(
                    "hooks",
                    "command hooks must be an array of hook module paths",
                    "each hook entry must be a module path",
                    "duplicate command hooks option",
                )
                .args(args)
                .malformed(MALFORMED),
        }
    }

    pub(super) fn build(self) -> MacroResult<Options> {
        let parsed = self.parser.build()?;
        Ok(Options {
            name: parsed.get::<LitStr>("name").cloned(),
            aliases: parsed.get::<Vec<LitStr>>("aliases").cloned(),
            machine_disabled: parsed.get::<bool>("machine").copied().unwrap_or_default(),
            middlewares: parsed
                .get::<Vec<Path>>("middleware")
                .cloned()
                .unwrap_or_default(),
            hooks: parsed
                .get::<Vec<Path>>("hooks")
                .cloned()
                .unwrap_or_default(),
        })
    }
}

crate::components::builder::options_builder!(CommandOptionsBuilder, Options);

/// Parses the `machine` command option: only the boolean literal
/// `false` is accepted. A command can refuse machine mode but
/// never force-enable it; `true`, a non-boolean value, and a duplicate
/// option are compile errors at the declaration.
pub(super) fn parse_machine_disabled(value: &Expr) -> Result<bool> {
    let boolean = support::bool_literal(
        value,
        "command machine option must be the boolean literal false",
    )?;
    if boolean.value {
        return Err(support::unsupported(
            value,
            "command machine option only accepts false; a command can disable machine mode but cannot force-enable it",
        ));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use syn::Expr;

    use super::{CommandOptionsBuilder, parse_machine_disabled};

    fn tokens(source: &str) -> TokenStream {
        source.parse().expect("fixture tokens")
    }

    fn naming(source: &str) -> Result<super::Options, String> {
        CommandOptionsBuilder::new(tokens(source))
            .build()
            .map_err(|error| error.to_string())
    }

    fn naming_err(source: &str) -> String {
        match naming(source) {
            Ok(_) => panic!("expected rejection for {source}"),
            Err(error) => error,
        }
    }

    #[test]
    fn naming_parses_options() {
        let empty = naming("").expect("empty");
        assert!(empty.name.is_none() && empty.aliases.is_none());
        assert!(!empty.machine_disabled);

        let named = naming(r#"name = "tool""#).expect("name");
        assert_eq!(named.name.expect("name").value(), "tool");

        let aliased = naming(r#"aliases = ["t", "tl"]"#).expect("aliases");
        let aliases: Vec<String> = aliased
            .aliases
            .expect("aliases")
            .iter()
            .map(|alias| alias.value())
            .collect();
        assert_eq!(aliases, ["t", "tl"]);

        assert!(naming("machine = false").expect("machine").machine_disabled);

        let hooked = naming("hooks = [observe, guards::audit]").expect("hooks");
        let hooks: Vec<String> = hooked
            .hooks
            .iter()
            .map(|path| {
                path.segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::")
            })
            .collect();
        assert_eq!(hooks, ["observe", "guards::audit"]);

        let wrapped = naming("middleware = [logging, guards::audit]").expect("middleware");
        let middlewares: Vec<String> = wrapped
            .middlewares
            .iter()
            .map(|path| {
                path.segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::")
            })
            .collect();
        assert_eq!(middlewares, ["logging", "guards::audit"]);
    }

    #[test]
    fn naming_rejections() {
        let cases: &[(&str, &str)] = &[
            ("machine", "expected a command name or aliases assignment"),
            (
                "machine = true",
                "command machine option only accepts false",
            ),
            (
                "machine = 1",
                "command machine option must be the boolean literal false",
            ),
            (r#"name = "a", name = "b""#, "duplicate command name option"),
            (
                "aliases = [], aliases = []",
                "duplicate command aliases option",
            ),
            (
                "machine = false, machine = false",
                "duplicate command machine option",
            ),
            (
                "bogus = 1",
                "unknown command option; use name, aliases, machine, middleware, or hooks",
            ),
            ("hooks = [], hooks = []", "duplicate command hooks option"),
            (
                "hooks = 1",
                "command hooks must be an array of hook module paths",
            ),
            ("hooks = [1]", "each hook entry must be a module path"),
            (
                "middleware = [], middleware = []",
                "duplicate command middleware option",
            ),
            (
                "middleware = 1",
                "command middleware must be an array of middleware module paths",
            ),
            (
                "middleware = [1]",
                "each middleware entry must be a module path",
            ),
            (
                "middleware = [<Foo as Bar>::baz]",
                "each middleware entry must be a module path",
            ),
            (
                "middleware = [foo::<Bar>]",
                "each middleware entry must be a module path",
            ),
            ("name = 1", "command name must be a string literal"),
            ("aliases = [1]", "command alias must be a string literal"),
            (
                "aliases = 1",
                "command aliases must be an array of string literals",
            ),
            (
                "name = ,",
                "malformed command options; use name = \"...\", aliases = [...], machine = false, middleware = [...], or hooks = [...]",
            ),
        ];
        for (source, expected) in cases {
            let err = naming_err(source);
            assert!(err.contains(expected), "{source}: {err}");
        }
    }

    #[test]
    fn parse_machine_disabled_direct() {
        let false_expr: Expr = syn::parse_quote!(false);
        assert!(parse_machine_disabled(&false_expr).expect("false"));
        let true_expr: Expr = syn::parse_quote!(true);
        let err = parse_machine_disabled(&true_expr).expect_err("true");
        assert!(err.to_string().contains("only accepts false"), "{err}");
    }
}
