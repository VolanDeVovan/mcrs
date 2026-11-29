use std::collections::BTreeMap;
use std::fs::DirBuilder;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::net::TcpListener;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;

use nix::errno::Errno;
use nix::sys::stat::Mode;
use nix::unistd;
use serde::Serialize;

use crate::arguments::Client;
use crate::arguments::Options;
use crate::arguments::Rules;
use crate::arguments::Target;
use crate::arguments::Variable;
use crate::failure::Failure;
use crate::guard::Outcome;
use crate::guard::Spec;
use crate::run;
use crate::run::Ended;
use crate::run::Kind;
use crate::run::Live;
use crate::run::Run;
use crate::run::RunDir;
use crate::run::Surface;
use crate::stamp::Game;
use crate::stamp::Stamps;
use crate::vanilla;
use crate::wait;
use crate::wait::DEFAULT_TIMEOUT;
use crate::wait::Until;
use crate::worktree::Worktree;

const DEFAULT_IDLE: u64 = 30 * 60;

const DEFAULT_OFFSCREEN: &str = "1280x720";

const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    New,
    Reused,
}

#[derive(Serialize)]
struct Previous {
    started: String,
    ended: Option<Ended>,
    seed: Option<String>,
    gamemode: Option<String>,
}

#[derive(Serialize)]
pub struct Started {
    id: String,
    pid: u32,
    port: Option<u16>,
    log: String,
    screenshots: Option<String>,
    game: String,
    state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous: Option<Previous>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
}

struct Program {
    path: PathBuf,
    args: Vec<String>,
}

struct Joined {
    address: Option<String>,
    run: Option<String>,
    _server: Option<Live>,
}

struct Claimed {
    dir: RunDir,
    state: State,
    previous: Option<Previous>,
}

impl Target {
    fn kind(&self) -> Kind {
        match self {
            Self::Server { .. } => Kind::Server,
            Self::Vanilla { .. } => Kind::Vanilla,
            Self::Client(_) => Kind::Client,
        }
    }

    fn options(&self) -> &Options {
        match self {
            Self::Server { options, .. } | Self::Vanilla { options, .. } => options,
            Self::Client(client) => &client.options,
        }
    }

    fn rules(&self) -> Option<&Rules> {
        match self {
            Self::Server { rules, .. } | Self::Vanilla { rules, .. } => Some(rules),
            Self::Client(_) => None,
        }
    }
}

impl Client {
    fn surface(&self) -> Surface {
        if self.headless {
            Surface::Headless
        } else if self.window {
            Surface::Window
        } else {
            Surface::Offscreen
        }
    }
}

pub fn start(worktree: &Worktree, target: Target) -> Result<Started, Failure> {
    let kind = target.kind();
    let pictured = matches!(&target, Target::Client(client) if !client.headless);
    let waited = target.options().wait;
    let runs = worktree.runs();
    std::fs::create_dir_all(&runs).map_err(|error| format!("{}: {error}", runs.display()))?;
    sweep(&runs);
    let program = program(worktree, &target)?;
    let joined = joined(worktree, &target)?;
    let port = match kind {
        Kind::Client => None,
        Kind::Server | Kind::Vanilla => Some(free_port()?),
    };
    let Claimed {
        dir,
        state,
        previous,
    } = claim(worktree, kind, target.options().name.as_deref())?;
    let note = note(&target, previous.as_ref());
    let kept = matches!(&target, Target::Server { world: Some(world), .. } if filled(&worktree.root().join(world)));
    let launched = prepare(&dir, port, &target)
        .map(|()| spec(worktree, &dir, port, program, &joined, target))
        .and_then(|spec| launch(&dir, &spec));
    let pid = match launched {
        Ok(pid) => pid,
        Err(error) => {
            if state == State::New && !dir.alive() {
                std::fs::remove_dir_all(dir.path()).ok();
            }
            return Err(error.into());
        }
    };
    let started = Started {
        pid,
        port,
        log: dir.shown("log.txt"),
        screenshots: pictured.then(|| dir.shown("screenshots")),
        game: dir.shown("game"),
        state: if kept { State::Reused } else { state },
        previous,
        note,
        id: dir.id.clone(),
    };
    if waited {
        let condition = match kind {
            Kind::Client => "world_ready",
            Kind::Server | Kind::Vanilla => "ready",
        };
        dir.live()
            .map_err(Failure::from)
            .and_then(|live| {
                wait::wait(
                    &live,
                    &Until::Named(condition.to_owned()),
                    Duration::from_secs(DEFAULT_TIMEOUT),
                )
            })
            .map_err(|failure| {
                format!(
                    "{} is started, but its wait for {condition} failed: {}",
                    started.id,
                    failure.text()
                )
            })?;
    }
    Ok(started)
}

const KEPT_WORLD: &str = "world";

