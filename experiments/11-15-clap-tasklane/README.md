# 11-15 Clap `tasklane` — pure-Clap recreation

Comparative recreation of
[`11-15-full-console-app`](../11-15-full-console-app/README.md) (the coconsole
dogfooding app) in pure [Clap](https://docs.rs/clap) derive API, serving the
same [Stage 11.15](../../plan/11-quality-dogfooding-and-public-release.md)
dogfooding substage and POC-14 register entry. Isolated experiment crate, pinned
to the same clap 4.6.10 the facade builds on.

## Scope

Identical command tree and observable behavior, implemented the
idiomatic clap way: one `#[derive(Parser)]` CLI, `Subcommand` enums for
`tasks`/`report`, `Args` structs for `add`/`list`, handlers receiving
`&Store` directly, and a plain error enum mapping to exit codes
(usage = 2, general = 1). No DI container, no hooks, no runtime:
`Store::new()` is called in `run()` and `store.ensure()` runs before
dispatch where the coconsole version hangs a `before` hook.

The data file is byte-identical TSV (`TASKLANE_FILE`, else
`.tasklane.tsv`), so both binaries operate on the same store.

## Build and run commands

Toolchain: rustc/cargo 1.100.1, Linux x86_64, from this directory:

```sh
cargo test
cargo run -- --help
cargo run -- tasks add "write spec" --tag docs --priority 1
cargo run -- report summary
```

## Observed results

The coconsole experiment's smoke suite was copied **unmodified** and
passes 11/11 against this binary (help, version, add/list/done/remove
round trip, report counts, `tick`, `--json` payload, unknown-command
exit 2). Command outputs are string-identical:

```text
$ tasklane tasks add "write spec" --tag docs --priority 1
[ ] #1 p1 write spec (tags: docs)
$ tasklane tasks done 1
[x] #1 p1 write spec (tags: docs)
$ tasklane report summary
open=1 done=1 total=2
$ tasklane tasks done 99          # exit 2, stderr: no task #99
```

Cross-compatibility probe: tasks created with this binary were read
back by the coconsole binary (`tasks list --all`, `report summary`)
with identical rendering.

Root `--help` is byte-identical to the coconsole binary's (verified by
`diff`, piped and on a pseudoterminal): both enable clap `color`,
`--json` is an ordinary global `bool` carrying the facade's help text,
and help/version flags are declared first/last. Subcommand helps still
differ in clap-native cosmetics: placeholders are upper-case
(`<TITLE>`, `<TAG>`) instead of lower-case, the auto help flag sorts
last instead of first, and the "May be repeated" note is absent;
aligning those screens is the next step. That the layouts are
otherwise the same shape is expected: the coconsole facade projects
its declarations onto clap builder, so both helps are clap-rendered.

`cargo clippy --all-targets` exits 0 with **no warnings**, versus 3
`type_complexity` warnings in the coconsole version: handlers here take
one `&Store` plus one `Args` struct instead of CLI parameters mixed
with injected services.

## Unverified / out of scope

- `tick` is a plain synchronous function here; the async leaf of the
  coconsole version is a framework execution-mode concern with no
  observable difference in this app.
- No signal bridging (the coconsole version opts into `.signals()`);
  no signal was sent to either binary in this spike.
- `--json` envelope for serializable returns: same unverified gap as
  the coconsole spike; `String` payloads render raw either way.
- Windows/macOS not exercised; storage semantics remain POC-08's.

## Implication and decision state

The observable surface of the dogfooding app is reproducible with
clap alone: same outputs, same exit codes, same data file, same smoke
suite. What coconsole adds on top is composition (declarative
registration, lazy DI, lifecycle hooks, fast paths) rather than a
different command behavior — which is precisely the delta Stage 11.15
dogfooding and 11.16 API review should weigh. No decision is recorded
by this spike; follow-up owned by those substages.

## Open-evidence register

Feeds [POC-14](../../docs/specifications/open-evidence.md) (full-
application dogfooding), shared with the coconsole experiment.
