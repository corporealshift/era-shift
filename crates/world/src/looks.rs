//! How growing buildings look, as far as the rules keep it: the setting a
//! home went up in (by the water, up on a hill, in the shadow of the
//! mills), which plots stand on a corner, and the builder's pattern a
//! postwar street was put up to. None of it changes what a building holds
//! or earns; the art reads it.

use crate::game::Game;
use crate::geom::*;
use crate::plots::{BKind, Zone};

/// `Building::setting`: not yet worked out (a town saved before settings).
pub const SETTING_UNSET: u8 = 255;
pub const PLAIN: u8 = 0;
/// A cabin by the water, with a boathouse at the shore.
pub const WATERSIDE: u8 = 1;
/// A mansion up on a hill where land is dear.
pub const HILLTOP: u8 = 2;
/// Company housing: plain, alike, within a walk of the mills.
pub const MILL_TOWN: u8 = 3;

/// A home's middle this close to the water's edge stands by the water.
pub const WATERSIDE_REACH: f32 = 1.4;
/// On a hill: this high, or this far above the ground about it...
pub const HILL_HEIGHT: f32 = 0.95;
pub const HILL_RISE: f32 = 0.25;
/// ...where land is worth at least this.
pub const HILL_VALUE: f32 = 0.65;
/// Mill housing goes up within this of a mill or factory.
pub const MILL_REACH: f32 = 3.0;
/// Of postwar homes on a street, about this share follow its builder's
/// plans (two of them, mirrored about); the rest are one-offs.
pub const TRACT_SHARE: f32 = 0.7;

impl Game {
    /// The setting a home of `kind` going up on plot k is built for.
    pub fn setting_for(&self, k: usize, kind: BKind) -> u8 {
        let c = self.plots[k].centre;
        let single = matches!(kind, BKind::Cottage | BKind::Detached);
        if single && self.map.water.edge_distance(c) <= WATERSIDE_REACH {
            return WATERSIDE;
        }
        if single && self.plots[k].st.land_value >= HILL_VALUE && self.on_hill(c) {
            return HILLTOP;
        }
        let mills = || self.plots.iter().any(|q| q.building.is_some_and(|b| b.zone() == Zone::Ind && !b.ruin) && dist(q.centre, c) <= MILL_REACH);
        if matches!(kind, BKind::Cottage | BKind::Rowhouse) && mills() {
            return MILL_TOWN;
        }
        PLAIN
    }

    /// High ground, or a rise above the land about it.
    pub fn on_hill(&self, c: P) -> bool {
        let g = &self.map.ground;
        let h = g.height(c);
        if h >= HILL_HEIGHT {
            return true;
        }
        let ring = (0..8)
            .map(|i| {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let q = [c[0] + 4.0 * a.cos(), c[1] + 4.0 * a.sin()];
                if g.inside(q) { g.height(q) } else { h }
            })
            .sum::<f32>()
            / 8.0;
        h - ring >= HILL_RISE
    }

    /// Work out the settings of homes saved before there were settings.
    pub fn settle_looks(&mut self) {
        for k in 0..self.plots.len() {
            if let Some(b) = self.plots[k].building
                && b.setting == SETTING_UNSET
            {
                let s = if b.suburb { PLAIN } else { self.setting_for(k, b.kind) };
                self.plots[k].building.as_mut().unwrap().setting = s;
            }
        }
    }

    /// Which side of plot k a cross street runs along, if it stands on a
    /// corner: 1 its building's right hand (looking out at its street), -1
    /// its left, 0 neither.
    pub fn corner_side(&self, k: usize) -> i8 {
        self.corner_side_by(k, &crate::near::Ways::new(&self.net))
    }

    /// `corner_side` with the ways indexed (`near::Ways` of `self.net`).
    fn corner_side_by(&self, k: usize, ways: &crate::near::Ways) -> i8 {
        let p = &self.plots[k];
        // The building's +x, across its front.
        let across = [p.face[1], -p.face[0]];
        for sgn in [1.0f32, -1.0] {
            let q = add(p.centre, mul(across, 0.75 * sgn));
            let hit = ways.nearest_on(&self.net, q, 1.2, |s| s.way.is_road()).is_some_and(|(s, t, _, d)| {
                let along = norm(tangent(&self.net.bez(s), t));
                d < self.net.segs[s].way.half() + 0.4 && dot(along, p.face).abs() > 0.6
            });
            if hit {
                return if sgn > 0.0 { 1 } else { -1 };
            }
        }
        0
    }

    /// Mark the plots on corners (after the plots are laid out or loaded).
    pub fn mark_corners(&mut self) {
        let ways = crate::near::Ways::new(&self.net);
        let sides: Vec<i8> = (0..self.plots.len()).map(|k| self.corner_side_by(k, &ways)).collect();
        for (p, s) in self.plots.iter_mut().zip(sides) {
            p.corner = s;
        }
    }

