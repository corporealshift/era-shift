//! Save slots. A save is a short header line that the load list can read
//! without opening the town (format version, date, people, money, when it
//! was written), then the town as gzipped JSON. JSON keeps old saves
//! loading as the game grows new fields (they take their defaults); gzip
//! takes an 11 MB town down to well under 1 MB.
//!
//! There are five slots the player saves into and three autosaves that take
//! turns. A save from before slots (`town.json`) still shows in the list
//! and loads.

use crate::World;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::PathBuf;

/// The save format this build writes. Bump it when a change needs old
/// saves converted on load.
pub const SAVE_VERSION: u32 = 2;
const MAGIC: &str = "ERA-SHIFT SAVE";
pub const SLOTS: u8 = 5;
pub const AUTOSAVES: u8 = 3;

/// Where a save lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// One of the player's slots, 1 to `SLOTS`.
    Manual(u8),
    /// One of the rotating autosaves, 1 to `AUTOSAVES`.
    Auto(u8),
    /// The single save of earlier versions.
    Old,
}

impl Slot {
    pub fn file_name(self) -> String {
        match self {
            Slot::Manual(n) => format!("slot-{n}.sav"),
            Slot::Auto(n) => format!("autosave-{n}.sav"),
            Slot::Old => "town.json".into(),
        }
    }

    pub fn path(self) -> PathBuf {
        World::save_dir().join(self.file_name())
    }

    pub fn name(self) -> String {
        match self {
            Slot::Manual(n) => format!("Slot {n}"),
            Slot::Auto(n) => format!("Autosave {n}"),
            Slot::Old => "Older save".into(),
        }
    }

    /// Every slot the load list shows, in order.
    pub fn all() -> Vec<Slot> {
        let mut v: Vec<Slot> = (1..=SLOTS).map(Slot::Manual).collect();
        v.extend((1..=AUTOSAVES).map(Slot::Auto));
        v.push(Slot::Old);
        v
    }

    /// A number for UI buttons: 1-5 manual, 11-13 auto, 99 old.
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

/// What the load list shows about a save, read from its header.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SaveMeta {
    pub version: u32,
    pub date: String,
    pub year: i32,
    pub population: u32,
    pub money: f64,
    /// The town's own number, so a slot can tell whether it holds this town.
    #[serde(default)]
    pub town: u64,
    /// Seconds since 1970 when it was written.
    pub saved_at: u64,
}