fn note(target: &Target, previous: Option<&Previous>) -> Option<&'static str> {
    let rules = target.rules()?;
    let previous = previous?;
    (rules.seed.is_some() && rules.seed != previous.seed).then_some(
        "previous.seed is the option of the previous start, not a fact about the world; a world that this run kept is not made again, so the new --seed does not change what it holds",
    )
}

fn filled(directory: &Path) -> bool {
    std::fs::read_dir(directory).is_ok_and(|mut entries| entries.next().is_some())
}

fn program(worktree: &Worktree, target: &Target) -> Result<Program, String> {
    let game = |game| {
        Stamps::load(worktree)
            .fresh(worktree, game)
            .map(Path::to_owned)
    };
    match target {
        Target::Server { world, options, .. } => {
            let kept = (world.is_none() && options.name.is_some()).then(|| KEPT_WORLD.to_owned());
            let world = world
                .as_ref()
                .map(|world| {
                    let world = worktree.root().join(world);
                    if world.is_dir() {
                        Ok(world.display().to_string())
                    } else {
                        Err(format!(
                            "the world {} is not a directory; create it first",
                            world.display()
                        ))
                    }
                })
                .transpose()?;
            Ok(Program {
                path: game(Game::Server)?,
                args: world.or(kept).into_iter().collect(),
            })
        }
        Target::Vanilla { .. } => {
            let java = vanilla::java(worktree)?;
            let jar = vanilla::jar(worktree)?;
            Ok(Program {
                path: java,
                args: ["-Xmx2G", "-jar", &jar, "nogui"]
                    .map(str::to_owned)
                    .to_vec(),
            })
        }
        Target::Client(client) => {
            let mut args = vec!["--control".to_owned(), "../control.sock".to_owned()];
            if client.headless {
                args.push("--headless".to_owned());
            }
            Ok(Program {
                path: game(Game::Client)?,
                args,
            })
        }
    }
}

fn joined(worktree: &Worktree, target: &Target) -> Result<Joined, String> {
    let none = Joined {
        address: None,
        run: None,
        _server: None,
    };
    let Target::Client(client) = target else {
        return Ok(none);
    };
    let Some(id) = &client.server else {
        return Ok(Joined {
            address: client.address.clone(),
            ..none
        });
    };
    let server = RunDir::of(worktree, id).live()?;
    let port = server
        .run
        .port
        .ok_or_else(|| format!("{id} is a client, not a server"))?;
    Ok(Joined {
        address: Some(format!("127.0.0.1:{port}")),
        run: Some(id.clone()),
        _server: Some(server),
    })
}

fn free_port() -> Result<u16, String> {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| format!("no free port: {error}"))
}

fn claim(worktree: &Worktree, kind: Kind, name: Option<&str>) -> Result<Claimed, String> {
    let create = |id: &str| {
        let dir = RunDir::of(worktree, id);
        DirBuilder::new()
            .mode(0o700)
            .create(dir.path())
            .map(|()| Claimed {
                dir,
                state: State::New,
                previous: None,
            })
    };
    let failed = |id: &str, error: io::Error| format!("target/runs/{id}: {error}");
    let Some(name) = name else {
        for number in 1..100_000_u32 {
            let id = format!("{}-{number}", kind.name());
            match create(&id) {
                Ok(claimed) => return Ok(claimed),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(failed(&id, error)),
            }
        }
        return Err("no free run directory in target/runs".to_owned());
    };
    match create(name) {
        Ok(claimed) => Ok(claimed),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let dir = RunDir::of(worktree, name);
            if dir.alive() {
                return Err(format!(
                    "the name {name} belongs to a live run; stop it or pick another name"
                ));
            }
            let record = dir.record();
            if let Some(orphan) = &record
                && orphan.ended.is_none()
                && run::pid_alive(orphan.pid)
            {
                return Err(dir.down(orphan));
            }
            let previous = record.map(|run| Previous {
                started: run.started,
                ended: run.ended,
                seed: run.seed,
                gamemode: run.gamemode,
            });
            Ok(Claimed {
                dir,
                state: State::Reused,
                previous,
            })
        }
        Err(error) => Err(failed(name, error)),
    }
}

