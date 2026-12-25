//! `#[command]` option grammars: handler naming and reuse registration.

use proc_macro2::TokenStream;
use syn::{Error, Expr, ExprPath, Ident, Lit, LitStr, Meta, Path, Result};

use crate::support;

#[derive(Default)]
pub(super) struct Naming {
    pub(super) name: Option<LitStr>,
    pub(super) aliases: Option<Vec<LitStr>>,
    pub(super) machine_disabled: bool,
    pub(super) middlewares: Vec<Path>,
    pub(super) hooks: Vec<Path>,
    machine_seen: bool,
    middleware_seen: bool,
    hooks_seen: bool,
}

impl Naming {
    pub(super) fn parse(args: TokenStream) -> Result<Self> {
        let options = support::parse_options(args).map_err(|error| {
            Error::new(
                error.span(),
                "malformed command options; use name = \"...\", aliases = [...], machine = false, middleware = [...], or hooks = [...]",
            )
        })?;
        let mut naming = Self::default();
        for option in options {
            let Meta::NameValue(option) = option else {
                return Err(support::unsupported(
                    &option,
                    "expected a command name or aliases assignment",
                ));
            };
            if option.path.is_ident("name") {
                if naming.name.is_some() {
                    return Err(support::unsupported(
                        &option.path,
                        "duplicate command name option",
                    ));
                }
                naming.name = Some(support::string_literal(
                    &option.value,
                    "command name must be a string literal",
                )?);
            } else if option.path.is_ident("aliases") {
                if naming.aliases.is_some() {
                    return Err(support::unsupported(
                        &option.path,
                        "duplicate command aliases option",
                    ));
                }
                let Expr::Array(array) = option.value else {
                    return Err(support::unsupported(
                        &option.value,
                        "command aliases must be an array of string literals",
                    ));
                };
                naming.aliases = Some(
                    array
                        .elems
                        .iter()
                        .map(|expr| {
                            support::string_literal(expr, "command alias must be a string literal")
                        })
                        .collect::<Result<_>>()?,
                );
            } else if option.path.is_ident("machine") {
                if naming.machine_seen {
                    return Err(support::unsupported(
                        &option.path,
                        "duplicate command machine option",
                    ));
                }
                naming.machine_seen = true;
                naming.machine_disabled = parse_machine_disabled(&option.value)?;
            } else if option.path.is_ident("middleware") {
                if naming.middleware_seen {
                    return Err(support::unsupported(
                        &option.path,
                        "duplicate command middleware option",
                    ));
                }
                naming.middleware_seen = true;
                naming.middlewares = parse_path_array(
                    &option.value,
                    "command middleware must be an array of middleware module paths",
                    "each middleware entry must be a module path",
                )?;
            } else if option.path.is_ident("hooks") {
                if naming.hooks_seen {
                    return Err(support::unsupported(
                        &option.path,
                        "duplicate command hooks option",
                    ));
                }
                naming.hooks_seen = true;
                naming.hooks = parse_path_array(
                    &option.value,
                    "command hooks must be an array of hook module paths",
                    "each hook entry must be a module path",
                )?;
            } else {
                return Err(support::unsupported(
                    &option,
                    "unknown command option; use name, aliases, machine, middleware, or hooks",
                ));
            }
        }
        Ok(naming)
    }
}

/// A plain module path without a qualified self or generic arguments.
fn is_simple_path(path: &ExprPath) -> bool {
    path.qself.is_none()
        && path
            .path
            .segments
            .iter()
            .all(|segment| segment.arguments.is_empty())
}

/// Parses an array of module paths from one command option value.
fn parse_path_array(value: &Expr, array_message: &str, entry_message: &str) -> Result<Vec<Path>> {
    let Expr::Array(array) = value else {
        return Err(support::unsupported(value, array_message));
    };
    array
        .elems
        .iter()
        .map(|element| {
            let Expr::Path(path) = element else {
                return Err(support::unsupported(element, entry_message));
            };
            if !is_simple_path(path) {
                return Err(support::unsupported(element, entry_message));
            }
            Ok(path.path.clone())
        })
        .collect()
}

