//! Mutable composition: registering generated declarations and freezing the
//! registry.

use std::collections::{BTreeMap, BTreeSet};

use std::any::{Any, TypeId};
use std::sync::Arc;

use crate::binding::GeneratedBinding;
use crate::descriptor::ConstructorMode;
use crate::identity::ServiceKey;
use crate::registry::entries::{Entry, EntryPayload};
use crate::registry::errors::{RegistrationFailure, ServiceCompositionError};
use crate::registry::frozen::{ErasedInvokers, Registry};
use crate::registry::registration::GeneratedServiceDescriptor;

/// One staged entry plus its registration sequence number and, for a
/// concrete service, its erased invokers.
struct StagedEntry {
    /// Monotonic declaration order assigned at registration/replacement.
    sequence: u64,
    /// Entry ready for freezing.
    entry: Entry,
    /// Erased invokers for a concrete service; `None` for binding entries.
    invokers: Option<ErasedInvokers>,
}

/// Mutable composition of generated service declarations.
#[derive(Default)]
pub struct Services {
    /// Registered entries keyed by their unique name. The map is the single
    /// collection of keys; `sequence` on each value preserves declaration
    /// order without a parallel order vector.
    entries: BTreeMap<&'static str, StagedEntry>,
    /// Next sequence number assigned to a newly staged entry.
    next_sequence: u64,
    /// Pre-built instances keyed by the service or binding name they
    /// override. Validated against the staged declarations at freeze.
    instances: BTreeMap<&'static str, InstanceEntry>,
}

/// One pre-built instance override staged before freeze.
struct InstanceEntry {
    /// Service type the instance was declared for.
    type_id: TypeId,
    /// The shared instance, erased for storage.
    value: Box<dyn Any + Send + Sync>,
}

impl core::fmt::Debug for Services {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut ordered: Vec<(&'static str, u64)> = self
            .entries
            .iter()
            .map(|(name, staged)| (*name, staged.sequence))
            .collect();
        ordered.sort_by_key(|(_, sequence)| *sequence);
        let names: Vec<&'static str> = ordered.into_iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Services")
            .field("names", &names)
            .finish()
    }
}

