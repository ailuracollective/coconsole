//! Builder-style parser for attribute options.

use std::any::Any;
use std::collections::BTreeMap;

use coconsole_core::Builder;
use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::{Error, Expr, LitStr, Meta, Path, Result};

use crate::error::{MacroError, MacroResult};
use crate::kernel::diag::{bool_literal, string_literal, unsupported};
use crate::kernel::parse::parse_options;

fn duplicate(name: &'static str) -> String {
    format!("duplicate {name} option")
}

trait Store {
    fn store(
        &mut self,
        name: &'static str,
        out: &mut ParsedOptions,
        option: Meta,
        msg: &str,
        shape_msg: &str,
        duplicate_msg: &str,
    ) -> Result<()>;
}

struct TypedStore<T>(std::marker::PhantomData<T>);

impl<T> TypedStore<T> {
    fn new() -> Self {
        Self(std::marker::PhantomData)
    }
}

impl<T> Store for TypedStore<T>
where
    T: OptionType + 'static,
{
    fn store(
        &mut self,
        name: &'static str,
        out: &mut ParsedOptions,
        option: Meta,
        msg: &str,
        shape_msg: &str,
        duplicate_msg: &str,
    ) -> Result<()> {
        let Meta::NameValue(nv) = option else {
            return Err(unsupported(&option, shape_msg));
        };
        out.claim(name, &nv.path, duplicate_msg)?;
        let parsed = T::parse(nv.value, msg)?;
        out.insert(name, parsed);
        Ok(())
    }
}

type CustomHandler<'a> = dyn FnMut(Meta, &mut ParsedOptions) -> Result<()> + 'a;

enum SpecKind<'a> {
    Typed(Box<dyn Store + 'a>),
    Custom(Box<CustomHandler<'a>>),
}

struct Spec<'a> {
    name: &'static str,
    /// Custom type/malformed message; `None` falls back to the
    /// message configured via [`OptionsParser::malformed`].
    msg: Option<&'static str>,
    /// Custom duplicate message; `None` falls back to
    /// `duplicate <name> option`.
    duplicate_msg: Option<&'static str>,
    kind: SpecKind<'a>,
}

#[derive(Default)]
pub struct ParsedOptions {
    values: BTreeMap<&'static str, Box<dyn Any>>,
}

impl ParsedOptions {
    pub fn get<T: 'static>(&self, name: &str) -> Option<&T> {
        self.values.get(name)?.downcast_ref()
    }

    /// Claims `name`'s slot, rejecting a repeat at `path` with
    /// `duplicate_msg`. Stores claim before parsing, so a duplicate
    /// diagnostic precedes any value error.
    pub(crate) fn claim(&self, name: &str, path: &Path, duplicate_msg: &str) -> Result<()> {
        self.claim_span(name, path, duplicate_msg)
    }

    /// Like [`claim`](Self::claim), spanning the diagnostic at any
    /// node (custom handlers claim at the whole option).
    pub(crate) fn claim_span(
        &self,
        name: &str,
        span: &impl ToTokens,
        duplicate_msg: &str,
    ) -> Result<()> {
        if self.values.contains_key(name) {
            return Err(unsupported(span, duplicate_msg));
        }
        Ok(())
    }

    pub(crate) fn insert<T: 'static>(&mut self, name: &'static str, value: T) {
        self.values.insert(name, Box::new(value));
    }
}

pub trait OptionType: Sized {
    fn parse(value: Expr, malformed: &str) -> Result<Self>;
}

impl OptionType for bool {
    fn parse(value: Expr, malformed: &str) -> Result<Self> {
        Ok(bool_literal(&value, malformed)?.value)
    }
}

impl OptionType for LitStr {
    fn parse(value: Expr, malformed: &str) -> Result<Self> {
        string_literal(&value, malformed)
    }
}

impl OptionType for Path {
    fn parse(value: Expr, malformed: &str) -> Result<Self> {
        let Expr::Path(path) = value else {
            return Err(unsupported(&value, malformed));
        };
        Ok(path.path)
    }
}

/// One element parser for array options, stored as `Vec<Self::Item>`.
trait ArrayElement: Sized {
    type Item: 'static;

    fn parse_element(element: &Expr, entry_msg: &str) -> Result<Self::Item>;
}

impl ArrayElement for Path {
    type Item = Path;

    fn parse_element(element: &Expr, entry_msg: &str) -> Result<Path> {
        let Expr::Path(entry) = element else {
            return Err(unsupported(element, entry_msg));
        };
        let simple = entry.qself.is_none()
            && entry
                .path
                .segments
                .iter()
                .all(|segment| segment.arguments.is_empty());
        if !simple {
            return Err(unsupported(element, entry_msg));
        }
        Ok(entry.path.clone())
    }
}

impl ArrayElement for LitStr {
    type Item = LitStr;

