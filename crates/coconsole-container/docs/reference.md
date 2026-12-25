# coconsole-container reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole-container --open` renders item-level Rustdoc.

## Registration and composition

| Item | Contract |
| --- | --- |
| `Services` | Mutable composition. `new`, `register`, `replace`, `compose`, `freeze`, `len`, `is_empty`, `contains`. It has no resolution path. |
| `Services::register` | Accepts one `GeneratedServiceDescriptor`; rejects an invalid invoker contract, duplicate concrete or binding keys, and stages one entry per generated binding. |
| `Services::replace` | Replaces an existing concrete service atomically: a rejected replacement changes nothing, a successful one gets fresh sequence numbers and a fresh singleton cache. A binding key is not a replacement target. |
| `Services::compose(register)` | Runs the closure, then `freeze()`. |
| `GeneratedServiceDescriptor` | The only registration-facing descriptor. Constructed by the macro ABI (`generated`, `with_*`); inspectors: `identity`, `lifetime`, `constructor_mode`, `dependencies`, `invocation`. |

## Freezing and inspection

| Item | Contract |
| --- | --- |
| `Registry` | Immutable registry produced by `freeze()`. Sealed: no registration or replacement exists on it. `resolver`, `descriptor`, `dependency_graph`, `validate`, `validate_sync_roots`, `len`, `is_empty`, `contains`. |
| `Resolver<'a>` | Borrowed resolution view (`Clone + Copy`); `registry()` returns the registry. |
| `DescriptorView<'a>` | Non-generic view of one descriptor: name plus erased metadata, inspectable without running a constructor. |
| `ServiceLifetime` | `Transient` (owned value per resolution) or `Singleton` (shared `Arc<T>`, built lazily and reused after success). |
| `ConstructorMode` | `Sync` or `Async`; async means polling/execution is external. |
| `EntryKind` | Whether a frozen entry is a service or a binding. |

## Identities, invocations and requests

| Item | Contract |
| --- | --- |
| `ServiceIdentity<T>` / `ServiceIdentityRef` | Typed service identity carrying the service type at the declaration site, and its type-erased form for heterogeneous dependency lists. The name is a stable, parser-neutral identifier. |
| `Invocation<I>` | Opaque invocation contract carried by a descriptor; generated code constructs it and consumers inspect it without executing it. |
| `DependencyKind` | `Required` fails when the dependency is absent; `Optional` returns `None` instead. |
| `DependencyOwnership` | `Owned` consumes the dependency as `T`, `Shared` as `Arc<T>`, `Unknown` records no expectation. |
| `DependencyRequest` / `UnknownDependency` | One ordered dependency request declared by a constructor, and the type identity used when a request records none. |

## Resolution

All methods live on `Resolver`:

| Family | Methods |
| --- | --- |
| Typed sync | `resolve_transient`, `resolve_singleton` |
| Erased sync | `resolve_transient_erased`, `resolve_singleton_erased` |
| Typed async | `resolve_transient_async`, `resolve_singleton_async` |
| Erased async | `resolve_transient_erased_async`, `resolve_singleton_erased_async` |
| Trait binding | `resolve_singleton_trait`, `resolve_singleton_trait_async` |
| Optional sync | `resolve_optional_transient`, `resolve_optional_singleton`, `resolve_optional_transient_erased`, `resolve_optional_singleton_erased`, `resolve_optional_singleton_trait` |
| Optional async | `resolve_optional_transient_async`, `resolve_optional_singleton_async`, `resolve_optional_transient_erased_async`, `resolve_optional_singleton_erased_async`, `resolve_optional_singleton_trait_async` |

`SyncTransientConstructor<T>` and `AsyncTransientConstructor<T>` are the
constructor contracts (`Error`, `call`, `into_resolve_error`). Every
resolution bounds depth, validates the declared graph, checks the entry's
type/lifetime/mode and, for erased paths, that an erased invoker is attached.
Optional resolution maps only a structural `Missing` to `Ok(None)`: a missing
transitive dependency reported by a registered constructor stays an error.

## Graph validation

| Item | Contract |
| --- | --- |
| `DependencyGraph` | Nodes in declaration order plus a name index and sync reachability. `nodes()`, `validate()`, `validate_sync_roots(&[&'static str])`, `Deref` to nodes. |
| `DependencyNode` | Name, `TypeId`, kind, lifetime, constructor mode, dependency requests and binding target. |
| `DependencyGraphError` | `MissingRequired`, `TypeMismatch`, `OwnershipMismatch`, `SyncAsyncIncompatibility { path }`, `Cycle { path }`. |

`validate` checks each declared dependency in node order, then that no sync
root reaches an async service (with a precise path), then declared cycles.
Validation never constructs a service and is memoized per registry.
`validate_sync_roots` skips unregistered roots and rejects async roots or
transitive async dependencies.

## Errors

| Type | Variants / production |
| --- | --- |
| `RegistryError` | `Missing`, `TypeMismatch`, `LifetimeMismatch`, `ModeMismatch`. |
| `ResolveError<E>` | `Structural(RegistryError)`, `Graph`, `Dependency(E)`, `Constructor(E)`, `Cancelled`, `Reentrant`, `WaitCycle { path }`. `map_constructor` maps dependency/constructor payloads. |
| `RegistrationFailure` | `Duplicate`, `Missing`, `Binding`, `InvalidInvokerContract`; `name()` is the rejected key. |
| `ServiceCompositionError` | `Registration` or `Graph`. |
| `TraitResolveError` | `ResolveError<ConstructorFailure>`. |
| `ConstructorFailure` | The original constructor error; keeps a source chain after erasure when the error is `Send + Sync`. |
| `ErasedConstructorError` | Cloneable, message-comparable erasure of a constructor error. |
| `TypedInvokeError<E>` | `Dependency(&'static str, ResolveError<ErasedConstructorError>)` or `Constructor(E)`. |

## Guarantees

- No constructor runs during registration, freeze or declared-graph
  validation.
- Duplicate keys are rejected; replacement is explicit and atomic before
  freeze; a frozen registry is sealed (compile-fail doctests pin it).
- Resolution is lazy: a singleton is built on first successful resolution and
  cached; failures and panics are never cached, and waiters retry.
- A singleton failure is not cached; a published value is shared by every
  later resolution.
- Wait cycles are detected through the registry's one `coconsole-runtime`
  coordinator; waits crossing different registries are not tracked.
- Erased resolution needs an attached erased invoker, even when a singleton
  value is already cached.
- `resolve_singleton` requires `T: Send + Sync`; the async singleton path also
  requires the invocation type to be `Sync`.
