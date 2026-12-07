//! Rivers, hills and bridges in the economy: spring floods spread from the
//! river over low ground until high ground or a levee stops them; homes with
//! a view (up the hillside, by the water) are sought after; timber trestles
//! wear out and an old one can be carried off by the flood.

use crate::traffic::neighbors;
use crate::*;

/// Land lower than this (above the river) floods in an ordinary spring.
pub const FLOOD_H: f32 = 0.35;
/// How many tiles from the river an ordinary flood spreads.
pub const FLOOD_REACH: u32 = 3;
/// Chance of a flood each spring on a map with a river.
pub const FLOOD_CHANCE: f32 = 0.3;
pub const LEVEE_COST: f64 = 60.0;
/// Monthly upkeep of a levee tile.
pub const LEVEE_UPKEEP: f64 = 0.3;
/// Desirability for homes with a view.
pub const VIEW_HILL: f32 = 0.08;
pub const VIEW_WATER: f32 = 0.05;
/// Desirability lost on the floodplain once the town has seen a flood.
pub const FLOODPLAIN_PENALTY: f32 = 0.08;
/// Timber trestles last about this long before they're unsafe.
pub const TIMBER_LIFE_YEARS: f32 = 30.0;
/// Monthly upkeep of a raised deck tile, by style.
pub const DECK_UPKEEP: [f64; 3] = [2.0, 1.2, 0.8];

impl World {
    /// How far (in steps from the river, 1-based) a flood of this reach and
    /// extra rise gets onto each tile; 0 where it stays dry.
    pub fn floodplain(&self, reach: u32, rise: f32) -> Vec<u8> {
        let mut d = vec![0u8; N];
        let mut q = std::collections::VecDeque::new();
        for i in 0..N {
            if self.tiles[i].river && self.tiles[i].kind == Kind::Water || self.tiles[i].river && self.tiles[i].bridge {
                q.push_back((i, 0u32));
            }
        }
        if q.is_empty() {
            return d;
        }
        let mut seen = vec![false; N];
        for &(i, _) in &q {
            seen[i] = true;
        }
        while let Some((i, k)) = q.pop_front() {
            if k >= reach {
                continue;
            }
            for j in neighbors(i) {
                if seen[j] {
                    continue;
                }
                seen[j] = true;
                let t = &self.tiles[j];
                let wet = match t.kind {
                    Kind::Water => continue, // other water: not the river's flood
                    _ if t.levee => false,
                    _ if t.deck.is_some() && !t.bridge => self.ground(j) < FLOOD_H + rise,
                    _ => self.ground(j) < FLOOD_H + rise,
                };
                if wet {
                    d[j] = (k + 1) as u8;
                    q.push_back((j, k + 1));
                }
            }
        }
        d
    }

    /// Whether this map has a river that can flood.
    pub fn has_river(&self) -> bool {
        self.tiles.iter().any(|t| t.river)
    }

    /// Each April the river may rise. Floodwater lies a couple of months,
    /// damages buildings, drives some residents out, and can carry off an
    /// old timber bridge.
    pub(crate) fn floods(&mut self) {
        for t in self.tiles.iter_mut() {
            t.flooded = t.flooded.saturating_sub(1);
        }
        if self.month % 12 != 3 || !self.has_river() || self.year() < START_YEAR + 2 {
            return;
        }
        if self.rand() >= FLOOD_CHANCE {
            return;
        }
        let severe = self.rand() < 0.3;
        self.flood_now(severe);
    }

