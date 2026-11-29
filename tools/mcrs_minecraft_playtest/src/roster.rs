use std::time::Duration;
use std::time::Instant;

use serde::Serialize;

use crate::run::Ended;
use crate::run::Kind;
use crate::run::RunDir;
use crate::worktree::Worktree;

const STOPPED: Duration = Duration::from_secs(20);

#[derive(Serialize)]
pub struct Listed {
    id: String,
    kind: Kind,
    port: Option<u16>,
    server: Option<String>,
    started: String,
    alive: bool,
    ended: Option<Ended>,
}

#[derive(Serialize)]
pub struct Stopped {
    id: String,
    ended: Ended,
}

pub struct Halted {
    pub stopped: Vec<Stopped>,
    pub failed: Option<String>,
}

pub fn list(worktree: &Worktree, prefix: Option<&str>) -> Vec<Listed> {
    let mut listed: Vec<Listed> = std::fs::read_dir(worktree.runs())
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();
            let id = name.to_str()?;
            if !id.starts_with(prefix.unwrap_or_default()) {
                return None;
            }
            let dir = RunDir::of(worktree, id);
            let run = dir.record()?;
            Some(Listed {
                alive: dir.alive(),
                id: run.id,
                kind: run.kind,
                port: run.port,
                server: run.server,
                started: run.started,
                ended: run.ended,
            })
        })
        .collect();
    listed.sort_by(|a, b| (&a.started, &a.id).cmp(&(&b.started, &b.id)));
    listed
}

pub fn stop(worktree: &Worktree, ids: &[String], prefix: Option<&str>) -> Halted {
    let mut dirs: Vec<RunDir> = Vec::new();
    let mut unknown: Vec<&str> = Vec::new();
    for id in ids {
        let dir = RunDir::of(worktree, id);
        if dir.record().is_none() {
            unknown.push(id);
        } else if !dirs.iter().any(|known| known.id == dir.id) {
            dirs.push(dir);
        }
    }
    for id in prefix
        .map(|prefix| prefixed(worktree, prefix))
        .unwrap_or_default()
    {
        let dir = RunDir::of(worktree, &id);
        if dir.alive() && dir.record().is_some() && !dirs.iter().any(|known| known.id == id) {
            dirs.push(dir);
        }
    }
    for dir in &dirs {
        std::fs::remove_file(dir.file("lease")).ok();
    }
    let start = Instant::now();
    while dirs.iter().any(RunDir::alive) && start.elapsed() < STOPPED {
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut stopped = Vec::new();
    let mut lost = Vec::new();
    for dir in dirs {
        match dir.record() {
            Some(run) => match run.ended {
                Some(ended) => stopped.push(Stopped { id: dir.id, ended }),
                None if dir.alive() => lost.push(format!("{} is still stopping", dir.id)),
                None => lost.push(dir.down(&run)),
            },
            None => lost.push(format!("{} lost its record", dir.id)),
        }
    }
    if !unknown.is_empty() {
        lost.push(format!(
            "no run {}; cargo playtest list shows the runs of this worktree",
            unknown.join(", ")
        ));
    }
    Halted {
        stopped,
        failed: (!lost.is_empty()).then(|| lost.join("; ")),
    }
}

fn prefixed(worktree: &Worktree, prefix: &str) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(worktree.runs())
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|id| id.starts_with(prefix))
        .collect();
    ids.sort();
    ids
}
