//! Generic base companion-module builder for generated macro
//! components, expanded with each component's specific case.
//!
//! Every generated companion shares the same scaffolding: the
//! item's visibility, its forwarded `cfg` gates, and a gated
//! `mod <name>`. Components supply only what differs — tokens
//! emitted before the module (`.prelude`, used for the hidden
//! service descriptor constant), the module body (`.mod_body`:
//! descriptor constant, re-exports and keys, or a middleware
//! `invoke`), and optionally a hidden `Declaration` struct with
//! its inherent impl (`.declaration`, used by commands and hooks).

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, Visibility};

/// Builds one generated companion module (plus its gated prelude
/// and declaration impl when requested).
pub struct Companion {
    vis: Visibility,
    name: Ident,
    gates: Vec<TokenStream>,
    prelude: TokenStream,
    mod_body: TokenStream,
    declaration_body: Option<TokenStream>,
}

impl Companion {
    /// Starts a companion for `mod <name>` with visibility `vis`,
    /// gated by `gates` (the item's forwarded conditional
    /// attributes).
    pub fn new(vis: Visibility, name: Ident, gates: Vec<TokenStream>) -> Self {
        Self {
            vis,
            name,
            gates,
            prelude: TokenStream::new(),
            mod_body: TokenStream::new(),
            declaration_body: None,
        }
    }

    /// Tokens emitted, gated, before the module (for example the
    /// hidden service descriptor constant that the module
    /// re-exports as `SERVICE`).
    pub fn prelude(mut self, prelude: TokenStream) -> Self {
        self.prelude = prelude;
        self
    }

    /// Tokens emitted inside `mod <name>`.
    pub fn mod_body(mut self, body: TokenStream) -> Self {
        self.mod_body = body;
        self
    }

    /// Adds the hidden `Declaration` struct inside the module and
    /// a gated inherent impl with `body` after it. Used by the
    /// descriptor consts whose adapters hang off `Declaration`
    /// (commands and hooks).
    pub fn declaration(mut self, body: TokenStream) -> Self {
        self.declaration_body = Some(body);
        self
    }

    /// Expands the gated prelude (when present), the gated module,
    /// and the gated declaration impl (when requested).
    pub fn expand(self) -> TokenStream {
        let vis = &self.vis;
        let name = &self.name;
        let gates = &self.gates;
        let prelude = if self.prelude.is_empty() {
            TokenStream::new()
        } else {
            let prelude = &self.prelude;
            quote! {
                #(#gates)*
                #prelude
            }
        };
        let declaration_struct = if self.declaration_body.is_some() {
            quote! {
                #[doc(hidden)]
                pub struct Declaration {
                    _private: (),
                }
            }
        } else {
            TokenStream::new()
        };
        let declaration_impl = match &self.declaration_body {
            Some(body) => quote! {
                #(#gates)*
                impl #name::Declaration {
                    #body
                }
            },
            None => TokenStream::new(),
        };
        let mod_body = &self.mod_body;
        quote! {
            #prelude

            #(#gates)*
            #vis mod #name {
                #mod_body

                #declaration_struct
            }

            #declaration_impl
        }
    }
}
