use std::path::PathBuf;

use clap::Args;
use clap::Parser;
use clap::Subcommand;

use crate::failure::Failure;
use crate::run;
use crate::run::MAX_NAME;
use crate::stamp::Game;
use crate::wait::DEFAULT_TIMEOUT;
use crate::wait::MAX_TIMEOUT;

const NOTES: &str = "\
Run it from the root of the worktree, the directory with Cargo.lock.
wait: a server and a vanilla server wait for ready; a client waits for joined,
world_ready or on_ground. The default timeout is 90 s.
start --wait returns when a server is ready or a client has world_ready.
start --name N starts a new run N or reuses the folder of a finished run N with
its world; a start without --name gets a clean folder.
DUR is a number with a unit, 90s, 30m or 2h; 0 means no limit. A run stops after
30m without a command; a client with --window has no limit.
Output is JSON on stdout. An error is {\"error\": ...} on stderr with exit code 1,
or 2 for a wrong command line. The files of a run are in target/runs/<id>/.";

#[derive(Parser)]
#[command(
    name = "cargo playtest",
    bin_name = "cargo playtest",
    about = "Builds, starts, drives and stops the mcrs server, a vanilla server and the mcrs client",
    after_help = NOTES
)]
struct Arguments {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(hide = true)]
    Guard { dir: PathBuf, spec: String },
    #[command(about = "Release build of the game, both by default; run it in the background")]
    Build { games: Vec<Game> },
    #[command(subcommand, about = "Start a server, a vanilla server or a client")]
    Start(Target),
    #[command(
        about = "Block until a condition holds: ready, joined, world_ready, on_ground or --log"
    )]
    Wait {
        #[arg(value_parser = id)]
        id: String,
        #[arg(required_unless_present = "log", conflicts_with = "log")]
        condition: Option<String>,
        #[arg(long, value_name = "REGEX", help = "A log line written after the call")]
        log: Option<String>,
        #[arg(long, value_name = "S", default_value_t = DEFAULT_TIMEOUT, value_parser = timeout, help = "Seconds for the whole call")]
        timeout: u64,
    },
    #[command(about = "Run console commands of a server in order")]
    Cmd {
        #[arg(value_parser = id)]
        id: String,
        #[arg(required = true, value_parser = line)]
        commands: Vec<String>,
        #[arg(
            long,
            value_name = "MS",
            default_value_t = 2000,
            help = "The longest wait for the reply of one command"
        )]
        window: u64,
    },
    #[command(about = "Run actions of a client in order; stops at the first error")]
    Input {
        #[arg(value_parser = id)]
        id: String,
        #[arg(required = true, allow_negative_numbers = true)]
        actions: Vec<String>,
        #[arg(long, value_name = "S", default_value_t = DEFAULT_TIMEOUT, value_parser = timeout, help = "Seconds for the whole call")]
        timeout: u64,
    },
    #[command(about = "Read a client: player, target, ready, entities [R], block X Y Z")]
    State {
        #[arg(value_parser = id)]
        id: String,
        #[arg(required = true, allow_negative_numbers = true)]
        query: Vec<String>,
        #[arg(long, value_name = "S", default_value_t = DEFAULT_TIMEOUT, value_parser = timeout, help = "Seconds for the whole call")]
        timeout: u64,
    },
    #[command(about = "Take a screenshot of a client and print its path")]
    Shot {
        #[arg(value_parser = id)]
        id: String,
    },
    #[command(about = "The runs of this worktree, alive and finished")]
    List {
        #[arg(long, value_name = "P", value_parser = id, help = "Only the runs whose id starts with P")]
        prefix: Option<String>,
    },
    #[command(about = "Stop runs by id, and every live run whose id starts with --prefix")]
    Stop {
        #[arg(required_unless_present = "prefix", value_parser = id)]
        ids: Vec<String>,
        #[arg(long, value_name = "P", value_parser = id, help = "Every live run of this worktree whose id starts with P")]
        prefix: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum Target {
    #[command(about = "Start the mcrs server")]
    Server {
        #[command(flatten)]
        options: Options,
        #[arg(long, value_name = "DIR", help = "An existing world directory")]
        world: Option<PathBuf>,
        #[command(flatten)]
        rules: Rules,
        #[arg(long = "env", value_name = "KEY=VALUE", value_parser = variable, help = "A variable of the game; wins over the defaults")]
        env: Vec<Variable>,
    },
    #[command(about = "Start the pinned vanilla server")]
    Vanilla {
        #[command(flatten)]
        options: Options,
        #[command(flatten)]
        rules: Rules,
    },
    #[command(about = "Start the mcrs client")]
    Client(Client),
}

#[derive(Args)]
pub struct Options {
    #[arg(long, value_parser = id, help = "A fixed id; a finished run of this name is reused")]
    pub name: Option<String>,
    #[arg(long, value_name = "DUR", value_parser = span, help = "Stop after this time without a command")]
    pub idle: Option<u64>,
    #[arg(
        long,
        help = "Return when the server is ready or the client has world_ready"
    )]
    pub wait: bool,
}