    /// The river rises now (also used by the `--flood` screenshot flag).
    pub fn flood_now(&mut self, severe: bool) {
        let (reach, rise) = if severe { (FLOOD_REACH + 2, 0.25) } else { (FLOOD_REACH, 0.0) };
        let plain = self.floodplain(reach, rise);
        self.foul_wells(&plain);
        self.flood_crops(&plain);
        let mut damaged = 0u32;
        let mut displaced = 0u32;
        for i in 0..N {
            if plain[i] == 0 {
                continue;
            }
            let t = &mut self.tiles[i];
            t.flooded = 2;
            if let Some(b) = t.building.as_mut() {
                b.condition = (b.condition - if severe { 0.3 } else { 0.18 }).max(0.0);
                let out = (b.occ as f32 * if severe { 0.35 } else { 0.2 }).round() as u16;
                b.occ -= out.min(b.occ);
                displaced += out as u32;
                damaged += 1;
            }
        }
        // Old timber over the river goes with the ice and the current.
        let mut lost = Vec::new();
        for i in 0..N {
            let t = &self.tiles[i];
            if t.river && t.bridge && t.deck_style == DeckStyle::TIMBER && self.bridge_age_years(i) > TIMBER_LIFE_YEARS * 0.6 && self.rand() < if severe { 0.6 } else { 0.25 } {
                lost.push(i);
            }
        }
        for &i in &lost {
            self.wash_out(i);
        }
        self.floods_total += 1;
        self.flood_damage_total += damaged;
        let mut msg = format!(
            "{} spring flood: the river came up over the low ground. {damaged} building(s) damaged, {displaced} residents flooded out.",
            if severe { "A great" } else { "A" }
        );
        if !lost.is_empty() {
            msg += &format!(" The flood carried off {} span(s) of an old timber bridge.", lost.len());
        }
        if self.floods_total == 1 {
            msg += " Levees (L) along the bank, or building on higher ground, keep the water out.";
        }
        self.say(&msg);
        if !lost.is_empty() {
            self.refresh_network();
        }
    }

    /// Years since a raised deck or bridge tile was built.
    pub fn bridge_age_years(&self, i: usize) -> f32 {
        (self.month.saturating_sub(self.tiles[i].deck_built)) as f32 / 12.0
    }

    /// A bridge or viaduct span falls: water (or the ground) is left.
    fn wash_out(&mut self, i: usize) {
        let t = &mut self.tiles[i];
        if t.bridge {
            t.kind = Kind::Water;
            t.bridge = false;
        } else {
            t.kind = if t.kind == Kind::Crossing { Kind::Rail } else { Kind::Empty };
        }
        t.deck = None;
        t.rail_deck = None;
        t.streetcar = false;
        t.wide = false;
        t.vol = 0.0;
    }

    /// Timber trestles rot: past their life a span may be closed as unsafe
    /// and has to be rebuilt (drag the elevated road over it again, in iron
    /// or concrete if the era allows).
    pub(crate) fn bridges_age(&mut self) {
        if self.month % 12 != 6 {
            return;
        }
        let mut warn = None;
        let mut fell = Vec::new();
        for i in 0..N {
            let t = &self.tiles[i];
            if t.deck.is_none() || t.deck_style != DeckStyle::TIMBER {
                continue;
            }
            let age = self.bridge_age_years(i);
            if age > TIMBER_LIFE_YEARS - 5.0 && warn.is_none() {
                warn = Some(i);
            }
            if age > TIMBER_LIFE_YEARS && self.rand() < 0.35 {
                fell.push(i);
            }
        }
        for &i in &fell {
            self.wash_out(i);
        }
        if !fell.is_empty() {
            let i = fell[0];
            self.say(&format!(
                "A rotten timber trestle gave way at ({},{}): {} span(s) down. Rebuild it with the elevated road (Page Up) — iron or concrete lasts.",
                i % W,
                i / W,
                fell.len()
            ));
            self.refresh_network();
        } else if let Some(i) = warn {
            self.say(&format!("The timber trestle at ({},{}) is getting old; it will need rebuilding before long.", i % W, i / W));
        }
    }

    /// Monthly upkeep of every raised deck.
    pub fn deck_upkeep(&self) -> f64 {
        self.tiles.iter().filter(|t| t.deck.is_some()).map(|t| DECK_UPKEEP[t.deck_style.min(2) as usize]).sum()
    }
}
