//! Recursively validates service-constructor signatures and explicit types.
//! `require_explicit_type` is the single deep check; `signature` calls it
//! with the command-owned message.

use syn::{Result, ReturnType, Type};

use crate::domain::support::{ungroup, unsupported};

pub(crate) fn require_explicit_type(ty: &Type, message: &str) -> Result<()> {
    match ungroup(ty) {
        Type::ImplTrait(_) | Type::Infer(_) | Type::Macro(_) | Type::Verbatim(_) => {
            return Err(crate::domain::support::unsupported(ty, message));
        }
        Type::Array(t) => require_explicit_type(&t.elem, message)?,
        Type::FnPtr(t) => {
            for input in &t.inputs {
                require_explicit_type(&input.ty, message)?;
            }
            if let ReturnType::Type(_, ret) = &t.output {
                require_explicit_type(ret, message)?;
            }
        }
        Type::Paren(t) => require_explicit_type(&t.elem, message)?,
        Type::Path(t) => {
            if let Some(qself) = &t.qself {
                require_explicit_type(&qself.ty, message)?;
            }
            for segment in &t.path.segments {
                match &segment.arguments {
                    syn::PathArguments::None => {}
                    syn::PathArguments::AngleBracketed(args) => {
                        for arg in &args.args {
                            match arg {
                                syn::GenericArgument::Type(inner) => {
                                    require_explicit_type(inner, message)?;
                                }
                                syn::GenericArgument::AssocType(assoc) => {
                                    require_explicit_type(&assoc.ty, message)?;
                                }
                                _ => {}
                            }
                        }
                    }
                    syn::PathArguments::Parenthesized(args) => {
                        for input in &args.inputs {
                            require_explicit_type(&input.ty, message)?;
                        }
                        if let ReturnType::Type(_, ret) = &args.output {
                            require_explicit_type(ret, message)?;
                        }
                    }
                }
            }
        }
        Type::Ptr(t) => require_explicit_type(&t.elem, message)?,
        Type::Reference(t) => require_explicit_type(&t.elem, message)?,
        Type::Slice(t) => require_explicit_type(&t.elem, message)?,
        Type::Tuple(t) => {
            for elem in &t.elems {
                require_explicit_type(elem, message)?;
            }
        }
        Type::TraitObject(t) => {
            for bound in &t.bounds {
                if let syn::TypeParamBound::Trait(bound) = bound {
                    for segment in &bound.path.segments {
                        match &segment.arguments {
                            syn::PathArguments::None => {}
                            syn::PathArguments::AngleBracketed(args) => {
                                for arg in &args.args {
                                    match arg {
                                        syn::GenericArgument::Type(inner) => {
                                            require_explicit_type(inner, message)?;
                                        }
                                        syn::GenericArgument::AssocType(assoc) => {
                                            require_explicit_type(&assoc.ty, message)?;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            syn::PathArguments::Parenthesized(args) => {
                                for input in &args.inputs {
                                    require_explicit_type(&input.ty, message)?;
                                }
                                if let ReturnType::Type(_, ret) = &args.output {
                                    require_explicit_type(ret, message)?;
                                }
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// The shared parameter tail for service constructors and hooks, in
/// pinned order: input markers, conditional parameters, explicit type,
/// borrowed rejection. Marker predicate and messages are owner-specific.
pub(crate) fn validate_param_tail(
    typed: &syn::PatType,
    is_marker: impl Fn(&syn::Path) -> bool,
    marker_message: &str,
    cfg_message: &str,
    explicit_message: &str,
    borrowed_message: &str,
) -> Result<()> {
    if let Some(marker) = typed.attrs.iter().find(|attr| is_marker(attr.path())) {
        return Err(unsupported(marker, marker_message));
    }
    if let Some(attr) = typed
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"))
    {
        return Err(unsupported(attr, cfg_message));
    }
    crate::domain::type_check::require_explicit_type(&typed.ty, explicit_message)?;
    if matches!(ungroup(&typed.ty), Type::Reference(_)) {
        return Err(unsupported(&typed.ty, borrowed_message));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::require_explicit_type;
    use crate::test_support::ty;

    #[test]
    fn deep_check_rejects_nested_opaque_types_with_caller_message() {
        for source in [
            "impl Sized",
            "Vec<impl Sized>",
            "(u32, impl Sized)",
            "[impl Sized; 2]",
            "fn(impl Sized) -> u32",
            "fn(u32) -> impl Sized",
            "Box<dyn Fn(impl Sized)>",
            "Box<dyn Iterator<Item = impl Sized>>",
            "Option<Result<impl Sized, String>>",
            "_",
        ] {
            let err = require_explicit_type(&ty(source), "custom explicit message")
                .expect_err("nested opaque type");
            assert_eq!(err.to_string(), "custom explicit message", "{source}");
        }
    }

    #[test]
    fn deep_check_accepts_explicit_types() {
        for source in [
            "u32",
            "Vec<u32>",
            "(u32, String)",
            "[u8; 3]",
            "*const u32",
            "&str",
            "fn(u32) -> String",
            "Box<dyn Fn(u32) -> String>",
            "std::sync::Arc<dyn Read + Send>",
            "Result<Vec<u32>, String>",
        ] {
            assert!(
                require_explicit_type(&ty(source), "custom explicit message").is_ok(),
                "{source}"
            );
        }
    }
}
