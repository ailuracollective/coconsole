//! Item generation inside an existing project.
//!
//! The project contract is marker-based: each declarative area file
//! (`src/commands/surface.rs`, `src/services/surface.rs` and
//! `src/hooks/surface.rs`) carries one
//! `// coconsole:generated-<section>:begin` / `:end` pair per section, and new
//! items are inserted before the end marker. Missing or duplicated markers are
//! refused instead of guessed, and the file is replaced atomically.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Kind of declarative item a generator writes.
#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// A `#[command]` handler with its `Args` group.
    Command,
    /// A `#[service]` constructor.
    Service,
    /// A `#[singleton]` constructor.
    Singleton,
    /// A `#[before]` lifecycle hook.
    BeforeHook,
    /// An `#[after]` lifecycle hook.
    AfterHook,
    /// A `#[finally]` lifecycle hook.
    FinallyHook,
}

impl Item {
    /// The user-facing noun for messages.
    fn noun(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Service => "service",
            Self::Singleton => "singleton",
            Self::BeforeHook | Self::AfterHook | Self::FinallyHook => "hook",
        }
    }

    /// Project-relative file owning this item's section. `mod.rs` files are
    /// barrels, so the declarative module lives in `surface.rs`.
    pub(crate) fn path(self) -> &'static str {
        match self {
            Self::Command => "src/commands/surface.rs",
            Self::Service | Self::Singleton => "src/services/surface.rs",
            Self::BeforeHook | Self::AfterHook | Self::FinallyHook => "src/hooks/surface.rs",
        }
    }

    /// The opening and closing markers of the item's section. Services and
    /// singletons share the `services` module, so they share its markers;
    /// every hook phase shares the `hooks` module.
    pub(crate) fn markers(self) -> (&'static str, &'static str) {
        match self {
            Self::Command => (
                "// coconsole:generated-commands:begin",
                "// coconsole:generated-commands:end",
            ),
            Self::Service | Self::Singleton => (
                "// coconsole:generated-services:begin",
                "// coconsole:generated-services:end",
            ),
            Self::BeforeHook | Self::AfterHook | Self::FinallyHook => (
                "// coconsole:generated-hooks:begin",
                "// coconsole:generated-hooks:end",
            ),
        }
    }

    /// The block template; `{{name}}` is the item name and `{{type}}` its
    /// upper-camel-case form.
    fn template(self) -> &'static str {
        match self {
            Self::Command => COMMAND_BLOCK,
            Self::Service => SERVICE_BLOCK,
            Self::Singleton => SINGLETON_BLOCK,
            Self::BeforeHook => BEFORE_HOOK_BLOCK,
            Self::AfterHook => AFTER_HOOK_BLOCK,
            Self::FinallyHook => FINALLY_HOOK_BLOCK,
        }
    }

    /// The companion type the generated code declares, if any.
    fn declared_type(self, type_name: &str) -> Option<String> {
        match self {
            Self::Command => Some(format!("{type_name}Args")),
            Self::Service | Self::Singleton => Some(type_name.to_owned()),
            Self::BeforeHook | Self::AfterHook | Self::FinallyHook => None,
        }
    }

    /// Parses the item kind accepted by the `generate` command.
    ///
    /// # Errors
    ///
    /// Returns the user-facing reason when `kind` or `phase` is invalid, or
    /// when `phase` is supplied for a non-hook item.
    pub(crate) fn parse_kind(kind: &str, phase: Option<&str>) -> Result<Self, String> {
        let item = match kind {
            "command" => Self::Command,
            "service" => Self::Service,
            "singleton" => Self::Singleton,
            "hook" => return Self::parse_hook(phase),
            other => {
                return Err(format!(
                    "unknown item kind {other:?}: expected command, service, singleton or hook"
                ));
            }
        };
        if phase.is_some() {
            return Err("--phase only applies to `generate hook`".to_owned());
        }
        Ok(item)
    }

    /// Selects the hook declaration for an optional phase.
    ///
    /// # Errors
    ///
    /// Returns the user-facing reason when `phase` is unknown.
    pub(crate) fn parse_hook(phase: Option<&str>) -> Result<Self, String> {
        match phase.unwrap_or("before") {
            "before" => Ok(Self::BeforeHook),
            "after" => Ok(Self::AfterHook),
            "finally" => Ok(Self::FinallyHook),
            other => Err(format!(
                "unknown hook phase {other:?}: expected before, after or finally"
            )),
        }
    }
}

