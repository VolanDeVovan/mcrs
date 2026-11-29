use std::io::BufRead;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::time::Instant;
use std::time::SystemTime;

use serde::Deserialize;
use serde::Serialize;

use crate::stamp::Game;
use crate::stamp::Stamp;
use crate::stamp::Stamps;
use crate::worktree::Worktree;

#[derive(Serialize)]
pub struct Built {
    built: Vec<&'static str>,
    seconds: u64,
}

#[derive(Deserialize)]
struct Message {
    reason: String,
    executable: Option<PathBuf>,
    target: Option<Target>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
}

struct Binary {
    package: &'static str,
    features: &'static [&'static str],
}

fn binary(game: Game) -> Binary {
    match game {
        Game::Server => Binary {
            package: "mcrs",
            features: &[],
        },
        Game::Client => Binary {
            package: "mcrs_minecraft_client",
            features: &["--features", "control"],
        },
    }
}

pub fn build(worktree: &Worktree, games: &[Game]) -> Result<Built, String> {
    let games = match games {
        [] => &[Game::Server, Game::Client],
        games => games,
    };
    let start = Instant::now();
    let mut built = Vec::new();
    for game in games {
        let started = SystemTime::now();
        let executable = compile(worktree, *game)?;
        let mut stamps = Stamps::load(worktree);
        stamps.set(
            *game,
            Stamp {
                executable,
                started,
            },
        );
        stamps.save(worktree)?;
        built.push(game.name());
    }
    Ok(Built {
        built,
        seconds: start.elapsed().as_secs(),
    })
}

fn compile(worktree: &Worktree, game: Game) -> Result<PathBuf, String> {
    let Binary { package, features } = binary(game);
    let mut cargo = Command::new("cargo")
        .current_dir(worktree.root())
        .args(["build", "--release", "--locked"])
        .arg("--message-format=json-render-diagnostics")
        .args(["-p", package, "--bin", package])
        .args(features)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cargo did not run: {error}"))?;
    let mut executable = None;
    if let Some(messages) = cargo.stdout.take() {
        for line in BufReader::new(messages).lines().map_while(Result::ok) {
            let Ok(message) = serde_json::from_str::<Message>(&line) else {
                continue;
            };
            let named = message.target.is_some_and(|target| target.name == package);
            if message.reason == "compiler-artifact" && named && message.executable.is_some() {
                executable = message.executable;
            }
        }
    }
    let status = cargo.wait().map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!(
            "cargo build of the {} failed; its errors are above",
            game.name()
        ));
    }
    executable.ok_or_else(|| format!("cargo named no executable of {package}"))
}
