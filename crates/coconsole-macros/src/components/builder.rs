//! Base builder for fn-shaped component expansions.
//!
//! Every fn-shaped component (`command`, `service`, `hook`,
//! `middleware`, `cli`) shares this scaffolding: resolve the facade
//! crate path, reject combined or duplicate declarative activations
//! and foreign parameter markers, capture the forwarded `cfg`
//! gates before markers are stripped, and assemble the preserved
//! function plus any extra items plus the companion module. Each
//! component supplies its own activation lists and tokens through
//! its specific builder (`CommandBuilder`, `ServiceBuilder`, ...),
//! which embeds this base and delegates the final assembly to it.
//!
//! Implements the builder contract from `coconsole-core`
//! ([`Builder`]): configuration steps are fluent and consume
//! `self`, and [`build`](BaseBuilder::build) produces the expansion.

use coconsole_core::Builder;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{ItemFn, Path, Result};

use crate::domain::support;
use crate::domain::support::Companion;
use crate::error::{MacroError, MacroResult};

/// The shared expansion builder: owns the function being expanded
/// and accumulates the tokens [`build`](Self::build) assembles
/// around it.
pub(crate) struct BaseBuilder {
    function: ItemFn,
    facade: Path,
    gates: Vec<TokenStream>,
    prelude: TokenStream,
    mod_body: TokenStream,
    declaration: Option<TokenStream>,
    middle: TokenStream,
}

impl BaseBuilder {
    /// Starts a builder for `function`, resolving the facade crate
    /// path from its identifier span. Component-specific activation
    /// checks are the specific builder's constructor's job.
    pub(crate) fn new(function: ItemFn) -> MacroResult<Self> {
        let facade = support::facade_path(function.sig.ident.span())?;
        Ok(Self {
            function,
            facade,
            gates: Vec::new(),
            prelude: TokenStream::new(),
            mod_body: TokenStream::new(),
            declaration: None,
            middle: TokenStream::new(),
        })
    }

    /// The function being expanded.
    pub fn function(&self) -> &ItemFn {
        &self.function
    }

    /// The function being expanded, for marker stripping and other
    /// in-place preparation of the preserved item.
    pub fn function_mut(&mut self) -> &mut ItemFn {
        &mut self.function
    }

    /// The facade crate path every generated token hangs off.
    pub fn facade(&self) -> &Path {
        &self.facade
    }

    /// The gates captured so far by [`gates`](Self::gates).
    pub fn gate_tokens(&self) -> &[TokenStream] {
        &self.gates
    }

    /// Rejects any of `names` activating on the function (a second
    /// declarative attribute of the same kind), spanning the
    /// offending attribute.
    pub fn forbid(&self, names: &[&str], message: &str) -> Result<()> {
        support::forbid_activation(&self.function.attrs, names, &self.facade, message)
    }

    /// Rejects a foreign declarative attribute beside the
    /// `allowed` activations.
    pub fn forbid_foreign(&self, allowed: &[&str], message: &str) -> Result<()> {
        if let Some(attr) = support::foreign_activation(&self.function.attrs, allowed, &self.facade)
        {
            return Err(support::unsupported(attr, message));
        }
        Ok(())
    }

    /// Rejects foreign parameter markers on the function's inputs,
    /// beside the `allowed` ones, for diagnostics owned by `owner`.
    pub fn reject_foreign_inputs(&self, allowed: &[&str], owner: &str) -> Result<()> {
        support::reject_foreign_inputs(&self.function.sig.inputs, allowed, owner)
    }

    /// Captures the forwarded `cfg`/`cfg_attr` gates from the
    /// function's attributes. Call before marker stripping, which
    /// consumes them.
    pub fn gates(mut self) -> MacroResult<Self> {
        self.gates = support::conditional_attrs(&self.function.attrs)?;
        Ok(self)
    }

    /// Tokens emitted, gated, before the companion module.
    pub fn prelude(mut self, tokens: TokenStream) -> Self {
        self.prelude = tokens;
        self
    }

