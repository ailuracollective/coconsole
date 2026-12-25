---
name: adr-writing
description: Write, evaluate and maintain Architecture Decision Records.
when_to_use: Use when a decision will outlive its feature, when reviewing an ADR, or when deciding whether a change deserves one.
license: MIT
metadata:
  author: Ailura
---

# Write an ADR

An ADR records one decision that outlives the work that produced it, with its reasoning.
It is not a task document, an accepted one is never rewritten, and task-local reasoning
does not belong here.

## 1. Decide whether it deserves an ADR

Write one only when the decision changes a boundary, a significant dependency, a
technology, a public contract or a system-wide convention; is expensive to reverse; or
resolves a real trade-off. Keep everything else in the feature or pull request document.

## 2. Use the MADR shape

Minimal: title, status, context, decision, consequences. Complete, for a significant or
controversial decision: add drivers, considered options and references. Search the
existing ADRs first and link, depend on or supersede them; never assume an accepted ADR is
still implemented.

- **Status**: Proposed, Accepted, Rejected, Deprecated or Superseded.
- **Context**: situation, constraints, requirements and quality attributes.
- **Drivers**: only the criteria that actually decide it.
- **Options**: what each involves, its pros and cons, and why it was rejected.
- **Outcome**: what was decided, included and excluded, with constraints or assumptions.
- **Consequences**: positive and negative, including migration, operations and flexibility.

## 3. Keep the evidence honest

Distinguish verified fact, observation, requirement, assumption, hypothesis, opinion and
prediction. Never fabricate an alternative or claim an option was evaluated. Record
uncertainty when evidence is thin, and note that a rejected option is not inferior in
general.

## 4. Keep the record

Proposed (hypotheses apart from facts), Accepted (the record of the choice), Rejected
(keep the reasons), Deprecated (no longer recommended), Superseded (link the successor,
keep the original intact). When an accepted decision changes, write a new ADR and link both.
Keep the status `Proposed` until a person or body named in the ADR approves it; a request
to record it, or its implementation, is not approval.

The file is the record: an index or memory entry is a disposable pointer, rebuildable from
the repository, never the authority for a status or a decision.

## 5. Write and review

- Delegate the file to `documentation-writing`, and review it with `documentation-review`.
  If either is not installed, follow this format and review it by hand.
- Concise technical English: concrete statements, explicit trade-offs, no marketing;
  tables to compare, diagrams only when they help.
- It must stand alone without the original conversation.
