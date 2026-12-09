//! Where saves live: a redirect for scripted runs, else
//! `$ERA_SHIFT_SAVE_DIR`, else `$XDG_DATA_HOME/era-shift` (or
//! `~/.local/share/era-shift`). The free world saves to its own file there
//! and never to the tile game's.

use std::path::PathBuf;
use std::sync::Mutex;

static SAVE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Send saves to `dir` for the rest of this run (scripted runs).
pub fn redirect(dir: PathBuf) {
    *SAVE_DIR.lock().unwrap() = Some(dir);
}

pub fn dir() -> PathBuf {
    if let Some(d) = SAVE_DIR.lock().unwrap().clone() {
        return d;
    }
    if let Some(d) = std::env::var_os("ERA_SHIFT_SAVE_DIR") {
        return d.into();
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("era-shift")
}

/// The free world's save.
pub fn free_path() -> PathBuf {
    dir().join("free-world.sav")
}
