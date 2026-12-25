# coconsole-runtime

Runtime coordination for dependency resolution: a wait-for graph that turns
would-be cross-task deadlocks into cycle errors, per-thread attempt scopes,
active-lease frames and a bound on nested resolution depth.
Status: experimental

## Quick start

```sh
cargo test -p coconsole-runtime --locked
```

## Where to look

- [Crate design notes](docs/design.md) — module map and invariants.
- [Crate reference](docs/reference.md) — the public surface and its contracts.
- Crate boundaries — allowed
  dependency graph; this crate has no internal dependencies.
- Local quality checks — commands CI runs.

## What this crate does not do

- **No executor**: it starts no runtime and owns no threads; callers poll
  their own futures.
- **No registry**: descriptors, resolution and construction belong to
  `coconsole-container`; this crate only coordinates waiting between its
  tasks.
- **No I/O or async runtime dependency**: coordination uses `std` mutexes,
  condvars and wakers only.
- **No policy for errors**: it reports a cycle or a foreign-coordinator edge;
  how the registry surfaces that is the container's decision.

## License

MIT OR Apache-2.0, at your option: [MIT](../../LICENSE-MIT) or
[Apache-2.0](../../LICENSE-APACHE).