#[derive(Clone, Debug)]
pub struct SaveInfo {
    pub slot: Slot,
    pub meta: SaveMeta,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl World {
    pub fn save_meta(&self) -> SaveMeta {
        SaveMeta {
            version: SAVE_VERSION,
            date: self.date_string(),
            year: self.year(),
            population: self.population(),
            money: self.money,
            town: self.town_id,
            saved_at: now_secs(),
        }
    }

    /// The town as save-file bytes.
    pub fn encode(&self) -> Vec<u8> {
        let (meta, json) = self.save_parts();
        pack(&meta, &json)
    }

    /// The header and the town's JSON: the part of saving that needs the
    /// town. `pack` (the slow part) can then run on another thread.
    pub fn save_parts(&self) -> (SaveMeta, Vec<u8>) {
        (self.save_meta(), serde_json::to_vec(self).expect("world serialises"))
    }

    /// A town from save-file bytes, either format.
    pub fn decode(bytes: &[u8]) -> Result<World, String> {
        let Some((meta, body)) = split_header(bytes)? else {
            // A plain-JSON save from before slots.
            let s = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
            return World::from_json(s);
        };
        if meta.version > SAVE_VERSION {
            return Err(format!("This save is from a newer version of the game (format {})", meta.version));
        }
        let mut json = String::new();
        flate2::read::GzDecoder::new(body).read_to_string(&mut json).map_err(|e| format!("The save is damaged: {e}"))?;
        World::from_json(&json)
    }

    /// Save into a slot. Writes a temporary file and renames it, so a crash
    /// mid-save leaves the old save whole.
    pub fn save_slot(&self, slot: Slot) -> Result<String, String> {
        write_bytes(slot, &self.encode())?;
        Ok(format!("Saved {} to {}", self.date_string(), slot.name()))
    }

    pub fn load_slot(slot: Slot) -> Result<World, String> {
        let bytes = std::fs::read(slot.path()).map_err(|_| format!("{} is empty", slot.name()))?;
        World::decode(&bytes)
    }

    /// The autosave to write next: an empty one, else the oldest.
    pub fn next_autosave() -> Slot {
        let infos = list_saves();
        (1..=AUTOSAVES)
            .map(Slot::Auto)
            .min_by_key(|s| infos.iter().find(|i| i.slot == *s).map(|i| i.meta.saved_at).unwrap_or(0))
            .unwrap_or(Slot::Auto(1))
    }

    /// Quick save (F5 in the macroquad build): into slot 1.
    pub fn save(&self) -> String {
        self.save_slot(Slot::Manual(1)).unwrap_or_else(|e| e)
    }

    /// Quick load: the most recent save of any kind.
    pub fn load() -> Result<World, String> {
        let newest = list_saves().into_iter().max_by_key(|i| i.meta.saved_at).ok_or("No saved town yet")?;
        World::load_slot(newest.slot)
    }
}

/// Header plus gzipped JSON.
pub fn pack(meta: &SaveMeta, json: &[u8]) -> Vec<u8> {
    let meta = serde_json::to_string(meta).expect("meta serialises");
    let out = format!("{MAGIC}\n{meta}\n").into_bytes();
    let mut gz = flate2::write::GzEncoder::new(out, flate2::Compression::fast());
    gz.write_all(json).expect("gzip in memory");
    gz.finish().expect("gzip in memory")
}

/// Write save bytes to a slot (used directly by the autosave thread).
pub fn write_bytes(slot: Slot, bytes: &[u8]) -> Result<(), String> {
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
    r.map_err(|e| format!("Could not save: {e}"))
}

/// The header of a new-format save, and the bytes after it; None for an
/// old plain-JSON save.
fn split_header(bytes: &[u8]) -> Result<Option<(SaveMeta, &[u8])>, String> {
    if !bytes.starts_with(MAGIC.as_bytes()) {
        return Ok(None);
    }
    let mut lines = bytes.splitn(3, |&b| b == b'\n');
    let (_, meta, body) = (lines.next(), lines.next(), lines.next());
    let (Some(meta), Some(body)) = (meta, body) else { return Err("The save is damaged".into()) };
    let meta: SaveMeta = serde_json::from_slice(meta).map_err(|e| format!("The save is damaged: {e}"))?;
    Ok(Some((meta, body)))
}

/// What one slot holds, read from as little of the file as possible.
pub fn read_meta(slot: Slot) -> Option<SaveMeta> {
    let p = slot.path();
    if slot == Slot::Old {
        // No header: read the town to describe it (it's only ever one file).
        let s = std::fs::read_to_string(&p).ok()?;
        let w = World::from_json(&s).ok()?;
        let at = std::fs::metadata(&p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        return Some(SaveMeta { version: 1, saved_at: at, ..w.save_meta() });
    }
    let mut f = std::fs::File::open(&p).ok()?;
    let mut head = vec![0u8; 1024];
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    split_header(&head).ok().flatten().map(|(m, _)| m)
}

/// Every save on disk, in list order.
pub fn list_saves() -> Vec<SaveInfo> {
    Slot::all().into_iter().filter_map(|slot| read_meta(slot).map(|meta| SaveInfo { slot, meta })).collect()
}

/// "just now", "5 minutes ago", "3 days ago".
pub fn age_text(saved_at: u64) -> String {
    let s = now_secs().saturating_sub(saved_at);
    match s {
        0..60 => "just now".into(),
        60..3600 => plural(s / 60, "minute"),
        3600..86400 => plural(s / 3600, "hour"),
        _ => plural(s / 86400, "day"),
    }
}

fn plural(n: u64, unit: &str) -> String {
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}
