use std::{net::IpAddr, path::PathBuf};

use clap::{Arg, Command, value_parser};

pub enum Args {
    Run {
        state_db: Option<PathBuf>,
        /// Open this thread instead of a new one.
        thread: Option<String>,
        /// Serve the web client beside the terminal one.
        web: Option<WebOptions>,
        /// The layout of a small screen whatever the size.
        compact: bool,
    },
    Remove(RemoveOptions),
    /// One prompt in, the answer out, without the screen.
    Headless(Headless),
    /// Restore data offline, before config, logs or SQLite are opened.
    Restore {
        archive: PathBuf,
    },
    /// Explicitly resume a journaled offline restore after interruption.
    RecoverRestore,
    /// Bring this client, and the desktop app when installed, to the newest version on
    /// the configured channel, without the screen, the core, the config or the database;
    /// `check` only says what would be updated.
    Update {
        check: bool,
    },
    /// Internal installer entry point; does not initialize config or start the UI.
    InstallResources {
        directory: PathBuf,
    },
}

/// Where `--web` serves, and who may reach it.
pub struct WebOptions {
    pub bind: IpAddr,
    pub port: u16,
    /// Names, with port, a request may use besides the bound address.
    pub allow_hosts: Vec<String>,
}

/// What `duskcode remove` was asked: the desktop client runs it without the question.
pub struct RemoveOptions {
    pub assume_yes: bool,
    /// Also delete the chats' files in the workspace folder.
    pub files: bool,
}

pub struct Headless {
    /// `-` reads the prompt from standard input.
    pub prompt: String,
    pub project: Option<PathBuf>,
    pub access: Option<String>,
    pub timeout_seconds: Option<u64>,
    pub json: bool,
}

pub fn parse_args() -> Args {
    from_matches(command().get_matches())
}

/// The arguments the command line holds; a refused one ends the process with its usage.
#[cfg(test)]
fn parse_from<I: IntoIterator<Item = &'static str>>(args: I) -> clap::error::Result<Args> {
    command().try_get_matches_from(args).map(from_matches)
}

fn command() -> Command {
    Command::new("duskcode")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Terminal agent for coding, run in the current directory")
        .arg(
            Arg::new("state-db")
                .long("state-db")
                .value_name("PATH")
                .value_parser(value_parser!(PathBuf))
                .help("SQLite state database (default: ~/.config/duskcode/session/state.db)"),
        )
        .arg(
            Arg::new("thread")
                .long("thread")
                .value_name("ID")
                .help("Open a thread instead of starting a new one"),
        )
        .arg(
            Arg::new("compact")
                .long("compact")
                .action(clap::ArgAction::SetTrue)
                .help("Keep the layout of a small screen at any size, for a terminal inside an editor; DUSKCODE_COMPACT=1 does the same"),
        )
        .arg(
            Arg::new("web")
                .long("web")
                .action(clap::ArgAction::SetTrue)
                .help("Also serve the web client; the address to open is printed once"),
        )
        .arg(
            Arg::new("port")
                .long("port")
                .value_name("PORT")
                .value_parser(value_parser!(u16))
                .default_value("8080")
                .requires("web")
                .help("Port of the web client"),
        )
        .arg(
            Arg::new("bind")
                .long("bind")
                .value_name("ADDRESS")
                .value_parser(value_parser!(IpAddr))
                .default_value("127.0.0.1")
                .requires("web")
                .help("Address of the web client; anything but a loopback address opens it to the network"),
        )
        .arg(
            Arg::new("global")
                .long("global")
                .action(clap::ArgAction::SetTrue)
                .requires("web")
                .conflicts_with("bind")
                .help("Serve the web client on every address of this machine, for other devices on the network"),
        )
        .arg(
            Arg::new("allow-host")
                .long("allow-host")
                .value_name("HOST:PORT")
                .action(clap::ArgAction::Append)
                .requires("web")
                .help("A host name a request may use besides the bound address, such as one behind a proxy"),
        )
        .arg(
            Arg::new("update")
                .long("update")
                .action(clap::ArgAction::SetTrue)
                .help("Update duskcode, and the desktop app when installed, to the newest release (pre-release on the dev channel) and exit; works when duskcode does not start"),
        )
        .arg(
            Arg::new("check")
                .long("check")
                .action(clap::ArgAction::SetTrue)
                .requires("update")
                .help("With --update: only say what would be updated"),
        )
        .arg(
            Arg::new("install-resources")
                .long("install-resources")
                .value_name("PATH")
                .value_parser(value_parser!(PathBuf))
                .hide(true),
        )
        .subcommand(
            Command::new("remove")
                .about(
                    "Remove duskcode, its resources, links and ~/.config/duskcode after one question",
                )
                .arg(
                    Arg::new("yes")
                        .long("yes")
                        .action(clap::ArgAction::SetTrue)
                        .hide(true),
                )
                .arg(
                    Arg::new("files")
                        .long("files")
                        .action(clap::ArgAction::SetTrue)
                        .hide(true),
                ),
        )
        .subcommand(
            Command::new("run")
                .about("Run one prompt without the screen and print the answer")
                .long_about("Runs one prompt in a new chat with your config and prints the answer to standard output; progress goes to standard error. A request for approval is denied unless --access allows it, and a question is answered with a note that nobody is there. Exit code 0: the turn completed; 1: it failed or timed out; 130: interrupted.")
                .arg(Arg::new("prompt").required(true).value_name("PROMPT").help("The prompt, or - to read it from standard input"))
                .arg(
                    Arg::new("project")
                        .long("project")
                        .value_name("DIR")
                        .value_parser(value_parser!(PathBuf))
                        .help("The folder to work in (default: the current one)"),
                )
                .arg(
                    Arg::new("access")
                        .long("access")
                        .value_name("MODE")
                        .value_parser(["ask", "sandbox", "auto", "arbiter", "full"])
                        .help("Approval mode of this chat (default: the one in the settings)"),
                )
                .arg(
                    Arg::new("timeout")
                        .long("timeout")
                        .value_name("SECONDS")
                        .value_parser(value_parser!(u64))
                        .help("Stop the chat after this long and exit with 1"),
                )
                .arg(
                    Arg::new("json")
                        .long("json")
                        .action(clap::ArgAction::SetTrue)
                        .help("Print one JSON object with the answer and the usage"),
                ),
        )
        .subcommand(
            Command::new("update")
                .about("The same as --update")
                .arg(
                    Arg::new("check")
                        .long("check")
                        .action(clap::ArgAction::SetTrue)
                        .help("Only say what would be updated"),
                ),
        )
        .subcommand(
            Command::new("restore")
                .about("Restore a private migration archive offline into absent or empty data roots")
                .long_about("Restore a /migrate archive before starting duskcode. Close every other duskcode process first. Both ~/.config/duskcode and ~/Documents/duskcode must be absent or empty, real directories. Existing data is never merged or replaced. An interrupted restore blocks normal startup; use duskcode restore --recover to validate and finish its journaled installation. Archives include API keys and chat history; keep them private. Absolute project paths inside saved data are not rewritten.")
                .arg(
                    Arg::new("archive")
                        .required_unless_present("recover")
                        .conflicts_with("recover")
                        .value_name("ARCHIVE")
                        .value_parser(value_parser!(PathBuf)),
                )
                .arg(Arg::new("recover")
                    .long("recover")
                    .action(clap::ArgAction::SetTrue)
                    .help("Validate and finish an interrupted restore from its private transaction journal")),
        )
}

