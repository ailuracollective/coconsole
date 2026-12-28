//! `#[derive(Command)]` expansion: identity generation, per-field
//! code generation and expansion-time collision checks.

use std::collections::HashSet;

use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{ToTokens, quote};
use syn::{Attribute, DeriveInput, Expr, Lit, LitStr, Path, Type};

use crate::kernel::activation::attribute_matches;
use crate::kernel::codegen::crate_path;
use crate::kernel::diag::unsupported;
use crate::kernel::ident::ident_text;
use crate::kernel::options::{OptionType, OptionsParser};
use crate::kernel::parse::marker_options;
use crate::kernel::structs::named_fields;
use crate::kernel::types::{last_is, last_segment, single_argument};

use super::options::{
    inner_type, is_option, is_vec, kebab, options_tokens, parse_command_attrs, shape_tag,
    validate_cli_token, validate_closed_values,
};

pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream2> {
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new(
            input.ident.span(),
            "Command derive does not support generic structs yet",
        ));
    }
    let span = input.ident.span();
    let core = crate_path("coconsole-core", span)?;
    let macros = crate_path("coconsole-macros", span)?;
    let named = named_fields(&input, "Command derive requires a struct with named fields")?;

    let (command_name, command_aliases) = parse_command_attrs(&input, &macros)?;
    let mut inputs = Vec::new();
    let mut extra_consts = Vec::new();
    let mut declared = Vec::new();
    for field in named.named.iter() {
        let (input_tokens, consts, decl) = generate_field(field, &core, &macros)?;
        inputs.push(input_tokens);
        extra_consts.extend(consts);
        if let Some(decl) = decl {
            declared.push(decl);
        }
    }
    validate_collisions(&declared)?;

    let ident = &input.ident;
    let identity_name = name_expr(&core, &command_name);
    let (aliases_slice, aliases_const) = command_names_slice(
        &core,
        syn::Ident::new("__COMMAND_ALIASES", Span::call_site()),
        &command_aliases
            .iter()
            .map(|(alias, _)| alias.clone())
            .collect::<Vec<_>>(),
    );
    if let Some(const_def) = aliases_const {
        extra_consts.push(const_def);
    }
    Ok(quote! {
        impl #ident {
            /// The command identity declared by this struct.
            pub const COMMAND_IDENTITY: #core::metadata::CommandIdentity<'static> =
                #core::metadata::CommandIdentity::new(
                    #identity_name, #identity_name, #aliases_slice,
                );

            #(#extra_consts)*

            /// The public inputs declared by this struct, in order.
            pub const PUBLIC_INPUTS: &[#core::metadata::PublicInput<'static>] =
                &[ #(#inputs),* ];
        }
    })
}

/// One leaf declaration's spellings, for expansion-time collision checks.
struct Declared {
    name: String,
    name_span: Span,
    aliases: Vec<(String, Span)>,
    short: Option<char>,
}

fn validate_collisions(declared: &[Declared]) -> syn::Result<()> {
    let mut spellings: HashSet<&str> = HashSet::new();
    let mut shorts: HashSet<char> = HashSet::new();
    for decl in declared {
        claim_spelling(&mut spellings, &decl.name, decl.name_span)?;
        for (alias, span) in &decl.aliases {
            claim_spelling(&mut spellings, alias, *span)?;
        }
        if let Some(short) = decl.short
            && !shorts.insert(short)
        {
            return Err(syn::Error::new(
                decl.name_span,
                format!("duplicate short flag `{short}`"),
            ));
        }
    }
    Ok(())
}

fn claim_spelling<'a>(
    spellings: &mut HashSet<&'a str>,
    spelling: &'a str,
    span: Span,
) -> syn::Result<()> {
    if spellings.insert(spelling) {
        Ok(())
    } else {
        Err(syn::Error::new(
            span,
            format!("duplicate spelling `{spelling}`"),
        ))
    }
}

