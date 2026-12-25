use syn::{ItemFn, LitChar, LitStr, Type};

/// One analyzed handler parameter: name, type, and classified kind.
pub(crate) struct Input<'a> {
    pub(crate) name: LitStr,
    pub(crate) ty: &'a Type,
    pub(crate) kind: Kind,
    pub(crate) help: Option<LitStr>,
    pub(crate) secret: bool,
    /// Whether a custom validator applies, so machine metadata cannot claim
    /// the input is fully representable.
    pub(crate) has_validators: bool,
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

/// Remove the declaration markers (`#[positional]`/`#[option]`/`#[args]`/`#[globals]`/`#[validate]`/`#[cancellation]`) from a
/// handler function before it is emitted.
pub(crate) fn strip_markers(function: &mut ItemFn) {
    for argument in &mut function.sig.inputs {
        if let syn::FnArg::Typed(argument) = argument {
            argument.attrs.retain(|attr| {
                crate::signature::InputMarker::from_ident_path(attr.path()).is_none()
                    && !attr.path().is_ident("validate")
                    && !attr.path().is_ident("secret")
            });
        }
    }
}
