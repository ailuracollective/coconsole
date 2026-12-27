# coconsole tutorial

Build one small synchronous application with the public facade: three
top-level commands, a `task` group, one structured output that can render as
JSON, and one error path with its documented exit code. Each step compiles on
top of the previous one.

## 1. Add the dependency

```toml
[dependencies]
coconsole = { version = "0.0.0", features = ["json", "middleware"] }
serde = { version = "1", features = ["derive"] }
```

The `json` feature is optional: it installs the reserved `--json` global flag
and machine rendering, and backs the derive's JSON output. A text-only
application needs neither it nor serde.

## 2. Declare a command

```rust
use coconsole::prelude::*;

#[commands]
mod commands {
    use coconsole::prelude::*;

    #[derive(Args)]
    pub struct GreetArgs {
        #[positional] pub name: String,
        #[option(short = 's', help = "Uppercase the greeting")] pub shout: bool,
    }

    #[command]
    pub fn greet(#[args] args: GreetArgs) -> String {
        if args.shout {
            format!("HELLO, {}", args.name.to_uppercase())
        } else {
            format!("hello, {}", args.name)
        }
    }
}
```

`#[commands]` marks the module whose `#[command]` functions are registered.
`#[derive(Args)]` groups the inputs: `#[positional]` fields become positionals
and `#[option]` fields named options. The return type becomes the command's
output, and a `String` renders as text by default.

## 3. Add structured output

```rust
use std::fmt;

#[derive(CommandOutput, serde::Serialize)]
#[coconsole(json)]
pub struct Status {
    running: bool,
    version: &'static str,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "running: {}, version: {}", self.running, self.version)
    }
}

#[command]
pub fn status() -> Status {
    Status { running: true, version: "0.1.0" }
}
```

`#[derive(CommandOutput)]` renders text from `Display` and preserves the
returned value; `#[coconsole(json)]` opts into JSON capability, and serde
supplies the payload. Nothing is hand-written. Both items live inside the
`commands` module.

## 4. Report a classified error

```rust
#[derive(Args)]
pub struct AddArgs {
    #[positional] pub title: String,
}

#[command]
pub fn add(#[args] args: AddArgs) -> Result<String, CommandError> {
    if args.title.trim().is_empty() {
        return Err(CommandError::invalid_usage("task title must not be empty"));
    }
    Ok(format!("added task: {}", args.title))
}
```

`CommandError` classifies the failure; the framework decides process status
and framing. Invalid usage exits 2. With `--json`, the same failure becomes
one machine error document.

## 5. Group a command

```rust
#[commands]
pub mod task {
    use coconsole::prelude::*;

    #[command]
    pub fn list() -> String {
        "tasks:\n1. write the tutorial\n2. run it".to_string()
    }
}
```

A `#[commands]` module nested inside another registers as a group named after
the module (`task` here), so `task list` resolves without manual registration.

## 6. Wrap a command with middleware

```rust
#[middleware]
fn trace<T>(#[next] next: Next<'_, T>) -> Outcome<T> {
    eprintln!("-> {}", next.path().join(" "));
    next.run()
}
```

Then annotate `greet` with `#[command(middleware = [trace])]`. Middleware is
typed around the handler call: `T` is the handler's output, `Next` is the rest
of the chain, and the list composes at compile time with the first entry
outermost. It is declared per command and may be synchronous or
asynchronous: an async handler requires async middleware, and a sync handler
requires sync middleware.

## 7. Compose the application

```rust
app! {
    name: "getting-started",
    services: [],
    commands: [crate::commands],
    hooks: []
}

fn main() -> Run {
    app::run()
}
```

`app!` composes every command module, validates the tree and generates a module
(`app` by default) with `build` and `run`. `Application` is the composition
draft; the validated result is one `App`. `run()` returns a pending value that
`main` returns directly for the synchronous path; awaited inside an async
`main`, it drives the asynchronous path instead.

## 8. Run it

```sh
cargo run -- greet world                # hello, world
cargo run -- greet --shout world        # HELLO, WORLD
cargo run -- --json status              # {"running":true,"version":"0.1.0"}
cargo run -- status                    # running: true, version: 0.1.0
cargo run -- add ""                    # stderr: task title must not be empty (exit 2)
cargo run -- task list                 # tasks: ...
cargo run -- --json add ""             # one machine error document (exit 2)
```

`--help` and `--version` render without constructing services or starting a
runtime.

## Next

- [How-to guides](how-to.md) for one problem at a time.
- [Reference](reference.md) for the whole public surface.
