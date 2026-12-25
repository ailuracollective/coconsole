---
name: documentation-architecture
description: Design and structure technical documentation by purpose.
when_to_use: Use when planning, classifying, auditing or reorganizing documentation, or when deciding which document a topic needs.
license: MIT
metadata:
  author: Ailura
---

# Design documentation

Organize by the reader's need, not by file or tool; write only what carries value.

## 1. Classify by need

| Need        | Shape                                                            | Assumes                   |
| ----------- | ---------------------------------------------------------------- | ------------------------- |
| Tutorial    | Teaches by doing, toward a concrete result                       | Little prior knowledge    |
| How-to      | Solves one practical problem                                     | The concepts are known    |
| Reference   | Describes elements precisely: API, config, types, errors, limits | Nothing; it is consulted  |
| Explanation | Why: architecture, decisions, trade-offs, history                | Interest in understanding |

Do not force every topic into all four: write only the categories that add value.

## 2. Choose complementary forms

- **ADR**: context, decision, alternatives, consequences, status. **Invariants**: what
  must remain true whatever the implementation.
- **Boundaries**: responsibilities, ownership, dependencies, interfaces, exclusions.
  **Intent**: why an abstraction exists, not only what it does.
- **Negative**: non-goals, unsupported behavior, prohibited approaches. **Contracts**:
  observable guarantees, requirements, limits.
- **Context**: enough to understand a component without the project. **Examples**:
  minimal, realistic, correct.

## 3. Establish the source of truth

1. Inspect the implementation and existing docs; find the authoritative source.
2. Separate verified behavior from intent; record contradictions and open questions.
3. Never invent details or change a decision; mark uncertainty when evidence is thin.

## 4. Cover the component

Purpose, responsibilities and non-responsibilities, interfaces, dependencies, boundaries,
invariants, lifecycle, supported and unsupported behavior, constraints, decisions and
examples. Skip what does not apply.

## 5. Write and review

- Delegate the file to `documentation-writing`, review it with `documentation-review`, and
  link related documents instead of reproducing them.
- Separate fact, intent, constraint and recommendation, and stable concepts from
  implementation detail.
- Ask a targeted question when essential information is missing; never fill it in.
- A document that fails accuracy, clarity, purpose, structure, completeness, consistency,
  traceability, maintainability or agent usability is not done.
