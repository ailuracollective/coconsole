//! Template model and rendering: parts, composition, area files,
//! manifest fragments and the file set of each project.

use std::collections::BTreeSet;

use crate::codegen::Item;

use super::request::{CreateError, NewProject};

const MANIFEST: &str = include_str!("../../templates/Cargo.toml.tmpl");
/// Shared ignore file.
const GITIGNORE: &str = include_str!("../../templates/gitignore.tmpl");
/// Shared project README.
const README: &str = include_str!("../../templates/README.md.tmpl");
/// Shared entry point.
const MAIN: &str = include_str!("../../templates/main.rs.tmpl");
/// Agent instructions for templates that ship them.
const AGENTS: &str = include_str!("../../templates/AGENTS.md.tmpl");
/// Captured smoke test for templates that ship it.
const TESTS: &str = include_str!("../../templates/tests.rs.tmpl");
/// Typed configuration module for the `config` part.
const CONFIG: &str = include_str!("../../templates/config.rs.tmpl");
/// Example project settings for the `config` part.
const CONFIG_TOML: &str = include_str!("../../templates/coconsole.toml.tmpl");

/// Example command block.
const GREET: &str = include_str!("../../templates/blocks/greet.rs");
/// Example command block consuming a service.
const ADD: &str = include_str!("../../templates/blocks/add.rs");
/// Example command group block.
const TASK: &str = include_str!("../../templates/blocks/task.rs");
/// Example transient service block.
const FORMATTER: &str = include_str!("../../templates/blocks/formatter.rs");
/// Example singleton block.
const STORE: &str = include_str!("../../templates/blocks/store.rs");
/// Example command block consuming a singleton.
const REMEMBER: &str = include_str!("../../templates/blocks/remember.rs");
/// Example before-hook block.
const BEFORE: &str = include_str!("../../templates/blocks/before.rs");
/// Example command block reading typed configuration.
const SETTINGS: &str = include_str!("../../templates/blocks/settings.rs");
/// Example JSON-capable output and command.
const STATUS: &str = include_str!("../../templates/blocks/status.rs");

/// One declarative area of the generated application.
struct Area {
    /// Attribute applied to the area module.
    attribute: &'static str,
    /// Module name inside the area file.
    module: &'static str,
    /// Item kind whose markers and file this area owns.
    item: Item,
    /// Module documentation.
    doc: &'static str,
}

/// The command area.
const COMMANDS_AREA: Area = Area {
    attribute: "#[coconsole::commands]",
    module: "commands",
    item: Item::Command,
    doc: "Application commands.",
};

/// The service area; services and singletons share it.
const SERVICES_AREA: Area = Area {
    attribute: "#[coconsole::services]",
    module: "services",
    item: Item::Service,
    doc: "Application services.",
};

/// The hook area.
const HOOKS_AREA: Area = Area {
    attribute: "#[coconsole::hooks]",
    module: "hooks",
    item: Item::BeforeHook,
    doc: "Application hooks.",
};

/// Supported project shapes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Template {
    /// One example command.
    #[default]
    Minimal,
    /// Several commands, a group and a service.
    Standard,
    /// Every area in use, with a test and agent instructions.
    Advanced,
    /// Only the selected `--with` parts.
    Custom,
}

impl Template {
    /// Parses a template name.
    fn parse(name: &str) -> Result<Self, CreateError> {
        match name {
            "minimal" => Ok(Self::Minimal),
            "standard" => Ok(Self::Standard),
            "advanced" => Ok(Self::Advanced),
            "custom" => Ok(Self::Custom),
            other => Err(CreateError::InvalidTemplate {
                template: other.to_owned(),
            }),
        }
    }

    /// The parts this template includes before `--with` additions.
    fn preset(self) -> Vec<Part> {
        match self {
            Self::Minimal => vec![Part::Command],
            Self::Standard => vec![Part::Command, Part::Service, Part::Group],
            Self::Advanced => vec![
                Part::Command,
                Part::Service,
                Part::Group,
                Part::Singleton,
                Part::Hook,
                Part::Test,
                Part::Agents,
            ],
            Self::Custom => Vec::new(),
        }
    }
}

