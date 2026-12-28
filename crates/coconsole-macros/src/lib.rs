//! Procedural macros used by the Coconsole declarative facade.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Item, parse_macro_input};

#[allow(dead_code, unused_imports)]
mod components;
#[allow(dead_code, unused_imports)]
mod domain;
#[allow(dead_code, unused_imports)]
mod error;
#[allow(dead_code, unused_imports)]
mod inputs;
#[allow(dead_code, unused_imports)]
mod kernel;
#[cfg(test)]
mod test_support;
#[allow(dead_code, unused_imports)]
mod validate;

pub(crate) use components::{cli, command, composition, derives, hook, middleware, service, test};

/// Generates a `CommandOutput` implementation for a custom output type.
///
/// The derive is unconditional: no cargo feature gates it, and the
/// same expansion is emitted in every feature combination. A
/// bare derive is text-only: `render_text` delegates to the type's
/// `std::fmt::Display` implementation, the `JSON_CAPABLE` constant is
/// `false`, and no serializer enters the dependency graph. Opt into
/// JSON capability with the `#[coconsole(json)]` helper attribute
/// (bare `json`, `json = true`, or the explicit text-only
/// `json = false`): the generated `render_json` then delegates to
/// the facade's internal serializer, which exists only under the
/// facade `json` feature, so a JSON-opted type compiled without that
/// feature fails loudly instead of silently degrading to text. The
/// type must also implement `serde::Serialize` (typically via a
/// serde derive beside this one); which fields serialize, and how
/// they are named or skipped, stay serde's grammar -- this derive
/// declares no field attributes. The derive also generates the
/// internal preservation implementation a handler return requires,
/// so a derived type is directly returnable from a handler with
/// no hand-written glue; a hand-written preservation
/// implementation beside this derive duplicates the generated one
/// and fails to compile.
///
/// The implementation references the facade trait by its resolved
/// `coconsole` path, so Cargo renames of the facade keep working.
#[proc_macro_derive(CommandOutput, attributes(coconsole))]
pub fn command_output(item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as syn::DeriveInput);
    derives::command_output::expand(item)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Derives `COMMAND_IDENTITY` and `PUBLIC_INPUTS` from annotated fields.
#[proc_macro_derive(Command, attributes(command, option, positional, args))]
pub fn derive_command(item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as syn::DeriveInput);
    derives::command::expand(item)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a command on a function.
/// `#[command(hooks = [module, ...])]` attaches lifecycle hook modules
/// declared with [`after`] or [`finally`] to this command only (`before`
/// hooks are not allowed on a single command: use [`middleware`] instead);
/// they compose with application-wide hooks in registration order
/// (application-wide first, then the listed command hooks). A duplicate
/// `(kind, name)` in that list is rejected when commands compose.
/// `#[positional]`/`#[option]` parameters may declare `#[validate(...)]`
/// (same grammar as `Config` fields): validation runs after
/// binding and before the handler, with failures as invalid
/// usage, generating calls through the facade's `validation`
/// re-export.
/// The original handler remains callable; register either generated companion
/// through the same `Commands::register` method. Unannotated parameters
/// resolve from the application's frozen registry (`Application::services`)
/// after CLI binding and before the handler runs; async handlers use the
/// async resolvers when polled.
///
/// To register from a parent module, keep the handler in its own module,
/// re-export the descriptor there (`pub use self::<handler>::COMMAND;`),
/// and register the re-export from the parent. The generated companion
/// follows the handler's visibility, so flag and output types keep their
/// natural visibility; no widening (such as `pub(crate)`) is required.
#[proc_macro_attribute]
pub fn command(args: TokenStream, item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as Item);
    let expanded = match item {
        Item::Fn(function) => command::expand(args.into(), function),
        other => Err(domain::support::unsupported(
            &other,
            "#[command] requires a handler function",
        )),
    };
    expanded
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Generates a `coconsole_config::Config` implementation for a typed
/// configuration struct with named fields 07.03.
///
/// Field attributes declare the metadata later substages consume:
/// `#[config(path = "db.host")]` sets the canonical dotted path
/// (the field name by default), `#[config(env = "NAME")]` sets the
/// exact environment name, `#[config(default = <expr>)]` declares a
/// per-property default expression. Validation lives in its
/// own orthogonal `#[validate(...)]` attribute:
/// `int(min = .., max = ..)` and `float(min = .., max = ..)`
/// bound numeric fields, `string(min_length = ..,
/// max_length = ..)` bounds text lengths (with `bytes_`,
/// `utf16_`, and `graphemes_` length-mode prefixes),
/// `collections(min_length = .., max_length = ..)` bounds
/// item counts (only validators compatible with the field
/// type are accepted at expansion; diagnostics list the
/// compatible ones), garde-native text rules `ascii`,
/// `alphanumeric`, `ip`, `contains`, `prefix`, and `suffix`
/// delegate to garde through the validation crate's entry
/// points, cross-type rules `required`, `matches`, and
/// `inner` cover presence, sibling equality, and per-element
/// checks, `function = <path>`
/// (repeatable) names `fn(&Field) -> Result<(), E>` validators,
/// and `custom = <expr>` (repeatable) evaluates custom
/// `Validator<Field>` implementations (structs or functions via
/// the shared contract), generating the comparisons from the
/// declaration with the fn/custom paths kept as escape hatches.
/// Applicability is compiler inference, not macro spelling:
/// numeric bounds need `PartialOrd` with a literal of the field
/// type, and length rules go through the independent
/// `coconsole-validation` crate (re-exported by config when
/// its `validation` feature is enabled — required to use
/// `#[validate(...)]` on config fields; implemented for
/// `String`/`str`/`Vec`/arrays), so aliases and other
/// implementations resolve through the same rules.
/// `#[config(flatten)]` expands a nested `Config` struct under the
/// field prefix, and the bare `#[secret]` classifies a field as
/// secret, orthogonal to its type and source. When any field
/// declares `default`, the derive also generates the struct's
/// `Default` implementation from those expressions, so a manual or
/// derived `Default` beside default attributes fails as a duplicate
/// implementation. The trait and metadata types live in
/// `coconsole-config` (never the facade, so configuration keeps no
/// dependency on it); the generated code names the trait through
/// the consumer's resolved `coconsole-config` Cargo alias, so the
/// consumer must depend on that crate directly. Facade `Secret<T>`
/// remains the unchanged output-boundary guardian.
#[proc_macro_derive(Config, attributes(config, secret, validate))]
pub fn config(item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as syn::DeriveInput);
    derives::config::expand(item)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Describes explicitly annotated positional and named fields as a command group.
