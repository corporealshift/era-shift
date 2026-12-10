//! Saving the free world: a header line naming the format and its version,
//! then the game (land, ways, money, date) as gzipped JSON. Tile-game saves don't load (Kyle: old
//! saves may break), and these say so if the tile game is handed one.

use crate::game::Game;
use std::io::{Read, Write};

const MAGIC: &str = "ERA-SHIFT FREE WORLD";
/// 3: a second header line describes the save (date, people, money) so the
/// Saves window can list it without opening the town.
pub const VERSION: u32 = 3;

impl Game {
    /// The town as save-file bytes.
    pub fn encode(&self) -> Vec<u8> {
        let (meta, json) = self.save_parts();
        pack(&meta, &json)
    }

    /// The header and the town's JSON: the part of saving that needs the
    /// town. `pack` (the compression, the slow part) can then run on
    /// another thread.
    pub fn save_parts(&self) -> (SaveMeta, Vec<u8>) {
        (self.save_meta(), serde_json::to_vec(self).expect("the game serialises"))
    }

    pub fn save_meta(&self) -> SaveMeta {
        SaveMeta {
            version: VERSION,
            date: crate::finance::month_name(self.month),
            year: self.year(),
            population: self.population(),
            money: self.money,
            town: self.town_id,
            saved_at: now_secs(),
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Game, String> {
        let (version, meta, body) = split(bytes)?;
        if version > VERSION {
            return Err(format!("this save is from a newer version of the game (format {version})"));
        }
        let _ = meta;
        let mut json = Vec::new();
        flate2::read::GzDecoder::new(body).read_to_end(&mut json).map_err(|e| format!("the save is damaged: {e}"))?;
        let mut g: Game = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
        if g.ground_laid < crate::game::GROUND_LAID {
            g.lay_ground_again();
        }
        if g.town.power_from == 0.0 {
            g.town.power_from = g.year_f().max(crate::power::POWER_MATTERS);
        }
        // Historic districts were markers once; now they're painted on.
        g.historic_from_markers();
        g.redraw_ground();
        g.settle_looks();
        g.mark_corners();
        Ok(g)
    }
}

/// What the Saves window shows about a save, read from its header.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SaveMeta {
    pub version: u32,
    pub date: String,
    pub year: i32,
    pub population: u32,
    pub money: f64,
    pub town: u64,
    /// Seconds since 1970 when it was written.
    pub saved_at: u64,
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The header lines and the gzipped JSON.
pub fn pack(meta: &SaveMeta, json: &[u8]) -> Vec<u8> {
    let m = serde_json::to_string(meta).expect("the header serialises");
    let mut out = format!("{MAGIC} {VERSION}\n{m}\n").into_bytes();
    let mut z = flate2::write::GzEncoder::new(&mut out, flate2::Compression::new(6));
    z.write_all(json).expect("writing to memory");
    z.finish().expect("writing to memory");
    out
}

/// The format version, the description (from version 3) and the body.
fn split(bytes: &[u8]) -> Result<(u32, Option<SaveMeta>, &[u8]), String> {
    let nl = bytes.iter().position(|&b| b == b'\n').ok_or("not a free-world save")?;
    let head = std::str::from_utf8(&bytes[..nl]).map_err(|_| "not a free-world save")?;
    let version: u32 = head
        .strip_prefix(MAGIC)
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| if head.starts_with("ERA-SHIFT SAVE") { "a tile-game save: it can't be opened in the free world".to_string() } else { "not a free-world save".to_string() })?;
    let rest = &bytes[nl + 1..];
    if version < 3 {
        return Ok((version, None, rest));
    }
    let nl2 = rest.iter().position(|&b| b == b'\n').ok_or("the save is damaged")?;
    let meta = serde_json::from_slice(&rest[..nl2]).map_err(|e| format!("the save is damaged: {e}"))?;
    Ok((version, Some(meta), &rest[nl2 + 1..]))
}

/// A save's description, from as little of the file as can be read. A save
/// from before version 3 is opened to describe it.
pub fn read_meta(path: &std::path::Path) -> Option<SaveMeta> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = vec![0u8; 2048];
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    match split(&head) {
        Ok((_, Some(m), _)) => Some(m),
        Ok((v, None, _)) if v < 3 => {
            let g = Game::decode(&std::fs::read(path).ok()?).ok()?;
            let at = std::fs::metadata(path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(SaveMeta { saved_at: at, version: v, ..g.save_meta() })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::game::Game;

    #[test]
    fn a_game_saves_and_loads() {
        let m = Game::new(7);
        let b = m.encode();
        assert!(b.len() < 3_000_000, "{} bytes", b.len());
        assert_eq!(Game::decode(&b).unwrap(), m);
        assert!(Game::decode(b"ERA-SHIFT SAVE\n{}").unwrap_err().contains("tile-game"));
    }

    #[test]
    fn a_save_describes_itself_and_older_saves_still_load() {
        use std::io::Write;
        let mut m = Game::new(3);
        m.town_id = 42;
        let dir = std::env::temp_dir().join(format!("era-free-meta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.sav");
        std::fs::write(&p, m.encode()).unwrap();
        let meta = super::read_meta(&p).unwrap();
        assert_eq!((meta.version, meta.town, meta.date.as_str(), meta.money), (super::VERSION, 42, "Jan 1885", m.money));
        // A version-2 save: one header line, then the gzipped game.
        let mut old = b"ERA-SHIFT FREE WORLD 2\n".to_vec();
        let mut z = flate2::write::GzEncoder::new(&mut old, flate2::Compression::fast());
        z.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        z.finish().unwrap();
        assert_eq!(Game::decode(&old).unwrap(), m);
        std::fs::write(dir.join("b.sav"), &old).unwrap();
        assert_eq!(super::read_meta(&dir.join("b.sav")).unwrap().town, 42);
        std::fs::remove_dir_all(&dir).ok();
    }
}