fn prepare(dir: &RunDir, port: Option<u16>, target: &Target) -> Result<(), String> {
    let named = |name: &str, error: io::Error| format!("{}: {error}", dir.shown(name));
    let console = || match unistd::mkfifo(&dir.file("stdin"), Mode::S_IRUSR | Mode::S_IWUSR) {
        Ok(()) | Err(Errno::EEXIST) => Ok(()),
        Err(error) => Err(named("stdin", error.into())),
    };
    std::fs::create_dir_all(dir.file("game")).map_err(|error| named("game", error))?;
    match target {
        Target::Client(_) => std::fs::create_dir_all(dir.file("screenshots"))
            .map_err(|error| named("screenshots", error)),
        Target::Server { world, options, .. } => {
            if world.is_none() && options.name.is_some() {
                let kept = format!("game/{KEPT_WORLD}");
                std::fs::create_dir_all(dir.file(&kept)).map_err(|error| named(&kept, error))?;
            }
            console()
        }
        Target::Vanilla { rules, .. } => {
            console()?;
            let properties = vanilla::properties(
                port.unwrap_or_default(),
                rules.seed.as_deref(),
                rules.gamemode.as_deref(),
            );
            std::fs::write(dir.file("game/eula.txt"), "eula=true\n")
                .and_then(|()| std::fs::write(dir.file("game/server.properties"), properties))
                .map_err(|error| named("game", error))
        }
    }
}

fn spec(
    worktree: &Worktree,
    dir: &RunDir,
    port: Option<u16>,
    program: Program,
    joined: &Joined,
    target: Target,
) -> Spec {
    let kind = target.kind();
    let mut env = BTreeMap::new();
    let mut set = |key: &str, value: String| {
        env.insert(key.to_owned(), value);
    };
    let mut idle_seconds = DEFAULT_IDLE;
    let mut display = None;
    let (options, rules, given) = match target {
        Target::Vanilla { options, rules } => (options, rules, Vec::new()),
        Target::Server {
            options,
            rules,
            env,
            ..
        } => {
            set("NO_COLOR", "1".to_owned());
            set("BEVY_ASSET_ROOT", worktree.root().display().to_string());
            set("MCRS_PORT", port.unwrap_or_default().to_string());
            set("MCRS_LAN_ANNOUNCE", "0".to_owned());
            if let Some(seed) = &rules.seed {
                set("MCRS_WORLD_SEED", seed.clone());
            }
            if let Some(gamemode) = &rules.gamemode {
                set("MCRS_DEFAULT_GAMEMODE", gamemode.clone());
            }
            (options, rules, env)
        }
        Target::Client(client) => {
            let surface = client.surface();
            set("NO_COLOR", "1".to_owned());
            set("BEVY_ASSET_ROOT", worktree.root().display().to_string());
            set("MCRS_GAME_DIR", dir.file("game").display().to_string());
            set(
                "MCRS_SCREENSHOT_DIR",
                dir.file("screenshots").display().to_string(),
            );
            set(
                "MCRS_USERNAME",
                client.username.unwrap_or_else(|| dir.id.replace('-', "_")),
            );
            if let Some(address) = &joined.address {
                set("MCRS_SERVER", address.clone());
            }
            match surface {
                Surface::Offscreen => set(
                    "MCRS_OFFSCREEN",
                    client
                        .offscreen
                        .unwrap_or_else(|| DEFAULT_OFFSCREEN.to_owned()),
                ),
                Surface::Window => idle_seconds = 0,
                Surface::Headless => {}
            }
            display = Some(surface);
            (client.options, Rules::default(), client.env)
        }
    };
    for Variable { key, value } in given {
        env.insert(key, value);
    }
    Spec {
        run: Run {
            id: dir.id.clone(),
            kind,
            pid: 0,
            port,
            server: joined.run.clone(),
            display,
            started: String::new(),
            named: options.name.is_some(),
            seed: rules.seed,
            gamemode: rules.gamemode,
            idle_seconds: options.idle.unwrap_or(idle_seconds),
            ended: None,
        },
        program: program.path,
        args: program.args,
        env,
    }
}

fn launch(dir: &RunDir, spec: &Spec) -> Result<u32, String> {
    let guard = std::env::current_exe().map_err(|error| error.to_string())?;
    let spec = serde_json::to_string(spec).map_err(|error| error.to_string())?;
    let mut guard = Command::new(guard)
        .arg("guard")
        .arg(dir.path())
        .arg(spec)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("the guard did not start: {error}"))?;
    let mut line = String::new();
    if let Some(answer) = guard.stdout.take() {
        BufReader::new(answer).read_line(&mut line).ok();
    }
    match serde_json::from_str(&line) {
        Ok(Outcome::Started(pid)) => Ok(pid),
        Ok(Outcome::Error(error)) => Err(error),
        Err(_) => Err("the guard died before it started the game".to_owned()),
    }
}

fn sweep(runs: &Path) {
    let Ok(entries) = std::fs::read_dir(runs) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || run::alive(&path) {
            continue;
        }
        let record = path.join("run.json");
        let named = std::fs::read_to_string(&record)
            .ok()
            .and_then(|text| serde_json::from_str::<Run>(&text).ok())
            .is_some_and(|run| run.named);
        let dated = if record.exists() { &record } else { &path };
        if !named && age(dated).is_some_and(|age| age > KEPT) {
            std::fs::remove_dir_all(&path).ok();
        }
    }
}

fn age(path: &Path) -> Option<Duration> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()
}
