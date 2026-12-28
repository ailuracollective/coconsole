//! Function-signature head validation shared by fn-shaped macros.

use syn::{FnArg, Pat, Result, Signature};

use crate::kernel::diag::unsupported;

/// Where the explicit-ABI diagnostic sits in an owner's check order.
#[derive(Clone, Copy)]
pub enum AbiCheck {
    BeforeGenerics,
    AfterVariadic,
}

/// Ordering/shape rules for one owner's signature-head validation.
pub struct HeadRules {
    /// Diagnostic subject, e.g. `command handlers`.
    pub owner: &'static str,
    /// Variadic is diagnosed before unsafe/ABI (a C-variadic hook is
    /// also unsafe and extern, which would shadow the variadic error).
    pub variadic_first: bool,
    /// Reject `const` functions (hooks only).
    pub check_const: bool,
    /// Where the explicit-ABI check sits, if anywhere.
    pub abi: AbiCheck,
    /// Reject generic parameters. Middleware allows one output parameter
    /// and validates it separately.
    pub check_generics: bool,
}

impl HeadRules {
    fn new(
        owner: &'static str,
        variadic_first: bool,
        check_const: bool,
        abi: AbiCheck,
        check_generics: bool,
    ) -> Self {
        Self {
            owner,
            variadic_first,
            check_const,
            abi,
            check_generics,
        }
    }

    /// The `#[command]` handler case: explicit ABI diagnosed after variadic.
    pub fn command() -> Self {
        Self::new(
            "command handlers",
            false,
            false,
            AbiCheck::AfterVariadic,
            true,
        )
    }

    /// The `#[service]` constructor case: same ordering as commands.
    pub fn service() -> Self {
        Self::new(
            "service constructors",
            false,
            false,
            AbiCheck::AfterVariadic,
            true,
        )
    }

    /// The lifecycle-hook case: variadic/const diagnosed early, generics rejected.
    pub fn hook() -> Self {
        Self::new(
            "lifecycle hooks",
            true,
            true,
            AbiCheck::BeforeGenerics,
            true,
        )
    }

    /// The `#[middleware]` case: like hooks, but one output parameter is
    /// allowed and its generics are validated separately.
    pub fn middleware() -> Self {
        Self::new("middleware", true, true, AbiCheck::BeforeGenerics, false)
    }
}

/// Validates the signature head (safety, constness, ABI, generics,
/// where clause, variadic) in the owner's pinned diagnostic order.
pub fn validate_head(sig: &Signature, rules: &HeadRules) -> Result<()> {
    let owner = rules.owner;
    let check_variadic = |sig: &Signature| -> Result<()> {
        if let Some(variadic) = &sig.variadic {
            return Err(unsupported(
                variadic,
                &format!("{owner} cannot be variadic"),
            ));
        }
        Ok(())
    };
    if rules.variadic_first {
        check_variadic(sig)?;
    }
    if let syn::Safety::Unsafe(unsafety) = &sig.safety {
        return Err(unsupported(unsafety, &format!("{owner} cannot be unsafe")));
    }
    if rules.check_const
        && let Some(constness) = &sig.constness
    {
        return Err(unsupported(
            constness,
            &format!("{owner} cannot be const functions"),
        ));
    }
    if matches!(rules.abi, AbiCheck::BeforeGenerics)
        && let Some(abi) = &sig.abi
    {
        return Err(unsupported(
            abi,
            &format!("{owner} cannot declare an explicit ABI"),
        ));
    }
    if rules.check_generics && !sig.generics.params.is_empty() {
        return Err(unsupported(
            &sig.generics,
            &format!("{owner} cannot declare generic parameters"),
        ));
    }
    if let Some(clause) = &sig.generics.where_clause {
        return Err(unsupported(
            clause,
            &format!("{owner} cannot have a where clause"),
        ));
    }
    if !rules.variadic_first {
        check_variadic(sig)?;
    }
    if matches!(rules.abi, AbiCheck::AfterVariadic)
        && let Some(abi) = &sig.abi
    {
        return Err(unsupported(
            abi,
            &format!("{owner} cannot declare an explicit ABI"),
        ));
    }
    Ok(())
}

/// Unpacks one typed parameter, rejecting receivers, destructuring,
/// and by-ref/subpattern bindings with the owner's messages.
pub fn typed_param<'a>(
    input: &'a FnArg,
    self_message: &str,
    destructure_message: &str,
    by_ref_message: &str,
) -> Result<(&'a syn::PatType, &'a syn::PatIdent)> {
    let FnArg::Typed(typed) = input else {
        return Err(unsupported(input, self_message));
    };
    let Pat::Ident(binding) = typed.pat.as_ref() else {
        return Err(unsupported(&typed.pat, destructure_message));
    };
    if binding.by_ref.is_some() || binding.subpat.is_some() {
        return Err(unsupported(&typed.pat, by_ref_message));
    }
    Ok((typed, binding))
}