/// Command block: an `Args` group and one handler.
///
/// Every path is fully qualified: the generator may write into an area with
/// no template examples, where the prelude is not imported.
const COMMAND_BLOCK: &str = r#"/// Arguments accepted by `{{name}}`.
#[derive(coconsole::Args)]
pub struct {{type}}Args {
    /// Name to greet.
    #[positional(help = "Name to greet")]
    pub name: String,
}

/// Greets someone by name.
#[coconsole::command]
pub fn {{name}}(#[args] args: {{type}}Args) -> String {
    format!("Hello, {}!", args.name)
}"#;

/// Transient service block: one type and its constructor.
const SERVICE_BLOCK: &str = r#"/// A generated service.
#[derive(Clone, Copy, Debug)]
pub struct {{type}};

#[coconsole::service]
pub fn {{name}}() -> {{type}} {
    {{type}}
}"#;

/// Singleton block: one type and its constructor.
const SINGLETON_BLOCK: &str = r#"/// A generated singleton.
#[derive(Clone, Copy, Debug)]
pub struct {{type}};

#[coconsole::singleton]
pub fn {{name}}() -> {{type}} {
    {{type}}
}"#;

/// Before-hook block: one no-op hook.
const BEFORE_HOOK_BLOCK: &str = r#"/// Runs before every command.
#[coconsole::before]
pub fn {{name}}() -> Result<(), coconsole::CommandError> {
    Ok(())
}"#;

/// After-hook block: one no-op hook.
const AFTER_HOOK_BLOCK: &str = r#"/// Runs after every command.
#[coconsole::after]
pub fn {{name}}() -> Result<(), coconsole::CommandError> {
    Ok(())
}"#;

/// Finally-hook block: one no-op hook.
const FINALLY_HOOK_BLOCK: &str = r#"/// Runs after every command, whatever its outcome.
#[coconsole::finally]
pub fn {{name}}() -> Result<(), coconsole::CommandError> {
    Ok(())
}"#;

/// Rust keywords and reserved words that cannot name a generated function,
/// including edition-2024 reservations.
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "union", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Why item generation failed.
#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    /// The name is not a valid Rust identifier fragment.
    #[error(
        "invalid {kind} name {name:?}: use lowercase ASCII letters, \
         digits or '_', starting with a letter, and not a Rust keyword"
    )]
    InvalidName {
        /// The kind being generated, for the message.
        kind: &'static str,
        /// The rejected name.
        name: String,
    },
    /// The area file is absent, so this is not a Coconsole project.
    #[error("not a Coconsole project: {} not found (run from the project root)", path.display())]
    ProjectNotFound {
        /// The expected area file.
        path: PathBuf,
    },
    /// The entry point has no single marker pair for this kind.
    #[error("{} needs exactly one pair of {} / {} markers", path.display(), item.markers().0, item.markers().1)]
    MissingMarker {
        /// The kind being generated.
        item: Item,
        /// The entry point.
        path: PathBuf,
    },
    /// A handler or type with the generated name already exists.
    #[error("{} {name:?} is already declared", item.noun())]
    AlreadyExists {
        /// The kind being generated.
        item: Item,
        /// The conflicting name.
        name: String,
    },
    /// A filesystem operation failed.
    #[error("filesystem error at {}: {source}", path.display())]
    Io {
        /// The path the operation was working on.
        path: PathBuf,
        /// The underlying failure.
        source: io::Error,
    },
}

/// Generates `item` named `name` inside the project rooted at `root`.
///
/// Returns a human-readable summary of the change.
///
/// # Errors
///
/// Returns [`GenerateError::InvalidName`] for a name that is not a Rust
/// identifier fragment, [`GenerateError::ProjectNotFound`] when the area file
/// is absent, [`GenerateError::MissingMarker`] when the marker
/// pair is missing or duplicated, [`GenerateError::AlreadyExists`] on a name
/// collision and [`GenerateError::Io`] for filesystem failures.
pub fn generate(root: &Path, item: Item, name: &str) -> Result<String, GenerateError> {
    render(root, item, name)?.write()
}

/// A validated generation change that has not been written.
#[must_use = "rendering does not write; call write()"]
pub struct Rendered {
    path: PathBuf,
    source: String,
    description: String,
}