fn generate_field(
    field: &syn::Field,
    core: &Path,
    macros: &Path,
) -> syn::Result<(TokenStream2, Vec<TokenStream2>, Option<Declared>)> {
    let ident = field.ident.clone().expect("named field");
    let matched: Vec<(&'static str, &Attribute)> = ["option", "positional", "args"]
        .iter()
        .filter_map(|kind| {
            field
                .attrs
                .iter()
                .find(|attr| attribute_matches(attr, &[*kind], macros))
                .map(|attr| (*kind, attr))
        })
        .collect();
    let (kind, attr) = match matched.as_slice() {
        [(kind, attr)] => (*kind, *attr),
        [] => {
            return Err(unsupported(
                &ident,
                "field must carry one of #[option], #[positional], or #[args]",
            ));
        }
        _ => {
            return Err(unsupported(
                &ident,
                "field must carry exactly one of #[option], #[positional], or #[args]",
            ));
        }
    };
    let name = kebab(&ident_text(&ident));
    match kind {
        "positional" => generate_positional(field, core, attr, &name),
        "option" => generate_option(field, core, attr, &name),
        _ => generate_args(field, core, attr, &name),
    }
}

fn generate_positional(
    field: &syn::Field,
    core: &Path,
    attr: &Attribute,
    name: &str,
) -> syn::Result<(TokenStream2, Vec<TokenStream2>, Option<Declared>)> {
    let parsed = OptionsParser::new()
        .opt_with::<LitStr>(
            "help",
            "help must be a string literal",
            "duplicate help option",
        )
        .unknown_msg("unknown #[positional] key; only `help` is supported")
        .parse(
            options_tokens(
                attr,
                "expected #[positional(help = \"...\")]",
                "malformed #[positional] options",
            )?,
            "malformed #[positional] options",
        )?;
    let help = help_expr(parsed.get::<LitStr>("help").map(|lit| lit.value()));
    let shape = shape_expr(core, shape_tag(&field.ty));
    let name_tokens = name_expr(core, name);
    let ident = field.ident.clone().expect("named field");
    Ok((
        quote! {
            #core::metadata::PublicInput::new(
                #name_tokens,
                #core::metadata::InputKind::Positional {
                    help: #help,
                    value_shape: #shape,
                },
                #core::metadata::ValidationRepresentability::None,
            )
        },
        Vec::new(),
        Some(Declared {
            name: name.to_string(),
            name_span: ident.span(),
            aliases: Vec::new(),
            short: None,
        }),
    ))
}

fn generate_args(
    field: &syn::Field,
    core: &Path,
    attr: &Attribute,
    name: &str,
) -> syn::Result<(TokenStream2, Vec<TokenStream2>, Option<Declared>)> {
    let parsed = OptionsParser::new()
        .opt_with::<LitStr>(
            "help",
            "help must be a string literal",
            "duplicate help option",
        )
        .unknown_msg("unknown #[args] key; only `help` is supported")
        .parse(
            options_tokens(
                attr,
                "expected #[args(help = \"...\")]",
                "malformed #[args] options",
            )?,
            "malformed #[args] options",
        )?;
    let help = help_expr(parsed.get::<LitStr>("help").map(|lit| lit.value()));
    let name_tokens = name_expr(core, name);
    let ty = &field.ty;
    Ok((
        quote! {
            #core::metadata::PublicInput::new(
                #name_tokens,
                #core::metadata::InputKind::Group {
                    members: <#ty>::PUBLIC_INPUTS,
                    help: #help,
                },
                #core::metadata::ValidationRepresentability::None,
            )
        },
        Vec::new(),
        None,
    ))
}

