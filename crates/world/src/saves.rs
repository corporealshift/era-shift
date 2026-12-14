//! Where saves live, and the slots. The folder: a redirect for scripted
//! runs, else `$ERA_SHIFT_SAVE_DIR`, else `$XDG_DATA_HOME/era-shift` (or
//! `~/.local/share/era-shift`). Five slots the player saves into and three
//! autosaves that take turns, in files of their own (`free-slot-N.sav`,
//! `free-autosave-N.sav`): never the tile game's (`slot-N.sav`,
//! `autosave-N.sav`, `town.json`). The single save of before the slots
//! (`free-world.sav`) still lists and loads.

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

use crate::game::Game;
use crate::save::{now_secs, read_meta, SaveMeta};

pub const SLOTS: u8 = 5;
pub const AUTOSAVES: u8 = 3;

/// Where a save lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// One of the player's slots, 1 to `SLOTS`.
    Manual(u8),
    /// One of the rotating autosaves, 1 to `AUTOSAVES`.
    Auto(u8),
    /// The single save from before the slots.
    Old,
}

impl Slot {
    pub fn file_name(self) -> String {
        match self {
            Slot::Manual(n) => format!("free-slot-{n}.sav"),
            Slot::Auto(n) => format!("free-autosave-{n}.sav"),
            Slot::Old => "free-world.sav".into(),
        }
    }

    pub fn path(self) -> PathBuf {
        dir().join(self.file_name())
    }

    pub fn name(self) -> String {
        match self {
            Slot::Manual(n) => format!("Slot {n}"),
            Slot::Auto(n) => format!("Autosave {n}"),
            Slot::Old => "Earlier save".into(),
        }
    }

    /// Every slot the Saves window shows, in order.
    pub fn all() -> Vec<Slot> {
        let mut v: Vec<Slot> = (1..=SLOTS).map(Slot::Manual).collect();
        v.extend((1..=AUTOSAVES).map(Slot::Auto));
        v.push(Slot::Old);
        v
    }

    /// A number for UI buttons: 1-5 the player's, 11-13 auto, 99 the old one.
    pub fn code(self) -> i32 {
        match self {
            Slot::Manual(n) => n as i32,
            Slot::Auto(n) => 10 + n as i32,
            Slot::Old => 99,
        }
    }

    pub fn from_code(c: i32) -> Option<Slot> {
        match c {
            1..=5 => Some(Slot::Manual(c as u8)),
            11..=13 => Some(Slot::Auto((c - 10) as u8)),
            99 => Some(Slot::Old),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SaveInfo {
    pub slot: Slot,
    pub meta: SaveMeta,
}

/// Every save on disk, in list order.
pub fn list_saves() -> Vec<SaveInfo> {
    Slot::all().into_iter().filter_map(|slot| read_meta(&slot.path()).map(|meta| SaveInfo { slot, meta })).collect()
}

/// What one slot holds.
pub fn slot_meta(slot: Slot) -> Option<SaveMeta> {
    read_meta(&slot.path())
}

/// Write save bytes to a slot: to a temporary file, then renamed, so a
/// crash mid-save leaves the old save whole.
pub fn write_bytes(slot: Slot, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let p = slot.path();
    let tmp = p.with_extension("tmp");
    let r = (|| {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, &p)
    })();
    r.map_err(|e| format!("Couldn't save: {e}"))
}

/// The autosave to write next: an empty one, else the oldest.
pub fn next_autosave() -> Slot {
    let infos = list_saves();
    (1..=AUTOSAVES)
        .map(Slot::Auto)
        .min_by_key(|s| infos.iter().find(|i| i.slot == *s).map(|i| i.meta.saved_at).unwrap_or(0))
        .unwrap_or(Slot::Auto(1))
}

/// The most recent save of any kind.
pub fn newest() -> Option<SaveInfo> {
    list_saves().into_iter().max_by_key(|i| i.meta.saved_at)
}

impl Game {
    pub fn save_slot(&self, slot: Slot) -> Result<(), String> {
        write_bytes(slot, &self.encode())
    }

    pub fn load_slot(slot: Slot) -> Result<Game, String> {
        let bytes = std::fs::read(slot.path()).map_err(|_| format!("{} is empty", slot.name()))?;
        Game::decode(&bytes).map_err(|e| format!("{} won't open: {e}", slot.name()))
    }
}

/// "just now", "5 minutes ago", "3 days ago".
pub fn age_text(saved_at: u64) -> String {
    let s = now_secs().saturating_sub(saved_at);
    let plural = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match s {
        0..60 => "just now".into(),
        60..3600 => plural(s / 60, "minute"),
        3600..86400 => plural(s / 3600, "hour"),
        _ => plural(s / 86400, "day"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_autosaves_take_turns_and_tile_saves_are_left_alone() {
        let d = std::env::temp_dir().join(format!("era-free-slots-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        redirect(d.clone());
        // A tile-game save in the same folder is never listed or written.
        std::fs::write(d.join("slot-1.sav"), b"ERA-SHIFT SAVE\n{}").unwrap();
        std::fs::write(d.join("town.json"), b"{}").unwrap();
        let mut g = Game::classic(5);
        g.town_id = 9;
        g.save_slot(Slot::Manual(2)).unwrap();
        let list = list_saves();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].slot, list[0].meta.town), (Slot::Manual(2), 9));
        assert_eq!(Game::load_slot(Slot::Manual(2)).unwrap(), g);
        // Autosaves fill the empty ones, then go round oldest first.
        assert_eq!(next_autosave(), Slot::Auto(1));
        g.save_slot(Slot::Auto(1)).unwrap();
        assert_eq!(next_autosave(), Slot::Auto(2));
        assert_eq!(std::fs::read(d.join("slot-1.sav")).unwrap(), b"ERA-SHIFT SAVE\n{}");
        assert_eq!(std::fs::read(d.join("town.json")).unwrap(), b"{}");
        assert!(Game::load_slot(Slot::Manual(4)).unwrap_err().contains("empty"));
        std::fs::remove_dir_all(&d).ok();
    }
}
