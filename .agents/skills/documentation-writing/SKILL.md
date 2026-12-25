---
name: documentation-writing
description: Write a Markdown document that follows the Ailura criteria.
when_to_use: Use when creating or updating a .md file, such as a README, AGENTS.md, a doc or a skill.
license: MIT
metadata:
  author: Ailura
---

# Write documentation

Write the file where it lives, against the criteria the standard defines. Do not invent a
format.

## 1. Find the criteria

Use the `standards-guidance` skill; do not look the criteria up again here. If it is not
installed, read the repository's `AGENTS.md` and the template for the kind of file.

Typical matches: `README.md`, `AGENTS.md`, `docs/`, a `SKILL.md` (also the `skill-writing`
skill), and issue or pull request text (also their writing skills).

## 2. Plan

- State in one sentence what the reader must be able to do after reading.
- Keep only what changes that: no background essay, no restated standard.
- Choose the smallest structure that delivers it, reusing the repository's headings and
  terms.
- Split when the file stops serving one purpose: sibling files at the same level when the
  parts can be independent documents, a directory named after the original when they stay
  coupled, and siblings when both apply. Update the index and the links.

## 3. Write

- Imperative and concise; one term per concept.
- Lead with the outcome, then the steps or the evidence.
- Link the authoritative source instead of copying it.
- Keep short examples inline; move long ones to a supporting file linked from the step.
- Never state a claim you have not verified in this repository.

## 4. Evaluate against the standard

Run the `documentation-review` skill on the written file before finishing; if it is not
installed, review structure, facts, links, context and language by hand. Fix blockers and
shoulds, and keep a nit only when it is deliberate.

Report the path, what changed, and the review verdict.

Do not merge or approve without explicit authorization.