    fn parse_element(element: &Expr, entry_msg: &str) -> Result<LitStr> {
        string_literal(element, entry_msg)
    }
}

/// Stores an array of `E` elements, reporting `array_msg` when the
/// value is not an array and `entry_msg` when an entry fails to parse.
struct ArrayStore<E: ArrayElement> {
    array_msg: &'static str,
    entry_msg: &'static str,
    element: std::marker::PhantomData<fn() -> E>,
}

impl<E: ArrayElement> ArrayStore<E> {
    fn new(array_msg: &'static str, entry_msg: &'static str) -> Self {
        Self {
            array_msg,
            entry_msg,
            element: std::marker::PhantomData,
        }
    }
}

impl<E: ArrayElement> Store for ArrayStore<E> {
    fn store(
        &mut self,
        name: &'static str,
        out: &mut ParsedOptions,
        option: Meta,
        _msg: &str,
        shape_msg: &str,
        duplicate_msg: &str,
    ) -> Result<()> {
        let Meta::NameValue(nv) = option else {
            return Err(unsupported(&option, shape_msg));
        };
        out.claim(name, &nv.path, duplicate_msg)?;
        let Expr::Array(array) = &nv.value else {
            return Err(unsupported(&nv.value, self.array_msg));
        };
        let mut items = Vec::with_capacity(array.elems.len());
        for element in &array.elems {
            items.push(E::parse_element(element, self.entry_msg)?);
        }
        out.insert(name, items);
        Ok(())
    }
}

/// Stores a bare flag (`name`, `name = true`, `name = false`) as `bool`.
struct FlagStore;

impl Store for FlagStore {
    fn store(
        &mut self,
        name: &'static str,
        out: &mut ParsedOptions,
        option: Meta,
        msg: &str,
        _shape_msg: &str,
        duplicate_msg: &str,
    ) -> Result<()> {
        out.claim(name, option.path(), duplicate_msg)?;
        let value = match option {
            Meta::Path(_) => true,
            Meta::NameValue(nv) => bool_literal(&nv.value, msg)?.value,
            Meta::List(list) => return Err(unsupported(&list.path, msg)),
        };
        out.insert(name, value);
        Ok(())
    }
}

pub struct OptionsParser<'a> {
    specs: Vec<Spec<'a>>,
    /// Message for options with no registered spec; `None` falls
    /// back to the message configured via [`Self::malformed`].
    unknown_msg: Option<&'static str>,
    /// Message for typed options written without `= value`;
    /// `None` falls back to the option's own message.
    shape_msg: Option<&'static str>,
    args: TokenStream,
    malformed: Option<String>,
}

impl<'a> OptionsParser<'a> {
    pub fn new() -> Self {
        Self {
            specs: Vec::new(),
            unknown_msg: None,
            shape_msg: None,
            args: TokenStream::new(),
            malformed: None,
        }
    }

    /// Sets the token stream [`build`](Self::build) parses.
    pub fn args(mut self, args: TokenStream) -> Self {
        self.args = args;
        self
    }

    /// Sets the message reported for malformed token streams by
    /// [`build`](Self::build); unknown options report it too unless
    /// fixed with [`unknown_msg`](Self::unknown_msg).
    pub fn malformed(mut self, msg: &str) -> Self {
        self.malformed = Some(msg.to_owned());
        self
    }

    /// Fixes the message reported for unknown options, independently
    /// of the `malformed` default used for token-stream parse errors.
    /// The diagnostic spans the unknown option's path.
    pub fn unknown_msg(mut self, msg: &'static str) -> Self {
        self.unknown_msg = Some(msg);
        self
    }

    /// Fixes the message reported when a typed option is written
    /// without `= value` (for example a bare `#[macro(name)]`), for
    /// all typed specs registered on this parser.
    pub fn shape_msg(mut self, msg: &'static str) -> Self {
        self.shape_msg = Some(msg);
        self
    }

