//! Private attribute grammar, span diagnostics and generated crate paths.

pub mod activation;
pub mod attrs;
pub mod codegen;
pub mod companion;
pub mod diag;
pub mod fn_head;
pub mod ident;
pub mod options;
pub mod parse;
pub mod registrar;
pub mod structs;
pub mod types;

#[allow(unused_imports)]
pub use activation::{
    attribute_matches, bare_marker, bare_meta, forbid_activation, path_matches, take_activation,
};
pub use attrs::conditional_attrs;
pub use codegen::{crate_path, fresh_local};
#[allow(unused_imports)]
pub use companion::Companion;
pub use diag::{bool_literal, claim_once, string_literal, unsupported};
#[allow(unused_imports)]
pub use fn_head::{AbiCheck, HeadRules, typed_param, validate_head};
pub use ident::{declared_name, ident_text};
#[allow(unused_imports)]
pub use options::{OptionsParser, ParsedOptions};
pub use parse::{list_options, marker_options, parse_options};
#[allow(unused_imports)]
pub use registrar::Registrar;
pub use structs::{inline_items, named_fields, param_attrs};
#[allow(unused_imports)]
pub use types::{last_is, last_segment, single_argument, spelled_path, type_arguments, ungroup};

#[cfg(test)]
mod tests {
    use crate::kernel::*;

    use proc_macro2::TokenStream;
    use quote::ToTokens;
    use syn::{Attribute, ItemFn, Path, Type};

    fn attrs(source: &str) -> Vec<syn::Attribute> {
        syn::parse_str::<ItemFn>(source)
            .expect("fixture function")
            .attrs
    }