/// Composable piece of a template.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Part {
    /// One example command.
    Command,
    /// One example command group.
    Group,
    /// One transient service and its consumer command.
    Service,
    /// One singleton and its consumer command.
    Singleton,
    /// One before hook.
    Hook,
    /// The captured smoke test.
    Test,
    /// Agent project instructions.
    Agents,
    /// Typed configuration module and example TOML.
    Config,
    /// JSON-capable output example and the facade `json` feature.
    Json,
}

impl Part {
    /// Applies this part's blocks and feature flags to one composition.
    fn apply(self, composition: &mut Composition) {
        match self {
            Self::Command => composition.commands.push(GREET),
            Self::Service => {
                composition.services.push(FORMATTER);
                composition.commands.push(ADD);
            }
            Self::Singleton => {
                composition.services.push(STORE);
                composition.commands.push(REMEMBER);
            }
            Self::Group => composition.commands.push(TASK),
            Self::Hook => composition.hooks.push(BEFORE),
            Self::Config => {
                composition.config = true;
                composition.commands.push(SETTINGS);
            }
            Self::Json => {
                composition.json = true;
                composition.commands.push(STATUS);
            }
            Self::Test => composition.test = true,
            Self::Agents => composition.agents = true,
        }
    }

    /// Parses a part name as accepted by repeatable `--with`.
    fn parse(name: &str) -> Result<Self, CreateError> {
        match name {
            "command" => Ok(Self::Command),
            "group" => Ok(Self::Group),
            "service" => Ok(Self::Service),
            "singleton" => Ok(Self::Singleton),
            "hook" => Ok(Self::Hook),
            "test" => Ok(Self::Test),
            "agents" => Ok(Self::Agents),
            "config" => Ok(Self::Config),
            "json" => Ok(Self::Json),
            other => Err(CreateError::InvalidPart {
                part: other.to_owned(),
            }),
        }
    }
}

/// Resolved template content.
#[derive(Default)]
struct Composition {
    /// Example blocks of the command area, in display order.
    commands: Vec<&'static str>,
    /// Example blocks of the service area.
    services: Vec<&'static str>,
    /// Example blocks of the hook area.
    hooks: Vec<&'static str>,
    /// Whether the smoke test and its module are written.
    test: bool,
    /// Whether agent instructions are written.
    agents: bool,
    /// Whether the configuration module and example TOML are written.
    config: bool,
    /// Whether the JSON example is written and the facade `json` feature is
    /// enabled.
    json: bool,
}

impl Composition {
    /// Resolves a template preset plus requested parts; duplicates collapse.
    fn new(template: Template, requested: &[String]) -> Result<Self, CreateError> {
        let mut parts: BTreeSet<Part> = template.preset().into_iter().collect();
        for name in requested {
            parts.insert(Part::parse(name)?);
        }

        let mut composition = Self::default();
        for part in parts {
            part.apply(&mut composition);
        }
        Ok(composition)
    }
}
/// Validates a template name for declarative field validation.
pub(crate) fn validate_template(name: &str) -> Result<(), CreateError> {
    Template::parse(name).map(|_| ())
}

/// Validates one `--with` part for declarative field validation.
pub(crate) fn validate_part(name: &str) -> Result<(), CreateError> {
    Part::parse(name).map(|_| ())
}

