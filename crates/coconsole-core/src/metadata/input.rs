//! Public input declarations: kinds, flag rules, and validation.

use super::name::CommandName;

/// A single-character short flag for a named option.
///
/// Optional short flags are single-character. Only ASCII alphanumeric
/// characters are accepted.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ShortFlag(char);

impl ShortFlag {
    /// Creates a short flag when `value` is one ASCII alphanumeric character.
    pub const fn new(value: char) -> Option<Self> {
        if value.is_ascii_alphanumeric() {
            Some(Self(value))
        } else {
            None
        }
    }

    /// The short flag character.
    pub const fn get(self) -> char {
        self.0
    }
}

/// How a named option is presented to the parser.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FlagMode {
    /// Presence is true; omission is false. It consumes no value.
    #[default]
    Switch,
    /// The option consumes one value of the declared Rust type per
    /// occurrence (repeatable options collect every occurrence).
    Value,
}

/// Named declaration data for one flag-shaped input.
///
/// Built through [`FlagSpec::new`] so adding a field does not break
/// generated or external callers that construct flags through the
/// constructor.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlagSpec<'a> {
    /// Whether this option consumes a value.
    pub mode: FlagMode,
    /// Optional single-character short.
    pub short: Option<ShortFlag>,
    /// Optional aliases for the named option.
    pub aliases: &'a [CommandName<'a>],
    /// Whether an invocation must supply this option explicitly.
    /// Switches and options with a declared default are not required;
    /// an absent optional value binds as `None`.
    pub required: bool,
    /// Whether the option may occur repeatedly, collecting every
    /// supplied value in invocation order instead of rejecting a
    /// second occurrence. Only value-bearing options may set this.
    pub repeatable: bool,
    /// Author-declared flag rules, when any.
    pub rules: Option<FlagRules<'a>>,
    /// Author-declared help text, when any.
    pub help: Option<&'a str>,
    /// Validated primitive value shape, when recognized.
    pub value_shape: Option<ValueShapeTag>,
    /// Closed set of accepted values, when the option restricts its
    /// domain; absent means any value is accepted.
    pub allowed_values: Option<ValueSet<'a>>,
}

impl<'a> FlagSpec<'a> {
    /// Creates declaration data for one named flag input.
    pub const fn new(
        mode: FlagMode,
        short: Option<ShortFlag>,
        aliases: &'a [CommandName<'a>],
        required: bool,
        repeatable: bool,
    ) -> Self {
        Self {
            mode,
            short,
            aliases,
            required,
            repeatable,
            rules: None,
            help: None,
            value_shape: None,
            allowed_values: None,
        }
    }

    /// Whether this option consumes a value.
    pub const fn mode(&self) -> FlagMode {
        self.mode
    }

    /// Optional single-character short.
    pub const fn short(&self) -> Option<ShortFlag> {
        self.short
    }

    /// Optional aliases for the named option.
    pub const fn aliases(&self) -> &'a [CommandName<'a>] {
        self.aliases
    }

    /// Whether an invocation must supply this option explicitly.
    pub const fn required(&self) -> bool {
        self.required
    }

    /// Whether the option may occur repeatedly.
    pub const fn repeatable(&self) -> bool {
        self.repeatable
    }

    /// Author-declared flag rules, when any.
    pub const fn rules(&self) -> Option<FlagRules<'a>> {
        self.rules
    }

    /// Author-declared help text, when any.
    pub const fn help(&self) -> Option<&'a str> {
        self.help
    }

    /// Validated primitive value shape, when recognized.
    pub const fn value_shape(&self) -> Option<ValueShapeTag> {
        self.value_shape
    }

    /// Closed set of accepted values, when declared.
    pub const fn allowed_values(&self) -> Option<ValueSet<'a>> {
        self.allowed_values
    }
}

/// A validated opaque tag naming a facade-declared value shape.
///
/// Constructible only from the closed tag vocabulary through
/// [`ValueShapeTag::from_static`]; unknown or misspelled tags are
/// rejected at construction instead of silently degrading in the
/// facade.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct ValueShapeTag(&'static str);

