//! Land: the town owns squares of the map and buys adjoining ones to grow
//! (the tile game's land.rs on the free world). Each purchase costs more
//! than the last; each era lets the town buy a few more, and the last era
//! has no cap. The town builds and zones only on its own land; it keeps up
//! what lies in the valley it started in and on land it owns.

use crate::game::Game;
use crate::geom::*;

/// Parcel side in units.
pub const PARCEL: f32 = 16.0;
pub const LAND_BASE_COST: f64 = 1_500.0;
pub const LAND_COST_GROWTH: f64 = 1.15;
pub const LAND_STEEP: i32 = 12;
pub const LAND_COST_LATER: f64 = 1.03;

/// Parcels the town may have bought by the end of the era starting at each
/// year (None: no cap).
pub const PURCHASE_CAPS: [(i32, Option<u32>); 6] = [(0, Some(4)), (1915, Some(10)), (1945, Some(18)), (1970, Some(28)), (1985, Some(40)), (2000, None)];

/// The parcels across and down a map of the size given.
pub fn grid(size: P) -> (usize, usize) {
    ((size[0] / PARCEL) as usize, (size[1] / PARCEL) as usize)
}

/// The parcel a point is in, on a map of the size given.
pub fn parcel_of(size: P, p: P) -> Option<usize> {
    let (pw, ph) = grid(size);
    let (x, y) = ((p[0] / PARCEL).floor(), (p[1] / PARCEL).floor());
    (x >= 0.0 && y >= 0.0 && (x as usize) < pw && (y as usize) < ph).then(|| y as usize * pw + x as usize)
}

/// A parcel's corners (min, max), on a map of the size given.
pub fn parcel_box(size: P, k: usize) -> (P, P) {
    let pw = grid(size).0;
    let (x, y) = ((k % pw) as f32 * PARCEL, (k / pw) as f32 * PARCEL);
    ([x, y], [x + PARCEL, y + PARCEL])
}

/// The land the town owns and what it has bought (saved with the game).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Land {
    /// Owned parcels (empty: everything, for games from before land).
    pub owned: Vec<bool>,
    pub bought: u32,
}

