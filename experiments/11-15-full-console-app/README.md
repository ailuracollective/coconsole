# 11-15 Full console app (`tasklane`) — dogfooding spike

Serves
[Stage 11.15 real-world dogfooding](../../plan/11-quality-dogfooding-and-public-release.md)
(pending; no issue exists yet). This directory is an isolated experiment crate,
not a workspace member and not production code.

## Scope

`tasklane` is a small task manager written only against the public
declarative facade (`crates/coconsole`), exercising the implemented
surface end to end in one binary:

- command tree with groups (`tasks add|list|done|remove`,
  `report summary`) plus a root leaf (`tick`, asynchronous);
- positional arguments, a repeatable value flag (`--tag`/`-t`), a
  defaulted flag (`--priority`, default 2) and a switch flag (`--all`);
- dependency injection: a singleton file-backed `Store` and a transient
  `Formatter`, resolved lazily into handlers and hooks;
- lifecycle hooks: a `before` hook that ensures the data file exists and
  a silent `finally` hook;
- built-in `--help` / `--version` fast paths and the reserved `--json`
  global flag (features `json`, `signals`, `tokio`, `color` enabled);
- framework-owned Tokio entry point (`run_tokio`) so the async leaf and
  the sync leaves run through one process entry.

State persists as TSV lines in one file (`TASKLANE_FILE`, else
`.tasklane.tsv` in the working directory). Each mutation rewrites the
whole file. That storage is spike-local: locking, fault handling and
durability semantics belong to
[POC-08](../../docs/specifications/open-evidence.md), and configuration
loading belongs to Stage 07 (ADR-18 still pending); the spike reads one
environment variable instead.

## Build and run commands

Toolchain: rustc/cargo 1.100.1, Linux x86_64, from this directory:

```sh
cargo test
cargo run -- --help
cargo run -- tasks add "write spec" --tag docs --priority 1
cargo run -- tasks list --all
cargo run -- report summary
```

## Observed results

`cargo test` (smoke tests drive the built binary in temp directories):
11 passed, 0 failed — help, version, add/list/done/remove round trip,
report counts, async `tick`, `--json` payload propagation, and the
unknown-command usage error. The same probes were run by hand:

```text
$ tasklane --help                      # exit 0; lists tick, tasks, report, help
$ tasklane tasks add --help            # exit 0; shows -t/--tag repeatable,
                                       # --priority [default: 2], --json
$ tasklane tasks add "write spec" --tag docs --priority 1
[ ] #1 p1 write spec (tags: docs)      # exit 0
$ tasklane tasks add "ship it" -t docs -t release
[ ] #2 p2 ship it (tags: docs,release)
$ tasklane tasks list --all
[ ] #1 p1 write spec (tags: docs)
[ ] #2 p2 ship it (tags: docs,release)
$ tasklane tasks done 1
[x] #1 p1 write spec (tags: docs)
$ tasklane tasks list
[ ] #2 p2 ship it (tags: docs,release)
$ tasklane report summary
open=1 done=1 total=2
$ tasklane tick hello
tock:hello                             # async leaf via run_tokio
$ tasklane --version
tasklane 0.1.0
```

Intentional failing controls (all exit 2):

```text
$ tasklane bogus
error: unrecognized subcommand 'bogus' ... Usage: tasklane [OPTIONS] <COMMAND>
$ tasklane tasks add
error: the following required arguments were not provided: <title>
$ tasklane tasks done 99
no task #99
$ tasklane tasks add x --priority 9
priority must be between 0 and 5
```

Observed friction, recorded as evidence rather than smoothed over:

- Under `--json`, handlers returning `String` emit the raw text payload
  unchanged (no JSON envelope observed). Machine rendering of
  serializable/custom returns was not probed by this spike.
- `cargo clippy --all-targets` exits 0 with 3 `type_complexity`
  warnings on handler signatures: CLI parameters plus injected services
  make those signatures long by construction.
- Generated help shows no per-command descriptions (handlers carry no
  doc text in this spike).

## Unverified / out of scope

- Windows and macOS: only Linux was exercised here.
- Storage atomicity, locking, permissions and durability (POC-08 owns
  persistence semantics; Stage 07 owns configuration).
- Shell completions: the facade exposes none; nothing was generated.
- Live signal delivery: the `signals` feature is enabled and `.signals()`
  is opted in, but no signal was sent during this spike (the production
  signal-probe fixture covers delivery).
- `--json` envelope for serializable returns, planned execution,
  prompts, and AI/developer-experience surfaces (Stages 06/09).

## Implication and decision state

A complete multi-command application — tree, injection, hooks, sync and
async leaves, persistence, help/version, usage errors — works today
against the unreleased facade with no manual API underneath. The gaps
above are feature-surface and hardening gaps, not blockers for writing
such an app. No decision is recorded by this spike: follow-up is owned
by Stage 11 substages 11.15 (dogfooding) and 11.16 (public API review).
The facade README warning applies: APIs may change without notice.

## Open-evidence register

Feeds the new POC-14 entry (full-application dogfooding) in
[open-evidence.md](../../docs/specifications/open-evidence.md),
triggered by Stage 11.15.