    /// The look of a home going up on plot k (`r` the draw that picked
    /// it): from the postwar years most homes on a street side follow its
    /// builder's two plans, the rest are one-offs.
    pub fn home_variant(&self, k: usize, style: u8, r: f32) -> u8 {
        let one_off = (r * 251.0) as u8;
        if style < 2 || r >= TRACT_SHARE {
            return one_off;
        }
        let p = &self.plots[k];
        let h = (p.street.wrapping_mul(2654435761) ^ (p.left as u32).wrapping_mul(40503) ^ (style as u32).wrapping_mul(97)) >> 7;
        // Two plans a street, three apart so they differ in form as well.
        let plan = (h % 6) as u8;
        if r < TRACT_SHARE * 0.6 { plan } else { (plan + 3) % 6 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::Building;

    /// A town with a street east from the county lane's end: (game, its
    /// start).
    fn street_town() -> (Game, P) {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false);
        (g, [x, y])
    }

    #[test]
    fn a_plot_by_a_cross_street_is_on_a_corner_and_one_mid_block_is_not() {
        let (mut g, [x, y]) = street_town();
        g.build_way(&straight([x + 8.0, y - 6.0], [x + 8.0, y]), Way::Street, false);
        // North of the long street, facing it.
        let north: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].centre[1] < y && g.plots[k].face[1] > 0.9).collect();
        let dx = |k: usize| (g.plots[k].centre[0] - (x + 8.0)).abs();
        let near: Vec<usize> = north.iter().copied().filter(|&k| dx(k) < 1.6).collect();
        let far: Vec<usize> = north.iter().copied().filter(|&k| dx(k) > 3.5 && dx(k) < 6.0).collect();
        assert!(!near.is_empty() && !far.is_empty(), "plots either side of the cross street and further along");
        for &k in &near {
            assert_eq!(g.plots[k].corner as f32, if g.plots[k].centre[0] < x + 8.0 { 1.0 } else { -1.0 }, "plot at {:?} by the cross street", g.plots[k].centre);
        }
        for &k in &far {
            assert_eq!(g.plots[k].corner, 0, "plot at {:?} mid-block", g.plots[k].centre);
        }
    }

    #[test]
    fn postwar_homes_on_a_street_mostly_follow_two_plans() {
        let (g, _) = street_town();
        let k = g.plots.len() / 2;
        let mut seen = std::collections::HashSet::new();
        for i in 0..100 {
            let r = i as f32 / 100.0;
            if r < TRACT_SHARE {
                seen.insert(g.home_variant(k, 2, r) % 6);
            }
        }
        assert_eq!(seen.len(), 2, "two plans: {seen:?}");
        // Before the war every house is a one-off.
        assert_eq!(g.home_variant(k, 0, 0.1), (0.1f32 * 251.0) as u8);
    }

    #[test]
    fn settings_by_the_water_on_a_hill_and_by_the_mills() {
        let (mut g, _) = street_town();
        let k = g.plots.len() / 2;
        // A mill next door makes a cottage mill housing.
        let j = (0..g.plots.len()).find(|&j| j != k && dist(g.plots[j].centre, g.plots[k].centre) < 2.5).unwrap();
        g.plots[j].building = Some(Building::new(BKind::Mill, 0));
        let c = g.plots[k].centre;
        let by_water = g.map.water.edge_distance(c) <= WATERSIDE_REACH;
        let s = g.setting_for(k, BKind::Cottage);
        if by_water {
            assert_eq!(s, WATERSIDE);
        } else if g.plots[k].st.land_value >= HILL_VALUE && g.on_hill(c) {
            assert_eq!(s, HILLTOP);
        } else {
            assert_eq!(s, MILL_TOWN);
        }
        assert_eq!(g.setting_for(k, BKind::Tenement), PLAIN);
    }
}

/// `LOOKS_SAVE=path cargo test -p era-world --lib looks_in_a_save -- --ignored --nocapture`:
/// how many homes of each setting, shops on corners, and where (valley
/// coordinates), for picking screenshot views.
#[cfg(test)]
#[test]
#[ignore]
fn looks_in_a_save() {
    let path = std::env::var("LOOKS_SAVE").expect("LOOKS_SAVE");
    let g = Game::decode(&std::fs::read(path).unwrap()).unwrap();
    let mut by: std::collections::BTreeMap<String, Vec<P>> = Default::default();
    for (k, p) in g.plots.iter().enumerate() {
        let Some(b) = p.building else { continue };
        let c = sub(p.centre, g.map.valley().0);
        let s = match b.setting {
            WATERSIDE => "waterside",
            HILLTOP => "hilltop",
            MILL_TOWN => "mill town",
            _ => "",
        };
        if !s.is_empty() {
            by.entry(format!("{s} {:?} style {}", b.kind, b.style)).or_default().push(c);
        }
        if matches!(b.kind, BKind::Shop | BKind::Store) && p.corner != 0 && b.wide == 1 {
            by.entry(format!("corner {:?} style {}", b.kind, b.style)).or_default().push(c);
        }
        let _ = k;
    }
    println!("year {} pop {}", g.year(), g.population());
    for (k, v) in by {
        println!("{k}: {} e.g. {:?}", v.len(), &v[..v.len().min(4)]);
    }
}