impl ValueShapeTag {
    /// Validates one static tag against the closed shape vocabulary.
    pub const fn from_static(value: &'static str) -> Option<Self> {
        const SHAPES: &[&str] = &[
            "custom", "string", "bool", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16",
            "i32", "i64", "i128", "isize", "f32", "f64",
        ];
        let mut index = 0;
        while index < SHAPES.len() {
            if str_eq(SHAPES[index], value) {
                return Some(Self(value));
            }
            index += 1;
        }
        None
    }

    /// The validated tag text.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Byte-string equality usable in const contexts.
const fn str_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// A closed set of accepted values for one flag input.
///
/// Created through [`ValueSet::new`] so a generated or external
/// caller cannot build an empty or duplicate-bearing set.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct ValueSet<'a> {
    values: &'a [&'a str],
}

impl<'a> ValueSet<'a> {
    /// Creates the closed set when `values` is nonempty and
    /// duplicate-free; membership stays exact and case-sensitive.
    pub const fn new(values: &'a [&'a str]) -> Option<Self> {
        if values.is_empty() {
            return None;
        }
        let mut index = 0;
        while index < values.len() {
            let mut other = index + 1;
            while other < values.len() {
                if str_eq(values[index], values[other]) {
                    return None;
                }
                other += 1;
            }
            index += 1;
        }
        Some(Self { values })
    }

    /// Whether `value` is one of the admitted values.
    pub const fn contains(&self, value: &str) -> bool {
        let mut index = 0;
        while index < self.values.len() {
            if str_eq(self.values[index], value) {
                return true;
            }
            index += 1;
        }
        false
    }

    /// The admitted values in declaration order.
    pub const fn as_slice(&self) -> &'a [&'a str] {
        self.values
    }
}

/// The source kind of a public command input.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputKind<'a> {
    /// A positional input (`#[positional]`).
    Positional {
        /// Author-declared help text, when any.
        help: Option<&'a str>,
        /// Validated primitive value shape, when recognized.
        value_shape: Option<ValueShapeTag>,
    },
    /// A named option (`#[option]`).
    Flag(FlagSpec<'a>),
    /// An explicit grouped-input declaration (`#[args]`).
    Group {
        /// Ordered public members declared inside the group.
        members: &'a [PublicInput<'a>],
        /// Author-declared help text, when any.
        help: Option<&'a str>,
    },
}

/// Whether a validation rule can be represented by machine metadata.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ValidationRepresentability {
    /// The validation has no custom rule beyond representable metadata.
    None,
    /// A custom validator exists but cannot be represented faithfully.
    CustomUnrepresentable,
}

/// Canonical rules for one named option, independent of a parser or syntax.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlagRules<'a> {
    /// The declared default value, when any.
    default: Option<&'a str>,
    /// Options that must also be present when this one is used.
    requires: &'a [CommandName<'a>],
    /// Options that must not be present when this one is used.
    conflicts: &'a [CommandName<'a>],
}

impl<'a> FlagRules<'a> {
    /// Names refer to effective long spellings, without the leading `--`.
    pub const fn new(
        default: Option<&'a str>,
        requires: &'a [CommandName<'a>],
        conflicts: &'a [CommandName<'a>],
    ) -> Self {
        Self {
            default,
            requires,
            conflicts,
        }
    }

    /// The fallback literal for an absent, value-bearing option.
    pub const fn default_value(self) -> Option<&'a str> {
        self.default
    }

    /// Options that must be supplied explicitly with this one.
    pub const fn requires(self) -> &'a [CommandName<'a>] {
        self.requires
    }

    /// Options that cannot be supplied explicitly with this one.
    pub const fn conflicts(self) -> &'a [CommandName<'a>] {
        self.conflicts
    }
}

/// A public command input carried by metadata.
///
/// Injection-only parameters are intentionally absent from this type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PublicInput<'a> {
    /// The effective public name of this input.
    name: CommandName<'a>,
    /// The declared input kind.
    kind: InputKind<'a>,
    /// The representability validation for this input.
    validation: ValidationRepresentability,
    /// Whether the input is classified as secret.
    secret: bool,
}

