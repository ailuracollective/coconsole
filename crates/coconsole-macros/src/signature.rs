//! Classifies syntax without resolving Rust types or building adapters.

use syn::{Attribute, FnArg, Ident, Pat, Result, ReturnType, Signature, Type};

use crate::support::{ungroup, unsupported};
use crate::validate::Validators;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Sync,
    Async,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Positional,
    Flag,
    Grouped,
    Planned,
    Globals,
    Cancellation,
    Injected,
}

pub(crate) struct Parameter<'a> {
    pub(crate) name: &'a Ident,
    pub(crate) ty: &'a Type,
    pub(crate) source: Source,
    /// The marker arguments preserved for the feature that owns their grammar.
    pub(crate) marker: Option<&'a Attribute>,
    /// Validators declared via `#[validate(...)]` (empty when absent).
    pub(crate) validators: Validators,
    /// Whether `#[secret]` classifies this input as secret.
    pub(crate) secret: bool,
}

pub(crate) enum Return<'a> {
    ImplicitUnit,
    /// The declared type preserved unchanged, with its identity resolved and
    /// compatibility checked by Rust, including aliases and relative paths.
    Declared(&'a Type),
}

pub(crate) struct Analysis<'a> {
    pub(crate) mode: Mode,
    pub(crate) parameters: Vec<Parameter<'a>>,
    pub(crate) output: Return<'a>,
}

/// Where the explicit-ABI diagnostic sits in an owner's check order.
#[derive(Clone, Copy)]
pub(crate) enum AbiCheck {
    BeforeGenerics,
    AfterVariadic,
}

/// Ordering/shape rules for one owner's signature-head validation.
pub(crate) struct HeadRules {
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

/// Validates the signature head (safety, constness, ABI, generics,
/// where clause, variadic) in the owner's pinned diagnostic order.
pub(crate) fn validate_head(sig: &Signature, rules: &HeadRules) -> Result<()> {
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
pub(crate) fn named_typed_param<'a>(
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

/// Classifies a handler signature by syntax only; no type resolution.
pub(crate) fn analyze(signature: &Signature) -> Result<Analysis<'_>> {
    validate_head(
        signature,
        &HeadRules {
            owner: "command handlers",
            variadic_first: false,
            check_const: false,
            abi: AbiCheck::AfterVariadic,
            check_generics: true,
        },
    )?;

    let parameters: Vec<_> = signature
        .inputs
        .iter()
        .map(parameter)
        .collect::<Result<_>>()?;
    for (source, message) in [
        (Source::Globals, "declare only one #[globals] parameter"),
        (
            Source::Cancellation,
            "declare only one #[cancellation] parameter",
        ),
        (Source::Planned, "declare only one #[planned] parameter"),
    ] {
        if let Some(repeated) = parameters
            .iter()
            .filter(|parameter| parameter.source == source)
            .nth(1)
        {
            return Err(unsupported(
                repeated.marker.expect("repeated marker"),
                message,
            ));
        }
    }
    let output = match &signature.output {
        ReturnType::Default => Return::ImplicitUnit,
        ReturnType::Type(_, ty) => {
            require_explicit_type(ty)?;
            Return::Declared(ty)
        }
    };

    Ok(Analysis {
        mode: if signature.asyncness.is_some() {
            Mode::Async
        } else {
            Mode::Sync
        },
        parameters,
        output,
    })
}

fn parameter(input: &FnArg) -> Result<Parameter<'_>> {
    let (input, name) = named_typed_param(
        input,
        "command handlers cannot take a self receiver",
        "use a named command parameter without destructuring",
        "use a plain or mutable parameter name",
    )?;

    if let Some(attr) = input
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"))
    {
        return Err(unsupported(
            attr,
            "conditional command parameters are not supported",
        ));
    }

