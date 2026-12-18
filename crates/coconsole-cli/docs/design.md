# coconsole-cli design notes

Detailed documentation for `coconsole-cli`; the [README](../README.md) is the
entry point.

## Status

Scaffold only (`src/main.rs`). The binary reports that developer tooling is
unavailable and exits with failure:

```text
Coconsole developer tooling is not implemented yet.
# exit status: failure
```

Declarative commands are exercised through the library API and the test suite,
not through this binary.

## Role

The crate is a workspace member so the eventual developer tooling shares the
pinned toolchain and dependency policy. It is not a consumer-facing CLI and
ships no supported command surface today.

## Invariants

- No consumer role: end-user applications are built on the `coconsole` facade
  library, never by shelling out to this binary.
- No premature surface: commands land only with the Stage 10 tooling design,
  behind the same declarative model as the library.

## Verification

```sh
cargo build -p coconsole-cli --locked
cargo test -p coconsole-cli --tests --locked
```
