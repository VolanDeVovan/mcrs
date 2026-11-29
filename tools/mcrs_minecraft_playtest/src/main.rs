mod arguments;
mod build;
mod client;
mod clock;
mod console;
mod dispatch;
mod failure;
mod guard;
mod lease;
mod log_file;
mod roster;
mod run;
mod shot;
mod socket;
mod stamp;
mod start;
mod vanilla;
mod wait;
mod worktree;

use std::process::ExitCode;

fn main() -> ExitCode {
    match arguments::parse().and_then(dispatch::run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => failure.report(),
    }
}