///
/// The `#[positional]`, `#[option]`, and `#[args]` attributes are auxiliary
/// attributes of this derive, not standalone macros. Fields may also
/// declare `#[validate(...)]` (the same grammar as on `Config`
/// fields): validation runs when the group binds — before the
/// handler — and failures surface as invalid usage. Generated calls
/// resolve through the facade's `validation` feature, so the
/// consumer enables that feature instead of adding a crate.
#[proc_macro_derive(Args, attributes(positional, option, args, planned, validate, secret))]
pub fn args(item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as syn::DeriveInput);
    derives::args::expand(item)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares the application-wide flag group on the root registration function.
///
/// Renamed from `#[console]`: the facade type keeps the name
/// `Console`, while the composition attribute is `#[cli]`.
#[proc_macro_attribute]
pub fn cli(args: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as syn::ItemFn);
    cli::expand(args.into(), function)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Former name of [`cli`], retained only to emit a migration diagnostic.
///
/// ```compile_fail
/// use coconsole_macros::console;
///
/// #[console(globals = FlagGroup)]
/// fn register(commands: &mut ()) {}
/// ```
#[proc_macro_attribute]
pub fn console(_args: TokenStream, _item: TokenStream) -> TokenStream {
    syn::Error::new(
        proc_macro2::Span::call_site(),
        "#[console] was renamed to #[cli]; replace #[console(globals = FlagGroup)] with #[cli(globals = FlagGroup)]",
    )
    .to_compile_error()
    .into()
}

/// Declares a typed middleware around a command handler.
///
/// The function declares exactly one unbounded type parameter `T` (the
/// handler output), takes one `#[next] next: Next<'_, T>` parameter and
/// returns `Outcome<T>`. Remaining parameters are injected services or one
/// `#[cancellation] token: CancellationToken`; command input markers,
/// `#[context]`, borrowed or opaque parameters are rejected. The generated
/// companion module exposes `invoke::<T>`, composed by
/// `#[command(middleware = [module, ...])]`, outermost first. Middleware may
/// be synchronous or asynchronous; an async handler requires async middleware
/// and a sync handler requires sync middleware.
///
/// The facade's `middleware` feature must be enabled: the expansion names
/// `Next` and `Outcome`, which the facade gates on it.
///
/// ```ignore
/// #[middleware]
/// fn logging<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
///     next.run()
/// }
///
/// #[command(middleware = [logging])]
/// fn work() -> String {
///     "done".to_string()
/// }
/// ```
#[proc_macro_attribute]
pub fn middleware(args: TokenStream, item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as Item);
    middleware::expand_item(args.into(), item)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a synchronous Rust test, optionally with a fresh application fixture.
///
/// `#[coconsole::test]` is a lightweight wrapper over Rust's built-in test
/// harness. Add `app = path::to::factory` to build a fresh `TestApp` from a
/// zero-argument factory before the test body runs; the body may take one
/// `TestApp` argument (optionally marked `#[app]`) or none.
///
/// ```ignore
/// #[coconsole::test(app = crate::testing::app)]
/// fn dry_run(app: TestApp) {
///     app.invoke(["tool", "--dry-run"]).run().assert_success();
/// }
/// ```
///
/// Async tests and generic or `unsafe` signatures are rejected; async work
/// must be driven explicitly by the caller's executor.
#[proc_macro_attribute]
pub fn test(args: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as syn::ItemFn);
    test::wrapper::expand(args.into(), function)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a transient test double that registers in place of a production service.
