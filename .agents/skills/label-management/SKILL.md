---
name: label-management
description: Manage the label families of an Ailura repository.
when_to_use: Use when adding, renaming, retiring or batch-updating labels.
license: MIT
compatibility: Verifying the remote label set requires the GitHub CLI (gh).
metadata:
  author: Ailura
---

# Manage labels

A label is a family member, `family:member`. The separator is a convention, not a
constant.

## 1. Keep the shape

- Every label belongs to a family, even a one-member one: `pkg:cli`, not `cli`.
- Lowercase families and members; hyphenate the member, never the family.
- Read the separator from the label files and policy inputs: today `:`, and it can change.
- Do not invent a member in a core family; families and rules are in `AGENTS.md` and the
  label file.

## 2. Edit the sources

- The standard publishes the canonical set; `.github/labels.yml` adds labels and overrides
  fields by name.
- Every label has a quoted six-digit color; standard labels prefix the description with
  `[Ailura]`.
- Avoid color collisions: reuse the family color, or pick an unused hex.
- A rename keeps the old name in `aliases`: deleting it loses every issue association.

## 3. Batch update, for example a separator change

1. Freeze the current names: canonical file, local overrides and remote labels.
2. Map every old name to its new name; no label keeps the old separator.
3. Update every reader together: label files, template `labels:`, policy inputs
   (`type-labels`, `title-types`, `approved-label`, `auto-label-name`), docs and skills.
4. Apply with the labels workflow, never by delete-and-create. Without Actions, rename
   the labels by hand in the repository settings (a rename keeps associations) and verify
   the remote set.
5. Verify the remote set and that the gate still passes on a pull request.

## 4. Before finishing

- No bare label, no mixed separators, colors unique unless deliberate.
- The remote set matches the declared one: editing a file alone changes nothing.