    /// Registers an option by native Rust type, fixing a custom
    /// message for type/shape errors and for repeated occurrences
    /// of this option.
    ///
    /// ```ignore
    /// OptionsParser::new()
    ///     .opt_with::<u32>("count", "count must be a u32", "duplicate count option")
    ///     .parse(args, "malformed options")?;
    /// ```
    pub fn opt_with<T: OptionType + 'static>(
        mut self,
        name: &'static str,
        msg: &'static str,
        duplicate_msg: &'static str,
    ) -> Self {
        self.specs.push(Spec {
            name,
            msg: Some(msg),
            duplicate_msg: Some(duplicate_msg),
            kind: SpecKind::Typed(Box::new(TypedStore::<T>::new())),
        });
        self
    }

    /// Registers an option holding an array of simple module paths
    /// (`[crate::foo, bar]`), stored as `Vec<Path>` (read with
    /// `get::<Vec<Path>>`). A non-array value reports `array_msg`;
    /// a non-path or non-simple entry reports `entry_msg`; a repeat
    /// reports `duplicate_msg`.
    pub fn opt_paths(
        mut self,
        name: &'static str,
        array_msg: &'static str,
        entry_msg: &'static str,
        duplicate_msg: &'static str,
    ) -> Self {
        self.specs.push(Spec {
            name,
            msg: Some(array_msg),
            duplicate_msg: Some(duplicate_msg),
            kind: SpecKind::Typed(Box::new(ArrayStore::<Path>::new(array_msg, entry_msg))),
        });
        self
    }

    /// Registers an option holding an array of string literals
    /// (`["a", "b"]`), stored as `Vec<LitStr>` (read with
    /// `get::<Vec<LitStr>>`). A non-array value reports `array_msg`;
    /// a non-string entry reports `entry_msg`; a repeat reports
    /// `duplicate_msg`.
    pub fn opt_strings(
        mut self,
        name: &'static str,
        array_msg: &'static str,
        entry_msg: &'static str,
        duplicate_msg: &'static str,
    ) -> Self {
        self.specs.push(Spec {
            name,
            msg: Some(array_msg),
            duplicate_msg: Some(duplicate_msg),
            kind: SpecKind::Typed(Box::new(ArrayStore::<LitStr>::new(array_msg, entry_msg))),
        });
        self
    }

    /// Registers a boolean flag option spelled bare (`name`), as
    /// `name = true`, or as `name = false`, stored as `bool` (read
    /// with `get::<bool>`; absent reads as `None`). A list-shaped
    /// use or a non-boolean value reports `msg` at the value (at the
    /// path for a list); a repeat reports `duplicate_msg`.
    pub fn opt_flag(
        mut self,
        name: &'static str,
        msg: &'static str,
        duplicate_msg: &'static str,
    ) -> Self {
        self.specs.push(Spec {
            name,
            msg: Some(msg),
            duplicate_msg: Some(duplicate_msg),
            kind: SpecKind::Typed(Box::new(FlagStore)),
        });
        self
    }

    /// Register a custom handler for complex option shapes. Handler
    /// errors are reported as returned.
    pub fn on<F>(mut self, name: &'static str, handler: F) -> Self
    where
        F: FnMut(Meta, &mut ParsedOptions) -> Result<()> + 'a,
    {
        self.specs.push(Spec {
            name,
            msg: None,
            duplicate_msg: None,
            kind: SpecKind::Custom(Box::new(handler)),
        });
        self
    }

    /// Parses the configured [`args`](Self::args). The message for
    /// malformed token streams is the one configured via
    /// [`malformed`](Self::malformed) (default `"malformed
    /// options"`); unknown options report it too unless fixed with
    /// [`Self::unknown_msg`]. Typed options registered with
    /// [`Self::opt_with`] report their own message instead.
    pub fn build(mut self) -> MacroResult<ParsedOptions> {
        let malformed = self.malformed.as_deref().unwrap_or("malformed options");
        let args = std::mem::take(&mut self.args);
        let options = parse_options(args).map_err(|error| Error::new(error.span(), malformed))?;
        let mut out = ParsedOptions::default();
        for option in options {
            let option_path = option.path().clone();
            let Some(spec) = self.specs.iter_mut().find(|s| option_path.is_ident(s.name)) else {
                let unknown = self.unknown_msg.unwrap_or(malformed);
                return Err(unsupported(&option_path, unknown).into());
            };
            let name = spec.name;
            let custom_msg = spec.msg;
            let msg = custom_msg.unwrap_or(malformed);
            let duplicate_owned;
            let duplicate_msg = match spec.duplicate_msg {
                Some(custom) => custom,
                None => {
                    duplicate_owned = duplicate(name);
                    &duplicate_owned
                }
            };
            match &mut spec.kind {
                SpecKind::Typed(store) => {
                    let shape = self.shape_msg.unwrap_or(msg);
                    store.store(name, &mut out, option, msg, shape, duplicate_msg)?;
                }
                SpecKind::Custom(handler) => {
                    handler(option, &mut out)?;
                }
            }
        }
        Ok(out)
    }

    /// Parses `args` with the `malformed` message: the one-shot
    /// form of [`args`](Self::args) + [`malformed`](Self::malformed)
    /// + [`build`](Self::build).
    pub fn parse(self, args: TokenStream, malformed: &str) -> MacroResult<ParsedOptions> {
        self.args(args).malformed(malformed).build()
    }
}

impl<'a> Builder for OptionsParser<'a> {
    type Output = ParsedOptions;
    type Error = MacroError;

    fn build(self) -> std::result::Result<Self::Output, Self::Error> {
        OptionsParser::build(self)
    }
}

impl Default for OptionsParser<'_> {
    fn default() -> Self {
        Self::new()
    }
}
