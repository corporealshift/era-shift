//! Saving the free world: a header line naming the format and its version,
//! a line describing the save (JSON, for the Saves window), then the game
//! (land, ways, money, date) gzipped in a binary form (postcard). Saves
//! from before the region (format 6) don't load (Kyle: "no need to map to
//! existing saves"), and say so.

use crate::game::Game;
use std::io::{Read, Write};

const MAGIC: &str = "ERA-SHIFT FREE WORLD";
/// 3: a second header line describes the save (date, people, money) so the
/// Saves window can list it without opening the town.
/// 4: a tick is a week, not a month.
/// 5: a tick is half a month.
/// 6: the game is played in a region 512 units a side (`Map::region`) and
/// saved in binary (JSON took seconds at that size); older saves don't
/// load.
/// 7: a region keeps the land beyond its edges (`mapgen::Beyond`).
/// 8: the town's land is rectangles bought (`land::Land`), not squares.
/// 9: buildings have floors (`Building::floors`).
/// 10: lots run to a whole block (`Building::deep`, `Plot::lots`).
/// 11: ways are laid to their kind's grade (`Seg::graded`). Saves of
/// format 10 still load: what's new since is read as its default (see
/// `since`), so their ways stand as they were drawn.
/// 12: junctions tilt with the land (`Node::tilt`), and keep the height
/// they were laid at (`Node::ground`); older ones lie flat, at the
/// ground's height.
/// 13: bridge styles & tunnels on segments (`Seg::bridge`, `Seg::tunnel`),
/// and repeatable facility-growth offers (`Offers::growth_cooldown`,
/// `Offer::cost`, `Offer::note`). Older saves (10–12) still load cleanly.
/// 14: dynamic region maps (`Water::islands`, `Beyond::regional`, new `ValleyKind`
/// archetypes). Older saves (10–13) still load cleanly.
pub const VERSION: u32 = 14;
/// The oldest format that still loads.
pub const OLDEST: u32 = 10;

thread_local! {
    /// The format of the save being read on this thread (`VERSION` when
    /// none is).
    static READING: std::cell::Cell<u32> = const { std::cell::Cell::new(VERSION) };
}

/// A field new in format `v`: read from a save of that format or later,
/// its default in an older one, which never wrote it (postcard keeps no
/// names: nothing is read for it). See `since_11`, `since_12`.
fn since<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de> + Default>(v: u32, d: D) -> Result<T, D::Error> {
    if READING.with(|r| r.get()) < v { Ok(T::default()) } else { T::deserialize(d) }
}

/// For a field new in format 11 (`#[serde(deserialize_with)]`; see
/// `since`).
pub(crate) fn since_11<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    since(11, d)
}

/// For a field new in format 12.
pub(crate) fn since_12<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    since(12, d)
}

/// For a field new in format 13.
pub(crate) fn since_13<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    since(13, d)
}

/// For a field new in format 14.
pub(crate) fn since_14<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    since(14, d)
}

#[cfg(test)]
thread_local! {
    /// The format a test writes a save in (`encode_as`).
    static WRITING: std::cell::Cell<u32> = const { std::cell::Cell::new(VERSION) };
}

/// The writing side of `since` (`#[serde(serialize_with)]`): nothing
/// for a field new in format `since` when a test writes a save of an
/// older format, so it can check those load (postcard writes nothing for
/// `()`).
fn write_since<S: serde::Serializer, T: serde::Serialize>(since: u32, v: &T, s: S) -> Result<S::Ok, S::Error> {
    #[cfg(test)]
    if WRITING.with(|w| w.get()) < since {
        return s.serialize_unit();
    }
    let _ = since;
    v.serialize(s)
}

pub(crate) fn write_since_11<S: serde::Serializer, T: serde::Serialize>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    write_since(11, v, s)
}

pub(crate) fn write_since_12<S: serde::Serializer, T: serde::Serialize>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    write_since(12, v, s)
}

pub(crate) fn write_since_13<S: serde::Serializer, T: serde::Serialize>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    write_since(13, v, s)
}

pub(crate) fn write_since_14<S: serde::Serializer, T: serde::Serialize>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    write_since(14, v, s)
}

impl Game {
    /// The town as save-file bytes.
    pub fn encode(&self) -> Vec<u8> {
        let (meta, json) = self.save_parts();
        pack(&meta, &json)
    }

    /// The header and the town in binary: the part of saving that needs
    /// the town. `pack` (the compression, the slow part) can then run on
    /// another thread.
    pub fn save_parts(&self) -> (SaveMeta, Vec<u8>) {
        (self.save_meta(), postcard::to_stdvec(self).expect("the game serialises"))
    }

    pub fn save_meta(&self) -> SaveMeta {
        SaveMeta {
            version: VERSION,
            date: crate::finance::month_name(self.week),
            year: self.year(),
            population: self.population(),
            money: self.money,
            town: self.town_id,
            saved_at: now_secs(),
        }
    }

