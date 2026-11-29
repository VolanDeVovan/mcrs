use std::time::Duration;
use std::time::Instant;

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::failure::Failure;
use crate::run::Live;
use crate::socket::Socket;
use crate::socket::Unanswered;
use crate::socket::down;

#[derive(Deserialize)]
struct Probe {
    error: Option<IgnoredAny>,
}

pub fn requests(live: &Live, requests: &[String], timeout: Duration) -> Result<(), Failure> {
    let mut socket = Socket::open(live, Instant::now() + timeout)?;
    for request in requests {
        let reply = socket
            .ask(request)
            .map_err(|closed| unanswered(live, request, timeout, closed))?;
        if is_error(&reply) {
            return Err(Failure::Reply(reply));
        }
        println!("{reply}");
    }
    Ok(())
}

fn is_error(reply: &str) -> bool {
    serde_json::from_str::<Probe>(reply).is_ok_and(|probe| probe.error.is_some())
}

pub fn wait(live: &Live, condition: &str, timeout: Duration) -> Result<String, Failure> {
    let request = format!("wait {condition}");
    let silent = match Socket::open(live, Instant::now() + timeout)?.ask(&request) {
        Ok(reply) if is_error(&reply) => return Err(Failure::Reply(reply)),
        Ok(reply) => return Ok(reply),
        Err(silent) => silent,
    };
    if !matches!(silent, Unanswered::TimedOut) {
        return Err(unanswered(live, &request, timeout, silent));
    }
    let ready = Socket::open(live, Instant::now() + Duration::from_secs(5))
        .ok()
        .and_then(|mut socket| socket.ask("ready").ok())
        .unwrap_or_else(|| "no answer".to_owned());
    Err(format!(
        "{} did not reach {condition} within {} s; now: {ready}",
        live.dir.id,
        timeout.as_secs()
    )
    .into())
}

fn unanswered(live: &Live, request: &str, timeout: Duration, unanswered: Unanswered) -> Failure {
    match unanswered {
        Unanswered::TimedOut => format!(
            "{} did not answer {request:?} within {} s",
            live.dir.id,
            timeout.as_secs()
        )
        .into(),
        Unanswered::Closed => down(&live.dir).into(),
        Unanswered::Failed(error) => format!("{}: {error}", live.dir.shown("control.sock")).into(),
    }
}
