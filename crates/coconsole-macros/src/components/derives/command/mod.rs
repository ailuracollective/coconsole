//! `#[derive(Command)]` component: a derive over a plain struct whose
//! fields declare the command's public inputs. Each field carries
//! exactly one of `#[option(...)]` (a named option; keys `short`,
//! `long`, `help`, `aliases`, `required`, closed `values`, and the
//! flag rules `default`/`requires`/`conflicts`), `#[positional(...)]`
//! or `#[args(...)]` (a grouped input from another `Command` struct's
//! `PUBLIC_INPUTS`); the struct may carry
//! `#[command(name = "...", aliases = ["..."])]` for its effective
//! name and alias spellings. Declared spellings are validated at
//! expansion time, and the expansion generates the `COMMAND_IDENTITY`
//! and `PUBLIC_INPUTS` associated constants.

mod expand;
mod options;

pub(crate) use expand::expand;
