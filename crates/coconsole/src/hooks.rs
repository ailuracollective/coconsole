//! Explicit lifecycle hook registration, separate from dispatch.
//!
//! The `#[before]`, `#[after]`, and `#[finally]` attributes emit one
//! [`HookDescriptor`] companion per annotated function. The generated
//! adapter carries the function itself, resolved from the frozen service
//! registry only through generated adapters; hooks observe the invocation
//! through a read-only cancellation observer and context, receive no command
//! inputs, and cannot request cancellation. Registering those companions
//! through [`Hooks`] preserves registration order in a validated
//! [`HookSet`], which applications supply through
//! [`Application::hooks`](crate::Application::hooks), or which a command
//! attaches to itself with `#[command(hooks = [module, ...])]` (only
//! `after` and `finally` hooks; `before` hooks are not allowed on a single
//! command, use middleware instead). Command-scoped
//! hooks run only for that command and compose after the application-wide set:
//! application-wide before hooks run first; after and finally hooks run in
//! reverse (command hooks first, then application-wide). Before hooks are
//! dispatched in registration order before the handler; after hooks are
//! dispatched in reverse registration order once the handler outcome exists;
//! finally hooks run in reverse registration order on every initiated
//! lifecycle path.

use std::future::Future;
use std::pin::Pin;

use crate::commands::Invoker;
use crate::core_contracts::command::ExecutionMode;
use crate::core_contracts::error::CommandError;
use crate::core_contracts::lifecycle::{HookKind, HookMetadata};
use crate::execution::{CancellationObserver, ExecutionContext};
use coconsole_container::Registry;
use thiserror::Error;

/// Generated callback for a synchronous lifecycle hook.
///
/// The first argument is the application's frozen registry, present only when
/// the application supplied one; generated adapters resolve injected
/// parameters from it before the hook runs. The second argument is the
/// invocation's read-only cancellation observer, handed to hooks that declare
/// `#[cancellation]`. The third is the invocation context, handed to hooks
/// that declare `#[context]`; it stays dispatcher-owned.
#[doc(hidden)]
pub type SyncHookAdapter =
    fn(Option<&Registry>, CancellationObserver, &ExecutionContext) -> Result<(), CommandError>;

/// Generated callback for an asynchronous lifecycle hook.
///
/// The returned future borrows the frozen registry and the context for the
/// call's duration.
/// Polling it is the caller's executor job: this framework never polls it
/// implicitly, starts no runtime, and calls no `block_on`.
#[doc(hidden)]
pub type AsyncHookAdapter =
    for<'a> fn(
        Option<&'a Registry>,
        CancellationObserver,
        &'a ExecutionContext,
    ) -> Pin<Box<dyn Future<Output = Result<(), CommandError>> + Send + 'a>>;

/// Opaque companion emitted by a lifecycle hook attribute.
///
/// Its fields are not available to consumer code.
///
/// ```compile_fail,E0451
/// use coconsole::__internal::{ExecutionMode, HookDescriptor, HookMetadata};
///
/// fn read(_: &()) -> HookMetadata<'static> { unreachable!() }
/// let _ = HookDescriptor { declaration: (), read_metadata: read, sync_adapter: None, async_adapter: None };
/// ```
#[doc(hidden)]
pub struct HookDescriptor<D> {
    declaration: D,
    read_metadata: fn(&D) -> HookMetadata<'static>,
    sync_adapter: Option<SyncHookAdapter>,
    async_adapter: Option<AsyncHookAdapter>,
}

impl<D> HookDescriptor<D> {
    pub(crate) fn sync_adapter(&self) -> Option<SyncHookAdapter> {
        self.sync_adapter
    }

    pub(crate) fn async_adapter(&self) -> Option<AsyncHookAdapter> {
        self.async_adapter
    }

