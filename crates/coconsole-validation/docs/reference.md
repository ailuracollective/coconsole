# coconsole-validation reference

The crate's public surface. [Design notes](design.md) explain the architecture,
[how-to guides](how-to.md) show usage, and
`cargo doc -p coconsole-validation --open` renders item-level Rustdoc.

## Error

`ValidationError` (re-exported at the crate root) is the single failure type:

| Member | Contract |
| --- | --- |
| `ValidationError::new(field, message)` | Builds a failure. The message is rule-provided and never a field value. |
| `field()` | The field name or canonical path that failed. |
| `message()` | The rule's message. |
| `Display` | `field: message`, or just the message when the field is empty. |
| `Error` | Implements `std::error::Error` with no source chain. |

Built-in rules never include the checked value. The blanket `Validator`
adapter copies a custom error's `Display` text verbatim, so custom validators
must not format the value either.

## Validator

```rust
pub trait Validator<Value: ?Sized> {
    fn validate(&self, value: &Value, field: &str) -> Result<(), ValidationError>;
}
```

- Object-safe per concrete `Value` (`dyn Validator<u16>` works).
- Blanket adapter: any `Fn(&Value) -> Result<(), E>` with `E: Display` is a
  `Validator`, with `field` as the error's field and the closure error as the
  message.

## Rule entry points (`types`)

Every function has the same shape: it takes the value, the rule argument and
the field name, and returns `Result<(), ValidationError>`. They delegate to
the garde rule of the same name; type applicability is compiler inference
through garde's traits.

| Module | Entry points |
| --- | --- |
| `types::int` / `types::float` | `check_min`, `check_max` (garde `range`) |
| `types::collections` | `check_min_length`, `check_max_length` (item count) |
| `types::required` | `check_required` for `Option` |
| `types::inner` | `check_inner` per element |
| `types::matches` | `check_matches`, `check_matches_option` (cross-field equality) |
| `types::string` | `check_min_length`, `check_max_length`, `check_min_length_bytes`, `check_max_length_bytes`, `check_min_length_utf16`, `check_max_length_utf16`, `check_min_length_graphemes`, `check_max_length_graphemes`, `check_ascii`, `check_alphanumeric`, `check_ip`, `check_contains`, `check_prefix`, `check_suffix`, `check_email`, `check_url`, `check_credit_card`, `check_phone_number`, `check_pattern` |

Feature-gated text rules exist only when the matching feature is on:
`email`, `url`, `credit-card`, `phone-number`, `pattern` and `unicode`
(graphemes). `email-idna` strengthens `check_email` for IDNA domains and
`rust_decimal` supports decimal types; neither adds a separate entry point.

## Features

| Feature | Effect |
| --- | --- |
| `garde` (default) | Enables the garde-backed rule entry points |
| `email`, `email-idna`, `url`, `credit-card`, `phone-number` | The matching garde rule |
| `pattern` | Pattern matching (adds `regex`) |
| `unicode` | Grapheme-aware length rules |
| `rust_decimal` | `rust_decimal` support |
| `full` | Every rule feature above |

## Guarantees

- One error type serves every consumer (configuration and command input).
- No configuration loading, command parsing or workspace dependency lives
  here.
- The `#[validate(...)]` grammar is parsed and expanded in
  `coconsole-macros`; this crate only exposes the runtime entry points.