impl Rendered {
    /// Human-readable summary of the change that would be written.
    pub fn summary(&self) -> String {
        format!("Would generate {}", self.description)
    }

    /// Writes the change and returns its summary.
    ///
    /// # Errors
    ///
    /// Returns [`GenerateError::Io`] for filesystem failures.
    pub fn write(self) -> Result<String, GenerateError> {
        replace(&self.path, &self.source)?;
        Ok(format!("Generated {}", self.description))
    }
}

/// Validates and renders `item` named `name` for the project at `root`
/// without writing.
///
/// # Errors
///
/// Same validation failures as [`generate`].
pub fn render(root: &Path, item: Item, name: &str) -> Result<Rendered, GenerateError> {
    validate_name(item, name)?;
    let path = root.join(item.path());
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(GenerateError::ProjectNotFound { path });
        }
        Err(source) => return Err(GenerateError::Io { path, source }),
    };

    let type_name = type_name(name);
    let declared_type = item.declared_type(&type_name);
    if contains_token(&source, &format!("fn {name}("))
        || declared_type
            .as_deref()
            .is_some_and(|declared| contains_token(&source, &format!("struct {declared}")))
    {
        return Err(GenerateError::AlreadyExists {
            item,
            name: name.to_owned(),
        });
    }

    let (begin, end) = item.markers();
    let updated = insert(&source, &block(item, name, &type_name), begin, end).ok_or_else(|| {
        GenerateError::MissingMarker {
            item,
            path: path.clone(),
        }
    })?;
    Ok(Rendered {
        description: format!("{} {name} in {}", item.noun(), path.display()),
        path,
        source: updated,
    })
}

/// Accepts lowercase Rust identifier fragments that are not keywords.
pub(crate) fn validate_name(item: Item, name: &str) -> Result<(), GenerateError> {
    validate_grammar(item.noun(), name)
}

/// Accepts the shared name grammar without an item kind: field validators run
/// before the kind is known, so the message says "item".
pub(crate) fn validate_item_name(name: &str) -> Result<(), GenerateError> {
    validate_grammar("item", name)
}

fn validate_grammar(kind: &'static str, name: &str) -> Result<(), GenerateError> {
    let valid = !name.is_empty()
        && name.starts_with(|character: char| character.is_ascii_lowercase())
        && name.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
        && !KEYWORDS.contains(&name);
    if valid {
        Ok(())
    } else {
        Err(GenerateError::InvalidName {
            kind,
            name: name.to_owned(),
        })
    }
}

/// Upper-camel-case form of a validated name.
fn type_name(name: &str) -> String {
    let mut type_name = String::with_capacity(name.len());
    for segment in name.split('_') {
        let mut characters = segment.chars();
        if let Some(first) = characters.next() {
            type_name.push(first.to_ascii_uppercase());
            type_name.extend(characters);
        }
    }
    type_name
}

/// Whether `needle` occurs in `source` delimited by a non-identifier
/// character (or the end), so `struct Clock` does not match `struct Clockwork`.
fn contains_token(source: &str, needle: &str) -> bool {
    source.match_indices(needle).any(|(index, _)| {
        source[index + needle.len()..]
            .chars()
            .next()
            .is_none_or(|character| !character.is_alphanumeric() && character != '_')
    })
}

/// The item block with its placeholders substituted.
fn block(item: Item, name: &str, type_name: &str) -> String {
    item.template()
        .replace("{{name}}", name)
        .replace("{{type}}", type_name)
}

/// Index of the end-marker line when `lines` contains exactly one ordered
/// begin/end marker pair.
pub(crate) fn marker_end_index(lines: &[&str], begin: &str, end: &str) -> Option<usize> {
    let begin_index = lines.iter().position(|line| line.trim() == begin)?;
    let end_index = lines.iter().position(|line| line.trim() == end)?;
    if end_index <= begin_index
        || lines.iter().filter(|line| line.trim() == begin).count() != 1
        || lines.iter().filter(|line| line.trim() == end).count() != 1
    {
        return None;
    }
    Some(end_index)
}

/// Counts begin/end marker lines in `source`.
pub(crate) fn marker_counts(source: &str, begin: &str, end: &str) -> (usize, usize) {
    let begins = source.lines().filter(|line| line.trim() == begin).count();
    let ends = source.lines().filter(|line| line.trim() == end).count();
    (begins, ends)
}

