//! Saving the free world: a header line naming the format and its version,
//! then the game (land, ways, money, date) as gzipped JSON. Tile-game saves don't load (Kyle: old
//! saves may break), and these say so if the tile game is handed one.

use crate::game::Game;
use std::io::{Read, Write};

const MAGIC: &str = "ERA-SHIFT FREE WORLD";
pub const VERSION: u32 = 2;

impl Game {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = format!("{MAGIC} {VERSION}\n").into_bytes();
        let json = serde_json::to_vec(self).expect("the game serialises");
        let mut z = flate2::write::GzEncoder::new(&mut out, flate2::Compression::new(6));
        z.write_all(&json).expect("writing to memory");
        z.finish().expect("writing to memory");
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Game, String> {
        let nl = bytes.iter().position(|&b| b == b'\n').ok_or("not a free-world save")?;
        let head = std::str::from_utf8(&bytes[..nl]).map_err(|_| "not a free-world save")?;
        let version: u32 = head
            .strip_prefix(MAGIC)
            .and_then(|v| v.trim().parse().ok())
            .ok_or_else(|| if head.starts_with("ERA-SHIFT SAVE") { "a tile-game save: it can't be opened in the free world".to_string() } else { "not a free-world save".to_string() })?;
        if version > VERSION {
            return Err(format!("this save is from a newer version of the game (format {version})"));
        }
        let mut json = Vec::new();
        flate2::read::GzDecoder::new(&bytes[nl + 1..]).read_to_end(&mut json).map_err(|e| e.to_string())?;
        serde_json::from_slice(&json).map_err(|e| e.to_string())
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
}
