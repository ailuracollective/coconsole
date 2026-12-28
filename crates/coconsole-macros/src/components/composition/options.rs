//! Composition input parsing: the shared comma-separated module
//! path lists and the `app!` grammar.

use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Path, Token};

/// Parses a comma-separated path list; entry grammars wrap this for
/// their bracketed (`app!`) and bare (`compose_*`) forms.
pub(super) fn parse_comma_paths(input: ParseStream) -> syn::Result<Vec<Path>> {
    let mut paths = Vec::new();
    while !input.is_empty() {
        paths.push(input.parse::<Path>()?);
        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
        } else {
            break;
        }
    }
    Ok(paths)
}

/// Parses a comma-separated path list inside `[...]` (the `app!` grammar).
fn parse_path_list(input: ParseStream) -> syn::Result<Vec<Path>> {
    let content;
    syn::bracketed!(content in input);
    parse_comma_paths(&content)
}

/// Parsed `app!` grammar: required `name:`/`hooks:`, optional `as:` rename, `sync_hooks: derived`, `flavor: multi_thread`.
pub(super) struct AppOptions {
    pub(super) name: LitStr,
    pub(super) services: Vec<Path>,
    pub(super) commands: Vec<Path>,
    pub(super) hooks: Vec<Path>,
    pub(super) module: Ident,
    pub(super) sync_hooks: bool,
    pub(super) flavor_multi_thread: bool,
}

impl Parse for AppOptions {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut name: Option<LitStr> = None;
        let mut seen_name = false;
        let mut services: Vec<Path> = Vec::new();
        let mut commands: Vec<Path> = Vec::new();
        let mut hooks: Option<Vec<Path>> = None;
        let mut seen_hooks = false;
        let mut module: Option<Ident> = None;
        let mut seen_module = false;
        let mut sync_hooks = false;
        let mut flavor_multi_thread = false;
        while !input.is_empty() {
            if input.peek(Token![as]) {
                input.parse::<Token![as]>()?;
                input.parse::<Token![:]>()?;
                if seen_module {
                    return Err(syn::Error::new(input.span(), "duplicate `as` field"));
                }
                seen_module = true;
                module = Some(input.parse()?);
                if input.peek(Token![,]) {
                    input.parse::<Token![,]>()?;
                }
                continue;
            }
            let field: Ident = input.parse()?;
            input.parse::<Token![:]>()?;
            match field.to_string().as_str() {
                "name" => {
                    if seen_name {
                        return Err(syn::Error::new(field.span(), "duplicate `name` field"));
                    }
                    seen_name = true;
                    name = Some(input.parse()?);
                }
                "services" => {
                    services = parse_path_list(input)?;
                }
                "commands" => {
                    commands = parse_path_list(input)?;
                }
                "hooks" => {
                    if seen_hooks {
                        return Err(syn::Error::new(field.span(), "duplicate `hooks` field"));
                    }
                    seen_hooks = true;
                    hooks = Some(parse_path_list(input)?);
                }
                "sync_hooks" => {
                    let value: Ident = input.parse()?;
                    if value != "derived" {
                        return Err(syn::Error::new(
                            value.span(),
                            "sync_hooks only supports `derived`",
                        ));
                    }
                    sync_hooks = true;
                }
                "flavor" => {
                    let value: Ident = input.parse()?;
                    if value != "multi_thread" {
                        return Err(syn::Error::new(
                            value.span(),
                            "flavor only supports `multi_thread`",
                        ));
                    }
                    flavor_multi_thread = true;
                }
                other => {
                    return Err(syn::Error::new(
                        field.span(),
                        format!("unknown app field `{other}`"),
                    ));
                }
            }
            if input.peek(Token![,]) {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(Self {
            name: name.ok_or_else(|| {
                syn::Error::new(proc_macro2::Span::call_site(), "app! requires `name:`")
            })?,
            services,
            commands,
            hooks: hooks.ok_or_else(|| {
                syn::Error::new(proc_macro2::Span::call_site(), "app! requires `hooks:`")
            })?,
            module: module
                .unwrap_or_else(|| syn::Ident::new("app", proc_macro2::Span::call_site())),
            sync_hooks,
            flavor_multi_thread,
        })
    }
}