    fn compact(tokens: &TokenStream) -> String {
        tokens
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    fn gates(source: &str) -> Vec<String> {
        conditional_attrs(&attrs(source))
            .expect("conditional attrs")
            .iter()
            .map(compact)
            .collect()
    }

    #[test]
    fn ordinary_cfg_is_forwarded() {
        assert_eq!(gates("#[cfg(any())] fn f() {}"), ["#[cfg(any())]"]);
    }

    #[test]
    fn nested_cfg_attr_is_forwarded() {
        assert_eq!(
            gates("#[cfg_attr(all(), cfg_attr(all(), cfg(any())))] fn f() {}"),
            ["#[cfg_attr(all(),cfg_attr(all(),cfg(any())))]"]
        );
    }

    #[test]
    fn non_conditional_attributes_are_not_forwarded() {
        assert!(gates("#[allow(dead_code)] fn f() {}").is_empty());
        assert!(gates("#[cfg_attr(all(), allow(dead_code))] fn f() {}").is_empty());
        assert!(gates("#[cfg_attr(all())] fn f() {}").is_empty());
        assert_eq!(
            gates("#[allow(dead_code)] #[cfg(any(unix))] fn f() {}"),
            ["#[cfg(any(unix))]"]
        );
    }

    #[test]
    fn attribute_matches_accepts_bare_and_crate_qualified_paths() {
        let parsed = attrs(
            "#[service] #[renamed_facade::service] #[other::service] #[renamed_facade::singleton] fn f() {}",
        );
        let crate_path: Path = syn::parse_str("::renamed_facade").expect("crate path");
        let names = ["service", "singleton"];
        assert!(attribute_matches(&parsed[0], &names, &crate_path));
        assert!(attribute_matches(&parsed[1], &names, &crate_path));
        assert!(!attribute_matches(&parsed[2], &names, &crate_path));
        assert!(attribute_matches(&parsed[3], &names, &crate_path));
    }

    #[test]
    fn attribute_matches_rejects_other_name_or_longer_foreign_prefix() {
        let parsed = attrs(
            "#[command] #[renamed_facade::other::service] #[renamed_facade::service::extra] fn f() {}",
        );
        let crate_path: Path = syn::parse_str("::renamed_facade").expect("crate path");
        for attr in &parsed {
            assert!(!attribute_matches(
                attr,
                &["service", "singleton"],
                &crate_path
            ));
        }
    }

    #[test]
    fn malformed_conditional_metadata_is_an_error() {
        assert!(conditional_attrs(&attrs("#[cfg_attr(all(), %%)] fn f() {}")).is_err());
    }

    #[test]
    fn ungroup_collapses_grouped_types() {
        let grouped = Type::Group(syn::TypeGroup {
            attrs: Vec::new(),
            group_token: syn::token::Group {
                span: proc_macro2::Span::call_site(),
            },
            elem: Box::new(syn::parse_str("bool").expect("inner type")),
        });
        assert_eq!(ungroup(&grouped).to_token_stream().to_string(), "bool");
        assert!(matches!(ungroup(&grouped), Type::Path(_)));

        let parenthesized: Type = syn::parse_str("((bool))").expect("parenthesized type");
        assert_eq!(
            ungroup(&parenthesized).to_token_stream().to_string(),
            "bool"
        );

        let reference: Type = syn::parse_str("&bool").expect("reference type");
        assert_eq!(ungroup(&reference).to_token_stream().to_string(), "& bool");
    }

    #[test]
    fn parse_options_rejects_malformed_metadata() {
        let tokens: TokenStream = "a = ,".parse().expect("tokens");
        assert!(parse_options(tokens).is_err());
        let tokens: TokenStream = "a, b = 1".parse().expect("tokens");
        assert_eq!(parse_options(tokens).expect("options").len(), 2);
    }

    #[test]
    fn unsupported_carries_the_given_message() {
        let ty: Type = syn::parse_str("u32").expect("type");
        let err = unsupported(&ty, "custom diagnostic");
        assert_eq!(err.to_string(), "custom diagnostic");
    }

    #[test]
    fn bare_marker_accepts_bare_and_rejects_others() {
        let f: syn::ItemFn = syn::parse_str("#[m] fn f() {}").unwrap();
        let bare = f.attrs.into_iter().next().unwrap();
        assert!(bare_marker(&bare, "usage").is_ok());

        let f2: syn::ItemFn = syn::parse_str("#[m(x)] fn f() {}").unwrap();
        let listed = f2.attrs.into_iter().next().unwrap();
        assert!(bare_marker(&listed, "usage").is_err());

        let f3: syn::ItemFn = syn::parse_str("#[m = 1] fn f() {}").unwrap();
        let nv = f3.attrs.into_iter().next().unwrap();
        assert!(bare_marker(&nv, "usage").is_err());
    }

    #[test]
    fn marker_options_variants() {
        let f: syn::ItemFn = syn::parse_str("#[m] fn f() {}").unwrap();
        let bare = f.attrs.into_iter().next().unwrap();
        assert!(
            marker_options(&bare, "usage", "malformed")
                .unwrap()
                .is_none()
        );

        let f2: syn::ItemFn = syn::parse_str("#[m(x, y)] fn f() {}").unwrap();
        let listed = f2.attrs.into_iter().next().unwrap();
        let opts = marker_options(&listed, "usage", "malformed")
            .unwrap()
            .unwrap();
        assert_eq!(opts.len(), 2);

        let f3: syn::ItemFn = syn::parse_str("#[m()] fn f() {}").unwrap();
        let empty = f3.attrs.into_iter().next().unwrap();
        assert!(marker_options(&empty, "usage", "malformed").is_err());

        let f4: syn::ItemFn = syn::parse_str("#[m = 1] fn f() {}").unwrap();
        let nv = f4.attrs.into_iter().next().unwrap();
        assert!(marker_options(&nv, "usage", "malformed").is_err());
    }

    #[test]
    fn string_literal_extracts_and_unwraps() {
        let expr: syn::Expr = syn::parse_str("\"hi\"").unwrap();
        assert_eq!(string_literal(&expr, "msg").unwrap().value(), "hi");

        let wrapped: syn::Expr = syn::parse_str("(\"hi\")").unwrap();
        assert_eq!(string_literal(&wrapped, "msg").unwrap().value(), "hi");

        let bad: syn::Expr = syn::parse_str("42").unwrap();
        assert!(string_literal(&bad, "msg").is_err());
    }

    #[test]
    fn ident_text_and_declared_name() {
        let id: syn::Ident = syn::parse_str("foo").unwrap();
        assert_eq!(ident_text(&id), "foo");
        let raw: syn::Ident = syn::parse_str("r#type").unwrap();
        assert_eq!(ident_text(&raw), "type");
        let dn = declared_name(&raw);
        assert_eq!(dn.value(), "type");
    }

    #[test]
    fn fresh_local_sanitizes() {
        let id = fresh_local("my-crate", "1value");
        assert_eq!(id.to_string(), "__my_crate__1value");
        let id2 = fresh_local("macro", "value");
        assert_eq!(id2.to_string(), "__macro_value");
    }

    #[test]
    fn spelled_path_and_single_argument() {
        let ty: Type = syn::parse_str("Option<String>").unwrap();
        assert!(spelled_path(&ty, &[&["Option"]]).is_some());
        assert_eq!(
            single_argument(&ty, &[&["Option"]])
                .unwrap()
                .to_token_stream()
                .to_string(),
            "String"
        );

        let qself: Type = syn::parse_str("<T as Foo>::Bar").unwrap();
        assert!(spelled_path(&qself, &[&["Bar"]]).is_none());

        let vec: Type = syn::parse_str("Vec<i32>").unwrap();
        assert!(single_argument(&vec, &[&["Option"]]).is_none());
    }

    #[test]
    fn path_matches_basics() {
        let crate_path: Path = syn::parse_str("::renamed_facade").unwrap();
        let p1: Path = syn::parse_str("renamed_facade::service").unwrap();
        assert!(path_matches(&p1, &["service"], &crate_path));
        let p2: Path = syn::parse_str("other::service").unwrap();
        assert!(!path_matches(&p2, &["service"], &crate_path));
        let p3: Path = syn::parse_str("service").unwrap();
        assert!(path_matches(&p3, &["service"], &crate_path));
    }

    #[test]
    fn options_opt_with_uses_custom_messages() {
        let tokens: TokenStream = "count = 1".parse().unwrap();
        let err = OptionsParser::new()
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "count must be a string");

        let ok: TokenStream = "count = \"x\"".parse().unwrap();
        let parsed = OptionsParser::new()
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(ok, "default malformed")
            .unwrap();
        assert_eq!(
            parsed.get::<syn::LitStr>("count").map(|s| s.value()),
            Some("x".to_owned())
        );

        let tokens: TokenStream = "count = \"x\", count = \"y\"".parse().unwrap();
        let err = OptionsParser::new()
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "only one count");
    }

    #[test]
    fn options_unknown_uses_default_message() {
        let tokens: TokenStream = "bogus = 1".parse().unwrap();
        let err = OptionsParser::new()
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "default malformed");
    }

    #[test]
    fn options_unknown_msg_overrides_default_for_unknown_only() {
        let tokens: TokenStream = "bogus = 1".parse().unwrap();
        let err = OptionsParser::new()
            .unknown_msg("unknown thing")
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "unknown thing");

        // Malformed token streams still report the parse default.
        let tokens: TokenStream = "count = ,".parse().unwrap();
        let err = OptionsParser::new()
            .unknown_msg("unknown thing")
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "default malformed");
    }

    #[test]
    fn options_on_propagates_handler_error() {
        let tokens: TokenStream = "bind(x)".parse().unwrap();
        let err = OptionsParser::new()
            .on("bind", |_, _| {
                Err(unsupported(
                    &syn::parse_str::<Type>("u32").unwrap(),
                    "handler detail",
                ))
            })
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "handler detail");
    }

    #[test]
    fn options_path_array_distinct_messages() {
        let ok: TokenStream = "middleware = [crate::a, b]".parse().unwrap();
        let parsed = OptionsParser::new()
            .opt_paths(
                "middleware",
                "must be array",
                "entry must be path",
                "only one middleware",
            )
            .parse(ok, "default malformed")
            .unwrap();
        let paths = parsed.get::<Vec<Path>>("middleware").unwrap();
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0].segments.len(), 2);

        let cases: &[(&str, &str)] = &[
            ("middleware = 1", "must be array"),
            ("middleware = [1]", "entry must be path"),
            ("middleware = [foo::<Bar>]", "entry must be path"),
            ("middleware = [], middleware = []", "only one middleware"),
        ];
        for (source, expected) in cases {
            let tokens: TokenStream = source.parse().unwrap();
            let err = OptionsParser::new()
                .opt_paths(
                    "middleware",
                    "must be array",
                    "entry must be path",
                    "only one middleware",
                )
                .parse(tokens, "default malformed")
                .err()
                .unwrap();
            assert_eq!(err.to_string(), *expected, "{source}");
        }
    }

    #[test]
    fn options_shape_msg_for_bare_typed_option() {
        let tokens: TokenStream = "count".parse().unwrap();
        let err = OptionsParser::new()
            .shape_msg("expected assignment")
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "expected assignment");

        let tokens: TokenStream = "count".parse().unwrap();
        let err = OptionsParser::new()
            .opt_with::<syn::LitStr>("count", "count must be a string", "only one count")
            .parse(tokens, "default malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "count must be a string");
    }

    #[test]
    fn options_flag_bare_value_and_rejections() {
        let parser =
            || OptionsParser::new().opt_flag("json", "json must be a boolean", "only one json");
        let bare: TokenStream = "json".parse().unwrap();
        let parsed = parser().parse(bare, "malformed").unwrap();
        assert_eq!(parsed.get::<bool>("json"), Some(&true));

        let explicit: TokenStream = "json = false".parse().unwrap();
        let parsed = parser().parse(explicit, "malformed").unwrap();
        assert_eq!(parsed.get::<bool>("json"), Some(&false));

        let absent: TokenStream = "".parse().unwrap();
        assert_eq!(
            parser()
                .parse(absent, "malformed")
                .unwrap()
                .get::<bool>("json"),
            None
        );

        for (source, expected) in [
            ("json = 1", "json must be a boolean"),
            ("json(x)", "json must be a boolean"),
            ("json, json", "only one json"),
            ("json = true, json = false", "only one json"),
        ] {
            let tokens: TokenStream = source.parse().unwrap();
            let err = parser().parse(tokens, "malformed").err().unwrap();
            assert_eq!(err.to_string(), expected, "{source}");
        }
    }

    #[test]
    fn options_bool_typed_option() {
        let ok: TokenStream = "flag = true".parse().unwrap();
        let parsed = OptionsParser::new()
            .opt_with::<bool>("flag", "flag must be a boolean", "only one flag")
            .parse(ok, "malformed")
            .unwrap();
        assert_eq!(parsed.get::<bool>("flag"), Some(&true));

        let tokens: TokenStream = "flag = \"yes\"".parse().unwrap();
        let err = OptionsParser::new()
            .opt_with::<bool>("flag", "flag must be a boolean", "only one flag")
            .parse(tokens, "malformed")
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "flag must be a boolean");
    }

    #[test]
    fn options_string_array_distinct_messages() {
        let ok: TokenStream = "aliases = [\"t\", \"tl\"]".parse().unwrap();
        let parsed = OptionsParser::new()
            .opt_strings(
                "aliases",
                "aliases must be an array of strings",
                "alias must be a string",
                "only one aliases",
            )
            .parse(ok, "malformed")
            .unwrap();
        let values: Vec<String> = parsed
            .get::<Vec<syn::LitStr>>("aliases")
            .unwrap()
            .iter()
            .map(|value| value.value())
            .collect();
        assert_eq!(values, ["t", "tl"]);

        for (source, expected) in [
            ("aliases = 1", "aliases must be an array of strings"),
            ("aliases = [1]", "alias must be a string"),
            ("aliases = [], aliases = []", "only one aliases"),
        ] {
            let tokens: TokenStream = source.parse().unwrap();
            let err = OptionsParser::new()
                .opt_strings(
                    "aliases",
                    "aliases must be an array of strings",
                    "alias must be a string",
                    "only one aliases",
                )
                .parse(tokens, "malformed")
                .err()
                .unwrap();
            assert_eq!(err.to_string(), expected, "{source}");
        }
    }

    #[test]
    fn registrar_commands_expands_uniform_shape() {
        let facade: Path = syn::parse_str("::facade").unwrap();
        let item = Registrar::commands(facade)
            .item(
                syn::Ident::new("greet", proc_macro2::Span::call_site()),
                Vec::new(),
            )
            .group(
                syn::Ident::new("task", proc_macro2::Span::call_site()),
                Vec::new(),
            )
            .expand();
        let text = compact(&item.to_token_stream());
        assert!(
            text.contains("pubfnregister_all(commands:&mut::facade::Commands)"),
            "{text}"
        );
        assert!(
            text.contains("Result<(),::facade::RegistrationError>"),
            "{text}"
        );
        assert!(
            text.contains("register_descriptor(greet::COMMAND)?;"),
            "{text}"
        );
        assert!(text.contains("group(\"task\""), "{text}");
        assert!(
            text.contains("let_=task::register_all(commands);"),
            "{text}"
        );
        assert!(text.ends_with("Ok(())}"), "{text}");
    }

    #[test]
    fn registrar_services_and_hooks_cases() {
        let facade: Path = syn::parse_str("::facade").unwrap();
        let services = Registrar::services(facade.clone())
            .item(
                syn::Ident::new("db", proc_macro2::Span::call_site()),
                Vec::new(),
            )
            .expand();
        let text = compact(&services.to_token_stream());
        assert!(
            text.contains("Result<(),::facade::services::RegistrationFailure>"),
            "{text}"
        );
        assert!(
            text.contains("register_descriptor(db::SERVICE)?;"),
            "{text}"
        );

        let hooks = Registrar::hooks(facade)
            .item(
                syn::Ident::new("audit", proc_macro2::Span::call_site()),
                Vec::new(),
            )
            .expand();
        let text = compact(&hooks.to_token_stream());
        assert!(
            text.contains("Result<(),::facade::HookRegistrationError>"),
            "{text}"
        );
        assert!(
            text.contains("register_descriptor(audit::HOOK)?;"),
            "{text}"
        );
    }

    #[test]
    fn registrar_empty_still_expands() {
        let facade: Path = syn::parse_str("::facade").unwrap();
        let item = Registrar::hooks(facade).expand();
        let text = compact(&item.to_token_stream());
        assert!(text.contains("RegisterDescriptoras_;"), "{text}");
        assert!(text.ends_with("Ok(())}"), "{text}");
    }

    #[test]
    fn companion_declaration_shape() {
        let vis: syn::Visibility = syn::parse_str("pub").unwrap();
        let gates = vec![quote::quote!(#[cfg(unix)])];
        let tokens = Companion::new(
            vis,
            syn::Ident::new("greet", proc_macro2::Span::call_site()),
            gates,
        )
        .mod_body(quote::quote!(
            pub const COMMAND: u32 = 0;
        ))
        .declaration(quote::quote!(
            pub fn __typed() {}
        ))
        .expand();
        let text = compact(&tokens);
        assert!(text.contains("#[cfg(unix)]pubmodgreet{pubconstCOMMAND:u32=0;#[doc(hidden)]pubstructDeclaration{_private:(),}}"), "{text}");
        assert!(
            text.contains("#[cfg(unix)]implgreet::Declaration{pubfn__typed(){}}"),
            "{text}"
        );
    }

    #[test]
    fn companion_prelude_and_module_shape() {
        let vis: syn::Visibility = syn::parse_str("pub").unwrap();
        let tokens = Companion::new(
            vis,
            syn::Ident::new("db", proc_macro2::Span::call_site()),
            Vec::new(),
        )
        .prelude(quote::quote!(
            const HIDDEN: u32 = 0;
        ))
        .mod_body(quote::quote!(
            pub use super::HIDDEN as SERVICE;
        ))
        .expand();
        let text = compact(&tokens);
        assert!(
            text.contains("constHIDDEN:u32=0;pubmoddb{pubusesuper::HIDDENasSERVICE;}"),
            "{text}"
        );
        assert!(!text.contains("Declaration"), "{text}");
    }

    #[test]
    fn companion_module_only_shape() {
        let vis: syn::Visibility = syn::parse_str("").unwrap();
        let tokens = Companion::new(
            vis,
            syn::Ident::new("mw", proc_macro2::Span::call_site()),
            Vec::new(),
        )
        .mod_body(quote::quote!(
            pub fn invoke() {}
        ))
        .expand();
        let text = compact(&tokens);
        assert_eq!(text, "modmw{pubfninvoke(){}}");
    }
}
