---
name: issue-writing
description: Write a GitHub issue that follows the ailuracollective standard.
when_to_use: Use when opening, drafting, or reviewing an issue.
license: MIT
compatibility: Requires the GitHub CLI (gh); without it, ask the developer to open or edit the issue.
metadata:
  author: Ailura
---

# Write an issue

An issue is the task contract: why the work exists, the observable outcome, what is
included, and how completion is recognized. Describe the result, not the implementation,
unless the implementation is the requirement. The forms in `.github/ISSUE_TEMPLATE/`
are the reference for each type's fields.

## 1. Choose exactly one type

| Type          | Template            | `title:`          | Label                |
| ------------- | ------------------- | ----------------- | -------------------- |
| `feat`        | `feat.yml`          | `"feat: "`        | `type:feature`       |
| `fix`         | `bug.yml`           | `"fix: "`         | `type:bug`           |
| `improvement` | `improvement.yml`   | `"improvement: "` | `type:improvement`   |
| `chore`       | `maintenance.yml`   | `"chore: "`       | `type:task`          |
| `test`        | `test.yml`          | `"test: "`        | `type:task`          |
| `docs`        | `docs.yml`          | `"docs: "`        | `type:documentation` |
| `spike`       | `investigation.yml` | `"spike: "`       | `type:task`          |

Do not derive the type from the filename: some are historical (`bug.yml`,
`maintenance.yml`, `investigation.yml`).

## 2. Write the body

Common sections, in this order; each answers a different question, without repeating:

- **Context** (required): what is true today and why the work exists, with evidence.
- **Goal** (required): the observable outcome, in one sentence.
- **Scope** (required): the boundary of what is included; not a second goal.
- **Acceptance criteria** (required): checkable conditions showing the goal is met; none
  is an implementation step.
- **Non-goals**, **Constraints**, **References**: only when they prevent ambiguity, and
  omitted rather than written as "N/A". References are authoritative links or paths; a
  path is a navigation hint unless the issue says modifying it is required.

Type-specific sections: **Bug** (`fix:`): Observed behavior, Expected behavior,
Reproduction. **Spike** (`spike:`): Question, Deliverable.

## 3. Classify and label

At most one `complexity:*`; `status:ready` requires exactly one. `low`: clear scope and
approach; `medium`: bounded choices; `high`: unknowns, cross-cutting impact or risk;
`unknown`: insufficient evidence, until it supports another.

Apply the type label and `status:needs-review`; a maintainer applies one `complexity:*`
during classification. Never set `status:ready` yourself. Change labels when evidence
changes, and never leave conflicting `complexity:*`.

## 4. Before opening

- Title `<prefix><summary>`, using the type's prefix.
- Search for an existing issue first and link it instead of duplicating.
- Inspect the referenced files or state what is uncertain; do not invent repository facts.

## 5. Migrating existing issues

Do not rewrite old bodies: only new issues use the current standard, and old filenames
stay as aliases. When adopting complexity labels, audit existing issues, especially
`status:ready`, and add exactly one `complexity:*`, using `unknown` when evidence is thin.
