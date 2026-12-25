---
name: documentation-review
description: Review a Markdown document against the Ailura criteria.
when_to_use: Use when reviewing or auditing a .md file, or before merging one.
license: MIT
metadata:
  author: Ailura
---

# Review documentation

Read the file, decide which criteria apply, and report. Do not rewrite it unless asked.

## 1. Find the criteria

Use the `standards-guidance` skill; do not look the criteria up again here. If it is not
installed, read the repository's `AGENTS.md` and the template for the file you review.

Typical matches: `README.md`, `AGENTS.md`, a `SKILL.md` (also the `skill-writing` skill),
and issue or pull request text (also their writing skills).

## 2. Check

- Structure: every required heading is present, in order, and filled.
- Facts: claims are true of this repository; no placeholders except the ones a template
  requires, no template text or invented paths.
- Links: referenced paths exist, and an external link never replaces stating a rule.
- Context: no restated standard, no duplicated rule, and nothing that does not change what
  the reader does.
- Language: imperative, concise, one term per concept.

## 3. Report

One finding per line: severity (`blocker`, `should`, `nit`), location, problem, and the
rule it breaks (path or link). End with a verdict: approve, approve with nits, or changes
requested.

Do not edit the file, approve, or merge without explicit authorization.
