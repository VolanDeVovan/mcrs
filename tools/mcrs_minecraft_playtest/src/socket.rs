use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;
use std::time::Instant;

use crate::lease;
use crate::run::Kind;
use crate::run::Live;
use crate::run::RunDir;

const RETRY: Duration = Duration::from_millis(100);

const RECORDED: Duration = Duration::from_secs(3);

const RENEWED: Duration = Duration::from_secs(1);

pub struct Socket {
    stream: BufReader<UnixStream>,
    deadline: Instant,
    lease: PathBuf,
}

pub enum Unanswered {
    TimedOut,
    Closed,
    Failed(String),
}

impl Socket {
    pub fn open(live: &Live, deadline: Instant) -> Result<Self, String> {
        let id = &live.dir.id;
        if live.run.kind != Kind::Client {
            return Err(format!(
                "{id} is a {}; only a client takes input and state requests",
                live.run.kind.name()
            ));
        }
        std::env::set_current_dir(live.dir.path()).map_err(|error| error.to_string())?;
        loop {
            match UnixStream::connect("control.sock") {
                Ok(stream) => {
                    return Ok(Self {
                        stream: BufReader::new(stream),
                        deadline,
                        lease: live.dir.file("lease"),
                    });
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
                {
                    if !live.dir.alive() {
                        return Err(down(&live.dir));
                    }
                    if Instant::now() >= deadline {
                        return Err(format!(
                            "{id} did not open its control socket in time; it may still load"
                        ));
                    }
                    std::thread::sleep(RETRY);
                }
                Err(error) => return Err(format!("{}: {error}", live.dir.shown("control.sock"))),
            }
        }
    }

    pub fn ask(&mut self, request: &str) -> Result<String, Unanswered> {
        let failed = |error: io::Error| Unanswered::Failed(error.to_string());
        match writeln!(self.stream.get_mut(), "{}", request.trim()) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
                return Err(Unanswered::Closed);
            }
            Err(error) => return Err(failed(error)),
        }
        let mut reply = String::new();
        loop {
            let left = self.deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Unanswered::TimedOut);
            }
            self.stream
                .get_mut()
                .set_read_timeout(Some(left.min(RENEWED)))
                .map_err(failed)?;
            match self.stream.read_line(&mut reply) {
                Ok(0) => return Err(Unanswered::Closed),
                Ok(_) => return Ok(reply.trim_end().to_owned()),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    lease::renew(&self.lease);
                }
                Err(error) => return Err(failed(error)),
            }
        }
    }
}

pub fn down(dir: &RunDir) -> String {
    let start = Instant::now();
    while dir.alive() && start.elapsed() < RECORDED {
        std::thread::sleep(RETRY);
    }
    match dir.record() {
        Some(run) if run.ended.is_some() || !dir.alive() => dir.down(&run),
        _ => format!(
            "{} closed its control socket (log: {})",
            dir.id,
            dir.shown("log.txt")
        ),
    }
}
