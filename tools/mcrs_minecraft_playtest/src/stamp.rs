use std::collections::BTreeSet;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;

use clap::ValueEnum;
use serde::Deserialize;
use serde::Serialize;

use crate::worktree::Worktree;

const SHOWN_PATHS: usize = 20;

const WORKSPACE_FILES: [&str; 3] = ["Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Game {
    Server,
    Client,
}

impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Client => "client",
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Stamps {
    server: Option<Stamp>,
    client: Option<Stamp>,
}

#[derive(Serialize, Deserialize)]
pub struct Stamp {
    pub executable: PathBuf,
    pub started: SystemTime,
}

impl Stamps {
    pub fn load(worktree: &Worktree) -> Self {
        std::fs::read_to_string(path(worktree))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn set(&mut self, game: Game, stamp: Stamp) {
        match game {
            Game::Server => self.server = Some(stamp),
            Game::Client => self.client = Some(stamp),
        }
    }

    pub fn save(&self, worktree: &Worktree) -> Result<(), String> {
        let path = path(worktree);
        let draft = path.with_extension("json.new");
        let text = serde_json::to_string(self).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(worktree.runs())
            .and_then(|()| std::fs::write(&draft, text))
            .and_then(|()| std::fs::rename(&draft, &path))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn fresh(&self, worktree: &Worktree, game: Game) -> Result<&Path, String> {
        let name = game.name();
        let unstamped = |cause: String| {
            format!("the {name} binary is unstamped ({cause}); run cargo playtest build {name}")
        };
        let stamp = match game {
            Game::Server => &self.server,
            Game::Client => &self.client,
        }
        .as_ref()
        .ok_or_else(|| unstamped("no build of this worktree is recorded".to_owned()))?;
        let sources = sources(worktree, &stamp.executable).map_err(unstamped)?;
        let newer = |path: &Path| {
            std::fs::metadata(worktree.root().join(path))
                .and_then(|metadata| metadata.modified())
                .map(|modified| modified > stamp.started)
        };
        let mut settings: BTreeSet<PathBuf> = WORKSPACE_FILES.iter().map(PathBuf::from).collect();
        let mut stale = BTreeSet::new();
        for source in &sources {
            if newer(source).unwrap_or(true) {
                stale.insert(source.as_path());
            }
            for directory in source.ancestors().skip(1) {
                settings.insert(directory.join("Cargo.toml"));
            }
        }
        for setting in &settings {
            if newer(setting).unwrap_or(false) {
                stale.insert(setting.as_path());
            }
        }
        if stale.is_empty() {
            return Ok(&stamp.executable);
        }
        let shown: Vec<String> = stale
            .iter()
            .take(SHOWN_PATHS)
            .map(|path| path.display().to_string())
            .collect();
        let more = match stale.len().saturating_sub(shown.len()) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        Err(format!(
            "the {name} binary is stale: {} of its sources changed after its build ({}{more}); run cargo playtest build {name}",
            stale.len(),
            shown.join(", ")
        ))
    }
}

fn path(worktree: &Worktree) -> PathBuf {
    worktree.runs().join("build.json")
}

fn sources(worktree: &Worktree, executable: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let mut list = executable.as_os_str().to_owned();
    list.push(".d");
    let list = PathBuf::from(list);
    let text =
        std::fs::read_to_string(&list).map_err(|error| format!("{}: {error}", list.display()))?;
    let outputs = executable.parent().unwrap_or(executable);
    let mut sources = BTreeSet::new();
    let mut keep = |path: &mut String| {
        let mut plain = PathBuf::new();
        for part in Path::new(path.as_str()).components() {
            match part {
                Component::CurDir => {}
                Component::ParentDir => {
                    plain.pop();
                }
                part => plain.push(part),
            }
        }
        if !plain.starts_with(outputs)
            && let Ok(inside) = plain.strip_prefix(worktree.root())
        {
            sources.insert(inside.to_owned());
        }
        path.clear();
    };
    for line in text.lines() {
        let Some((_, dependencies)) = line.split_once(": ") else {
            continue;
        };
        let mut path = String::new();
        let mut letters = dependencies.chars();
        while let Some(letter) = letters.next() {
            match letter {
                '\\' => path.extend(letters.next()),
                ' ' => keep(&mut path),
                letter => path.push(letter),
            }
        }
        keep(&mut path);
    }
    Ok(sources)
}
