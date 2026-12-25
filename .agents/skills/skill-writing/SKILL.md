---
name: skill-writing
description: Write or review an Ailura agent skill.
when_to_use: Use when creating a new SKILL.md or editing an existing one.
license: MIT
metadata:
  author: Ailura
---

# Write a skill

A skill is an opt-in procedure loaded when the task matches, not reference material.

## Format

Path: `.agents/skills/<name>/SKILL.md`, one directory per skill. The directory and the
frontmatter `name` match, lowercase and hyphenated. The directory may also hold, only
when the skill needs them:

- `references/` for material read on demand (long examples, tables, detail),
  `scripts/` for real executable code, `assets/` for anything else.

```yaml
---
name: <name>
description: <what it does>.
when_to_use: Use when <trigger>.
license: MIT
metadata:
  author: Ailura
---
```

- `name` and `description` are mandatory; every other field is optional.
- `description` says what the skill does; the trigger goes in `when_to_use`, which is
  appended to it in the listing and shares its length cap.
- `when_to_use` is a Claude Code field: a host that reads only the open Agent Skills spec
  may ignore it. Keep the body's first lines enough to recognize the trigger.
- `compatibility` is optional: a string of at most 500 characters naming environment
  requirements, such as a required CLI.
- `allowed-tools` and `disallowed-tools` are optional tool lists. Without them, propose
  the concrete minimal tools and the ones excluded for safety by name, then wait for the
  developer's explicit confirmation before writing them. If a requested tool exceeds the
  task or adds risk, warn and require explicit confirmation before adding it.
- `license` is `MIT` and `metadata.author` is `Ailura` by default, or the developer's
  values. A custom field such as `author` lives under `metadata`, never at the top level.

## Body

- One topic per skill, in imperative steps. No background essay, no duplicated rules.
- Before writing, check the existing skills in `.agents/skills/*/SKILL.md`. If one already
  covers the use completely, tell the developer and suggest reviewing it internally:
  this is advice, not a block, so act on their decision. Prefer using that skill from the
  new one over copying it.
- State a hard environment requirement (a CLI, a service, a platform) in the optional
  `compatibility` field, with the fallback when it is absent; keep it under 500 characters.
- Link the standard instead of restating it, and stay out of its internals: a skill never
  overrides the standard, a template or the repository's instructions, and carries no
  file, command or layout that only the standards repository has. Name a public artifact
  only when the procedure needs it.
- Optimize context: keep the procedure in `SKILL.md`, short examples inline and longer
  ones in `references/` linked from the step; every line must change the agent's behavior.
