//! `Result<T, E>` decomposition for service identity types.

use syn::Type;

use crate::domain::support;

/// Extracts `T` from `Result<T, E>` for service identity.
pub(super) fn result_success_type(ty: &Type) -> Option<Type> {
    result_parts(ty).map(|(ok, _)| ok)
}

pub(super) fn result_error_type(ty: &Type) -> Option<Type> {
    result_parts(ty).map(|(_, error)| error)
}

fn result_parts(ty: &Type) -> Option<(Type, Type)> {
    let segment = support::last_segment(ty)?;
    if segment.ident != "Result" {
        return None;
    }
    let args = support::type_arguments(ty)?;
    let mut iter = args.iter();
    let ok = match iter.next()? {
        syn::GenericArgument::Type(ty) => ty.clone(),
        _ => return None,
    };
    // An explicit error type argument is required.
    let error = match iter.next()? {
        syn::GenericArgument::Type(ty) => ty.clone(),
        _ => return None,
    };
    if iter.next().is_some() {
        return None;
    }
    let is_result = support::spelled_path(
        ty,
        &[
            &["Result"],
            &["std", "result", "Result"],
            &["core", "result", "Result"],
        ],
    )
    .is_some();
    is_result.then_some((ok, error))
}

#[cfg(test)]
mod tests {
    use quote::ToTokens as _;

    use super::*;
    use crate::test_support::ty;

    #[test]
    fn result_parts_require_exactly_ok_and_error_types() {
        for source in [
            "Result<u32, String>",
            "std::result::Result<u32, String>",
            "core::result::Result<u32, String>",
        ] {
            let (ok, error) = result_parts(&ty(source)).expect("result parts");
            assert_eq!(ok.to_token_stream().to_string(), "u32", "{source}");
            assert_eq!(error.to_token_stream().to_string(), "String", "{source}");
            assert_eq!(
                result_success_type(&ty(source))
                    .expect("success")
                    .to_token_stream()
                    .to_string(),
                "u32"
            );
            assert_eq!(
                result_error_type(&ty(source))
                    .expect("error")
                    .to_token_stream()
                    .to_string(),
                "String"
            );
        }
        for source in [
            "Result<u32>",
            "Result<u32, String, u8>",
            "Vec<u32>",
            "my::Result<u32, String>",
            "alloc::result::Result<u32, String>",
            "std::other::Result<u32, String>",
        ] {
            assert!(result_parts(&ty(source)).is_none(), "{source}");
        }
    }
}