impl<'a> PublicInput<'a> {
    /// Creates a public input description.
    pub const fn new(
        name: CommandName<'a>,
        kind: InputKind<'a>,
        validation: ValidationRepresentability,
    ) -> Self {
        Self {
            name,
            kind,
            validation,
            secret: false,
        }
    }

    /// Classifies this input as secret: metadata consumers and parser
    /// diagnostics may know that it is sensitive, never its value.
    pub const fn with_secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    /// Whether this input is classified as secret.
    pub const fn is_secret(&self) -> bool {
        self.secret
    }

    /// Attaches declared flag rules for effective metadata consumers;
    /// only flag inputs carry rules.
    pub const fn with_flag_rules(mut self, rules: FlagRules<'a>) -> Self {
        if let InputKind::Flag(spec) = &mut self.kind {
            spec.rules = Some(rules);
        }
        self
    }

    /// Restricts this flag input to a closed set of accepted
    /// values; only flag inputs carry a value domain.
    pub const fn with_allowed_values(mut self, values: ValueSet<'a>) -> Self {
        if let InputKind::Flag(spec) = &mut self.kind {
            spec.allowed_values = Some(values);
        }
        self
    }

    /// Attaches author-declared help text for this input.
    pub const fn with_help(mut self, help: &'a str) -> Self {
        match &mut self.kind {
            InputKind::Positional { help: slot, .. } | InputKind::Group { help: slot, .. } => {
                *slot = Some(help)
            }
            InputKind::Flag(spec) => spec.help = Some(help),
        }
        self
    }

    /// Author-declared help text for this input, if any.
    pub const fn help(&self) -> Option<&'a str> {
        match &self.kind {
            InputKind::Positional { help, .. } | InputKind::Group { help, .. } => *help,
            InputKind::Flag(spec) => spec.help,
        }
    }

    /// Attaches a validated value-shape tag to a positional or flag
    /// input; group labels carry no value shape.
    pub const fn with_value_shape(mut self, value_shape: ValueShapeTag) -> Self {
        match &mut self.kind {
            InputKind::Positional {
                value_shape: slot, ..
            } => *slot = Some(value_shape),
            InputKind::Flag(spec) => spec.value_shape = Some(value_shape),
            InputKind::Group { .. } => {}
        }
        self
    }

    /// Attaches `value_shape` when resolved; leaves the default otherwise.
    pub const fn with_value_shape_opt(self, value_shape: Option<ValueShapeTag>) -> Self {
        match value_shape {
            Some(value_shape) => self.with_value_shape(value_shape),
            None => self,
        }
    }

    /// Validated value-shape tag, or `None` for binder parsing.
    pub const fn value_shape(&self) -> Option<ValueShapeTag> {
        match &self.kind {
            InputKind::Positional { value_shape, .. } => *value_shape,
            InputKind::Flag(spec) => spec.value_shape,
            InputKind::Group { .. } => None,
        }
    }

    /// Rules authored for this option, if any.
    pub const fn flag_rules(&self) -> Option<FlagRules<'a>> {
        match &self.kind {
            InputKind::Flag(spec) => spec.rules,
            _ => None,
        }
    }

    /// Closed set of accepted values for this flag input, when
    /// declared.
    pub const fn allowed_values(&self) -> Option<ValueSet<'a>> {
        match &self.kind {
            InputKind::Flag(spec) => spec.allowed_values,
            _ => None,
        }
    }

    /// The effective public name of this input.
    pub const fn name(&self) -> CommandName<'a> {
        self.name
    }

    /// The declared input kind.
    pub const fn kind(&self) -> InputKind<'a> {
        self.kind
    }

    /// The representability of validation for this input.
    pub const fn validation(&self) -> ValidationRepresentability {
        self.validation
    }
}

/// Visits grouped inputs' leaf declarations in declaration order.
pub fn for_each_leaf<'a>(inputs: &[PublicInput<'a>], visit: &mut impl FnMut(PublicInput<'a>)) {
    for input in inputs {
        match input.kind() {
            InputKind::Group { members, .. } => for_each_leaf(members, visit),
            _ => visit(*input),
        }
    }
}

