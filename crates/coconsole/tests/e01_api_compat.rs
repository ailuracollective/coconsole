use coconsole::Console;
use std::io::Cursor;

#[test]
fn e01_api_available_without_prompter() {
    let console = Console::builder()
        .input(Cursor::new(b"".to_vec()))
        .cancellation_token(None)
        .build();
    let _ = console.is_cancelled();
    let _ = Console::cancelled_error();
    let _ = console.capability(coconsole::Capability::Interactive);
    let _ = console.capabilities();
    // read_line available
    let mut buf = String::new();
    let _ = console.read_line(&mut buf);
}

#[cfg(feature = "prompter")]
#[test]
fn e01_prompt_methods_available_with_prompter() {
    use coconsole::{AutocompleteOptions, InputOptions, PasswordOptions};
    let console = Console::default();
    // just type-check method existence
    let _ = console.confirm("p");
    let _ = console.input("p", &InputOptions::default());
    let _ = console.password("p", &PasswordOptions::default());
    let _ = console.select("p", &[]);
    let _ = console.multiselect("p", &[], true);
    let _ = console.autocomplete("p", &AutocompleteOptions::default());
    let _ = console.spinner();
    let _ = console.progress_bar(1);
    let _ = console.confirmer::<i32>("p");
}