/// Parses the `machine` command option: only the boolean literal
/// `false` is accepted. A command can refuse machine mode but
/// never force-enable it; `true`, a non-boolean value, and a duplicate
/// option are compile errors at the declaration.
pub(super) fn parse_machine_disabled(value: &Expr) -> Result<bool> {
    if let Expr::Lit(literal) = value
        && let Lit::Bool(boolean) = &literal.lit
    {
        return if boolean.value {
            Err(support::unsupported(
                value,
                "command machine option only accepts false; a command can disable machine mode but cannot force-enable it",
            ))
        } else {
            Ok(true)
        };
    }
    Err(support::unsupported(
        value,
        "command machine option must be the boolean literal false",
    ))
}

pub(super) struct ReuseOptions {
    pub(super) reuse: Path,
    pub(super) name: LitStr,
    pub(super) machine_disabled: Option<bool>,
}

/// Parses the reuse form's options: exactly one `reuse` path and one
/// `name`, plus an optional `machine` override for this registration.
pub(super) fn parse_reuse(args: TokenStream, ident: &Ident) -> Result<ReuseOptions> {
    let mut reuse = None;
    let mut name = None;
    let mut machine_disabled = None;
    for option in support::parse_options(args)? {
        let Meta::NameValue(option) = option else {
            return Err(support::unsupported(
                &option,
                "expected reuse or name assignment",
            ));
        };
        if option.path.is_ident("reuse") && reuse.is_none() {
            let Expr::Path(path) = option.value else {
                return Err(support::unsupported(
                    &option.value,
                    "reuse must be a command path",
                ));
            };
            if !is_simple_path(&path) {
                return Err(support::unsupported(&path, "reuse must be a command path"));
            }
            reuse = Some(path.path);
        } else if option.path.is_ident("name") && name.is_none() {
            name = Some(support::string_literal(
                &option.value,
                "command name must be a string literal",
            )?);
        } else if option.path.is_ident("machine") && machine_disabled.is_none() {
            // The reuse form accepts the same option and
            // applies it to this registration only.
            machine_disabled = Some(parse_machine_disabled(&option.value)?);
        } else {
            return Err(support::unsupported(
                &option.path,
                "use exactly one reuse and one name option, plus an optional machine option",
            ));
        }
    }
    let Some((reuse, name)) = reuse.zip(name) else {
        return Err(support::unsupported(
            ident,
            "named command reuse needs a handler path and a name",
        ));
    };
    Ok(ReuseOptions {
        reuse,
        name,
        machine_disabled,
    })
}

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;
    use syn::{Expr, Ident};

    use super::{Naming, parse_machine_disabled, parse_reuse};

    fn tokens(source: &str) -> TokenStream {
        source.parse().expect("fixture tokens")
    }

    fn naming(source: &str) -> Result<Naming, String> {
        Naming::parse(tokens(source)).map_err(|error| error.to_string())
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

    fn reuse(source: &str) -> Result<(String, String, Option<bool>), String> {
        let ident: Ident = syn::parse_str("Tool").expect("ident");
        parse_reuse(tokens(source), &ident)
            .map(|options| {
                (
                    options
                        .reuse
                        .segments
                        .last()
                        .expect("path segment")
                        .ident
                        .to_string(),
                    options.name.value(),
                    options.machine_disabled,
                )
            })
            .map_err(|error| error.to_string())
    }

    fn reuse_err(source: &str) -> String {
        match reuse(source) {
            Ok(_) => panic!("expected rejection for {source}"),
            Err(error) => error,
        }
    }

    #[test]
    fn parse_reuse_options() {
        assert_eq!(
            reuse(r#"reuse = handler, name = "alias""#).expect("reuse"),
            ("handler".to_string(), "alias".to_string(), None)
        );
        assert_eq!(
            reuse(r#"reuse = crate::handler::cmd, name = "x", machine = false"#).expect("reuse"),
            ("cmd".to_string(), "x".to_string(), Some(true))
        );
    }

    #[test]
    fn parse_reuse_rejections() {
        let cases: &[(&str, &str)] = &[
            (
                "reuse = handler",
                "named command reuse needs a handler path and a name",
            ),
            (
                r#"name = "x""#,
                "named command reuse needs a handler path and a name",
            ),
            (
                r#"reuse = a, reuse = b, name = "x""#,
                "use exactly one reuse and one name option, plus an optional machine option",
            ),
            ("reuse = 1, name = \"x\"", "reuse must be a command path"),
            (r#"reuse, name = "x""#, "expected reuse or name assignment"),
            (
                r#"name = 1, reuse = a"#,
                "command name must be a string literal",
            ),
        ];
        for (source, expected) in cases {
            let err = reuse_err(source);
            assert!(err.contains(expected), "{source}: {err}");
        }
    }
}
