use super::collect::needs_value;
use super::*;
use crate::__internal::FlagInput;
use crate::core_contracts::metadata::{
    CommandName, FlagMode, FlagRules, InputKind, PublicInput, Validation,
};

const fn flag(name: &'static str, required: bool) -> PublicInput<'static> {
    PublicInput::new(
        CommandName::new(name),
        InputKind::Flag {
            mode: FlagMode::Value,
            repeatable: false,
            short: None,
            aliases: &[],
            required,
        },
        Validation::None,
    )
}

#[test]
fn nested_help_child_or_alias_is_reserved() {
    mod declarations {
        use crate::command;

        #[command]
        pub fn help() {}

        #[command]
        pub fn build() {}
    }

    let commands = crate::commands::Commands::compose(|scope| {
        scope.register(declarations::help::COMMAND);
    })
    .unwrap();
    let err = Parser::nested("app", &commands, &[])
        .err()
        .expect("help child reserved");
    assert!(
        err.message().contains("reserved subcommand 'help'"),
        "{}",
        err.message()
    );

    let commands = crate::commands::Commands::compose(|scope| {
        scope.group_with_aliases("build", &["help"], |scope| {
            scope.register(declarations::build::COMMAND);
        });
    })
    .unwrap();
    let err = Parser::nested("app", &commands, &[])
        .err()
        .expect("help alias child reserved");
    assert!(
        err.message().contains("reserved subcommand 'help'"),
        "{}",
        err.message()
    );
}

#[test]
fn collect_allows_local_option_already_present_as_global() {
    const GLOBALS: &[PublicInput<'static>] = &[flag("glob", false)];
    const LOCALS: &[PublicInput<'static>] = &[flag("local", false)];
    let parser = Parser::with_globals("app", GLOBALS, LOCALS, None).expect("parser");
    let matches = parser
        .command_lock()
        .clone()
        .try_get_matches_from(["app", "--local", "x"])
        .expect("matches");
    let mut invocation = Invocation {
        path: Vec::new(),
        leaf_indices: Vec::new(),
        positionals: Vec::new(),
        options: std::collections::BTreeMap::from([("local", Some(vec!["pre".to_string()]))]),
        json_present: false,
    };

    parser
        .collect(&matches, &mut invocation)
        .expect("collect ok");
    assert!(matches!(
        invocation.option("local"),
        Some(FlagInput::Value("x"))
    ));
}

#[test]
fn clap_marks_only_the_leading_globals() {
    const GLOBALS: &[PublicInput<'static>] = &[flag("glob", true)];
    const LOCALS: &[PublicInput<'static>] = &[flag("local", true)];
    let parser = Parser::with_globals("app", GLOBALS, LOCALS, None).expect("parser");
    let command = parser.command_lock();

    let glob = command
        .get_arguments()
        .find(|arg| arg.get_id() == "glob")
        .expect("global arg");
    let glob_help = glob
        .get_help()
        .map(|help| help.to_string())
        .unwrap_or_default();
    assert!(
        glob_help.contains("Required when invoking a command"),
        "{glob_help}"
    );
    assert!(!glob.is_required_set());

    let local = command
        .get_arguments()
        .find(|arg| arg.get_id() == "local")
        .expect("local arg");
    assert!(local.is_required_set());
    let local_help = local
        .get_help()
        .map(|help| help.to_string())
        .unwrap_or_default();
    assert!(
        !local_help.contains("Required when invoking a command"),
        "{local_help}"
    );
}

#[cfg(feature = "json")]
#[test]
fn root_reserves_the_json_spelling_by_name_and_alias_when_the_feature_is_on() {
    const JSON_NAME: &[CommandName<'static>] = &[CommandName::new("json")];
    const ALIASED: PublicInput<'static> = PublicInput::new(
        CommandName::new("output"),
        InputKind::Flag {
            mode: FlagMode::Switch,
            repeatable: false,
            short: None,
            aliases: JSON_NAME,
            required: false,
        },
        Validation::None,
    );
    const BY_NAME: &[PublicInput<'static>] = &[flag("json", false)];
    const BY_ALIAS: &[PublicInput<'static>] = &[ALIASED];
    for inputs in [BY_NAME, BY_ALIAS] {
        let err = Parser::root_with_inputs("app", inputs, None)
            .err()
            .expect("json spelling is reserved");
        assert!(
            err.message().contains("reserved option '--json'"),
            "{}",
            err.message()
        );
        assert_eq!(err.exit_code(), 1);
    }
}

#[cfg(feature = "json")]
#[test]
fn collect_records_the_reserved_flag_as_presence_without_binding_it() {
    let parser = Parser::root_with_inputs("app", &[], None).expect("parser");
    let outcome = parser
        .parse(["app", "--json"])
        .expect("single reserved flag parses");
    let ParseOutcome::Invoke(invocation) = outcome else {
        panic!("expected invoke outcome");
    };
    assert!(invocation.json_present());
    assert!(invocation.option("json").is_none());

    // ADR-31: same-level repeats follow ordinary Clap boolean semantics.
    let repeated = parser.parse(["app", "--json", "--json"]);
    assert!(repeated.is_err(), "same-level repeat is a parse error");
}

#[cfg(feature = "color")]
#[test]
fn help_rendering_preserves_clap_styles_with_color_enabled() {
    let parser = Parser::root_with_inputs("app", &[], None).expect("parser");
    let outcome = parser
        .parse(["app", "--help"])
        .expect("help is a display request");
    let ParseOutcome::Help(rendered) = outcome else {
        panic!("expected help display");
    };
    assert!(rendered.contains("\u{1b}["), "styled help: {rendered:?}");
}

#[test]
fn parse_typed_funnel_matches_core_parse_errors() {
    use crate::core_contracts::metadata::ValueKind;
    use crate::parser::clap_adapter::parse_typed;

    // The funnel parses through u128/i128/f64; its accept/reject and
    // error strings must match parsing with the target type itself.
    macro_rules! case {
        ($kind:ident, $t:ty, $value:expr) => {{
            let expected = $value
                .parse::<$t>()
                .map(|_| $value.to_string())
                .map_err(|error: core::num::ParseIntError| error.to_string());
            assert_eq!(
                parse_typed(ValueKind::$kind, $value),
                expected,
                "{kind} {value:?}",
                kind = stringify!($kind),
                value = $value
            );
        }};
    }
    case!(U8, u8, "256");
    case!(U8, u8, "-1");
    case!(U8, u8, "");
    case!(U8, u8, "12x");
    case!(U8, u8, "255");
    case!(U16, u16, "65536");
    case!(U64, u64, "18446744073709551615");
    case!(U64, u64, "18446744073709551616");
    case!(Usize, usize, "42");
    case!(I8, i8, "128");
    case!(I8, i8, "-129");
    case!(I32, i32, "-2147483648");
    case!(I64, i64, "9223372036854775807");
    // Floats share one ParseFloatError display; compare against f64.
    assert_eq!(
        parse_typed(ValueKind::F32, "1e400"),
        "1e400"
            .parse::<f64>()
            .map(|_| "1e400".to_string())
            .map_err(|e| e.to_string())
    );
    assert_eq!(
        parse_typed(ValueKind::F32, "x").unwrap_err(),
        "x".parse::<f32>().unwrap_err().to_string()
    );
    assert_eq!(
        parse_typed(ValueKind::Bool, "yes").unwrap_err(),
        "yes".parse::<bool>().unwrap_err().to_string()
    );
}

#[test]
fn check_long_rejects_equals_and_needs_value_tracks_defaults() {
    assert!(check_long("verbose").is_ok());
    assert!(check_long("a=b").is_err());

    assert!(needs_value(&flag("count", true)));

    let with_default = flag("count", true).with_flag_rules(FlagRules::new(Some("4"), &[], &[]));
    assert!(!needs_value(&with_default));

    assert!(!needs_value(&flag("count", false)));

    let switch = PublicInput::new(
        CommandName::new("loud"),
        InputKind::Flag {
            mode: FlagMode::Switch,
            repeatable: false,
            short: None,
            aliases: &[],
            required: true,
        },
        Validation::None,
    );
    assert!(!needs_value(&switch));
}
