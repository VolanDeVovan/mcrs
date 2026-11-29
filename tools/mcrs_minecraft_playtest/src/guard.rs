use std::collections::BTreeMap;
use std::fs::File;
use std::fs::OpenOptions;
use std::fs::TryLockError;
use std::io;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Stdio;
use std::time::Duration;
use std::time::Instant;

use nix::sys::signal;
use nix::sys::signal::Signal;
use nix::unistd::Pid;
use serde::Deserialize;
use serde::Serialize;

use crate::clock;
use crate::lease;
use crate::run::Ended;
use crate::run::Reason;
use crate::run::Run;

const POLL: Duration = Duration::from_millis(500);

const GRACE: Duration = Duration::from_secs(10);

#[derive(Serialize, Deserialize)]
pub struct Spec {
    pub run: Run,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Started(u32),
    Error(String),
}

struct Guarded {
    child: Child,
    run: Run,
    _lock: File,
}

pub fn run(dir: &Path, spec: &str) {
    let started = start(dir, spec);
    let outcome = match &started {
        Ok(guarded) => Outcome::Started(guarded.run.pid),
        Err(error) => Outcome::Error(error.clone()),
    };
    if let Ok(line) = serde_json::to_string(&outcome) {
        writeln!(io::stdout(), "{line}").ok();
    }
    if let Ok(mut guarded) = started {
        let ended = watch(dir, &mut guarded);
        guarded.run.ended = Some(ended);
        record(dir, &guarded.run).ok();
    }
}

fn start(dir: &Path, spec: &str) -> Result<Guarded, String> {
    let spec: Spec = serde_json::from_str(spec).map_err(|error| error.to_string())?;
    let named = |name: &str, error: io::Error| format!("{}: {error}", dir.join(name).display());
    let lock = File::create(dir.join("lock")).map_err(|error| named("lock", error))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(format!(
                "the name {} belongs to a live run; stop it or pick another name",
                spec.run.id
            ));
        }
        Err(TryLockError::Error(error)) => return Err(named("lock", error)),
    }
    std::fs::remove_file(dir.join("control.sock")).ok();
    std::fs::write(dir.join("lease"), lease::stamp()).map_err(|error| named("lease", error))?;
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("log.txt"))
        .map_err(|error| named("log.txt", error))?;
    log.set_len(0).map_err(|error| named("log.txt", error))?;
    let errors = log.try_clone().map_err(|error| named("log.txt", error))?;
    let console = dir.join("stdin");
    let input = if console.exists() {
        let console = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&console)
            .map_err(|error| named("stdin", error))?;
        Stdio::from(console)
    } else {
        Stdio::null()
    };
    let child = Command::new(&spec.program)
        .args(&spec.args)
        .envs(&spec.env)
        .current_dir(dir.join("game"))
        .stdin(input)
        .stdout(log)
        .stderr(errors)
        .process_group(0)
        .spawn()
        .map_err(|error| format!("{}: {error}", spec.program.display()))?;
    let run = Run {
        pid: child.id(),
        started: clock::now(),
        ..spec.run
    };
    let mut guarded = Guarded {
        child,
        run,
        _lock: lock,
    };
    if let Err(error) = record(dir, &guarded.run) {
        stop(&mut guarded.child, Reason::Stopped);
        return Err(named("run.json", error));
    }
    Ok(guarded)
}

fn record(dir: &Path, run: &Run) -> io::Result<()> {
    let text = serde_json::to_string(run).map_err(io::Error::other)?;
    let draft = dir.join("run.json.new");
    std::fs::write(&draft, text)?;
    std::fs::rename(draft, dir.join("run.json"))
}

fn watch(dir: &Path, guarded: &mut Guarded) -> Ended {
    let lease = dir.join("lease");
    let idle = Duration::from_secs(guarded.run.idle_seconds);
    let mut seen = std::fs::read(&lease).ok();
    let mut touched = Instant::now();
    loop {
        if let Ok(Some(status)) = guarded.child.try_wait() {
            return ended(Reason::Exited, Some(status));
        }
        match std::fs::read(&lease) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return stop(&mut guarded.child, Reason::Stopped);
            }
            Ok(now) if seen.as_ref() != Some(&now) => {
                seen = Some(now);
                touched = Instant::now();
            }
            _ => {}
        }
        if !idle.is_zero() && touched.elapsed() >= idle {
            return stop(&mut guarded.child, Reason::Idle);
        }
        if let Some(server) = &guarded.run.server {
            lease::renew(&dir.with_file_name(server).join("lease"));
        }
        std::thread::sleep(POLL);
    }
}

fn stop(child: &mut Child, asked: Reason) -> Ended {
    signal_group(child, Signal::SIGTERM);
    let signalled = Instant::now();
    while signalled.elapsed() < GRACE {
        if let Ok(Some(status)) = child.try_wait() {
            return ended(asked, Some(status));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    signal_group(child, Signal::SIGKILL);
    ended(Reason::Killed, child.wait().ok())
}

fn signal_group(leader: &Child, signal: Signal) {
    if let Some(leader) = i32::try_from(leader.id()).ok().filter(|leader| *leader > 0) {
        signal::killpg(Pid::from_raw(leader), signal).ok();
    }
}

fn ended(reason: Reason, status: Option<ExitStatus>) -> Ended {
    let status = status.and_then(|status| {
        status
            .code()
            .or_else(|| status.signal().map(|signal| signal.saturating_add(128)))
    });
    Ended {
        reason,
        status,
        at: clock::now(),
    }
}
