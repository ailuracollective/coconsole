# coconsole-validation design notes

Detailed documentation for `coconsole-validation`; the [README](../README.md) is
the entry point.

## What the crate owns

Reusable primitive validation rules shared by configuration fields and command
input, with one error type and one `Validator` contract.

## Module map

- `types`: per-type entry points, 1:1 with garde's rules, in one file per
  subtype (`int`, `float`, `collections`, `required`, `inner`, `matches`,
  `string`). Numeric rules delegate
  to garde's `range`; length rules to its `chars`/`bytes`/`utf16`/`simple` (and
  `graphemes` behind `unicode`) modes; text and format rules to their garde
  counterparts. Applicability is compiler inference, so aliases resolve exactly
  like the types they name.
- `ValidationError`: carries the field and a rule message. Built-in rules never
  include the offending value, and custom validators must uphold the same rule.
- `Validator`: the contract for stateful or domain checks that are not free
  functions.
- No macro-support module: the `#[validate(...)]` grammar parser and code
  generation live in `coconsole-macros`, so runtime consumers never compile
  `syn`/`quote` through this crate.

## Feature matrix

Features mirror garde's own names. `default = ["garde"]` keeps default builds on
garde's minimal tree; `full` opts into every rule (`email`, `email-idna`, `url`,
`credit-card`, `phone-number`, `pattern`, `unicode`, `rust_decimal`).

## Invariants

- The crate has no internal dependencies and no configuration-loading or
  CLI-parsing behavior.
- Rule applicability is never decided by macro spelling alone.
- Error messages are redaction-safe by construction.

## Verification

```sh
cargo test -p coconsole-validation --locked
cargo clippy -p coconsole-validation --all-targets --locked -- -D warnings
```