#[allow(clippy::too_many_lines)]
fn generate_option(
    field: &syn::Field,
    core: &Path,
    attr: &Attribute,
    default_name: &str,
) -> syn::Result<(TokenStream2, Vec<TokenStream2>, Option<Declared>)> {
    let parsed = OptionsParser::new()
        .opt_with::<char>(
            "short",
            "short must be a char literal",
            "duplicate short option",
        )
        .opt_with::<LitStr>(
            "long",
            "long must be a string literal",
            "duplicate long option",
        )
        .opt_with::<LitStr>(
            "help",
            "help must be a string literal",
            "duplicate help option",
        )
        .opt_with::<bool>(
            "required",
            "required must be a bool literal",
            "duplicate required option",
        )
        .opt_with::<LitStr>(
            "default",
            "default must be a string literal",
            "duplicate default option",
        )
        .opt_strings(
            "aliases",
            "aliases must be an array of string literals",
            "aliases entries must be string literals",
            "duplicate aliases option",
        )
        .opt_strings(
            "values",
            "values must be an array of string literals",
            "values entries must be string literals",
            "duplicate values option",
        )
        .opt_strings(
            "requires",
            "requires must be an array of string literals",
            "requires entries must be string literals",
            "duplicate requires option",
        )
        .opt_strings(
            "conflicts",
            "conflicts must be an array of string literals",
            "conflicts entries must be string literals",
            "duplicate conflicts option",
        )
        .unknown_msg("unknown #[option] key")
        .parse(
            options_tokens(
                attr,
                "expected #[option(key = value, ...)]",
                "malformed #[option] options",
            )?,
            "malformed #[option] options",
        )?;

    let ident = field.ident.clone().expect("named field");
    let long_lit = parsed.get::<LitStr>("long");
    let long = long_lit.map_or_else(|| default_name.to_string(), LitStr::value);
    if let Some(lit) = long_lit {
        validate_cli_token(&lit.value(), lit.span())?;
    } else {
        validate_cli_token(&long, ident.span())?;
    }
    let str_array = |name: &str| -> Vec<(String, Span)> {
        parsed
            .get::<Vec<LitStr>>(name)
            .map(|lits| lits.iter().map(|lit| (lit.value(), lit.span())).collect())
            .unwrap_or_default()
    };
    let aliases = str_array("aliases");
    for (alias, span) in &aliases {
        validate_cli_token(alias, *span)?;
    }
    let values = str_array("values");
    let requires = str_array("requires");
    let conflicts = str_array("conflicts");
    for (spelling, span) in requires.iter().chain(&conflicts) {
        validate_cli_token(spelling, *span)?;
    }
    validate_closed_values(&values)?;

    let inner = inner_type(&field.ty);
    let is_bool = last_is(inner, "bool");
    let repeatable = is_vec(&field.ty);
    if parsed.get::<LitStr>("default").is_some() && is_bool && !repeatable {
        return Err(unsupported(
            parsed.get::<LitStr>("default").expect("checked above"),
            "default requires a value-bearing option",
        ));
    }
    if !values.is_empty() && is_bool && !repeatable {
        return Err(syn::Error::new(
            values[0].1,
            "values requires a value-bearing option",
        ));
    }

    let mode = if is_bool && !repeatable {
        quote! { #core::metadata::FlagMode::Switch }
    } else {
        quote! { #core::metadata::FlagMode::Value }
    };
    let required = parsed
        .get::<bool>("required")
        .copied()
        .unwrap_or(!is_option(&field.ty) && !repeatable && !is_bool);
    let short = match parsed.get::<char>("short") {
        Some(short) => quote! {
            Some(match #core::metadata::ShortFlag::new(#short) {
                Some(short) => short,
                None => panic!("valid short flag"),
            })
        },
        None => quote! { None },
    };
    let field_upper = ident_text(&ident).to_uppercase();
    let mut extra_consts = Vec::new();
    let mut slice_const = |suffix: &str, names: &[(String, Span)]| {
        let (slice, definition) = command_names_slice(
            core,
            syn::Ident::new(&format!("__{field_upper}_{suffix}"), Span::call_site()),
            &names
                .iter()
                .map(|(name, _)| name.clone())
                .collect::<Vec<_>>(),
        );
        extra_consts.extend(definition);
        slice
    };
    let aliases_slice = slice_const("ALIASES", &aliases);
    let requires_slice = slice_const("REQUIRES", &requires);
    let conflicts_slice = slice_const("CONFLICTS", &conflicts);

    let name_tokens = name_expr(core, &long);
    let mut input = quote! {
        #core::metadata::PublicInput::new(
            #name_tokens,
            #core::metadata::InputKind::Flag(
                #core::metadata::FlagSpec::new(
                    #mode, #short, #aliases_slice, #required, #repeatable,
                ),
            ),
            #core::metadata::ValidationRepresentability::None,
        )
    };
    if let Some(help) = parsed.get::<LitStr>("help") {
        let help = help.value();
        input = quote! { #input.with_help(#help) };
    }
    if let Some(tag) = shape_tag(&field.ty) {
        input = quote! {
            #input.with_value_shape(
                match #core::metadata::ValueShapeTag::from_static(#tag) {
                    Some(tag) => tag,
                    None => panic!("valid value shape"),
                },
            )
        };
    }
    if !values.is_empty() {
        let value_lits: Vec<&str> = values.iter().map(|(value, _)| value.as_str()).collect();
        input = quote! {
            #input.with_allowed_values(
                match #core::metadata::ValueSet::new(&[#(#value_lits),*]) {
                    Some(set) => set,
                    None => panic!("valid value set"),
                },
            )
        };
    }
    if parsed.get::<LitStr>("default").is_some() || !requires.is_empty() || !conflicts.is_empty() {
        let default = match parsed.get::<LitStr>("default") {
            Some(lit) => {
                let value = lit.value();
                quote! { Some(#value) }
            }
            None => quote! { None },
        };
        input = quote! {
            #input.with_flag_rules(
                #core::metadata::FlagRules::new(#default, #requires_slice, #conflicts_slice),
            )
        };
    }

    Ok((
        input,
        extra_consts,
        Some(Declared {
            name: long,
            name_span: ident.span(),
            aliases,
            short: parsed.get::<char>("short").copied(),
        }),
    ))
}

