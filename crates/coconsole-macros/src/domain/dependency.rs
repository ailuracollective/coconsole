//! Dependency resolution generation shared by service invokers, hook
//! adapters, and command adapters. Error channels stay caller-side:
//! service invokers match into typed/erased errors, while hook/command
//! adapters propagate with `?` through `resolve_binding`.

pub(crate) mod deps;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, LitStr, Path, Type};

use crate::domain::dependency::deps::{DepKind, DepOwnership, is_dyn_trait};
use crate::domain::support::{declared_name, fresh_local};

/// Returns the base resolution method and trait-generic flag for one dependency shape.
fn dependency_base(
    kind: DepKind,
    ownership: DepOwnership,
    dyn_trait: bool,
) -> (&'static str, bool) {
    match (kind, ownership, dyn_trait) {
        (DepKind::Required, DepOwnership::Owned, _) => ("resolve_transient_erased", false),
        (DepKind::Required, DepOwnership::Shared, false) => ("resolve_singleton_erased", false),
        (DepKind::Required, DepOwnership::Shared, true) => ("resolve_singleton_trait", true),
        (DepKind::Optional, DepOwnership::Owned, _) => ("resolve_optional_transient_erased", false),
        (DepKind::Optional, DepOwnership::Shared, false) => {
            ("resolve_optional_singleton_erased", false)
        }
        (DepKind::Optional, DepOwnership::Shared, true) => {
            ("resolve_optional_singleton_trait", true)
        }
    }
}