/// Inserts `block` before the end marker, reusing the marker's indentation
/// and line ending; `None` when the marker pair is missing or duplicated.
fn insert(source: &str, block: &str, begin: &str, end: &str) -> Option<String> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let end_index = marker_end_index(&lines, begin, end)?;

    let end_line = lines[end_index];
    let indent: String = end_line
        .chars()
        .take_while(|character| character.is_whitespace())
        .collect();
    let newline = if end_line.ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    let mut inserted = String::new();
    for line in block.lines() {
        if !line.is_empty() {
            inserted.push_str(&indent);
            inserted.push_str(line);
        }
        inserted.push_str(newline);
    }
    inserted.push_str(newline);

    let mut output = String::with_capacity(source.len() + inserted.len());
    for line in &lines[..end_index] {
        output.push_str(line);
    }
    output.push_str(&inserted);
    for line in &lines[end_index..] {
        output.push_str(line);
    }
    Some(output)
}

/// Atomically replaces `path` with `contents`, keeping its permissions.
fn replace(path: &Path, contents: &str) -> Result<(), GenerateError> {
    let metadata = fs::metadata(path).map_err(|source| GenerateError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let temp = path.with_file_name(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    let written = (|| -> io::Result<()> {
        fs::write(&temp, contents)?;
        fs::set_permissions(&temp, metadata.permissions())?;
        fs::rename(&temp, path)
    })();
    written.map_err(|source| {
        let _ = fs::remove_file(&temp);
        GenerateError::Io {
            path: path.to_path_buf(),
            source,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    const COMMANDS: &str = "\
#[commands]
mod commands {
    // coconsole:generated-commands:begin
    // coconsole:generated-commands:end
}
";

    const SERVICES: &str = "\
#[services]
mod services {
    // coconsole:generated-services:begin
    // coconsole:generated-services:end
}
";

    const HOOKS: &str = "\
#[hooks]
mod hooks {
    // coconsole:generated-hooks:begin
    // coconsole:generated-hooks:end
}
";

    fn write(directory: &Path, relative: &str, source: &str) {
        let path = directory.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    fn write_project(directory: &Path) {
        write(directory, "src/commands/surface.rs", COMMANDS);
        write(directory, "src/services/surface.rs", SERVICES);
        write(directory, "src/hooks/surface.rs", HOOKS);
    }

    fn read(directory: &Path, item: Item) -> String {
        fs::read_to_string(directory.join(item.path())).unwrap()
    }

    #[test]
    fn inserts_each_kind_in_its_own_section() {
        let directory = TempDir::new();
        write_project(directory.path());
        for (item, name, expected) in [
            (
                Item::Command,
                "hello",
                "    pub fn hello(#[args] args: HelloArgs) -> String {",
            ),
            (Item::Service, "clock", "    pub fn clock() -> Clock {"),
            (Item::Singleton, "store", "    pub fn store() -> Store {"),
            (
                Item::BeforeHook,
                "guard",
                "    pub fn guard() -> Result<(), coconsole::CommandError> {",
            ),
        ] {
            let output = generate(directory.path(), item, name).expect("generated");
            assert!(output.contains(name));
            let source = read(directory.path(), item);
            assert!(source.contains(expected), "{name}");
            let (begin, end) = item.markers();
            assert_eq!(source.matches(begin).count(), 1);
            assert_eq!(source.matches(end).count(), 1);
            assert!(source.find(begin).unwrap() < source.find(end).unwrap());
        }
        assert!(!read(directory.path(), Item::Command).contains("guard"));
        assert!(!read(directory.path(), Item::BeforeHook).contains("hello"));
        let leftovers: Vec<_> = fs::read_dir(directory.path().join("src/commands"))
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "tmp")
            })
            .collect();
        assert!(leftovers.is_empty(), "temporary files left behind");
    }

    #[test]
    fn inserts_each_hook_phase() {
        let directory = TempDir::new();
        write_project(directory.path());
        for (item, name, attribute) in [
            (Item::BeforeHook, "guard", "#[coconsole::before]"),
            (Item::AfterHook, "audit", "#[coconsole::after]"),
            (Item::FinallyHook, "cleanup", "#[coconsole::finally]"),
        ] {
            generate(directory.path(), item, name).expect("generated hook");
            let source = read(directory.path(), item);
            assert!(
                source.contains(&format!("{attribute}\n    pub fn {name}(")),
                "{name}"
            );
        }
    }

    #[test]
    fn service_and_singleton_share_the_services_section() {
        let directory = TempDir::new();
        write_project(directory.path());
        generate(directory.path(), Item::Service, "clock").expect("service");
        generate(directory.path(), Item::Singleton, "store").expect("singleton");
        let source = read(directory.path(), Item::Service);
        let (_, end) = Item::Service.markers();
        let end = source.find(end).unwrap();
        assert!(source.find("fn clock").unwrap() < end);
        assert!(source.find("fn store").unwrap() < end);
    }

    #[test]
    fn preserves_crlf_line_endings() {
        let directory = TempDir::new();
        write(
            directory.path(),
            "src/hooks/surface.rs",
            &HOOKS.replace('\n', "\r\n"),
        );
        generate(directory.path(), Item::BeforeHook, "guard").expect("generated hook");

        let source = read(directory.path(), Item::BeforeHook);
        assert!(source.contains("\r\n    pub fn guard("));
        assert!(!source.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn refuses_invalid_names_and_rust_keywords() {
        let directory = TempDir::new();
        write_project(directory.path());
        for name in ["", "Hello", "1hello", "hello-world", "match", "gen"] {
            for item in [
                Item::Command,
                Item::Service,
                Item::Singleton,
                Item::BeforeHook,
                Item::AfterHook,
                Item::FinallyHook,
            ] {
                let error = generate(directory.path(), item, name).expect_err("invalid name");
                assert!(matches!(error, GenerateError::InvalidName { .. }), "{name}");
            }
        }
    }

    #[test]
    fn refuses_a_missing_entry_point() {
        let directory = TempDir::new();
        let error = generate(directory.path(), Item::Service, "clock").expect_err("no project");
        assert!(matches!(error, GenerateError::ProjectNotFound { .. }));
    }

    #[test]
    fn refuses_missing_or_duplicated_markers() {
        for source in [
            "#[hooks]\nmod hooks {}\n",
            "// coconsole:generated-hooks:begin\n// coconsole:generated-hooks:end\n// coconsole:generated-hooks:end\n",
            "// coconsole:generated-hooks:end\n// coconsole:generated-hooks:begin\n",
        ] {
            let directory = TempDir::new();
            write(directory.path(), "src/hooks/surface.rs", source);
            let error =
                generate(directory.path(), Item::BeforeHook, "guard").expect_err("bad markers");
            assert!(matches!(error, GenerateError::MissingMarker { .. }));
        }
    }

    #[test]
    fn refuses_a_duplicate_item() {
        let directory = TempDir::new();
        write_project(directory.path());
        for (item, name) in [
            (Item::Command, "hello"),
            (Item::Service, "clock"),
            (Item::Singleton, "store"),
            (Item::BeforeHook, "guard"),
            (Item::AfterHook, "audit"),
            (Item::FinallyHook, "cleanup"),
        ] {
            generate(directory.path(), item, name).expect("first generation");
            let error = generate(directory.path(), item, name).expect_err("duplicate");
            assert!(
                matches!(error, GenerateError::AlreadyExists { .. }),
                "{name}"
            );
        }
    }

    #[test]
    fn render_reports_without_writing() {
        let directory = TempDir::new();
        write_project(directory.path());
        let rendered = render(directory.path(), Item::Command, "hello").expect("rendered");
        assert!(rendered.summary().contains("Would generate"));
        assert_eq!(read(directory.path(), Item::Command), COMMANDS);

        let output = rendered.write().expect("written");
        assert!(output.contains("Generated"));
        assert!(read(directory.path(), Item::Command).contains("fn hello"));
    }

    #[test]
    fn command_block_is_self_contained_without_the_prelude() {
        let directory = TempDir::new();
        write_project(directory.path());
        generate(directory.path(), Item::Command, "hello").expect("generated");
        let source = read(directory.path(), Item::Command);
        assert!(source.contains("#[derive(coconsole::Args)]"));
        assert!(source.contains("#[coconsole::command]"));
    }

    #[test]
    fn duplicate_detection_uses_identifier_boundaries() {
        let directory = TempDir::new();
        write(
            directory.path(),
            "src/services/surface.rs",
            &SERVICES.replace(
                "// coconsole:generated-services:begin",
                "// coconsole:generated-services:begin\npub struct Clockwork;",
            ),
        );
        generate(directory.path(), Item::Service, "clock").expect("Clock is not Clockwork");
    }
}
