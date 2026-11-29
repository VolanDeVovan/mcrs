use std::path::Path;
use std::path::PathBuf;

use crate::failure::Failure;

pub struct Worktree {
    root: PathBuf,
}

impl Worktree {
    pub fn here() -> Result<Self, Failure> {
        let here = std::env::current_dir()
            .and_then(|here| here.canonicalize())
            .map_err(|error| format!("the current directory is unusable: {error}"))?;
        if !here.join("Cargo.lock").is_file() {
            return Err(Failure::usage(
                "cargo playtest runs from the root of the worktree, the directory with Cargo.lock",
            ));
        }
        Ok(Self { root: here })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn runs(&self) -> PathBuf {
        self.root.join("target/runs")
    }

    pub fn shown(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }
}