impl Services {
    /// Creates an empty service composition.
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            next_sequence: 0,
            instances: BTreeMap::new(),
        }
    }

    /// Registers a pre-built shared instance for `key`, overriding the
    /// declared constructor when the registry resolves that service.
    ///
    /// The key must name an already or later registered concrete service or
    /// generated trait binding of exactly `T`; freeze validates it and fails
    /// otherwise. Instance overrides follow singleton (shared `Arc`)
    /// resolution: a handler requesting the owned value of a transient
    /// service does not see them. Use this for test doubles and injected
    /// consoles; production composition registers constructors.
    ///
    /// # Errors
    ///
    /// Returns [`RegistrationFailure::Duplicate`] when an instance for
    /// the same key is already staged.
    pub fn instance<T: ?Sized + Send + Sync + 'static>(
        &mut self,
        key: ServiceKey<T>,
        value: Arc<T>,
    ) -> Result<(), RegistrationFailure> {
        let name = key.name();
        if self.instances.contains_key(name) {
            return Err(RegistrationFailure::Duplicate { name });
        }
        self.instances.insert(
            name,
            InstanceEntry {
                type_id: TypeId::of::<T>(),
                value: Box::new(value),
            },
        );
        Ok(())
    }

    /// Runs registration, validates the declared dependency graph, and freezes
    /// only a valid registry.
    ///
    /// # Errors
    ///
    /// Returns [`ServiceCompositionError::Registration`] for a rejected
    /// registration or [`ServiceCompositionError::Graph`] when the completed
    /// declared graph is invalid.
    pub fn compose(
        register: impl FnOnce(&mut Self) -> Result<(), RegistrationFailure>,
    ) -> Result<Registry, ServiceCompositionError> {
        let mut services = Self::new();
        register(&mut services)?;
        services.freeze()
    }

    /// Validates candidate names against an already-registered key set. This
    /// single path is shared by registration and replacement staging: the
    /// first conflicting declaration in candidate order is reported.
    fn validate_candidate_names(
        existing: impl Fn(&str) -> bool,
        candidates: impl IntoIterator<Item = &'static str>,
    ) -> Result<(), RegistrationFailure> {
        let mut seen = BTreeSet::new();
        for candidate in candidates {
            if existing(candidate) || !seen.insert(candidate) {
                return Err(RegistrationFailure::Duplicate { name: candidate });
            }
        }
        Ok(())
    }

    /// Candidate registration keys in declaration order: the concrete
    /// name followed by each generated binding key.
    fn candidate_names<'a>(
        name: &'static str,
        bindings: &'a [GeneratedBinding],
    ) -> impl Iterator<Item = &'static str> + 'a {
        core::iter::once(name).chain(bindings.iter().map(|binding| binding.name()))
    }

    /// Rejects erased-invoker contracts incompatible with the declared mode.
    fn validate_invoker_contract<T: ?Sized + 'static, I: 'static + Send + Sync>(
        service: &GeneratedServiceDescriptor<T, I>,
    ) -> Result<(), RegistrationFailure> {
        let invokers = service.invokers();
        let has_sync = invokers.sync().is_some();
        let has_async = invokers.asynchronous().is_some();
        let invalid = match service.constructor_mode() {
            ConstructorMode::Sync => has_async && !has_sync,
            ConstructorMode::Async => has_sync && !has_async,
        };
        if invalid {
            return Err(RegistrationFailure::InvalidInvokerContract {
                name: service.identity().name(),
            });
        }
        Ok(())
    }

    /// Appends one generated declaration and its generated binding entries.
    fn push_registered<T: ?Sized + 'static, I: 'static + Send + Sync>(
        &mut self,
        service: GeneratedServiceDescriptor<T, I>,
    ) {
        let name = service.identity().name();
        let bindings = service.bindings();
        let (descriptor, invokers, invocation) = service.into_parts();
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        self.entries.insert(
            name,
            StagedEntry {
                sequence,
                entry: Entry {
                    name,
                    payload: EntryPayload::Service {
                        descriptor,
                        invocation: Box::new(invocation),
                    },
                },
                invokers: Some(invokers),
            },
        );
        for binding in bindings {
            let entry = Entry::binding(binding);
            let binding_name = entry.name;
            let sequence = self.next_sequence;
            self.next_sequence += 1;
            self.entries.insert(
                binding_name,
                StagedEntry {
                    sequence,
                    entry,
                    invokers: None,
                },
            );
        }
    }

    /// Registers one generated declaration without constructing its service.
    ///
    /// # Errors
    ///
    /// Returns [`RegistrationFailure::InvalidInvokerContract`] when the
    /// erased invoker contract conflicts with the constructor mode, or
    /// [`RegistrationFailure::Duplicate`] when a candidate key already
    /// exists or repeats within the declaration.
    pub fn register<T: ?Sized + 'static, I: 'static + Send + Sync>(
        &mut self,
        service: GeneratedServiceDescriptor<T, I>,
    ) -> Result<(), RegistrationFailure> {
        Self::validate_invoker_contract(&service)?;
        let name = service.identity().name();
        let bindings = service.bindings();
        let candidates = Self::candidate_names(name, bindings);
        Self::validate_candidate_names(
            |candidate| self.entries.contains_key(candidate),
            candidates,
        )?;
        self.push_registered(service);
        Ok(())
    }

    /// Explicitly replaces an already registered generated descriptor before
    /// freeze.
    ///
    /// The key must name a concrete service (a binding key fails with
    /// [`RegistrationFailure::Binding`]; a missing key with
    /// [`RegistrationFailure::Missing`]). Checks run against a staged
    /// copy of the key index with the old declaration's names removed and
    /// before any change, so a rejected replacement leaves the original
    /// untouched; a successful one swaps the whole declaration (bindings
    /// included) with a fresh singleton cache. Freeze consumes the
    /// composition, so replacement after freeze is not expressible:
    ///
    /// ```compile_fail,E0599
    /// use coconsole_container::{ConstructorMode, GeneratedServiceDescriptor, ServiceIdentity, ServiceLifetime, Services};
    ///
    /// struct App;
    /// fn build() -> App { App }
    ///
    /// let mut services = Services::new();
    /// services.register(GeneratedServiceDescriptor::generated(
    ///     ServiceIdentity::<App>::new("app"),
    ///     ServiceLifetime::Transient,
    ///     ConstructorMode::Sync,
    ///     &[],
    ///     build as fn() -> App,
    /// )).unwrap();
    /// let registry = services.freeze().unwrap();
    /// let _ = registry.register(GeneratedServiceDescriptor::generated(
    ///     ServiceIdentity::<App>::new("other"),
    ///     ServiceLifetime::Transient,
    ///     ConstructorMode::Sync,
    ///     &[],
    ///     build as fn() -> App,
    /// ));
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`RegistrationFailure::Missing`] for an unregistered
    /// target, [`RegistrationFailure::Binding`] for a trait-binding key,
    /// [`RegistrationFailure::TypeMismatch`] when the replacement's
    /// service type differs from the target's,
    /// [`RegistrationFailure::InvalidInvokerContract`] for an invalid
    /// invoker contract, or [`RegistrationFailure::Duplicate`] when the
    /// candidate collides with another retained key.
    pub fn replace<T: ?Sized + 'static, I: 'static + Send + Sync>(
        &mut self,
        service: GeneratedServiceDescriptor<T, I>,
    ) -> Result<(), RegistrationFailure> {
        Self::validate_invoker_contract(&service)?;
        let name = service.identity().name();
        let staged = self
            .entries
            .get(name)
            .ok_or(RegistrationFailure::Missing { name })?;
        if staged.entry.payload.is_binding() {
            return Err(RegistrationFailure::Binding { name });
        }
        if staged.entry.payload.type_id() != TypeId::of::<T>() {
            return Err(RegistrationFailure::TypeMismatch { name });
        }

        // Names owned by the currently registered declaration: the concrete
        // key plus every binding entry targeting it.
        let old_names: Vec<&'static str> = core::iter::once(name)
            .chain(self.entries.iter().filter_map(|(entry_name, staged)| {
                (staged.entry.payload.binding_target() == Some(name)).then_some(*entry_name)
            }))
            .collect();

        // Stage the key index without the old declaration's names, then run
        // the same candidate validation as `register` against that snapshot.
        let staged: BTreeSet<&'static str> = self
            .entries
            .keys()
            .copied()
            .filter(|existing| !old_names.contains(existing))
            .collect();
        let candidates = Self::candidate_names(name, service.bindings());
        Self::validate_candidate_names(|candidate| staged.contains(candidate), candidates)?;

        // Every check passed before this point; only now does the registry
        // change, so a rejected replacement is atomic.
        for old_name in &old_names {
            self.entries.remove(old_name);
        }
        self.push_registered(service);
        Ok(())
    }

    /// Number of registered keys, including trait bindings.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no service keys have been registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether the given service or trait key is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// Consumes this composition, validates its declared graph, and seals it
    /// as an immutable registry.
    ///
    /// # Errors
    ///
    /// Returns [`ServiceCompositionError::Graph`] when the completed declared
    /// dependency graph fails validation.
    pub fn freeze(self) -> Result<Registry, ServiceCompositionError> {
        for (name, instance) in &self.instances {
            let Some(staged) = self.entries.get(name) else {
                return Err(RegistrationFailure::Missing { name }.into());
            };
            let registered = staged.entry.payload.type_id();
            if registered != instance.type_id {
                return Err(RegistrationFailure::TypeMismatch { name }.into());
            }
        }
        let instances = self
            .instances
            .into_iter()
            .map(|(name, instance)| (name, instance.value))
            .collect();
        let mut staged: Vec<StagedEntry> = self.entries.into_values().collect();
        staged.sort_by_key(|entry| entry.sequence);
        let mut entries = Vec::with_capacity(staged.len());
        let mut invokers = BTreeMap::new();
        for staged in staged {
            if let Some(erased) = staged.invokers {
                invokers.insert(staged.entry.name, erased);
            }
            entries.push(staged.entry);
        }
        Registry::new(entries, invokers, instances).map_err(ServiceCompositionError::from)
    }
}
