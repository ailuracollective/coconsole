//! Generated trait-binding entries for singletons.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{LitStr, Path, Type};

use super::options::Binding;
use crate::domain::support;

/// Generates the `.with_generated_bindings([...])` attach for every
/// parsed binding (empty when the constructor declares none).
pub(super) fn bind_entries(
    bindings: &[Binding],
    facade: &Path,
    service_identity_ty: &Type,
    invocation_ty: &TokenStream,
    service_name: &LitStr,
    mode: &TokenStream,
    asynchronous: bool,
) -> TokenStream {
    if bindings.is_empty() {
        return TokenStream::new();
    }
    let entries = bindings.iter().map(|binding| {
        let name = syn::LitStr::new(
            &crate::domain::support::ident_text(&binding.name),
            binding.name.span(),
        );
        let object = &binding.object;
        let capture_for = |async_call: bool| -> TokenStream {
            let (method, await_suffix) = if async_call {
                (quote!(resolve_singleton_async), quote!(.await))
            } else {
                (quote!(resolve_singleton), TokenStream::new())
            };
            quote! {
                use #facade::__internal::CaptureConstructorFailure as _;
                #[allow(unreachable_code)]
                let original = services
                    .resolver()
                    .#method::<#service_identity_ty, #invocation_ty>(
                        #facade::__internal::ServiceIdentity::new(#service_name),
                    )
                    #await_suffix
                    .map_err(|error| {
                        error.map_constructor(|failure| {
                            #facade::__internal::ConstructorFailureValue::new(failure)
                                .capture_constructor_failure()
                        })
                    })?;
                let shared: ::std::sync::Arc<#object> = original;
                ::core::result::Result::Ok(shared)
            }
        };
        let capture_sync = capture_for(false);
        let capture_async = capture_for(true);
        let async_resolver = quote! {
            || #facade::__internal::erase_binding_async::<#object>(|services| {
                ::std::boxed::Box::pin(async move {
                    #capture_async
                })
            })
        };
        let (sync_resolver, async_resolver) = if asynchronous {
            (
                quote! {
                    || #facade::__internal::erase_binding::<#object>(|_services| {
                        ::core::result::Result::Err(
                            #facade::__internal::ResolveError::Structural(
                                #facade::__internal::RegistryError::ModeMismatch {
                                    name: #service_name,
                                    found: #facade::__internal::ConstructorMode::Async,
                                },
                            ),
                        )
                    })
                },
                async_resolver.clone(),
            )
        } else if trait_object_is_thread_safe(object) {
            (
                quote! {
                    || #facade::__internal::erase_binding::<#object>(|services| {
                        #capture_sync
                    })
                },
                async_resolver,
            )
        } else {
            (
                quote! {
                    || #facade::__internal::erase_binding::<#object>(|services| {
                        #capture_sync
                    })
                },
                quote! {
                    || #facade::__internal::erase_binding_none()
                },
            )
        };
        let binding_mode = mode.clone();
        quote! {
            #facade::__internal::generated_binding_with_async(
                #name,
                #service_name,
                ::std::any::TypeId::of::<#object>(),
                #binding_mode,
                #sync_resolver,
                #async_resolver,
            )
        }
    });
    quote!(.with_generated_bindings(&[#(#entries),*]))
}

/// Returns whether a trait-object type (e.g. `dyn Read + Send + Sync`) carries
/// both auto-trait bounds as written. Used only to decide whether a
/// synchronous constructor's binding also registers an async resolver: written
/// bounds prove the object may cross the async boundary.
fn trait_object_is_thread_safe(ty: &Type) -> bool {
    let Type::TraitObject(object) = support::ungroup(ty) else {
        return false;
    };
    let mut send = false;
    let mut sync = false;
    for bound in &object.bounds {
        if let syn::TypeParamBound::Trait(bound) = bound
            && let Some(segment) = bound.path.segments.last()
        {
            send |= segment.ident == "Send";
            sync |= segment.ident == "Sync";
        }
    }
    send && sync
}

#[cfg(test)]
mod tests {
    use syn::Type;

    use super::trait_object_is_thread_safe;

    #[test]
    fn trait_object_thread_safety_requires_both_written_bounds() {
        for source in ["dyn Send + Sync", "dyn Sync + Send", "(dyn Send + Sync)"] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert!(trait_object_is_thread_safe(&ty), "{source}");
        }
        for source in ["dyn Send", "dyn Sync", "dyn Send + Send", "dyn Read", "u32"] {
            let ty: Type = syn::parse_str(source).expect("fixture type");
            assert!(!trait_object_is_thread_safe(&ty), "{source}");
        }
    }

    fn bindings(
        args_source: &str,
        fn_source: &str,
        attribute: &str,
    ) -> std::result::Result<Vec<(String, String)>, String> {
        use quote::ToTokens as _;

        let function: syn::ItemFn = syn::parse_str(fn_source).expect("fixture fn");
        let args: proc_macro2::TokenStream = args_source.parse().expect("args");
        crate::service::options::ServiceOptionsBuilder::new(args, &function, attribute)
            .and_then(|builder| builder.build())
            .map(|options| {
                options
                    .bindings
                    .iter()
                    .map(|binding| {
                        (
                            binding.name.to_string(),
                            binding.object.to_token_stream().to_string(),
                        )
                    })
                    .collect()
            })
            .map_err(|error| error.to_string())
    }

    fn bindings_err(args_source: &str, fn_source: &str, attribute: &str) -> String {
        match bindings(args_source, fn_source, attribute) {
            Ok(_) => panic!("expected rejection for {args_source}"),
            Err(error) => error,
        }
    }

    #[test]
    fn parse_bindings_cases() {
        assert!(
            bindings("", "fn make() {}", "service")
                .expect("empty")
                .is_empty()
        );

        let single = bindings("bind(key = \"dyn Trait\")", "fn make() {}", "singleton")
            .expect("one binding");
        assert_eq!(single, [("key".to_string(), "dyn Trait".to_string())]);

        let double = bindings(
            "bind(a = \"dyn A\", b = \"dyn B\")",
            "fn make() {}",
            "singleton",
        )
        .expect("two bindings");
        let names: Vec<&str> = double.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn parse_bindings_rejections() {
        let cases: &[(&str, &str, &str, &str)] = &[
            (
                "bind(key = \"dyn Trait\")",
                "fn make() {}",
                "service",
                "#[service] does not accept options",
            ),
            (
                "bogus",
                "fn make() {}",
                "singleton",
                "use #[singleton(bind(Name = \"dyn Trait\"))]",
            ),
            (
                "bind(key = \"dyn Trait\"), bind(x = \"dyn B\")",
                "fn make() {}",
                "singleton",
                "use #[singleton(bind(Name = \"dyn Trait\"))]",
            ),
            (
                "bind(key = \"String\")",
                "fn make() {}",
                "singleton",
                "binding target must be a dyn trait type",
            ),
            (
                "bind(key = \"dyn Trait\")",
                "fn make(x: u32) {}",
                "singleton",
                "trait bindings currently require a singleton with no constructor parameters",
            ),
        ];
        for (args, function, attribute, expected) in cases {
            let err = bindings_err(args, function, attribute);
            assert!(err.contains(expected), "{args}: {err}");
        }
    }
}