    crate::support::reject_foreign_param_markers(
        &input.attrs,
        &[
            "positional",
            "option",
            "args",
            "planned",
            "globals",
            "cancellation",
            "validate",
            "secret",
        ],
        "command handlers",
    )?;
    let (source, marker) = input_marker(&input.attrs, "command parameter")?;

    require_explicit_type(&input.ty)?;
    if let (Source::Globals, Some(marker)) = (&source, marker)
        && !matches!(marker.meta, syn::Meta::Path(_))
    {
        return Err(unsupported(
            marker,
            "use bare #[globals] for the application flag group",
        ));
    }
    if let (Source::Cancellation, Some(marker)) = (&source, marker)
        && !matches!(marker.meta, syn::Meta::Path(_))
    {
        return Err(unsupported(
            marker,
            "use bare #[cancellation] for the invocation cancellation token",
        ));
    }
    if source == Source::Cancellation && !is_cancellation_token_type(&input.ty) {
        return Err(unsupported(
            &input.ty,
            "the #[cancellation] parameter must be a CancellationToken",
        ));
    }
    if source == Source::Planned {
        if let Some(marker) = marker
            && !matches!(marker.meta, syn::Meta::Path(_))
        {
            return Err(unsupported(
                marker,
                "use bare #[planned] for the standard authorization inputs",
            ));
        }
        if !is_authorization_type(&input.ty) {
            return Err(unsupported(
                &input.ty,
                "the #[planned] parameter must be an Authorization",
            ));
        }
    }
    let validators = if matches!(source, Source::Positional | Source::Flag) {
        crate::validate::parse_validate_attribute(&input.attrs, &input.ty)?
    } else if let Some(attr) = input
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("validate"))
    {
        return Err(unsupported(
            attr,
            "#[validate(...)] requires an #[positional] or #[option] input; \
             declare it on Args struct fields for grouped inputs",
        ));
    } else {
        Validators::new()
    };
    if matches!(ungroup(&input.ty), Type::Reference(_)) {
        return Err(unsupported(
            &input.ty,
            "borrowed command parameters are unsupported; use an owned input or service type",
        ));
    }
    let secret = parse_secret_attribute(&input.attrs, &source, "command parameter")?;

    Ok(Parameter {
        name: &name.ident,
        ty: &input.ty,
        source,
        marker,
        validators,
        secret,
    })
}

/// Parses the optional bare `#[secret]` classification for a CLI input.
///
/// It requires an `#[positional]` or `#[option]` source and takes no arguments.
pub(crate) fn parse_secret_attribute(
    attrs: &[Attribute],
    source: &Source,
    target: &str,
) -> Result<bool> {
    let mut secret = false;
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("secret")) {
        if !matches!(attr.meta, syn::Meta::Path(_)) {
            return Err(unsupported(attr, "use bare #[secret]"));
        }
        if secret {
            return Err(unsupported(attr, "declare #[secret] once"));
        }
        if !matches!(source, Source::Positional | Source::Flag) {
            return Err(unsupported(
                attr,
                &format!("#[secret] requires an #[positional] or #[option] input on this {target}"),
            ));
        }
        secret = true;
    }
    Ok(secret)
}

/// A parameter marker consumed by expansion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InputMarker {
    /// `#[positional]`: a positional CLI input.
    Positional,
    /// `#[option]`: an option CLI input.
    Option,
    /// `#[args]`: a grouped CLI input.
    Args,
    /// `#[planned]`: the standard authorization inputs.
    Planned,
    /// `#[globals]`: the application-wide options group.
    Globals,
    /// `#[cancellation]`: the invocation cancellation token.
    Cancellation,
}

impl InputMarker {
    /// The marker named by `path`'s final segment, if any.
    pub(crate) fn from_path(path: &syn::Path) -> Option<Self> {
        match path.segments.last()?.ident.to_string().as_str() {
            "positional" => Some(Self::Positional),
            "option" => Some(Self::Option),
            "args" => Some(Self::Args),
            "planned" => Some(Self::Planned),
            "globals" => Some(Self::Globals),
            "cancellation" => Some(Self::Cancellation),
            _ => None,
        }
    }