/// Emits (slice expression, optional const definition) for a list
/// of command names: nonempty lists get their own associated const
/// so the slice reference promotes to `'static`.
fn command_names_slice(
    core: &Path,
    const_ident: syn::Ident,
    names: &[String],
) -> (TokenStream2, Option<TokenStream2>) {
    if names.is_empty() {
        return (quote! { &[] }, None);
    }
    let exprs: Vec<TokenStream2> = names.iter().map(|name| name_expr(core, name)).collect();
    let definition = quote! {
        const #const_ident: &[#core::metadata::CommandName<'static>] = &[#(#exprs),*];
    };
    (quote! { Self::#const_ident }, Some(definition))
}

fn name_expr(core: &Path, value: &str) -> TokenStream2 {
    quote! { #core::metadata::CommandName::new(#value) }
}

fn help_expr(help: Option<String>) -> TokenStream2 {
    match help {
        Some(help) => quote! { Some(#help) },
        None => quote! { None },
    }
}

fn shape_expr(core: &Path, tag: Option<&'static str>) -> TokenStream2 {
    match tag {
        Some(tag) => quote! {
            Some(match #core::metadata::ValueShapeTag::from_static(#tag) {
                Some(tag) => tag,
                None => panic!("valid value shape"),
            })
        },
        None => quote! { None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_spellings_are_rejected_at_expansion() {
        let span = Span::call_site();
        let declared = vec![
            Declared {
                name: "deploy".into(),
                name_span: span,
                aliases: vec![("ship".into(), span)],
                short: Some('v'),
            },
            Declared {
                name: "ship".into(),
                name_span: span,
                aliases: Vec::new(),
                short: Some('v'),
            },
        ];
        let err = validate_collisions(&declared).expect_err("duplicate spelling and short");
        assert!(
            err.to_string().contains("duplicate spelling `ship`"),
            "{err}"
        );
    }
}