/// Renders every file of the selected template.
pub(super) fn files(
    request: &NewProject<'_>,
    facade: Option<&str>,
) -> Result<Vec<(&'static str, String)>, CreateError> {
    let template = Template::parse(request.template)?;
    let composition = Composition::new(template, request.parts)?;

    let mut features = Vec::new();
    if composition.config {
        features.push("config");
    }
    if composition.json {
        features.push("json");
    }
    let dependency = dependency(facade, &features);
    let dependencies = if composition.config || composition.json {
        "serde = { version = \"1\", features = [\"derive\"] }\n"
    } else {
        ""
    };
    let manifest = MANIFEST
        .replace("{{name}}", request.name)
        .replace("{{coconsole}}", &dependency)
        .replace("{{dependencies}}", dependencies)
        .replace("{{rust_version}}", env!("CARGO_PKG_RUST_VERSION"));

    let mut files = vec![
        ("Cargo.toml", manifest),
        (".gitignore", GITIGNORE.to_string()),
        ("README.md", README.replace("{{name}}", request.name)),
        ("src/main.rs", main_source(request.name, &composition)),
        ("src/commands/mod.rs", COMMANDS_AREA.barrel()),
        (
            COMMANDS_AREA.item.path(),
            COMMANDS_AREA.render(&composition.commands),
        ),
        ("src/services/mod.rs", SERVICES_AREA.barrel()),
        (
            SERVICES_AREA.item.path(),
            SERVICES_AREA.render(&composition.services),
        ),
        ("src/hooks/mod.rs", HOOKS_AREA.barrel()),
        (
            HOOKS_AREA.item.path(),
            HOOKS_AREA.render(&composition.hooks),
        ),
    ];
    if composition.config {
        files.push(("src/config/mod.rs", CONFIG.to_string()));
        files.push(("coconsole.toml", CONFIG_TOML.to_string()));
    }
    if composition.test {
        files.push(("src/tests.rs", TESTS.to_string()));
    }
    if composition.agents {
        files.push(("AGENTS.md", AGENTS.to_string()));
    }
    Ok(files)
}

/// The entry point: module declarations in name order, then composition.
fn main_source(name: &str, composition: &Composition) -> String {
    let mut modules = vec!["commands", "hooks", "services"];
    if composition.config {
        modules.push("config");
    }
    modules.sort_unstable();

    let mut declarations = String::new();
    for module in modules {
        declarations.push_str(&format!("mod {module};\n"));
    }
    if composition.test {
        declarations.push_str("#[cfg(test)]\nmod tests;\n");
    }
    MAIN.replace("{{name}}", name)
        .replace("{{modules}}", &declarations)
}

impl Area {
    /// Renders the barrel `mod.rs`: one declaration and one re-export.
    fn barrel(&self) -> String {
        format!(
            "//! {}\n//!\n//! `surface.rs` owns the declarative module; this barrel re-exports it.\n\nmod surface;\n\npub use surface::{};\n",
            self.doc, self.module
        )
    }

    /// Renders the declarative surface file: the annotated module, the
    /// example blocks and the generator markers.
    fn render(&self, examples: &[&str]) -> String {
        let (begin, end) = self.item.markers();
        let mut source = format!("{}\npub mod {} {{\n", self.attribute, self.module);
        if !examples.is_empty() {
            source.push_str("    use coconsole::prelude::*;\n\n");
        }
        for example in examples {
            for line in example.trim_end().lines() {
                if !line.is_empty() {
                    source.push_str("    ");
                    source.push_str(line);
                }
                source.push('\n');
            }
            source.push('\n');
        }
        source.push_str(&format!("    {begin}\n    {end}\n}}\n"));
        source
    }
}
fn dependency(facade: Option<&str>, features: &[&str]) -> String {
    let mut table = match facade {
        Some(path) => format!("path = {}", toml_string(&path.replace('\\', "/"))),
        None => format!("version = {}", toml_string(env!("CARGO_PKG_VERSION"))),
    };
    if !features.is_empty() {
        let features: Vec<String> = features
            .iter()
            .map(|feature| toml_string(feature))
            .collect();
        table.push_str(&format!(", features = [{}]", features.join(", ")));
    }
    format!("{{ {table} }}")
}

/// Renders `value` as a TOML basic string.
fn toml_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            control if control.is_control() => {
                escaped.push_str(&format!("\\u{:04X}", u32::from(control)));
            }
            other => escaped.push(other),
        }
    }
    escaped.push('"');
    escaped
}

#[cfg(test)]
mod tests {
    use super::toml_string;

    #[test]
    fn toml_strings_escape_quotes_and_controls() {
        assert_eq!(toml_string("plain"), "\"plain\"");
        assert_eq!(toml_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(toml_string("a\nb\tc"), "\"a\\nb\\tc\"");
    }
}