#[derive(Args, Default)]
pub struct Rules {
    #[arg(long, help = "The seed of a new world")]
    pub seed: Option<String>,
    #[arg(long, help = "The game mode of a new world")]
    pub gamemode: Option<String>,
}

#[derive(Args)]
pub struct Client {
    #[command(flatten)]
    pub options: Options,
    #[arg(long, value_name = "ID", value_parser = id, group = "to", help = "Join a run of this worktree")]
    pub server: Option<String>,
    #[arg(
        long,
        value_name = "HOST:PORT",
        group = "to",
        help = "Join another server"
    )]
    pub address: Option<String>,
    #[arg(long, help = "The player name; the id with _ for - by default")]
    pub username: Option<String>,
    #[arg(long, value_name = "WxH", value_parser = size, group = "screen", help = "Draw off screen at this size; 1280x720 by default")]
    pub offscreen: Option<String>,
    #[arg(
        long,
        group = "screen",
        help = "Open a window; such a run has no idle limit"
    )]
    pub window: bool,
    #[arg(long, group = "screen", requires = "to", help = "Draw nothing")]
    pub headless: bool,
    #[arg(long = "env", value_name = "KEY=VALUE", value_parser = variable, help = "A variable of the game; wins over the defaults")]
    pub env: Vec<Variable>,
}

#[derive(Clone)]
pub struct Variable {
    pub key: String,
    pub value: String,
}

pub fn parse() -> Result<Option<Command>, Failure> {
    use clap::CommandFactory;
    match Arguments::try_parse() {
        Ok(Arguments { command: None }) => {
            Arguments::command().print_help().ok();
            Ok(None)
        }
        Ok(arguments) => Ok(arguments.command),
        Err(error) if !error.use_stderr() => {
            error.print().ok();
            Ok(None)
        }
        Err(error) => {
            let text = error.to_string();
            let text = text.trim();
            Err(Failure::usage(text.strip_prefix("error: ").unwrap_or(text)))
        }
    }
}

fn id(text: &str) -> Result<String, String> {
    if run::valid_id(text) {
        Ok(text.to_owned())
    } else {
        Err(format!(
            "not the id of a run: an id has at most {MAX_NAME} of a-z, 0-9 and -"
        ))
    }
}

fn line(text: &str) -> Result<String, String> {
    if text.contains('\n') {
        Err("a console command is one line".to_owned())
    } else {
        Ok(text.to_owned())
    }
}

fn timeout(text: &str) -> Result<u64, String> {
    match text.parse() {
        Ok(seconds) if seconds <= MAX_TIMEOUT => Ok(seconds),
        _ => Err(format!(
            "a timeout is a whole number of at most {MAX_TIMEOUT} seconds"
        )),
    }
}

fn variable(text: &str) -> Result<Variable, String> {
    match text.split_once('=') {
        Some((key, value)) if !key.is_empty() => Ok(Variable {
            key: key.to_owned(),
            value: value.to_owned(),
        }),
        _ => Err("--env takes KEY=VALUE".to_owned()),
    }
}

fn size(text: &str) -> Result<String, String> {
    let positive = |side: &str| side.parse::<u32>().is_ok_and(|side| side > 0);
    let sized = text
        .split_once('x')
        .is_some_and(|(width, height)| positive(width) && positive(height));
    if sized {
        Ok(text.to_owned())
    } else {
        Err("--offscreen takes WIDTHxHEIGHT, each above 0".to_owned())
    }
}

fn span(text: &str) -> Result<u64, String> {
    let wrong = || "--idle takes 90s, 30m, 2h or 0".to_owned();
    if text == "0" {
        return Ok(0);
    }
    let unit = match text.chars().last() {
        Some('s') => 1,
        Some('m') => 60,
        Some('h') => 3600,
        _ => return Err(wrong()),
    };
    let amount: u64 = text
        .get(..text.len().saturating_sub(1))
        .and_then(|amount| amount.parse().ok())
        .ok_or_else(wrong)?;
    amount.checked_mul(unit).ok_or_else(wrong)
}