    pub(crate) fn metadata(&self) -> HookMetadata<'static> {
        (self.read_metadata)(&self.declaration)
    }

    /// The execution mode represented by the annotated hook function,
    /// derived from the populated generated adapter slot.
    pub const fn execution_mode(&self) -> ExecutionMode {
        adapter_mode(self.sync_adapter.is_some(), self.async_adapter.is_some())
    }
}

impl<D> core::ops::Deref for HookDescriptor<D> {
    type Target = D;

    fn deref(&self) -> &D {
        &self.declaration
    }
}

/// Constructor for macro expansions; not a supported manual registration API.
#[doc(hidden)]
pub const fn generated_hook<D>(
    declaration: D,
    read_metadata: fn(&D) -> HookMetadata<'static>,
    sync_adapter: Option<SyncHookAdapter>,
    async_adapter: Option<AsyncHookAdapter>,
) -> HookDescriptor<D> {
    HookDescriptor {
        declaration,
        read_metadata,
        sync_adapter,
        async_adapter,
    }
}

/// The execution mode represented by populated generated adapter slots.
const fn adapter_mode(sync: bool, asynchronous: bool) -> ExecutionMode {
    match (sync, asynchronous) {
        (true, _) => ExecutionMode::Sync,
        (false, true) => ExecutionMode::Async,
        (false, false) => ExecutionMode::Sync,
    }
}

/// One registered hook's erased metadata and generated adapter, in
/// registration order. Equality is intentionally not derived: function
/// pointer identity is not meaningful across codegen units.
#[derive(Clone, Debug)]
pub struct HookEntry {
    declared_name: &'static str,
    kind: HookKind,
    sync_adapter: Option<SyncHookAdapter>,
    async_adapter: Option<AsyncHookAdapter>,
}

impl HookEntry {
    /// The Rust name of the annotated hook function.
    pub const fn declared_name(&self) -> &'static str {
        self.declared_name
    }

    /// The lifecycle kind declared for this hook.
    pub const fn kind(&self) -> HookKind {
        self.kind
    }

    /// The execution mode of the annotated hook function, derived
    /// from the populated generated adapter slot.
    pub const fn mode(&self) -> ExecutionMode {
        adapter_mode(self.sync_adapter.is_some(), self.async_adapter.is_some())
    }

    /// The generated sync adapter, present exactly on sync hooks.
    #[doc(hidden)]
    pub const fn sync_adapter(&self) -> Option<SyncHookAdapter> {
        self.sync_adapter
    }

    /// The generated async adapter, present exactly on async hooks.
    #[doc(hidden)]
    pub const fn async_adapter(&self) -> Option<AsyncHookAdapter> {
        self.async_adapter
    }
}

/// Collects hook declarations explicitly during application composition.
#[derive(Debug, Default)]
pub struct Hooks {
    entries: Vec<HookEntry>,
}

impl crate::compose::Composable for Hooks {
    type Output = HookSet;
    type Error = HookRegistrationError;

    fn empty() -> Self {
        Self::default()
    }

    fn validate(&self) -> Result<(), HookRegistrationError> {
        self.validate()
    }

    fn into_output(self) -> HookSet {
        HookSet {
            entries: self.entries,
        }
    }
}

impl Hooks {
    /// Runs an explicit registration function and publishes only a valid set.
    pub fn compose(register: impl FnOnce(&mut Self)) -> Result<HookSet, HookRegistrationError> {
        crate::compose::compose_registry(register)
    }

    /// Includes the companion declaration emitted by a hook attribute.
    ///
    /// An ordinary function is not a registration descriptor:
    ///
    /// ```compile_fail
    /// use coconsole::Hooks;
    ///
    /// fn raw_hook() -> Result<(), coconsole::CommandError> { Ok(()) }
    /// let _ = Hooks::compose(|hooks| hooks.register(raw_hook));
    /// ```
    pub fn register<D>(&mut self, descriptor: HookDescriptor<D>) {
        let metadata = descriptor.metadata();
        self.entries.push(HookEntry {
            declared_name: metadata.declared_name(),
            kind: metadata.kind(),
            sync_adapter: descriptor.sync_adapter(),
            async_adapter: descriptor.async_adapter(),
        });
    }

