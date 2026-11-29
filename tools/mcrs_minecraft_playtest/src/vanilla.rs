use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use regex::Regex;
use serde::Deserialize;

use crate::worktree::Worktree;

#[derive(Deserialize)]
struct Version {
    java_version: u32,
}

pub fn jar(worktree: &Worktree) -> Result<String, String> {
    let fetch = Command::new(worktree.root().join("tools/vanilla-server/run.sh"))
        .arg("fetch")
        .output()
        .map_err(|error| format!("tools/vanilla-server/run.sh did not run: {error}"))?;
    let jar = String::from_utf8_lossy(&fetch.stdout).trim().to_owned();
    if !fetch.status.success() || jar.is_empty() {
        return Err(format!(
            "the vanilla server jar is not available: {}",
            String::from_utf8_lossy(&fetch.stderr).trim()
        ));
    }
    Ok(jar)
}

pub fn java(worktree: &Worktree) -> Result<PathBuf, String> {
    let version = worktree.root().join("assets/minecraft/version.json");
    let needed = std::fs::read_to_string(&version)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str::<Version>(&text).map_err(|error| error.to_string()))
        .map_err(|error| format!("{}: {error}", version.display()))?
        .java_version;
    #[expect(
        clippy::disallowed_methods,
        reason = "JAVA_HOME is how a machine names its Java, and this is a developer tool"
    )]
    let java = std::env::var_os("JAVA_HOME").map_or_else(
        || PathBuf::from("java"),
        |home| Path::new(&home).join("bin/java"),
    );
    let hint = format!("the vanilla server needs Java {needed}; set JAVA_HOME to one");
    let output = Command::new(&java)
        .arg("-version")
        .output()
        .map_err(|error| format!("{} did not run: {error}; {hint}", java.display()))?;
    let banner = String::from_utf8_lossy(&output.stderr);
    let found = Regex::new(r#"version "(\d+)"#)
        .ok()
        .and_then(|pattern| {
            pattern
                .captures(&banner)?
                .get(1)?
                .as_str()
                .parse::<u32>()
                .ok()
        })
        .ok_or_else(|| format!("{} -version names no version; {hint}", java.display()))?;
    if found != needed {
        return Err(format!("{} is Java {found}; {hint}", java.display()));
    }
    Ok(java)
}

pub fn properties(port: u16, seed: Option<&str>, gamemode: Option<&str>) -> String {
    format!(
        "online-mode=false\nwhite-list=false\nenforce-whitelist=false\nserver-ip=127.0.0.1\nserver-port={port}\n\
level-seed={}\ngamemode={}\nforce-gamemode=true\nview-distance=6\nsimulation-distance=6\nspawn-protection=0\n\
enforce-secure-profile=false\nenable-rcon=false\nenable-query=false\n",
        seed.unwrap_or("42"),
        gamemode.unwrap_or("creative"),
    )
}
