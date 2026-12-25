# coconsole-validation how-to

Short recipes for one task each. The [reference](reference.md) lists every item
and the [design notes](design.md) explain the feature matrix. This is the
complete validation guide: configuration and command input point here.

## Validate a number with bounds

```rust
use coconsole_validation::types;

types::int::check_min(&8080_u16, &1, "server.port")?;
types::int::check_max(&8080_u16, &65535, "server.port")?;
```

`types::int` and `types::float` share the same ordered bounds. Every entry
point returns `Result<(), ValidationError>`; `field` is the path reported on
failure, and the checked value is never part of the message.

## Validate text

```rust
use coconsole_validation::types;

let name = String::from("coconsole");
types::string::check_min_length(&name, 3, "app.name")?;
types::string::check_max_length_bytes(&name, 64, "app.name")?;
types::string::check_ascii(&name, "app.name")?;
types::string::check_contains(&name, "console", "app.name")?;
```

Length rules come in chars (default), bytes, UTF-16 and graphemes (behind
`unicode`) variants. Format rules such as `check_email`, `check_url`,
`check_pattern` or `check_credit_card` exist only when their feature is on;
see the [feature matrix](reference.md#features).

## Validate an optional value

```rust
use coconsole_validation::types;

let port: Option<u16> = Some(8080);
types::required::check_required(&port, "server.port")?;
if let Some(port) = port {
    types::int::check_min(&port, &1, "server.port")?;
}
```

`required` checks presence only: `None` fails and `Some(_)` passes regardless
of the inner value, so pair it with the subtype rules.

## Validate every element of a collection

```rust
use coconsole_validation::{Validator, ValidationError, types};

struct Even;

impl Validator<u16> for Even {
    fn validate(&self, value: &u16, field: &str) -> Result<(), ValidationError> {
        if value.is_multiple_of(2) {
            Ok(())
        } else {
            Err(ValidationError::new(field, "must be even"))
        }
    }
}

types::inner::check_inner(&vec![2_u16, 4], &Even, "ports")?;
```

`check_inner` accepts `Vec<T>` and arrays, stops at the first failure and
re-paths it as `ports[1]`. `types::collections` measures item counts with
`check_min_length` and `check_max_length`.

## Compare two fields

```rust
use coconsole_validation::types;

let password = String::from("s3cret");
let confirm = String::from("s3cret");

types::matches::check_matches(&confirm, "password", &password, "confirm")?;
types::matches::check_matches_option(&confirm, "password", Some(&password), "confirm")?;
```

The failure names the sibling field only, never either value, so secret fields
stay redacted. The `_option` variant treats an absent sibling as a mismatch.

## Write a custom validator

```rust
use coconsole_validation::{ValidationError, Validator};

struct NonZero;

impl Validator<u16> for NonZero {
    fn validate(&self, value: &u16, field: &str) -> Result<(), ValidationError> {
        if *value == 0 {
            return Err(ValidationError::new(field, "must not be zero"));
        }
        Ok(())
    }
}

NonZero.validate(&8080, "server.port")?;
```

The trait is object-safe per concrete value (`dyn Validator<u16>` works) for
registries that hold heterogeneous validators. Never format the checked value
into the message: errors can reach logs.

## Reuse a function as a validator

```rust
use coconsole_validation::Validator;

fn nonempty(value: &str) -> Result<(), &'static str> {
    if value.is_empty() {
        Err("must not be empty")
    } else {
        Ok(())
    }
}

nonempty.validate("coconsole", "app.name")?;
```

Through the blanket adapter, any `Fn(&Value) -> Result<(), E>` with
`E: Display` is a `Validator`; the error text becomes the message verbatim.

## Read the failure

```rust
use coconsole_validation::ValidationError;

let error = ValidationError::new("server.port", "must be greater than 0");

assert_eq!(error.field(), "server.port");
assert_eq!(error.message(), "must be greater than 0");
assert_eq!(error.to_string(), "server.port: must be greater than 0");
```

`Display` renders `field: message`, or the message alone when the field is
empty. It is a `std::error::Error` with no source chain.

## Use it from configuration

```rust
// The consumer also declares `coconsole-config` with `validation`.
use coconsole::Config;
use coconsole_config::{Config as _, ValidationError, Validator, types};

#[derive(Config)]
struct AppConfig {
    #[config(path = "server.port")]
    #[validate(int(min = 1, max = 65535))]
    port: u16,
}

let app = AppConfig { port: 8080 };
let result: Result<(), ValidationError> = app.validate();
types::int::check_min(&app.port, &1, "server.port")?;
```

`ValidationError` is always re-exported by `coconsole-config`; `Validator` and
`types` appear when its `validation` feature is on. Loading and merging live in
its [how-to](../../coconsole-config/docs/how-to.md).

## Use it from a command

```rust
use coconsole::{Args, CommandError, command};
use coconsole_validation::{ValidationError, Validator};

struct EvenPort;

impl Validator<u16> for EvenPort {
    fn validate(&self, value: &u16, field: &str) -> Result<(), ValidationError> {
        if value.is_multiple_of(2) {
            Ok(())
        } else {
            Err(ValidationError::new(field, "must be even"))
        }
    }
}

#[derive(Args)]
struct ServeArgs {
    #[validate(int(min = 1, max = 65535))]
    #[positional]
    port: u16,
    #[validate(custom = EvenPort)]
    #[option(short = 'w')]
    workers: u16,
}

#[command]
fn serve(#[args] args: ServeArgs) -> Result<String, CommandError> {
    Ok(format!("port={} workers={}", args.port, args.workers))
}
```

Command input validation runs at bind/invoke time, before the handler, and a
failure becomes `CommandError::invalid_usage` (exit status 2). The consumer
enables the facade's `validation` feature, which re-exports this crate's
`ValidationError`, `Validator` and `types`.

## Choose the attribute grammar

`#[validate(...)]` on `Args` fields, `#[command]` parameters and `Config`
fields expands to calls into these entry points. The rule grammar
(`int(min = ...)`, `custom = ...`, `inner = ...`, `matches = ...`,
`function = ...`) is tabled in the
[macros reference](../../coconsole-macros/docs/reference.md#validate-grammar).