impl Game {
    /// Own only the middle of the valley, and the square where the road in
    /// ends (a new game: the free map's road can stop short of the middle).
    pub fn own_middle(&mut self) {
        let (pw, ph) = self.parcels();
        let mut owned = vec![false; pw * ph];
        let (o, e) = self.map.valley();
        let c = [o[0] + e[0] / 2.0, o[1] + e[1] / 2.0];
        let h = PARCEL / 2.0;
        for (dx, dy) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
            if let Some(k) = self.parcel_of([c[0] + dx, c[1] + dy]) {
                owned[k] = true;
            }
        }
        if let Some(k) = self.map.road.last().and_then(|&p| self.parcel_of(p)) {
            owned[k] = true;
        }
        self.land.owned = owned;
    }

    /// A new game owning the whole map (scripted shots and tests).
    pub fn open(seed: u64) -> Game {
        let mut g = Game::classic(seed);
        g.own_all();
        g
    }

    /// Own everything (scripted shots and tests).
    pub fn own_all(&mut self) {
        let (pw, ph) = self.parcels();
        self.land.owned = vec![true; pw * ph];
    }

    /// The parcels across and down this map.
    pub fn parcels(&self) -> (usize, usize) {
        grid(self.map.size())
    }

    /// The parcel a point is in.
    pub fn parcel_of(&self, p: P) -> Option<usize> {
        parcel_of(self.map.size(), p)
    }

    /// A parcel's corners (min, max).
    pub fn parcel_box(&self, k: usize) -> (P, P) {
        parcel_box(self.map.size(), k)
    }

    /// Does the town own the parcel at (x, y) in the grid (none off it)?
    fn owns_at(&self, x: i32, y: i32) -> bool {
        let (pw, ph) = self.parcels();
        x >= 0 && y >= 0 && (x as usize) < pw && (y as usize) < ph && self.owns_parcel(y as usize * pw + x as usize)
    }

    pub fn owns_parcel(&self, k: usize) -> bool {
        self.land.owned.get(k).copied().unwrap_or(true)
    }

    /// Does the town own the land at p?
    pub fn owns(&self, p: P) -> bool {
        self.parcel_of(p).is_none_or(|k| self.owns_parcel(k))
    }

    /// Does the town own all of a curve (sampled)?
    pub fn owns_line(&self, b: &Bez) -> bool {
        (0..=16).all(|k| self.owns(eval(b, k as f32 / 16.0)))
    }

    /// Does the town keep up what stands at p? Only on its own land (the
    /// tile game also kept up the whole starting valley).
    pub fn town_pays(&self, p: P) -> bool {
        self.owns(p)
    }

    /// What the next parcel costs: 15% dearer for each of the first dozen,
    /// then 3% for each after, and dearer with the years as everything is.
    pub fn land_cost(&self) -> f64 {
        let n = self.land.bought as i32;
        (LAND_BASE_COST * LAND_COST_GROWTH.powi(n.min(LAND_STEEP)) * LAND_COST_LATER.powi((n - LAND_STEEP).max(0)) * crate::net::price_index(self.year())).round()
    }

    /// How many more parcels this era allows (None: no cap).
    pub fn land_left(&self) -> Option<u32> {
        let cap = PURCHASE_CAPS.iter().rev().find(|(y, _)| self.year() >= *y).and_then(|c| c.1);
        cap.map(|c| c.saturating_sub(self.land.bought))
    }

    /// Parcels adjacent to owned land that are not yet owned.
    pub fn adjacent_unowned(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let (pw, ph) = self.parcels();
        for k in 0..pw * ph {
            if self.owns_parcel(k) {
                continue;
            }
            let (px, py) = ((k % pw) as i32, (k / pw) as i32);
            let next_to = [(0, -1), (0, 1), (-1, 0), (1, 0)].iter().any(|(dx, dy)| self.owns_at(px + dx, py + dy));
            if next_to {
                out.push(k);
            }
        }
        out
    }

    /// Parcels that can be bought right now.
    pub fn buyable_parcels(&self) -> Vec<usize> {
        let (pw, ph) = self.parcels();
        (0..pw * ph).filter(|&k| self.land_refused(k).is_none()).collect()
    }

    /// Why parcel k can't be bought now, if it can't.
    pub fn land_refused(&self, k: usize) -> Option<String> {
        let (pw, ph) = self.parcels();
        if k >= pw * ph {
            return Some("That's off the map".into());
        }
        if self.owns_parcel(k) {
            return Some("The town already owns this land".into());
        }
        let (px, py) = ((k % pw) as i32, (k / pw) as i32);
        let next_to = [(0, -1), (0, 1), (-1, 0), (1, 0)].iter().any(|(dx, dy)| self.owns_at(px + dx, py + dy));
        if !next_to {
            return Some("The town can only buy land next to its own".into());
        }
        if self.land_left() == Some(0) {
            let next = PURCHASE_CAPS.iter().find(|(y, _)| *y > self.year()).map(|c| c.0).unwrap_or(2000);
            return Some(format!("The county allows no more annexations until {next}"));
        }
        let cost = self.land_cost();
        if cost > self.money {
            return Some(format!("Not enough money (${cost:.0} needed)"));
        }
        None
    }

    /// Buy the parcel at p: its cost, or why not.
    pub fn buy_land(&mut self, p: P) -> Result<f64, String> {
        let k = self.parcel_of(p).ok_or("That's off the map")?;
        if let Some(why) = self.land_refused(k) {
            return Err(why);
        }
        let cost = self.land_cost();
        self.money -= cost;
        if self.land.owned.is_empty() {
            self.own_all();
        }
        self.land.owned[k] = true;
        self.land.bought += 1;
        Ok(cost)
    }

    /// The edges between owned and unowned land, to draw the town line.
    pub fn town_line(&self) -> Vec<[P; 2]> {
        let mut out = Vec::new();
        if self.land.owned.is_empty() {
            return out;
        }
        let (pw, ph) = self.parcels();
        for k in 0..pw * ph {
            if !self.owns_parcel(k) {
                continue;
            }
            let (lo, hi) = self.parcel_box(k);
            let (px, py) = ((k % pw) as i32, (k / pw) as i32);
            let owned = |x: i32, y: i32| self.owns_at(x, y);
            if !owned(px, py - 1) {
                out.push([[lo[0], lo[1]], [hi[0], lo[1]]]);
            }
            if !owned(px, py + 1) {
                out.push([[lo[0], hi[1]], [hi[0], hi[1]]]);
            }
            if !owned(px - 1, py) {
                out.push([[lo[0], lo[1]], [lo[0], hi[1]]]);
            }
            if !owned(px + 1, py) {
                out.push([[hi[0], lo[1]], [hi[0], hi[1]]]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    #[test]
    fn a_town_in_a_region_owns_its_valleys_middle_and_its_road_end() {
        let g = Game::new(1);
        let (o, e) = g.map.valley();
        let c = [o[0] + e[0] / 2.0, o[1] + e[1] / 2.0];
        for d in [[-4.0, -4.0], [4.0, -4.0], [-4.0, 4.0], [4.0, 4.0]] {
            assert!(g.owns([c[0] + d[0], c[1] + d[1]]), "the valley's middle");
        }
        assert!(g.owns(g.map.road[1]), "the road's end");
        assert!(!g.owns([256.0, 256.0]) || g.map.in_valley([256.0, 256.0]));
        assert!(g.land.owned.iter().filter(|&&o| o).count() <= 5);
    }

    #[test]
    fn the_town_builds_on_its_own_land_and_buys_more() {
        let mut g = Game::classic(9);
        g.money = 1e6;
        let mid = [g.map.size()[0] / 2.0, g.map.size()[1] / 2.0];
        assert!(g.owns(mid) && !g.owns([mid[0] + 40.0, mid[1]]));
        let far = straight([mid[0] + 20.0, mid[1]], [mid[0] + 30.0, mid[1]]);
        assert!(g.plan_way(&far, Way::Street, false).0.problem.is_some(), "not on land the town doesn't own");
        // Not a parcel away from its own; then the one next to it.
        assert!(g.buy_land([mid[0] + 40.0, mid[1]]).is_err());
        let c0 = g.land_cost();
        g.buy_land([mid[0] + 20.0, mid[1]]).unwrap();
        assert!(g.land_cost() > c0, "each dearer than the last");
        assert!(g.plan_way(&far, Way::Street, false).0.problem.is_none());
        // Four before 1915.
        g.buy_land([mid[0] - 20.0, mid[1]]).unwrap();
        g.buy_land([mid[0], mid[1] + 20.0]).unwrap();
        g.buy_land([mid[0], mid[1] - 20.0]).unwrap();
        assert!(g.buy_land([mid[0] + 36.0, mid[1]]).unwrap_err().contains("1915"));
        g.year_set(1916);
        assert!(g.buy_land([mid[0] + 36.0, mid[1]]).is_ok());
    }

    #[test]
    fn the_town_keeps_up_builds_and_clears_only_its_own_land() {
        use crate::services::{place, Service};
        let mut g = Game::classic(9);
        g.money = 1e6;
        let mid = [g.map.size()[0] / 2.0, g.map.size()[1] / 2.0];
        // The starting valley isn't the town's unless it owns it.
        let out = [mid[0] - 20.0, mid[1]];
        assert!(g.map.in_valley(out) && !g.owns(out) && !g.town_pays(out));
        // A street across the owned square, ending at its east edge.
        let edge = mid[0] + PARCEL;
        let st = straight([mid[0] - 10.0, mid[1] + 2.0], [edge - 0.05, mid[1] + 2.0]);
        assert!(g.build_way(&st, Way::Street, false).problem.is_none());
        g.year_set(1905);
        // Every corner of a landmark's site is on owned land.
        let sites = g.landmark_sites(Service::Asylum);
        assert!(!sites.is_empty());
        for s in &sites {
            assert!(s.corners.iter().all(|&c| g.owns(c)), "{:?}", s.corners);
        }
        // A service half over the town line is refused.
        let p = [edge - 0.3, mid[1] + 3.2];
        let err = place(&g, Service::Police, p).map(|_| ()).unwrap_err();
        assert!(err.contains("own"), "{err}");
        // Nothing is cleared on land the town doesn't own, nor the county's roads.
        let road = g.net.segs.iter().position(|s| s.county && s.way.is_road()).unwrap();
        let at = eval(&g.net.bez(road), 0.5);
        let n = g.net.segs.len();
        assert_eq!(g.bulldoze_at(at), None);
        assert_eq!(g.net.segs.len(), n, "the county keeps its road");
    }

    #[test]
    fn buyable_parcels_tracks_adjacent_money_and_era_cap() {
        let mut g = Game::classic(9);
        let adj = g.adjacent_unowned();
        assert!(!adj.is_empty());
        assert_eq!(g.buyable_parcels(), adj);
        g.money = 0.0;
        assert!(g.buyable_parcels().is_empty());
        assert!(!g.adjacent_unowned().is_empty());
        g.money = 1e6;
        g.land.bought = PURCHASE_CAPS[0].1.unwrap();
        assert!(g.buyable_parcels().is_empty());
    }
}