    /// Tokens emitted inside the companion module.
    pub fn mod_body(mut self, tokens: TokenStream) -> Self {
        self.mod_body = tokens;
        self
    }

    /// Adds the hidden `Declaration` struct and its gated inherent
    /// impl with `tokens`.
    pub fn declaration(mut self, tokens: TokenStream) -> Self {
        self.declaration = Some(tokens);
        self
    }

    /// Items emitted between the preserved function and the
    /// companion module (invoker wrappers, key constants).
    pub fn middle(mut self, tokens: TokenStream) -> Self {
        self.middle = tokens;
        self
    }

    /// Builds the preserved function, the `middle` items, and the
    /// companion module (when any companion step was configured).
    pub fn build(self) -> TokenStream {
        let Self {
            function,
            gates,
            prelude,
            mod_body,
            declaration,
            middle,
            ..
        } = self;
        let companion = if prelude.is_empty() && mod_body.is_empty() && declaration.is_none() {
            TokenStream::new()
        } else {
            let mut companion =
                Companion::new(function.vis.clone(), function.sig.ident.clone(), gates);
            if !prelude.is_empty() {
                companion = companion.prelude(prelude);
            }
            if !mod_body.is_empty() {
                companion = companion.mod_body(mod_body);
            }
            if let Some(body) = declaration {
                companion = companion.declaration(body);
            }
            companion.expand()
        };
        quote! {
            #function

            #middle

            #companion
        }
    }
}

impl Builder for BaseBuilder {
    type Output = TokenStream;
    type Error = MacroError;

    fn build(self) -> std::result::Result<Self::Output, Self::Error> {
        Ok(BaseBuilder::build(self))
    }
}

/// Generates the delegation boilerplate every per-component builder
/// shares: the wrapper steps it lists (the fallible `gates` step
/// plus infallible token steps delegating to the base),
/// `Deref`/`DerefMut` to the base, the inherent `build` delegating
/// to it, and the `Builder` trait impl. Each component builder
/// keeps only its constructor.
macro_rules! delegate_builder {
    ($ty:ty, gates $(, $step:ident)*) => {
        impl $ty {
            pub fn gates(self) -> $crate::error::MacroResult<Self> {
                Ok(Self {
                    base: self.base.gates()?,
                })
            }
            $(
                pub fn $step(self, tokens: proc_macro2::TokenStream) -> Self {
                    Self {
                        base: self.base.$step(tokens),
                    }
                }
            )*
        }

        $crate::components::builder::delegate_builder!($ty);
    };
    ($ty:ty $(, $step:ident)*) => {
        impl $ty {
            $(
                pub fn $step(self, tokens: proc_macro2::TokenStream) -> Self {
                    Self {
                        base: self.base.$step(tokens),
                    }
                }
            )*
        }

        impl std::ops::Deref for $ty {
            type Target = $crate::components::BaseBuilder;

            fn deref(&self) -> &$crate::components::BaseBuilder {
                &self.base
            }
        }

        impl std::ops::DerefMut for $ty {
            fn deref_mut(&mut self) -> &mut $crate::components::BaseBuilder {
                &mut self.base
            }
        }

        impl $ty {
            pub fn build(self) -> proc_macro2::TokenStream {
                self.base.build()
            }
        }

        impl coconsole_core::Builder for $ty {
            type Output = proc_macro2::TokenStream;
            type Error = $crate::error::MacroError;

            fn build(self) -> std::result::Result<Self::Output, Self::Error> {
                Ok(<$ty>::build(self))
            }
        }
    };
}
pub(crate) use delegate_builder;

/// Generates the `Builder` trait impl for an options builder whose
/// inherent fallible `build` already returns `MacroResult<Output>`.
macro_rules! options_builder {
    ($ty:ty, $output:ty) => {
        impl coconsole_core::Builder for $ty {
            type Output = $output;
            type Error = $crate::error::MacroError;

            fn build(self) -> std::result::Result<Self::Output, Self::Error> {
                <$ty>::build(self)
            }
        }
    };
}
pub(crate) use options_builder;