    /// The marker only when `path` is exactly one bare identifier.
    pub(crate) fn from_ident_path(path: &syn::Path) -> Option<Self> {
        path.get_ident().and_then(|_| Self::from_path(path))
    }

    /// Whether this marker carries a command input (every marker but the
    /// invocation cancellation).
    pub(crate) fn is_command_input(self) -> bool {
        !matches!(self, Self::Cancellation)
    }
}

/// Maps a parameter's marker attribute to its source (`Injected` when unmarked); rejects multiple markers.
pub(crate) fn input_marker<'a>(
    attrs: &'a [Attribute],
    target: &str,
) -> Result<(Source, Option<&'a Attribute>)> {
    let mut source = Source::Injected;
    let mut marker = None;
    for attr in attrs {
        let path = attr.path();
        let next = match InputMarker::from_ident_path(path) {
            Some(InputMarker::Positional) => Source::Positional,
            Some(InputMarker::Option) => Source::Flag,
            Some(InputMarker::Args) => Source::Grouped,
            Some(InputMarker::Planned) => Source::Planned,
            Some(InputMarker::Globals) => Source::Globals,
            Some(InputMarker::Cancellation) => Source::Cancellation,
            None => continue,
        };
        if marker.is_some() {
            return Err(unsupported(
                attr,
                &format!("use only one input marker per {target}"),
            ));
        }
        source = next;
        marker = Some(attr);
    }

    Ok((source, marker))
}

/// Returns whether the declared type names `CancellationToken` as its final
/// path segment. Aliases are not resolved: the marker contract is that the
/// parameter is written with the token type itself (in any qualified
/// spelling), so a same-named user service cannot be mistaken for the
/// invocation token.
pub(crate) fn is_cancellation_token_type(ty: &Type) -> bool {
    final_segment_is(ty, "CancellationToken")
}

/// Returns whether the declared type names `CancellationObserver` as its
/// final path segment. Hook `#[cancellation]` parameters receive this
/// read-only view; handlers keep `CancellationToken`.
pub(crate) fn is_cancellation_observer_type(ty: &Type) -> bool {
    final_segment_is(ty, "CancellationObserver")
}

/// Returns whether the declared type names `Authorization` as its final path
/// segment. Like the cancellation token, aliases are not resolved: the
/// `#[planned]` contract is written with the type itself.
pub(crate) fn is_authorization_type(ty: &Type) -> bool {
    final_segment_is(ty, "Authorization")
}

/// Returns whether the declared type names `ExecutionContext` as its final
/// path segment; the `#[context]` hook parameter is written with the type
/// itself, not an alias.
pub(crate) fn is_execution_context_type(ty: &Type) -> bool {
    final_segment_is(ty, "ExecutionContext")
}

pub(crate) fn final_segment_is(ty: &Type, expected: &str) -> bool {
    let Type::Path(type_path) = ungroup(ty) else {
        return false;
    };
    type_path.qself.is_none()
        && type_path
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == expected)
}

/// Command-owned wording over the shared deep explicit-type check.
///
/// The check recurses into nested types (generic arguments, associated
/// type bindings, tuples, arrays, references, pointers, function
/// pointers and trait objects): opaque `impl Trait`, inferred `_` and
/// macro-generated types are rejected at any depth, consistently with
/// service constructors, lifecycle hooks and `#[derive(Args)]` fields.
pub(crate) fn require_explicit_type(ty: &Type) -> Result<()> {
    crate::type_check::require_explicit_type(
        ty,
        "command signatures need an explicit type; opaque, inferred and macro types are unsupported",
    )
}

#[cfg(test)]
mod tests {
    use quote::ToTokens as _;
    use syn::{Attribute, ItemFn, Signature};

