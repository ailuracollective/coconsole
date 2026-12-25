//! Complex parity example — clap equivalent (builder API).
//!
//! Handwritten equivalent of `benches/common/complex_cli.rs`: same argv
//! surface (globals, nested groups with aliases, repeatable and
//! defaulted flags, conflicts/requires rules, custom-output leaf,
//! failing leaf), built directly with clap's builder API and
//! dispatched by hand. `benches/parity_clap.rs` measures both sides.

use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

use clap::{Arg, ArgAction, ArgMatches, Command};

static REQUEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn build_flag_args() -> Vec<Arg> {
    vec![
        Arg::new("release")
            .short('r')
            .long("release")
            .action(ArgAction::SetTrue)
            .help("Release mode"),
        Arg::new("jobs")
            .short('j')
            .long("jobs")
            .value_parser(clap::value_parser!(u32))
            .default_value("4")
            .help("Parallel jobs"),
        Arg::new("features")
            .long("features")
            .action(ArgAction::Append)
            .help("Feature to enable, repeatable"),
        Arg::new("publish")
            .long("publish")
            .action(ArgAction::SetTrue)
            .conflicts_with("watch")
            .help("Publish after building"),
        Arg::new("watch")
            .long("watch")
            .action(ArgAction::SetTrue)
            .help("Watch for changes"),
    ]
}

pub fn build_command() -> Command {
    Command::new("tool")
        .version("1.2.3")
        .subcommand_required(true)
        .arg(
            Arg::new("verbose")
                .short('v')
                .long("verbose")
                .action(ArgAction::SetTrue)
                .global(true)
                .help("Verbose output"),
        )
        .arg(
            Arg::new("config")
                .long("config")
                .global(true)
                .help("Config file path"),
        )
        .subcommand(
            Command::new("build")
                .alias("b")
                .subcommand_required(true)
                .subcommand(
                    Command::new("compile")
                        .args(build_flag_args())
                        .arg(Arg::new("target").required(true)),
                )
                .subcommand(
                    Command::new("test")
                        .args(build_flag_args())
                        .arg(
                            Arg::new("filter")
                                .long("filter")
                                .help("Filter tests by substring"),
                        )
                        .arg(
                            Arg::new("nocapture")
                                .long("nocapture")
                                .action(ArgAction::SetTrue)
                                .help("Show captured output"),
                        ),
                )
                .subcommand(
                    Command::new("clean").arg(
                        Arg::new("all")
                            .long("all")
                            .action(ArgAction::SetTrue)
                            .help("Remove everything"),
                    ),
                ),
        )
        .subcommand(
            Command::new("serve")
                .subcommand_required(true)
                .subcommand(
                    Command::new("start")
                        .arg(
                            Arg::new("port")
                                .long("port")
                                .value_parser(clap::value_parser!(u16))
                                .default_value("8080")
                                .help("Listen port"),
                        )
                        .arg(
                            Arg::new("host")
                                .long("host")
                                .default_value("127.0.0.1")
                                .help("Listen host"),
                        )
                        .arg(
                            Arg::new("tls")
                                .long("tls")
                                .action(ArgAction::SetTrue)
                                .requires("cert")
                                .help("Enable TLS"),
                        )
                        .arg(
                            Arg::new("insecure")
                                .long("insecure")
                                .action(ArgAction::SetTrue)
                                .conflicts_with("tls")
                                .help("Allow plaintext"),
                        )
                        .arg(Arg::new("cert").long("cert").help("TLS certificate path")),
                )
                .subcommand(Command::new("stop").arg(Arg::new("name").required(true))),
        )
        .subcommand(
            Command::new("config")
                .alias("cfg")
                .subcommand_required(true)
                .subcommand(Command::new("get").arg(Arg::new("key").required(true)))
                .subcommand(
                    Command::new("set")
                        .arg(Arg::new("key").required(true))
                        .arg(Arg::new("value").required(true))
                        .arg(
                            Arg::new("from-stdin")
                                .long("from-stdin")
                                .action(ArgAction::SetTrue)
                                .help("Read the value from stdin"),
                        ),
                )
                .subcommand(Command::new("list")),
        )
        .subcommand(
            Command::new("db").subcommand_required(true).subcommand(
                Command::new("migrate")
                    .subcommand_required(true)
                    .subcommand(
                        Command::new("up").arg(
                            Arg::new("steps")
                                .short('s')
                                .long("steps")
                                .value_parser(clap::value_parser!(u32))
                                .default_value("1")
                                .help("Migration steps"),
                        ),
                    )
                    .subcommand(
                        Command::new("down").arg(
                            Arg::new("steps")
                                .short('s')
                                .long("steps")
                                .value_parser(clap::value_parser!(u32))
                                .default_value("1")
                                .help("Migration steps"),
                        ),
                    ),
            ),
        )
        .subcommand(Command::new("report"))
        .subcommand(Command::new("ping"))
        .subcommand(Command::new("boom"))
}

