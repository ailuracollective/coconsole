# coconsole-runtime reference

The crate's public surface. [Design notes](design.md) explain the architecture;
`cargo doc -p coconsole-runtime --open` renders item-level Rustdoc.

## `wait_edges`

Every public item is re-exported from `wait_edges`.

### Coordination

| Item | Contract |
| --- | --- |
| `Coordinator` | Cloneable handle to one wait-for graph. `new()` (or `Default`) starts empty; clones share the graph. |
| `Coordinator::attempt()` | Starts one resolution chain and returns the owning `Attempt`. |
| `Coordinator::wait_for(from, to, key, lease)` | Registers a wait edge from the waiting attempt to the owning attempt. Returns the `WaitEdge` guard, `WaitError::Cycle { path }` when the edge would close a cycle, or `WaitError::Foreign` when either attempt belongs to another coordinator. |
| `Coordinator::invalidate_edges_for_lease(lease)` | Marks every edge awaiting `lease` inactive; those edges stay in the graph until their waiters drop them. |
| `WaitError` | `Cycle { path: Vec<&'static str> }` (path names each waited service, starting and ending with the requested key) or `Foreign`. |

The caller must hold the waited resource's state lock while registering the
edge and while parking, so the owner cannot finish between insertion and wait.

### Attempts

| Item | Contract |
| --- | --- |
| `Attempt` | One live resolution chain. Dropping it removes every edge still attributed to it, including after unwinding. |
| `AttemptIdentity` | Cheap, cloneable copy of an attempt's node identity, stored by owned leases. `is_same()` compares both id and graph. |
| `LeaseKey` | Opaque identity of a waited-on lease: `LeaseKey::new(resource, token)` from a caller-supplied resource id and the active lease token. Edges are retired per lease, not per attempt. |
| `WaitEdge` | One registered edge; dropping it retires the edge. |

### Thread and poll scopes

| Item | Contract |
| --- | --- |
| `AttemptScope::enter(&Coordinator)` | Enters the ambient attempt for this thread, reusing an enclosing one. The outermost scope creates the attempt and clears the thread identity on drop. |
| `current_attempt()` | Innermost ambient `AttemptIdentity`, if any. |
| `Coordinator::attempt_context()` | Captures the ambient attempt when one exists, otherwise owns a fresh one; for futures that may move between threads and polls. |
| `AttemptContext::identity()` | The captured identity. |
| `AttemptContext::install()` | Installs the identity as ambient for the current poll; returns an `InstalledAttempt` that restores the previous state on drop. |
| `InstalledAttempt::install(&AttemptIdentity)` | Lower-level installation used by `AttemptContext`. |
| `LeaseFrame` / `enter_lease_frame(lease)` / `lease_frame_active(lease)` | Marks one lease as actively executing on this thread, distinguishing a recursive self-wait (cycle) from a sibling branch (wait); the frame pops on drop. |

### Depth

| Item | Contract |
| --- | --- |
| `ResolutionDepthGuard::enter()` | Increments the thread-local resolution depth, or returns `None` at the internal ceiling (256). Dropping restores the budget, including while unwinding. |
| `poll_depth_guarded(fut, on_exceeded)` | Wraps a future so each poll runs with a depth guard; on overflow it resolves once to `on_exceeded()`. Nested polls accumulate depth. |

## Guarantees

- No executor is started and no runtime is owned.
- The crate has no dependencies beyond `std`.
- Dropping any guard on the normal path or while unwinding restores the graph,
  the thread scope and the depth budget.
- A cycle is reported before a wait could block, never as a timeout.