    use super::{
        Analysis, Mode, Return, Source, analyze, input_marker, is_cancellation_token_type,
        require_explicit_type,
    };

    fn signature(source: &str) -> Signature {
        syn::parse_str::<ItemFn>(source).expect("fixture fn").sig
    }

    fn with_analysis<R>(source: &str, check: impl FnOnce(&Analysis<'_>) -> R) -> R {
        let signature = signature(source);
        let analysis = analyze(&signature).expect("analysis");
        check(&analysis)
    }

    fn analyze_err(source: &str) -> String {
        match analyze(&signature(source)) {
            Ok(_) => panic!("expected rejection for {source}"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn modes_outputs_and_sources() {
        with_analysis(
            "fn handler(#[positional] count: u32, #[option] verbose: bool, config: Config, #[globals] globals: FlagGroup, #[cancellation] token: CancellationToken) -> u32 {}",
            |analysis| {
                assert_eq!(analysis.mode, Mode::Sync);
                let sources: Vec<String> = analysis
                    .parameters
                    .iter()
                    .map(|parameter| format!("{:?}", parameter.source))
                    .collect();
                assert_eq!(
                    sources,
                    ["Positional", "Flag", "Injected", "Globals", "Cancellation"]
                );
                let names: Vec<String> = analysis
                    .parameters
                    .iter()
                    .map(|parameter| parameter.name.to_string())
                    .collect();
                assert_eq!(names, ["count", "verbose", "config", "globals", "token"]);
                match &analysis.output {
                    Return::Declared(ty) => {
                        assert_eq!(ty.to_token_stream().to_string(), "u32")
                    }
                    Return::ImplicitUnit => panic!("expected a declared return"),
                }
            },
        );

        with_analysis("async fn handler() {}", |analysis| {
            assert_eq!(analysis.mode, Mode::Async);
            assert!(matches!(analysis.output, Return::ImplicitUnit));
            assert!(analysis.parameters.is_empty());
        });
    }

    #[test]
    fn analyze_rejects_unsupported_shapes() {
        let cases: &[(&str, &str)] = &[
            (
                "unsafe fn handler() {}",
                "command handlers cannot be unsafe",
            ),
            (
                "fn handler<T>() {}",
                "command handlers cannot declare generic parameters",
            ),
            (
                "fn handler() where u32: Sized {}",
                "command handlers cannot have a where clause",
            ),
            (
                "fn handler((a, b): (u32, u32)) {}",
                "use a named command parameter without destructuring",
            ),
            (
                "fn handler(ref a: u32) {}",
                "use a plain or mutable parameter name",
            ),
            (
                "fn handler(#[positional] #[option] a: u32) {}",
                "use only one input marker per command parameter",
            ),
            (
                "fn handler(#[globals] a: A, #[globals] b: B) {}",
                "declare only one #[globals] parameter",
            ),
            (
                "fn handler(#[cancellation] a: CancellationToken, #[cancellation] b: CancellationToken) {}",
                "declare only one #[cancellation] parameter",
            ),
            (
                "fn handler(#[cancellation] token: u32) {}",
                "the #[cancellation] parameter must be a CancellationToken",
            ),
            (
                "fn handler(#[cancellation(x)] token: CancellationToken) {}",
                "use bare #[cancellation] for the invocation cancellation token",
            ),
            (
                "fn handler(#[globals(x)] globals: FlagGroup) {}",
                "use bare #[globals] for the application flag group",
            ),
            (
                "fn handler(a: &u32) {}",
                "borrowed command parameters are unsupported; use an owned input or service type",
            ),
            (
                "fn handler(a: impl Sized) {}",
                "command signatures need an explicit type; opaque, inferred and macro types are unsupported",
            ),
            (
                "fn handler() -> impl Sized {}",
                "command signatures need an explicit type; opaque, inferred and macro types are unsupported",
            ),
        ];
        for (source, expected) in cases {
            let err = analyze_err(source);
            assert!(err.contains(expected), "{source}: {err}");
        }
    }

    #[test]
    fn validate_head_orders_diagnostics_per_owner() {
        use super::{AbiCheck, HeadRules, validate_head};

        let command_rules = HeadRules {
            owner: "command handlers",
            variadic_first: false,
            check_const: false,
            abi: AbiCheck::AfterVariadic,
            check_generics: true,
        };
        // Unsafe precedes generics for command handlers.
        let err = validate_head(&signature("unsafe fn handler<T>() {}"), &command_rules)
            .expect_err("unsafe first");
        assert_eq!(err.to_string(), "command handlers cannot be unsafe");

        let service_rules = HeadRules {
            owner: "service constructors",
            variadic_first: false,
            check_const: false,
            abi: AbiCheck::AfterVariadic,
            check_generics: true,
        };
        // Generics precede the ABI check for services.
        let err = validate_head(&signature("extern \"C\" fn make<T>() {}"), &service_rules)
            .expect_err("generics first");
        assert_eq!(
            err.to_string(),
            "service constructors cannot declare generic parameters"
        );

        let hook_rules = HeadRules {
            owner: "lifecycle hooks",
            variadic_first: true,
            check_const: true,
            abi: AbiCheck::BeforeGenerics,
            check_generics: true,
        };
        // Unsafe precedes ABI for hooks; const precedes ABI too.
        let err = validate_head(&signature("unsafe extern \"C\" fn hook() {}"), &hook_rules)
            .expect_err("unsafe first");
        assert_eq!(err.to_string(), "lifecycle hooks cannot be unsafe");
        let err = validate_head(&signature("const extern \"C\" fn hook() {}"), &hook_rules)
            .expect_err("const first");
        assert_eq!(err.to_string(), "lifecycle hooks cannot be const functions");
    }

    #[test]
    fn input_marker_defaults_to_injected() {
        let function: ItemFn =
            syn::parse_str("fn handler(#[doc = \"note\"] a: u32) {}").expect("fixture fn");
        let syn::FnArg::Typed(typed) = &function.sig.inputs[0] else {
            panic!("typed parameter");
        };
        let (source, marker) = input_marker(&typed.attrs, "thing").expect("marker");
        assert_eq!(source, Source::Injected);
        assert!(marker.is_none());

        let attrs: &[Attribute] = &[];
        let (source, marker) = input_marker(attrs, "thing").expect("marker");
        assert_eq!(source, Source::Injected);
        assert!(marker.is_none());
    }

    #[test]
    fn cancellation_token_type_uses_final_segment_only() {
        for source in [
            "CancellationToken",
            "crate::CancellationToken",
            "(CancellationToken)",
        ] {
            let ty: syn::Type = syn::parse_str(source).expect("fixture type");
            assert!(is_cancellation_token_type(&ty), "{source}");
        }
        for source in ["u32", "Vec<CancellationToken>", "MyCancellationToken"] {
            let ty: syn::Type = syn::parse_str(source).expect("fixture type");
            assert!(!is_cancellation_token_type(&ty), "{source}");
        }
    }

    #[test]
    fn explicit_check_rejects_nested_opaque_types() {
        for source in ["Vec<impl Sized>", "(u32, impl Sized)", "Option<fn() -> _>"] {
            let ty: syn::Type = syn::parse_str(source).expect("fixture type");
            require_explicit_type(&ty).expect_err("nested opaque type");
        }
        for source in ["u32", "Vec<u32>", "(bool)"] {
            let ty: syn::Type = syn::parse_str(source).expect("fixture type");
            assert!(require_explicit_type(&ty).is_ok(), "{source}");
        }
        for source in ["impl Sized", "_"] {
            let ty: syn::Type = syn::parse_str(source).expect("fixture type");
            let err = require_explicit_type(&ty).expect_err("opaque type");
            assert!(
                err.to_string().contains("need an explicit type"),
                "{source}"
            );
        }
    }
}
