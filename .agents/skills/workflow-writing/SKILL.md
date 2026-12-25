---
name: workflow-writing
description: Write and review GitHub Actions workflows for an Ailura repository.
when_to_use: Use when creating, editing, reviewing or debugging a workflow.
license: MIT
compatibility: Requires GitHub Actions; verify locally with actionlint and the repository's workflow validator.
metadata:
  author: Ailura
---

# Write a workflow

A workflow holds credentials: give it the least privilege, an explicit trigger and a
fallback when the gate is absent.

## 1. Read and look for an existing owner

Read the installed `AGENTS.md`, `policy.yml` and the workflow you are changing; use
`standards-guidance` for anything else. Check which check names other files and branch
protection depend on.

Before writing, search the other workflows for one that already does the task. If one
does, offer options instead of duplicating: reuse it as is, extend it, call it as a
reusable workflow, or split it if it now serves two purposes.

## 2. One responsibility per workflow

- One workflow per outcome and trigger set; do not mix unrelated jobs.
- One job per purpose, named by the check it reports: the name is a contract.
- Name steps by their action; comment only a non-obvious reason, never the YAML.
- Two spaces, no tabs, no CRLF, `"on":` quoted.

## 3. Spend the minimum

- Trigger narrowly (`branches`, `paths`, `types`) instead of on every event.
- Use the smallest runner that works, a short `timeout-minutes`, and no matrix without
  real combinations.
- `concurrency` with `cancel-in-progress` when runs are idempotent; never cancel a release
  in flight.
- Cache with `ucache` when it removes real work (see Toolbox), and upload only the
  artifacts you need, with short retention.
- Reuse jobs and workflows instead of repeating setup.

## 4. Minimum permissions and tools

- `permissions: {}` at the top; each job grants only what it needs, and `contents: write`
  only when it writes.
- Pin every action to a full commit SHA with a version comment; never a branch or a bare
  tag, which can move. Keep the repository and version in the comment.
- `persist-credentials: false` on checkout unless credentials are required.
- Pass shared values through `env`, and never interpolate untrusted input into `run:`.

## 5. Name secrets and variables

- Secrets: `AILURA_<PURPOSE>_TOKEN`, uppercase snake case, named by function, never by
  person.
- Variables: `<DOMAIN>_<PURPOSE>` (AILURA by default), uppercase snake case, for
  non-sensitive configuration.
- One secret per function: never merge them or reuse a token for another purpose.
- Non-sensitive settings are variables, never secrets; values never enter the repository.
- The bot in Ailura workflows is AiluraKitty: a comment-author check matches the account
  that owns the token.

## 6. Prohibitions

Style: no unpinned action, no implicit permissions, no job that runs steps without a
timeout, no unquoted `on`, no tab indentation.

Function:

- Never run pull-request head code with secrets or a write token; `pull_request_target`
  checks out the base and never executes the head.
- Never grant `contents: write` to a job that only reads.
- Never reuse `GITHUB_TOKEN` for a release or a status comment where the standard
  separates tokens.
- Never merge, approve, tag or release from automation unless that is its authorized
  purpose.
- Never duplicate an action to drop a dependency.

## 7. Dependencies between workflows

- Reusable workflow: declare `on: workflow_call` with typed `inputs` and `secrets`; the
  caller passes only what it needs.
- Local action: reference it by path; it must exist in the repository.
- Prefer `needs` inside one workflow; use `workflow_run` only when required, and treat its
  payload as untrusted.
- Shared templates: a change to one copy must reach the others through
  `standard-sync.yml`; never let copies diverge silently.
- No cycles: a workflow cannot call itself, directly or through a chain.

## 8. Verify

Run `actionlint` and the repository's workflow validator when they are available;
otherwise re-read the diff by hand. Check permission and trigger changes, and confirm the
check names still match the required contexts.

## Toolbox

To consult the list of approved tools for common use, see
[references/toolbox.md](references/toolbox.md).
