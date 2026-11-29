use std::fs::File;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;

use serde_json::Value;

const PREFIX: &str = "playtest-it-";

fn remove_sandboxes_of_dead_tests() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let owner = name
            .to_str()
            .and_then(|name| name.strip_prefix(PREFIX))
            .and_then(|rest| rest.split('-').next());
        if owner.is_some_and(|owner| !alive(&Value::from(owner.parse::<u64>().unwrap_or(0)))) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub struct Sandbox {
    home: PathBuf,
    pub root: PathBuf,
}

pub struct Failed {
    pub code: Option<i32>,
    pub error: String,
}

impl Sandbox {
    pub fn new(name: &str) -> Self {
        remove_sandboxes_of_dead_tests();
        let home = std::env::temp_dir().join(format!("{PREFIX}{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fixtures = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it"));
        std::fs::copy(fixtures.join("fake_cargo"), bin.join("cargo")).unwrap();
        std::fs::copy(fixtures.join("fake_game"), bin.join("fake_game")).unwrap();
        let root = home.join("repo");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("Cargo.lock"), "version = 4\n").unwrap();
        std::fs::write(root.join("game.rs"), "fn main() {}\n").unwrap();
        std::fs::write(root.join("with space.rs"), "\n").unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::write(root.join("notes.md"), "notes\n").unwrap();
        Self {
            root: root.canonicalize().unwrap(),
            home,
        }
    }

    pub fn run_in(&self, dir: &str, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.home.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new(env!("CARGO_BIN_EXE_mcrs_minecraft_playtest"))
            .current_dir(self.root.join(dir))
            .env("PATH", path)
            .args(args)
            .output()
            .unwrap()
    }

    pub fn ok(&self, args: &[&str]) -> Value {
        let output = self.run_in("", args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    pub fn fail(&self, args: &[&str]) -> Failed {
        let output = self.run_in("", args);
        let line: Value = serde_json::from_slice(&output.stderr).unwrap();
        Failed {
            code: output.status.code(),
            error: line["error"].as_str().unwrap().to_owned(),
        }
    }

    pub fn started(&self, args: &[&str]) -> String {
        self.ok(args)["id"].as_str().unwrap().to_owned()
    }

    pub fn listed(&self, id: &str) -> Value {
        let list = self.ok(&["list"]);
        let row = list
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap_or_else(|| panic!("list shows {id}"));
        row.clone()
    }

    pub fn ended_within(&self, id: &str, timeout: Duration) -> Value {
        let start = Instant::now();
        loop {
            let row = self.listed(id);
            if !row["ended"].is_null() {
                return row["ended"].clone();
            }
            assert!(start.elapsed() < timeout, "{id} ended within {timeout:?}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

pub fn touch(path: &Path) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now())
        .unwrap();
}

pub fn alive(pid: &Value) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .output()
        .unwrap()
        .status
        .success()
}

pub fn parent(pid: &str) -> String {
    let output = Command::new("ps")
        .args(["-o", "ppid=", "-p", pid])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

pub fn kill(pid: &str) {
    assert!(
        Command::new("kill")
            .args(["-9", pid])
            .status()
            .unwrap()
            .success(),
        "kill -9 {pid}"
    );
}
