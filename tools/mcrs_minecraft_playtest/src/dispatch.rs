use std::time::Duration;

use serde::Serialize;

use crate::arguments::Command;
use crate::build;
use crate::client;
use crate::console;
use crate::failure::Failure;
use crate::guard;
use crate::roster;
use crate::run::RunDir;
use crate::shot;
use crate::start;
use crate::wait;
use crate::wait::Until;
use crate::worktree::Worktree;

pub fn run(command: Option<Command>) -> Result<(), Failure> {
    let command = match command {
        None => return Ok(()),
        Some(Command::Guard { dir, spec }) => {
            guard::run(&dir, &spec);
            return Ok(());
        }
        Some(command) => command,
    };
    let worktree = Worktree::here()?;
    let live = |id: &str| RunDir::of(&worktree, id).live();
    match command {
        Command::Guard { .. } => Ok(()),
        Command::Build { games } => print(&build::build(&worktree, &games)?),
        Command::Start(target) => print(&start::start(&worktree, target)?),
        Command::Wait {
            id,
            condition,
            log,
            timeout,
        } => {
            let until = match (log, condition) {
                (Some(pattern), _) => Until::Log(pattern),
                (None, Some(name)) => Until::Named(name),
                (None, None) => return Err(Failure::usage("wait takes one condition")),
            };
            let line = wait::wait(&live(&id)?, &until, Duration::from_secs(timeout))?;
            println!("{line}");
            Ok(())
        }
        Command::Cmd {
            id,
            commands,
            window,
        } => print(&console::run(
            &live(&id)?,
            commands,
            Duration::from_millis(window),
        )?),
        Command::Input {
            id,
            actions,
            timeout,
        } => client::requests(&live(&id)?, &actions, Duration::from_secs(timeout)),
        Command::State { id, query, timeout } => client::requests(
            &live(&id)?,
            &[query.join(" ")],
            Duration::from_secs(timeout),
        ),
        Command::Shot { id } => print(&shot::capture(&live(&id)?)?),
        Command::List { prefix } => print(&roster::list(&worktree, prefix.as_deref())),
        Command::Stop { ids, prefix } => {
            let halted = roster::stop(&worktree, &ids, prefix.as_deref());
            print(&halted.stopped)?;
            halted.failed.map_or(Ok(()), |failed| Err(failed.into()))
        }
    }
}

fn print(value: &impl Serialize) -> Result<(), Failure> {
    let line = serde_json::to_string(value).map_err(|error| error.to_string())?;
    println!("{line}");
    Ok(())
}
