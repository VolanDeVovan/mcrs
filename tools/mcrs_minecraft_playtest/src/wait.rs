use std::time::Duration;
use std::time::Instant;

use regex::Regex;
use serde::Serialize;

use crate::client;
use crate::failure::Failure;
use crate::lease;
use crate::log_file;
use crate::run::Kind;
use crate::run::Live;
use crate::socket::down;

const POLL: Duration = Duration::from_millis(100);

pub const DEFAULT_TIMEOUT: u64 = 90;

pub const MAX_TIMEOUT: u64 = 24 * 60 * 60;

pub const CONDITIONS: &str = "a server and a vanilla server wait for ready; a client waits for joined, world_ready or on_ground; any run waits for --log REGEX";

pub enum Until {
    Named(String),
    Log(String),
}

#[derive(Serialize)]
struct Matched<'a> {
    line: &'a str,
}

pub fn wait(live: &Live, until: &Until, timeout: Duration) -> Result<String, Failure> {
    let log = live.dir.file("log.txt");
    let (pattern, from) = match until {
        Until::Log(pattern) => (pattern.as_str(), log_file::len(&log)),
        Until::Named(name) => match (live.run.kind, name.as_str()) {
            (Kind::Server, "ready") => ("entering Playing state", 0),
            (Kind::Vanilla, "ready") => (r"Done \(.*\)! For help", 0),
            (Kind::Client, "joined" | "world_ready" | "on_ground") => {
                return client::wait(live, name, timeout);
            }
            (kind, _) => {
                return Err(format!(
                    "{} is a {} and does not wait for {name}: {CONDITIONS}",
                    live.dir.id,
                    kind.name()
                )
                .into());
            }
        },
    };
    let pattern = Regex::new(pattern).map_err(|error| Failure::usage(error.to_string()))?;
    let start = Instant::now();
    let mut from = from;
    loop {
        let alive = live.dir.alive();
        let bytes = log_file::read_from(&log, from);
        let lines = log_file::complete(&bytes);
        from = from.saturating_add(u64::try_from(lines.len()).unwrap_or_default());
        let text = String::from_utf8_lossy(lines);
        if let Some(line) = text.lines().find(|line| pattern.is_match(line)) {
            let matched = serde_json::to_string(&Matched { line });
            return matched.map_err(|error| error.to_string().into());
        }
        if !alive {
            return Err(down(&live.dir).into());
        }
        if start.elapsed() >= timeout {
            return Err(format!(
                "{} wrote no line that matches {:?} within {} s (log: {})",
                live.dir.id,
                pattern.as_str(),
                timeout.as_secs(),
                live.dir.shown("log.txt")
            )
            .into());
        }
        lease::renew(&live.dir.file("lease"));
        std::thread::sleep(POLL);
    }
}