    /// The town as a save of an older format (`OLDEST` or later), as the
    /// game wrote them then (tests: that they still load).
    #[cfg(test)]
    pub(crate) fn encode_as(&self, version: u32) -> Vec<u8> {
        WRITING.with(|w| w.set(version));
        let body = postcard::to_stdvec(self).expect("the game serialises");
        WRITING.with(|w| w.set(VERSION));
        let meta = SaveMeta { version, ..self.save_meta() };
        let m = serde_json::to_string(&meta).expect("the header serialises");
        let mut out = format!("{MAGIC} {version}\n{m}\n").into_bytes();
        let mut z = flate2::write::GzEncoder::new(&mut out, flate2::Compression::fast());
        z.write_all(&body).expect("writing to memory");
        z.finish().expect("writing to memory");
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Game, String> {
        let (version, meta, body) = split(bytes)?;
        if version > VERSION {
            return Err(format!("this save is from a newer version of the game (format {version})"));
        }
        if version < OLDEST {
            return Err(format!("this save is from an older version of the game (format {version}) and can't be opened"));
        }
        let _ = meta;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(body).read_to_end(&mut raw).map_err(|e| format!("the save is damaged: {e}"))?;
        READING.with(|r| r.set(version));
        let read = postcard::from_bytes::<Game>(&raw);
        READING.with(|r| r.set(VERSION));
        let mut g: Game = read.map_err(|e| format!("the save is damaged: {e}"))?;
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

/// The header lines and the gzipped game.
pub fn pack(meta: &SaveMeta, body: &[u8]) -> Vec<u8> {
    let m = serde_json::to_string(meta).expect("the header serialises");
    let mut out = format!("{MAGIC} {VERSION}\n{m}\n").into_bytes();
    let mut z = flate2::write::GzEncoder::new(&mut out, flate2::Compression::new(6));
    z.write_all(body).expect("writing to memory");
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

/// A save's description, from as little of the file as can be read (None
/// for a save from before version 3).
pub fn read_meta(path: &std::path::Path) -> Option<SaveMeta> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = vec![0u8; 2048];
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    match split(&head) {
        Ok((_, Some(m), _)) => Some(m),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::game::Game;

    #[test]
    fn a_game_saves_and_loads() {
        let m = Game::classic(7);
        let b = m.encode();
        assert!(b.len() < 3_000_000, "{} bytes", b.len());
        assert_eq!(Game::decode(&b).unwrap(), m);
        assert!(Game::decode(b"ERA-SHIFT SAVE\n{}").unwrap_err().contains("tile-game"));
    }

    #[test]
    fn saves_from_before_grades_load_with_their_ways_as_drawn() {
        let m = Game::classic(7);
        assert!(!m.net.segs.is_empty() && m.net.segs.iter().all(|s| s.graded));
        let back = Game::decode(&m.encode()).unwrap();
        assert!(back.net.segs.iter().all(|s| s.graded));
        assert!(m.net.nodes.iter().any(|n| n.tilt != [0.0, 0.0]));
        let old = Game::decode(&m.encode_as(10)).unwrap();
        assert!(old.net.segs.iter().all(|s| !s.graded) && old.net.nodes.iter().all(|n| n.tilt == [0.0, 0.0] && n.ground.is_none()));
        let mut like = old.clone();
        like.net.segs.iter_mut().for_each(|s| s.graded = true);
        like.net.nodes.iter_mut().zip(&m.net.nodes).for_each(|(a, b)| (a.tilt, a.ground) = (b.tilt, b.ground));
        assert_eq!(like, m);
        // Format 11: graded, but its junctions lie flat.
        let eleven = Game::decode(&m.encode_as(11)).unwrap();
        assert!(eleven.net.segs.iter().all(|s| s.graded) && eleven.net.nodes.iter().all(|n| n.tilt == [0.0, 0.0] && n.ground.is_none()));
        // Format 12: tilted junctions, default Auto bridges and no tunnels.
        let twelve = Game::decode(&m.encode_as(12)).unwrap();
        assert!(twelve.net.segs.iter().all(|s| s.bridge == crate::net::BridgeKind::Auto && !s.tunnel));
        assert!(Game::decode(&m.encode_as(9)).unwrap_err().contains("from an older version"));
    }

    #[test]
    fn a_region_saves_and_loads_quickly() {
        let m = Game::new(1);
        let t = std::time::Instant::now();
        let (meta, body) = m.save_parts();
        let parts = t.elapsed();
        let b = super::pack(&meta, &body);
        let t = std::time::Instant::now();
        let back = Game::decode(&b).unwrap();
        let load = t.elapsed();
        assert_eq!(back, m);
        eprintln!("a region: {} MB saved ({:.1} MB before compression); {parts:?} to serialise, {load:?} to load", b.len() / 1_000_000, body.len() as f64 / 1e6);
        assert!(b.len() < 30_000_000, "{} bytes", b.len());
    }

    #[test]
    fn a_save_describes_itself_and_older_saves_are_refused() {
        use std::io::Write;
        let mut m = Game::classic(3);
        m.town_id = 42;
        let dir = std::env::temp_dir().join(format!("era-free-meta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.sav");
        std::fs::write(&p, m.encode()).unwrap();
        let meta = super::read_meta(&p).unwrap();
        assert_eq!((meta.version, meta.town, meta.date.as_str(), meta.money), (super::VERSION, 42, "Jan 1885", m.money));
        // A version-5 save: the header lines, then the gzipped JSON.
        let mut old = format!("ERA-SHIFT FREE WORLD 5\n{}\n", serde_json::to_string(&super::SaveMeta { version: 5, ..meta }).unwrap()).into_bytes();
        let mut z = flate2::write::GzEncoder::new(&mut old, flate2::Compression::fast());
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
        assert!(Game::decode(&old).unwrap_err().contains("from an older version"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