    fn validate(&self) -> Result<(), HookRegistrationError> {
        for (index, entry) in self.entries.iter().enumerate() {
            if self.entries[..index].iter().any(|earlier| {
                earlier.kind == entry.kind && earlier.declared_name == entry.declared_name
            }) {
                return Err(HookRegistrationError::DuplicateRegistration {
                    kind: entry.kind,
                    name: entry.declared_name,
                });
            }
        }
        Ok(())
    }
}

impl<D> crate::compose::RegisterDescriptor<HookDescriptor<D>> for Hooks {
    type Error = HookRegistrationError;

    fn register_descriptor(
        &mut self,
        descriptor: HookDescriptor<D>,
    ) -> Result<(), HookRegistrationError> {
        self.register(descriptor);
        // The entry stays staged, so `validate` at composition reports
        // the same duplicate; surfacing it here lets generated
        // `register_all` functions stop at the first conflict.
        let entry = self.entries.last().expect("just pushed");
        if self.entries[..self.entries.len() - 1]
            .iter()
            .any(|earlier| {
                earlier.kind == entry.kind && earlier.declared_name == entry.declared_name
            })
        {
            return Err(HookRegistrationError::DuplicateRegistration {
                kind: entry.kind,
                name: entry.declared_name,
            });
        }
        Ok(())
    }
}

/// A validated set of lifecycle hooks in explicit registration order.
#[derive(Debug)]
pub struct HookSet {
    entries: Vec<HookEntry>,
}

impl HookSet {
    /// Registered hooks in registration order.
    pub fn entries(&self) -> &[HookEntry] {
        &self.entries
    }

    /// Number of registered hooks.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no hooks were registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Hooks of one kind, preserving registration order.
    pub fn for_kind(&self, kind: HookKind) -> impl Iterator<Item = &HookEntry> + '_ {
        self.entries.iter().filter(move |entry| entry.kind == kind)
    }

    /// Derives the synchronous subset of this set
    /// by dropping every async-mode entry, so one registration can feed
    /// both the synchronous and asynchronous entry points. Asynchronous
    /// after/finally hooks would never run on the sync path anyway;
    /// asynchronous before hooks are dropped here instead of rejected
    /// at dispatch. The generated sync builder does not use this
    /// conversion: async hooks reach sync dispatch, where before hooks
    /// are rejected by name and secondary hooks are skipped by the
    /// runner contract.
    #[doc(hidden)]
    pub fn sync_only(self) -> Self {
        // The semantic for dropped asynchronous before hooks is decided in the DX4 issue.
        HookSet {
            entries: self
                .entries
                .into_iter()
                .filter(|entry| entry.mode() == ExecutionMode::Sync)
                .collect(),
        }
    }
}

/// Invalid hook registrations prevented the hook set from being published.
#[non_exhaustive]
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum HookRegistrationError {
    /// Two declarations claimed the same hook kind and declared name.
    #[error("duplicate lifecycle hook registration: {kind} hook '{name}' is already registered")]
    DuplicateRegistration {
        /// The disputed lifecycle kind.
        kind: HookKind,
        /// The disputed Rust function name.
        name: &'static str,
    },
    /// A before-hook was attached to a single command; use middleware instead.
    #[error(
        "before hook '{name}' cannot be attached to a command; use middleware for per-command before logic"
    )]
    BeforeHookNotAllowedOnCommand {
        /// The disputed hook's declared name.
        name: &'static str,
    },
}

/// A typed hook invoker: the single [`Invoker`] contract shared with
/// commands.
pub type HookInvoker<H> = Invoker<H>;

/// A hook contract: static declaration metadata plus typed invoker.
pub type Hook<M, H> = crate::commands::Declaration<M, H>;
