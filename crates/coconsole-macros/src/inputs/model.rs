use syn::{ItemFn, LitChar, LitStr, Type};

/// One analyzed handler parameter: name, type, and classified kind.
pub(crate) struct Input<'a> {
    pub(crate) name: LitStr,
    pub(crate) ty: &'a Type,
    pub(crate) kind: Kind,
    pub(crate) help: Option<LitStr>,
}

pub(crate) enum Kind {
    Positional,
    Group,
    Flag {
        short: Option<LitChar>,
        aliases: Vec<LitStr>,
        conflicts: Vec<LitStr>,
        requires: Vec<LitStr>,
        default: Option<LitStr>,
        switch: bool,
    },
}

/// Remove the declaration markers (`#[arg]`/`#[flag]`/`#[args]`/`#[globals]`/`#[validate]`/`#[cancellation]`) from a
/// handler function before it is emitted.
pub(crate) fn strip_markers(function: &mut ItemFn) {
    for argument in &mut function.sig.inputs {
        if let syn::FnArg::Typed(argument) = argument {
            argument.attrs.retain(|attr| {
                !(attr.path().is_ident("arg")
                    || attr.path().is_ident("flag")
                    || attr.path().is_ident("args")
                    || attr.path().is_ident("globals")
                    || attr.path().is_ident("validate")
                    || attr.path().is_ident("cancellation"))
            });
        }
    }
}
