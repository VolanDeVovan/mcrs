use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

use serde::Serialize;

use crate::run::Kind;
use crate::run::Live;
use crate::run::Surface;
use crate::socket::down;

const PNG_END: [u8; 8] = [0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82];

const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Serialize)]
pub struct Shot {
    path: String,
}

pub fn capture(live: &Live) -> Result<Shot, String> {
    let id = &live.dir.id;
    if live.run.kind != Kind::Client {
        return Err(format!(
            "{id} is a {}; only a client draws a picture",
            live.run.kind.name()
        ));
    }
    if live.run.display == Some(Surface::Headless) {
        return Err(format!("{id} is a headless client and draws no picture"));
    }
    let dir = live.dir.file("screenshots");
    let before = pngs(&dir);
    std::fs::write(dir.join("capture"), b"")
        .map_err(|error| format!("{}: {error}", live.dir.shown("screenshots")))?;
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        if !live.dir.alive() {
            return Err(down(&live.dir));
        }
        let shot = pngs(&dir).into_iter().find(|name| !before.contains(name));
        if let Some(name) = shot
            && std::fs::read(dir.join(&name)).is_ok_and(|png| png.ends_with(&PNG_END))
        {
            return Ok(Shot {
                path: live
                    .dir
                    .shown(&format!("screenshots/{}", name.to_string_lossy())),
            });
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "{id} wrote no screenshot within {} s; a client draws only after it has loaded",
        PATIENCE.as_secs()
    ))
}

fn pngs(dir: &Path) -> BTreeSet<OsString> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.file_name()))
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|extension| extension == "png")
        })
        .collect()
}