/// The `.method(args).await` suffix resolving one dependency from a
/// registry expression. Async dispatch is by the binding's registered
/// resolver, never by the trait object's written bounds: supertrait-
/// inherited `Send + Sync` and plain `dyn Trait` under a sync
/// constructor both resolve correctly.
pub(crate) fn dependency_call(
    facade: &Path,
    dep_name: &LitStr,
    service_ty: &Type,
    kind: DepKind,
    ownership: DepOwnership,
    asynchronous: bool,
) -> TokenStream {
    let (base, trait_bound) = dependency_base(kind, ownership, is_dyn_trait(service_ty));
    let method = if asynchronous {
        format_ident!("{base}_async")
    } else {
        format_ident!("{base}")
    };
    let await_suffix = if asynchronous {
        quote!(.await)
    } else {
        TokenStream::new()
    };
    let args = if trait_bound {
        quote!(::<#service_ty>(#dep_name))
    } else {
        quote!((#facade::__internal::ServiceIdentity::<#service_ty>::new(#dep_name)))
    };
    quote!(.resolver().#method #args #await_suffix)
}

/// One `let` binding resolving a dependency into `local`, propagating
/// failures with `?` (trait failures erased first). Required rejects a
/// missing registry; optional yields `None` without one.
#[expect(
    clippy::too_many_arguments,
    reason = "signature mirrors the generated call-site shape"
)]
pub(crate) fn resolve_binding(
    facade: &Path,
    services: &Ident,
    found: &Ident,
    local: &Ident,
    dep_name: &LitStr,
    full_ty: &Type,
    kind: DepKind,
    service_ty: &Type,
    ownership: DepOwnership,
    asynchronous: bool,
) -> TokenStream {
    // Trait failures are erased first (not necessarily Send + Sync).
    let map_err = if is_dyn_trait(service_ty) {
        quote! {
            |error| #facade::__internal::resolve_service_error(
                #facade::__internal::erase_trait_resolution_error(error),
            )
        }
    } else {
        quote! {
            |error| #facade::__internal::resolve_service_error(error)
        }
    };
    let call = dependency_call(facade, dep_name, service_ty, kind, ownership, asynchronous);
    match kind {
        DepKind::Required => quote! {
            let #local: #full_ty = #services
                .ok_or_else(|| #facade::__internal::missing_service_registry(#dep_name))?
                #call
                .map_err(#map_err)?;
        },
        DepKind::Optional => quote! {
            let #local: #full_ty = match #services {
                ::core::option::Option::Some(#found) => #found
                    #call
                    .map_err(#map_err)?,
                ::core::option::Option::None => ::core::option::Option::None,
            };
        },
    }
}

/// Whether the type is the framework-provided `Console`.
fn is_console_type(ty: &Type) -> bool {
    let Type::Path(type_path) = ty else {
        return false;
    };
    type_path.qself.is_none()
        && type_path
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "Console")
}

/// One `let` binding for a `Console` parameter: a registered console wins,
/// and the framework's process console fills in when none is registered.
fn resolve_console_binding(
    facade: &Path,
    services: &Ident,
    found: &Ident,
    local: &Ident,
    dep_name: &LitStr,
    service_ty: &Type,
    asynchronous: bool,
) -> TokenStream {
    let method = if asynchronous {
        format_ident!("resolve_optional_singleton_erased_async")
    } else {
        format_ident!("resolve_optional_singleton_erased")
    };
    let await_suffix = if asynchronous {
        quote!(.await)
    } else {
        TokenStream::new()
    };
    quote! {
        let #local: ::std::sync::Arc<#service_ty> = match #services {
            ::core::option::Option::Some(#found) => match #found
                .resolver()
                .#method(#facade::__internal::ServiceIdentity::<#service_ty>::new(#dep_name))
                #await_suffix
                .map_err(|error| #facade::__internal::resolve_service_error(error))?
            {
                ::core::option::Option::Some(value) => value,
                ::core::option::Option::None => #facade::__internal::default_console(),
            },
            ::core::option::Option::None => #facade::__internal::default_console(),
        };
    }
}

/// One parameter an adapter must wire: an injected service, a cancellation
/// argument, or the invocation context.
pub(crate) struct WiringParameter<'a> {
    /// Declared parameter name (the service key for injected services).
    pub(crate) name: &'a Ident,
    /// Full parameter type (including `Option` for optional services).
    pub(crate) ty: &'a Type,
    /// Whether this parameter receives the adapter's cancellation argument
    /// (the invocation token, or the read-only observer for hooks) instead
    /// of a resolved service.
    pub(crate) cancellation: bool,
    /// Whether a cancellation parameter receives the read-only observer
    /// instead of the writable token.
    pub(crate) cancellation_observer: bool,
    /// Whether an observer cancellation parameter must be built from an
    /// `Arc<dyn CancellationSource>` via `CancellationObserver::from_source`.
    pub(crate) cancellation_from_source: bool,
    /// Whether this parameter receives a clone of the invocation context.
    pub(crate) context: bool,
}

/// Generated wiring for one adapter's parameter list.
pub(crate) struct WiredParameters {
    /// Handler argument per parameter position (`None` = CLI input).
    pub(crate) arguments: Vec<Option<TokenStream>>,
    /// Compile-time ownership assertions for shared services.
    pub(crate) assertions: Vec<TokenStream>,
    /// `let` bindings resolving each injected service.
    pub(crate) resolutions: Vec<TokenStream>,
    /// Declared roots for the sync-handler precheck.
    pub(crate) roots: Vec<LitStr>,
}

/// Whether an adapter's `#[cancellation]` parameter receives the invocation
/// token or the read-only hook observer.
#[derive(Clone, Copy)]
enum CancellationArgument {
    /// Handlers and middleware: the concrete facade token.
    Token,
    /// Hooks: the read-only observer.
    Observer,
}

/// Wires injected services and cancellation arguments for one adapter,
/// shared by command handlers and middleware; hooks use
/// [`wire_hook_parameters`].
pub(crate) fn wire_parameters<'a>(
    parameters: impl IntoIterator<Item = Option<WiringParameter<'a>>>,
    facade: &Path,
    services: &Ident,
    cancellation: &Ident,
    _context: Option<&Ident>,
    found: &Ident,
    asynchronous: bool,
) -> syn::Result<WiredParameters> {
    wire_parameters_inner(
        parameters,
        facade,
        services,
        cancellation,
        _context,
        found,
        asynchronous,
        CancellationArgument::Token,
    )
}

/// Wires hook parameters: injected services, the invocation context and the
/// read-only cancellation observer handed to `#[cancellation]` hooks.
pub(crate) fn wire_hook_parameters<'a>(
    parameters: impl IntoIterator<Item = Option<WiringParameter<'a>>>,
    facade: &Path,
    services: &Ident,
    cancellation: &Ident,
    context: Option<&Ident>,
    found: &Ident,
    asynchronous: bool,
) -> syn::Result<WiredParameters> {
    wire_parameters_inner(
        parameters,
        facade,
        services,
        cancellation,
        context,
        found,
        asynchronous,
        CancellationArgument::Observer,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "signature mirrors the generated call-site shape"
)]
fn wire_parameters_inner<'a>(
    parameters: impl IntoIterator<Item = Option<WiringParameter<'a>>>,
    facade: &Path,
    services: &Ident,
    cancellation: &Ident,
    _context: Option<&Ident>,
    found: &Ident,
    asynchronous: bool,
    _cancellation_argument: CancellationArgument,
) -> syn::Result<WiredParameters> {
    let mut wired = WiredParameters {
        arguments: Vec::new(),
        assertions: Vec::new(),
        resolutions: Vec::new(),
        roots: Vec::new(),
    };
    for (index, parameter) in parameters.into_iter().enumerate() {
        let Some(WiringParameter {
            name,
            ty,
            cancellation: is_cancellation,
            cancellation_observer: is_observer,
            cancellation_from_source: from_source,
            context: is_context,
        }) = parameter
        else {
            wired.arguments.push(None);
            continue;
        };
        if is_cancellation {
            let observer =
                is_observer || crate::domain::signature::is_cancellation_observer_type(ty);
            wired.arguments.push(Some(if observer {
                if from_source {
                    quote!(#facade::CancellationObserver::from_source(#cancellation.clone()))
                } else {
                    quote!(#cancellation.clone())
                }
            } else {
                quote!(
                    #facade::__internal::CancellationToken::from_source(#cancellation.clone())
                )
            }));
            continue;
        }
        if is_context {
            let Some(context) = _context else {
                return Err(crate::domain::support::unsupported(
                    name,
                    "the invocation context is only available to hook adapters",
                ));
            };
            wired.arguments.push(Some(quote!(#context.clone())));
            continue;
        }
        let local = fresh_local(&format!("injected_{index}"));
        wired.arguments.push(Some(quote!(#local)));
        let (kind, service_ty, ownership) = crate::domain::dependency::deps::dependency_kind(ty)?;
        let dep_name = declared_name(name);
        let defaulted_console = is_console_type(&service_ty)
            && matches!(kind, DepKind::Required)
            && ownership == DepOwnership::Shared;
        if !defaulted_console {
            wired.roots.push(dep_name.clone());
        }
        if ownership == DepOwnership::Shared {
            wired
                .assertions
                .push(crate::domain::dependency::deps::shared_assertion(
                    ty,
                    kind,
                    &service_ty,
                ));
        }
        wired.resolutions.push(if defaulted_console {
            resolve_console_binding(
                facade,
                services,
                found,
                &local,
                &dep_name,
                &service_ty,
                asynchronous,
            )
        } else {
            resolve_binding(
                facade,
                services,
                found,
                &local,
                &dep_name,
                ty,
                kind,
                &service_ty,
                ownership,
                asynchronous,
            )
        });
    }
    Ok(wired)
}

/// The sync-handler precheck run before any service is constructed:
/// empty for async handlers and when nothing was injected.
pub(crate) fn sync_precheck(
    facade: &Path,
    services: &Ident,
    handler_name: &LitStr,
    roots: &[LitStr],
    asynchronous: bool,
) -> TokenStream {
    if asynchronous || roots.is_empty() {
        return TokenStream::new();
    }
    quote! {
        #facade::__internal::validate_sync_handler(
            #services,
            #handler_name,
            &[#(#roots),*],
        )?;
    }
}

#[cfg(test)]
mod tests {
    use super::dependency_base;
    use crate::domain::dependency::deps::{DepKind, DepOwnership};

    #[test]
    fn dependency_base_table() {
        use DepKind::{Optional, Required};
        use DepOwnership::{Owned, Shared};

        // (kind, ownership, dyn trait, expected base, expected trait-generic flag)
        let cases = [
            (Required, Owned, false, "resolve_transient_erased", false),
            (Required, Owned, true, "resolve_transient_erased", false),
            (Required, Shared, false, "resolve_singleton_erased", false),
            (Required, Shared, true, "resolve_singleton_trait", true),
            (
                Optional,
                Owned,
                false,
                "resolve_optional_transient_erased",
                false,
            ),
            (
                Optional,
                Owned,
                true,
                "resolve_optional_transient_erased",
                false,
            ),
            (
                Optional,
                Shared,
                false,
                "resolve_optional_singleton_erased",
                false,
            ),
            (
                Optional,
                Shared,
                true,
                "resolve_optional_singleton_trait",
                true,
            ),
        ];
        for (kind, ownership, dyn_trait, base, trait_bound) in cases {
            assert_eq!(
                dependency_base(kind, ownership, dyn_trait),
                (base, trait_bound),
                "dyn_trait={dyn_trait}"
            );
        }
    }
}
