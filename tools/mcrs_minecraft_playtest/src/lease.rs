use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

pub struct Lease {
    path: PathBuf,
}

impl Lease {
    pub fn hold(path: PathBuf) -> Self {
        renew(&path);
        Self { path }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        renew(&self.path);
    }
}

pub fn stamp() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    format!("{} {nanos}", std::process::id())
}

pub fn renew(path: &Path) {
    if let Ok(mut lease) = OpenOptions::new().write(true).truncate(true).open(path) {
        lease.write_all(stamp().as_bytes()).ok();
    }
}