fn from_matches(matches: clap::ArgMatches) -> Args {
    if let Some(run) = matches.subcommand_matches("run") {
        return Args::Headless(Headless {
            prompt: run.get_one::<String>("prompt").expect("required").clone(),
            project: run.get_one::<PathBuf>("project").cloned(),
            access: run.get_one::<String>("access").cloned(),
            timeout_seconds: run.get_one::<u64>("timeout").copied(),
            json: run.get_flag("json"),
        });
    }
    if let Some(restore) = matches.subcommand_matches("restore") {
        if restore.get_flag("recover") {
            return Args::RecoverRestore;
        }
        return Args::Restore {
            archive: restore
                .get_one::<PathBuf>("archive")
                .expect("required archive")
                .clone(),
        };
    }
    if let Some(directory) = matches.get_one::<PathBuf>("install-resources") {
        return Args::InstallResources {
            directory: directory.clone(),
        };
    }
    if let Some(remove) = matches.subcommand_matches("remove") {
        return Args::Remove(RemoveOptions {
            assume_yes: remove.get_flag("yes"),
            files: remove.get_flag("files"),
        });
    }
    if let Some(update) = matches.subcommand_matches("update") {
        return Args::Update {
            check: update.get_flag("check"),
        };
    }
    if matches.get_flag("update") {
        return Args::Update {
            check: matches.get_flag("check"),
        };
    }
    let web = matches.get_flag("web").then(|| WebOptions {
        bind: match matches.get_flag("global") {
            true => IpAddr::from([0, 0, 0, 0]),
            false => matches
                .get_one::<IpAddr>("bind")
                .copied()
                .unwrap_or(IpAddr::from([127, 0, 0, 1])),
        },
        port: matches
            .get_one::<u16>("port")
            .copied()
            .unwrap_or(dusk_server::DEFAULT_PORT),
        allow_hosts: matches
            .get_many::<String>("allow-host")
            .map(|hosts| hosts.cloned().collect())
            .unwrap_or_default(),
    });
    Args::Run {
        state_db: matches.get_one::<PathBuf>("state-db").cloned(),
        thread: matches.get_one::<String>("thread").cloned(),
        web,
        compact: matches.get_flag("compact")
            || std::env::var_os("DUSKCODE_COMPACT").is_some_and(|value| !value.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_takes_a_flag_or_a_subcommand_and_check() {
        for (args, wanted) in [
            (vec!["duskcode", "--update"], false),
            (vec!["duskcode", "--update", "--check"], true),
            (vec!["duskcode", "update"], false),
            (vec!["duskcode", "update", "--check"], true),
        ] {
            match parse_from(args.clone()) {
                Ok(Args::Update { check }) => assert_eq!(check, wanted, "{args:?}"),
                _ => panic!("{args:?} is not an update"),
            }
        }
        assert!(matches!(parse_from(["duskcode"]), Ok(Args::Run { .. })));
        // --check alone would start the screen while asking only for a look.
        assert!(parse_from(["duskcode", "--check"]).is_err());
    }
}
