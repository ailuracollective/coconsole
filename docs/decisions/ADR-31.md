# ADR-31: Clap parity for `--json` repeats and styled help

## Status

Proposed. The maintainer directed this change in the dogfooding
session of 2026-12-12, recorded in the feature logbook
`odd/tasks/clap-parity-rendering.md`; acceptance is to be recorded at
PR review per the change process. This partially supersedes the
repeat-idempotence rule in the SPEC-16 "Global layer" paragraph under
ADR-16; ADR-16 otherwise remains in force, and the supersession
completes only if this record is accepted.

## Context

The Stage 11.15 dogfooding experiments built the same application on
the facade (`experiments/11-15-full-console-app`) and on pure Clap
derive (`experiments/11-15-clap-tasklane`). Both binaries produced
identical command output, exit codes and data files, but diverged in
two framework-controlled behaviors:

- `--json` repeats: the facade built-in used `ArgAction::Count`, so
  repeating it at one scope level was idempotent (SPEC-16, a deliberate
  deviation from application boolean globals). Vanilla Clap's global
  `bool` accepts the flag at any level and across levels, but a
  same-level repeat is a parse error (exit 2).
- Help styling: vanilla Clap writes styled help (bold/underlined
  headings) to a terminal. The facade compiled Clap without its
  `color` feature, and its parser converts Clap help/errors to plain
  `String` outcomes for the output pipeline, so styled output was
  impossible on any stream.

## Decision

1. The built-in `--json` uses `ArgAction::SetTrue` and follows
   ordinary Clap boolean-global semantics: present at any scope
   level, never bound to a handler, a same-level repeat is invalid
   usage (exit 2), and occurrences at different levels still select
   machine mode.
2. A new opt-in facade feature `color` forwards `clap/color` (default
   stays empty; builds without it resolve no `anstream` dependency).
3. With `color` on, the parser renders help and parse-error text with
   Clap styles preserved, and the output pipeline strips ANSI unless
   writing a process entry in text rendering to a stream that passes
   the styled-output decision (terminal plus `NO_COLOR`/`CLICOLOR`/
   `CLICOLOR_FORCE`/`TERM=dumb` rules). Captured output and machine
   rendering are always plain, preserving SPEC-16's machine contract
   and the facade's message-styling boundary (06.07).

## Rationale

- Measured vanilla behavior (scratch crate, Clap 4.6.10): global
  `bool` accepted at root and leaf, same-level repeat exit 2
  ("cannot be used multiple times"), cross-level repeat accepted.
- Measured parity underneath: bypassing only the String conversion
  produced exactly the pure-Clap binary's 29 TTY escape sequences and
  identical styled samples, proving the styling engine is already
  Clap's; the conversion and the missing feature were the whole gap.
- The strip-at-write rule keeps every non-terminal surface (pipe,
  captured, machine JSON) byte-identical to today, so the change is
  confined to interactive terminals.

## Alternatives

- Keep `Count` idempotence: rejected by the maintainer decision;
  divergence from Clap was the complaint.
- Let Clap write help/errors directly, bypassing the pipeline:
  rejected; breaks captured entries, machine error documents and the
  single-pipeline guarantee.
- Add `color` unconditionally to the facade's Clap features:
  rejected; imposes `anstream` on every consumer and contradicts the
  empty-default feature contract (catalog still owned by 11.01).
- Render `Always` without stripping: rejected; pollutes pipes,
  captured buffers and machine documents (observed in the probe).

## Consequences

- Breaking: scripts repeating `--json` at one scope level now fail
  with exit 2; the `--json` help rendering loses its `...` suffix.
- Dependencies: `anstream`/`anstyle` enter the graph only when the
  new opt-in feature is enabled.
- Tests that pinned idempotent repeats are rewritten to Clap
  semantics; new unit coverage pins the strip and styled-decision
  rules. Follow-up: record acceptance at PR review and update the
  SPEC-16 traceability row if this record is accepted.

## References

- [SPEC-16](../specifications/runtime-and-io.md#spec-16) (affected
  paragraph), ADR-16 (execution and I/O), ADR-01 (declarative API).
- Experiments `11-15-full-console-app` and `11-15-clap-tasklane`;
  Stage 11.15 dogfooding, 11.16 public API review.
- Feature logbook: `odd/tasks/clap-parity-rendering.md`.

## Evidence

- Vanilla probe and TTY escape counts: recorded in the feature
  logbook (L2) with reproduction via the two experiment binaries
  (`script` pseudoterminal, byte counts, `cat -v` samples).
- Post-implementation matrix (facade suites with and without
  `color`, both experiment smokes, TTY/piped diffs, repeat matrix)
  is recorded in the logbook at task T5; Windows/macOS terminals are
  not yet probed and remain a stated limit.
