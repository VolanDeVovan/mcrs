use std::fs::File;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

use nix::fcntl::OFlag;
use serde::Serialize;

use crate::log_file;
use crate::run::Kind;
use crate::run::Live;

const QUIET: Duration = Duration::from_millis(300);

const POLL: Duration = Duration::from_millis(50);

const MARK: &str = "playtest> ";

const TURN: &str = "console.lock";

#[derive(Serialize)]
pub struct Answered {
    command: String,
    line: usize,
    reply: Vec<String>,
}

struct Mark {
    line: usize,
    end: u64,
}

pub fn run(live: &Live, commands: Vec<String>, window: Duration) -> Result<Vec<Answered>, String> {
    let kind = live.run.kind;
    if !kind.has_console() {
        return Err(format!(
            "{} is a client and has no console; a client runs a command with input ID \"command ...\"",
            live.dir.id
        ));
    }
    let log = live.dir.file("log.txt");
    let turn = File::create(live.dir.file(TURN))
        .and_then(|turn| turn.lock().map(|()| turn))
        .map_err(|error| format!("{}: {error}", live.dir.shown(TURN)))?;
    let mut answered = Vec::new();
    for command in commands {
        let mark = mark(&log, &command)?;
        let mut console = OpenOptions::new()
            .write(true)
            .custom_flags(OFlag::O_NONBLOCK.bits())
            .open(live.dir.file("stdin"))
            .map_err(|error| format!("the console of {} is closed: {error}", live.dir.id))?;
        writeln!(console, "{command}").map_err(|error| error.to_string())?;
        answered.push(Answered {
            command,
            line: mark.line,
            reply: replies(&log, mark.end, kind, window),
        });
    }
    drop(turn);
    Ok(answered)
}

fn mark(log: &Path, command: &str) -> Result<Mark, String> {
    let line = format!("{MARK}{command}\n");
    OpenOptions::new()
        .append(true)
        .open(log)
        .and_then(|mut log| log.write_all(line.as_bytes()))
        .map_err(|error| format!("{}: {error}", log.display()))?;
    let bytes = log_file::read_from(log, 0);
    let at = bytes
        .windows(line.len())
        .rposition(|window| window == line.as_bytes())
        .ok_or_else(|| format!("{} lost the mark of the command", log.display()))?;
    let before = bytes.get(..at).unwrap_or_default();
    let line_number = before.iter().filter(|byte| **byte == b'\n').count();
    Ok(Mark {
        line: line_number.saturating_add(1),
        end: u64::try_from(at.saturating_add(line.len())).unwrap_or(u64::MAX),
    })
}

fn replies(log: &Path, from: u64, kind: Kind, window: Duration) -> Vec<String> {
    let start = Instant::now();
    let mut found: Vec<String> = Vec::new();
    let mut last_change = start;
    while start.elapsed() < window {
        std::thread::sleep(POLL);
        let bytes = log_file::read_from(log, from);
        let text = String::from_utf8_lossy(log_file::complete(&bytes));
        let now: Vec<String> = text.lines().filter_map(|line| reply(kind, line)).collect();
        if now.len() != found.len() {
            found = now;
            last_change = Instant::now();
        } else if !found.is_empty() && last_change.elapsed() >= QUIET {
            break;
        }
    }
    found
}

fn reply(kind: Kind, line: &str) -> Option<String> {
    if line.starts_with(MARK) {
        return None;
    }
    let text = match kind {
        Kind::Server => line.split_once("mcrs_console: ")?.1,
        Kind::Vanilla => {
            let text = line.split_once("]: ")?.1;
            text.strip_prefix("System chat: ").unwrap_or(text)
        }
        Kind::Client => return None,
    };
    Some(text.to_owned())
}