///
/// The function also carries `#[service]` (or `#[singleton]`) for its lifetime
/// and constructor, and `replaces = path::to::SERVICE` names the declaration
/// it substitutes. The companion module gains `register(&mut Services)`, which
/// validates that both declarations share a name and then performs the atomic
/// replacement. The production declaration is untouched.
#[proc_macro_attribute]
pub fn test_service(args: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as syn::ItemFn);
    test::doubles::expand(args.into(), function, None)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Singleton counterpart of [`test_service`]: requires `#[singleton]`.
#[proc_macro_attribute]
pub fn test_singleton(args: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as syn::ItemFn);
    test::doubles::expand(args.into(), function, Some("singleton"))
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a transient service constructor and its generated descriptor.
#[proc_macro_attribute]
pub fn service(args: TokenStream, item: TokenStream) -> TokenStream {
    expand_service(args, item, quote!(Transient), "service")
}

/// Declares a singleton service constructor and its generated descriptor.
#[proc_macro_attribute]
pub fn singleton(args: TokenStream, item: TokenStream) -> TokenStream {
    expand_service(args, item, quote!(Singleton), "singleton")
}

/// Shared body of [`service`]/[`singleton`]: the two attributes differ
/// only in the lifetime token and the diagnostic label.
fn expand_service(
    args: TokenStream,
    item: TokenStream,
    lifetime: proc_macro2::TokenStream,
    label: &'static str,
) -> TokenStream {
    let item = parse_macro_input!(item as Item);
    let expanded = match item {
        Item::Fn(function) => service::expand(args.into(), function, lifetime, label),
        other => Err(domain::support::unsupported(
            &other,
            &format!("#[{label}] requires a constructor function"),
        )),
    };
    expanded
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Declares a before lifecycle hook on a function and emits its typed descriptor.
///
/// The function takes no parameters or owned dependency parameters only
/// (at most one `#[cancellation]` read-only cancellation observer parameter
/// and one `#[context]` invocation context parameter) and returns
/// `Result<(), CommandError>`; an absent/`()` return is accepted as
/// infallible. Hooks receive no command inputs and cannot request
/// cancellation. The generated `<name>::HOOK` companion registers through
/// `Hooks::register` for every invocation, or through
/// `#[command(hooks = [name, ...])]` for one command only: after and finally
/// hooks run in registration order around the handler; before hooks are not
/// allowed on a single command (use [`middleware`] instead).
#[proc_macro_attribute]
pub fn before(args: TokenStream, item: TokenStream) -> TokenStream {
    expand_hook(args, item, "before")
}

/// Declares an after lifecycle hook on a function and emits its typed descriptor.
///
/// See [`before`] for the supported signature and registration contract.
#[proc_macro_attribute]
pub fn after(args: TokenStream, item: TokenStream) -> TokenStream {
    expand_hook(args, item, "after")
}

/// Declares a finally lifecycle hook on a function and emits its typed descriptor.
///
/// See [`before`] for the supported signature and registration contract.
#[proc_macro_attribute]
pub fn finally(args: TokenStream, item: TokenStream) -> TokenStream {
    expand_hook(args, item, "finally")
}

/// Shared body of the lifecycle-hook attributes; they differ only in
/// the registration kind passed to `hook::expand_item`.
fn expand_hook(args: TokenStream, item: TokenStream, kind: &'static str) -> TokenStream {
    let item = parse_macro_input!(item as Item);
    hook::expand_item(args.into(), item, kind)
        .unwrap_or_else(|error| error.into_compile_error())
        .into()
}

/// Generates `register_all(&mut Services)` from the tagged items inside a
/// service module.
#[proc_macro_attribute]
pub fn services(args: TokenStream, item: TokenStream) -> TokenStream {
    composition::services(args, item)
}

/// Generates `register_all(&mut Commands)` from the tagged items inside a
/// command module.
#[proc_macro_attribute]
pub fn commands(args: TokenStream, item: TokenStream) -> TokenStream {
    composition::commands(args, item)
}

/// Generates `register_all(&mut Hooks)` from the tagged items inside a hook
/// module.
#[proc_macro_attribute]
pub fn hooks(args: TokenStream, item: TokenStream) -> TokenStream {
    composition::hooks(args, item)
}

/// Generates `pub mod app` with build/run entry points from one declaration.
#[proc_macro]
pub fn app(input: TokenStream) -> TokenStream {
    composition::app(input)
}

/// Composes a frozen service registry from whole modules (each exposing
/// generated `register_all`).
#[proc_macro]
pub fn compose_services(input: TokenStream) -> TokenStream {
    composition::compose_services(input)
}

/// Composes a validated command set from whole modules (each exposing
/// generated `register_all`).
#[proc_macro]
pub fn compose_commands(input: TokenStream) -> TokenStream {
    composition::compose_commands(input)
}

/// Composes a validated hook set from whole modules (each exposing generated
/// `register_all`).
#[proc_macro]
pub fn compose_hooks(input: TokenStream) -> TokenStream {
    composition::compose_hooks(input)
}