/// Visits every group declaration in declaration order, before its
/// members.
pub fn for_each_group<'a>(inputs: &[PublicInput<'a>], visit: &mut impl FnMut(PublicInput<'a>)) {
    for input in inputs {
        if let InputKind::Group { members, .. } = input.kind() {
            visit(*input);
            for_each_group(members, visit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        CommandIdentity, CommandMetadata, CommandName, FlagMode, FlagRules, FlagSpec, InputKind,
        PublicInput, ShortFlag, ValidationRepresentability,
    };
    use crate::test_support::{SCHEMA_V1, flag_input};

    #[test]
    fn metadata_distinguishes_positions_named_flags_and_explicit_group() {
        const GROUP_MEMBERS: &[PublicInput<'static>] = &[PublicInput::new(
            CommandName::new("out"),
            InputKind::Flag(FlagSpec::new(FlagMode::Value, None, &[], true, false)),
            ValidationRepresentability::None,
        )];

        const LOUD: &[CommandName<'static>] = &[CommandName::new("loud")];
        const INPUTS: &[PublicInput<'static>] = &[
            PublicInput::new(
                CommandName::new("name"),
                InputKind::Positional {
                    help: None,
                    value_shape: None,
                },
                ValidationRepresentability::None,
            ),
            PublicInput::new(
                CommandName::new("verbose"),
                InputKind::Flag(FlagSpec::new(
                    FlagMode::Value,
                    Some(match ShortFlag::new('v') {
                        Some(value) => value,
                        None => panic!("valid short"),
                    }),
                    LOUD,
                    true,
                    false,
                )),
                ValidationRepresentability::None,
            ),
            PublicInput::new(
                CommandName::new("output"),
                InputKind::Group {
                    members: GROUP_MEMBERS,
                    help: None,
                },
                ValidationRepresentability::CustomUnrepresentable,
            ),
        ];

        let metadata = CommandMetadata::new(
            CommandIdentity::new(CommandName::new("greet"), CommandName::new("greet"), &[]),
            SCHEMA_V1,
            INPUTS,
        );

        let names: Vec<&str> = metadata
            .inputs()
            .iter()
            .map(|i| i.name().as_str())
            .collect();
        assert_eq!(names, vec!["name", "verbose", "output"]);

        assert_eq!(
            metadata.inputs()[0].kind(),
            InputKind::Positional {
                help: None,
                value_shape: None,
            }
        );

        match metadata.inputs()[1].kind() {
            InputKind::Flag(spec) => {
                assert_eq!(spec.short().unwrap().get(), 'v');
                assert_eq!(spec.aliases().len(), 1);
                assert_eq!(spec.aliases()[0].as_str(), "loud");
            }
            other => panic!("expected named flag, got {other:?}"),
        }

        match metadata.inputs()[2].kind() {
            InputKind::Group { members, .. } => {
                assert_eq!(members.len(), 1);
                assert_eq!(members[0].name().as_str(), "out");
            }
            other => panic!("expected explicit group, got {other:?}"),
        }
    }

    #[test]
    fn short_flag_rejects_non_single_character_cli_forms() {
        assert!(ShortFlag::new('v').is_some());
        assert!(ShortFlag::new('1').is_some());
        assert!(ShortFlag::new('-').is_none());
        assert!(ShortFlag::new(' ').is_none());
        assert!(ShortFlag::new('é').is_none());
    }

    #[test]
    fn flag_rules_default_and_input_attachment_are_exact() {
        let rules = FlagRules::new(Some("4"), &[], &[]);
        assert_eq!(rules.default_value(), Some("4"));
        assert_eq!(FlagRules::new(None, &[], &[]).default_value(), None);

        let plain = flag_input("count", &[]);
        assert_eq!(plain.flag_rules(), None);
        assert_eq!(plain.with_flag_rules(rules).flag_rules(), Some(rules));
    }

    #[test]
    fn public_input_carries_secret_classification() {
        let plain = flag_input("token", &[]);
        assert!(!plain.is_secret());
        assert!(plain.with_secret(true).is_secret());
        assert!(!plain.with_secret(false).is_secret());
    }
}