fn flag_summary(matches: &ArgMatches) -> String {
    let features = matches
        .get_many::<String>("features")
        .map(|values| values.cloned().collect::<Vec<_>>().join(","))
        .unwrap_or_default();
    format!(
        "release={} jobs={} features={} publish={} watch={}",
        matches.get_flag("release"),
        matches.get_one::<u32>("jobs").copied().unwrap_or_default(),
        features,
        matches.get_flag("publish"),
        matches.get_flag("watch")
    )
}

/// Handler layer for the clap side: same stdout payloads as the
/// coconsole handlers; `Err` carries the boom leaf's fixed message.
pub fn dispatch(matches: &ArgMatches) -> Result<String, String> {
    match matches.subcommand() {
        Some(("build", sub)) => match sub.subcommand() {
            Some(("compile", m)) => Ok(format!(
                "compile target={} {}",
                m.get_one::<String>("target").expect("target present"),
                flag_summary(m)
            )),
            Some(("test", m)) => Ok(format!(
                "test {} filter={} nocapture={}",
                flag_summary(m),
                m.get_one::<String>("filter").map_or("-", String::as_str),
                m.get_flag("nocapture")
            )),
            Some(("clean", m)) => Ok(format!("clean all={}", m.get_flag("all"))),
            _ => unreachable!("subcommand_required guarantees a leaf"),
        },
        Some(("serve", sub)) => match sub.subcommand() {
            Some(("start", m)) => {
                let request = REQUEST_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(format!(
                    "serve host={} port={} tls={} insecure={} cert={} request={request}",
                    m.get_one::<String>("host").expect("host defaulted"),
                    m.get_one::<u16>("port").copied().unwrap_or_default(),
                    m.get_flag("tls"),
                    m.get_flag("insecure"),
                    m.get_one::<String>("cert").map_or("-", String::as_str),
                ))
            }
            Some(("stop", _)) => Ok(String::new()),
            _ => unreachable!("subcommand_required guarantees a leaf"),
        },
        Some(("config", sub)) => match sub.subcommand() {
            Some(("get", m)) => Ok(format!(
                "get {}",
                m.get_one::<String>("key").expect("key present")
            )),
            Some(("set", m)) => Ok(format!(
                "set {}={} from_stdin={}",
                m.get_one::<String>("key").expect("key present"),
                m.get_one::<String>("value").expect("value present"),
                m.get_flag("from-stdin")
            )),
            Some(("list", _)) => Ok("commands=9 services=1".to_string()),
            _ => unreachable!("subcommand_required guarantees a leaf"),
        },
        Some(("db", sub)) => {
            let (_, migrate) = sub.subcommand().expect("migrate present");
            match migrate.subcommand() {
                Some(("up", m)) => Ok(format!(
                    "migrate up steps={}",
                    m.get_one::<u32>("steps").copied().unwrap_or_default()
                )),
                Some(("down", m)) => Ok(format!(
                    "migrate down steps={}",
                    m.get_one::<u32>("steps").copied().unwrap_or_default()
                )),
                _ => unreachable!("subcommand_required guarantees a leaf"),
            }
        }
        Some(("report", _)) => Ok("commands=9 services=1".to_string()),
        Some(("ping", _)) => Ok("pong".to_string()),
        Some(("boom", _)) => Err("boom: invalid target".to_string()),
        _ => unreachable!("subcommand_required guarantees a leaf"),
    }
}

fn main() -> ExitCode {
    let matches = build_command().get_matches();
    match dispatch(&matches) {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
