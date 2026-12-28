//! Expands `#[cli(globals = ...)]` by prepending the globals declaration
//! to the registration function body.

use proc_macro2::TokenStream;
use syn::{FnArg, ItemFn, Pat, Result};

use crate::domain::support;

use super::options::CliOptionsBuilder;

/// Expands `#[cli(globals = ...)]` by prepending the globals declaration to the registration function body.
pub(crate) fn expand(args: TokenStream, function: ItemFn) -> Result<TokenStream> {
    let options = CliOptionsBuilder::new(args).build()?;
    let Some(group) = options.globals else {
        return Err(support::unsupported(
            &function.sig.ident,
            "use #[cli(globals = FlagGroup)]",
        ));
    };
    let signature = &function.sig;
    let Some(FnArg::Typed(first)) = signature.inputs.first() else {
        return Err(support::unsupported(
            signature,
            "cli registration needs one Commands parameter",
        ));
    };
    let Pat::Ident(commands) = first.pat.as_ref() else {
        return Err(support::unsupported(
            &first.pat,
            "use a named Commands parameter",
        ));
    };
    if signature.inputs.len() != 1 || signature.asyncness.is_some() {
        return Err(support::unsupported(
            signature,
            "cli registration must be synchronous with one Commands parameter",
        ));
    }
    let name = commands.ident.clone();
    let mut component = crate::components::CliBuilder::new(function)?;
    let facade = component.facade().clone();
    component.function_mut().block.stmts.insert(
        0,
        syn::parse_quote! {
            #facade::__internal::declare_console_globals(#name, <#group>::GLOBAL_FLAGS);
        },
    );
    Ok(component.build())
}
