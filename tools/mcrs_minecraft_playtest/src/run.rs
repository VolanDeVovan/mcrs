use std::fs::File;
use std::fs::TryLockError;
use std::path::Path;
use std::path::PathBuf;

use nix::errno::Errno;
use nix::sys::signal;
use nix::unistd::Pid;
use serde::Deserialize;
use serde::Serialize;

use crate::lease::Lease;
use crate::worktree::Worktree;

pub const MAX_NAME: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Server,
    Vanilla,
    Client,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Vanilla => "vanilla",
            Self::Client => "client",
        }
    }

    pub fn has_console(self) -> bool {
        self != Self::Client
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    Offscreen,
    Window,
    Headless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Exited,
    Stopped,
    Idle,
    Killed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ended {
    pub reason: Reason,
    pub status: Option<i32>,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub kind: Kind,
    pub pid: u32,
    pub port: Option<u16>,
    pub server: Option<String>,
    pub display: Option<Surface>,
    pub started: String,
    pub named: bool,
    pub seed: Option<String>,
    pub gamemode: Option<String>,
    pub idle_seconds: u64,
    pub ended: Option<Ended>,
}

pub struct RunDir {
    pub id: String,
    path: PathBuf,
    shown: String,
}

pub struct Live {
    pub dir: RunDir,
    pub run: Run,
    _lease: Lease,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_NAME
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

impl RunDir {
    pub fn of(worktree: &Worktree, id: &str) -> Self {
        let path = worktree.runs().join(id);
        Self {
            id: id.to_owned(),
            shown: worktree.shown(&path),
            path,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn shown(&self, name: &str) -> String {
        format!("{}/{name}", self.shown)
    }

    pub fn alive(&self) -> bool {
        alive(&self.path)
    }

    pub fn record(&self) -> Option<Run> {
        let text = std::fs::read_to_string(self.file("run.json")).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn live(self) -> Result<Live, String> {
        let run = self.record().ok_or_else(|| {
            format!(
                "no run {}; cargo playtest list shows the runs of this worktree",
                self.id
            )
        })?;
        if run.ended.is_some() || !self.alive() {
            return Err(self.down(&run));
        }
        Ok(Live {
            _lease: Lease::hold(self.file("lease")),
            dir: self,
            run,
        })
    }

    pub fn down(&self, run: &Run) -> String {
        let log = self.shown("log.txt");
        let Some(ended) = &run.ended else {
            let pid = run.pid;
            let again = if run.named {
                format!("start it under the name {} again", self.id)
            } else {
                "start a new one".to_owned()
            };
            return if pid_alive(pid) {
                format!(
                    "{} lost its guard and its game still runs as pid {pid}: kill {pid}, then {again} (log: {log})",
                    self.id
                )
            } else {
                format!(
                    "{} lost its guard and its game, pid {pid}, is gone: {again} (log: {log})",
                    self.id
                )
            };
        };
        let at = &ended.at;
        match ended.reason {
            Reason::Idle => format!(
                "{} was stopped after {} idle at {at} (log: {log}); start a new one",
                self.id,
                span(run.idle_seconds)
            ),
            Reason::Stopped => format!("{} was stopped at {at} (log: {log})", self.id),
            Reason::Killed => format!(
                "{} did not exit within 10 s after TERM and was killed at {at} (log: {log})",
                self.id
            ),
            Reason::Exited => match ended.status {
                Some(status) => format!(
                    "{} exited with status {status} at {at} (log: {log})",
                    self.id
                ),
                None => format!("{} exited at {at} (log: {log})", self.id),
            },
        }
    }
}

pub fn alive(run: &Path) -> bool {
    File::open(run.join("lock"))
        .is_ok_and(|lock| matches!(lock.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

pub fn pid_alive(pid: u32) -> bool {
    i32::try_from(pid)
        .ok()
        .filter(|pid| *pid > 0)
        .is_some_and(|pid| !matches!(signal::kill(Pid::from_raw(pid), None), Err(Errno::ESRCH)))
}

fn span(seconds: u64) -> String {
    if seconds >= 60 && seconds.is_multiple_of(60) {
        format!("{} min", seconds / 60)
    } else {
        format!("{seconds} s")
    }
}
