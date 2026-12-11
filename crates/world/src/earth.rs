//! Levelling the ground (Kyle: "it would be good to have a leveling tool
//! too ... for the ground"): a drag that flattens the ground it passes
//! over to the height where it began, on the town's own land. It leaves
//! alone the ground under buildings and services, under the ways (and a
//! little past their edges, so no road's grade changes) and along levees,
//! and keeps out of the water: it never touches ground under water, nor
//! digs dry ground down to it. The earth moved is paid for, the price
//! rising through the eras with the roads' (`price_index`). The rules see
//! the new ground: plots can be laid out where it was too steep for them.

use crate::game::{Game, VERGE};
use crate::geom::*;
use crate::ground::poly_distance;
use crate::net::{closest_on, price_index};
use crate::water::WATER_LEVEL;

/// The levelling tool's reach: flat to within `LEVEL_R` of the cursor,
/// easing back to the ground around over `LEVEL_BLEND` beyond.
pub const LEVEL_R: f32 = 0.7;
pub const LEVEL_BLEND: f32 = 0.5;
/// Dollars a cubic unit of earth moved (cut or fill), at 1885 prices.
pub const EARTH_COST: f64 = 160.0;
/// The lowest it leaves dry ground, above the water.
pub const DRY: f32 = 0.05;
/// Clearances kept: past a way's edge, around a building's plot or a
/// service's site, and from a levee.
const WAY_CLEAR: f32 = VERGE + 0.1;
const LOT_CLEAR: f32 = 0.1;
const LEVEE_CLEAR: f32 = 0.5;

/// A levelling drag under way: each lattice point it has moved, with its
/// height before the drag and how far it has been brought to the drag's
/// height (1 all the way). A point the drag passes again goes as far as
/// the nearest pass takes it, from where it was before the drag: going
/// back and forth over the same ground doesn't creep its eased edges
/// into cliffs. No part of what makes two games the same.
#[derive(Clone, Debug, Default)]
pub struct Drag(pub std::collections::HashMap<usize, (f32, f32)>);

impl PartialEq for Drag {
    fn eq(&self, _: &Drag) -> bool {
        true
    }
}

/// A stroke of the levelling tool, worked out: the ground's lattice
/// points it moves (index, new height), the earth moved and its price.
#[derive(Clone, Debug, Default)]
pub struct Levelling {
    /// (Index, new height, height before the drag, how far it's brought.)
    pub moves: Vec<(usize, f32, f32, f32)>,
    pub volume: f32,
    pub cost: f64,
}

impl Game {
    /// Why the ground at p can't be levelled, if it can't.
    pub fn level_refused(&self, p: P) -> Option<&'static str> {
        if !self.map.ground.inside(p) {
            return Some("Off the map");
        }
        if self.map.wet(p) {
            return Some("Not in the water");
        }
        if !self.owns(p) {
            return Some("The town doesn't own this land (buy it with the Land tool)");
        }
        if self.net.over_way(p, -WAY_CLEAR) {
            return Some("Not under a road or railway");
        }
        if self.plots.iter().any(|q| q.building.is_some() && poly_distance(&q.poly, p) < LOT_CLEAR) {
            return Some("Not under a building");
        }
        if self.services.iter().any(|s| poly_distance(&s.corners, p) < LOT_CLEAR) {
            return Some("Not under a service");
        }
        if self.utilities.levees.iter().any(|l| dist(closest_on(l[0], l[1], p).0, p) < LEVEE_CLEAR) {
            return Some("Not on a levee");
        }
        None
    }

    /// What levelling around p to height y would move and cost (as a
    /// step of the drag under way, if there is one). Lattice
    /// points it may not touch (see `level_refused`) are left as they are;
    /// at p itself, the reason is the answer.
    pub fn plan_level(&self, p: P, y: f32) -> Result<Levelling, String> {
        if let Some(why) = self.level_refused(p) {
            return Err(why.into());
        }
        let f = &self.map.ground.height;
        let reach = LEVEL_R + LEVEL_BLEND;
        let i0 = ((p[0] - reach) / f.step).floor().max(0.0) as usize;
        let j0 = ((p[1] - reach) / f.step).floor().max(0.0) as usize;
        let i1 = (((p[0] + reach) / f.step).ceil() as usize).min(f.nx - 1);
        let j1 = (((p[1] + reach) / f.step).ceil() as usize).min(f.ny - 1);
        // (Only the plots, services and levees near enough to matter.)
        let near = |q: P, r: f32| dist(q, p) < reach + r;
        let lots: Vec<&[P]> = self.plots.iter().filter(|q| q.building.is_some() && near(q.centre, 3.0)).map(|q| q.poly.as_slice()).collect();
        let sites: Vec<&[P; 4]> = self.services.iter().filter(|s| s.corners.iter().any(|&c| near(c, 6.0))).map(|s| &s.corners).collect();
        let levees: Vec<&[P; 2]> = self.utilities.levees.iter().filter(|l| dist(closest_on(l[0], l[1], p).0, p) < reach + LEVEE_CLEAR).collect();
        let mut out = Levelling::default();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let q = f.pos(i, j);
                let d = dist(q, p);
                let t = if d <= LEVEL_R { 1.0 } else { (1.0 - (d - LEVEL_R) / LEVEL_BLEND).max(0.0) };
                if t <= 0.0 {
                    continue;
                }
                let t = t * t * (3.0 - 2.0 * t);
                let k = j * f.nx + i;
                let h = f.v[k];
                // From where it was before this drag, as far as its
                // nearest pass takes it.
                let (h0, t) = match self.drag.0.get(&k) {
                    Some(&(h0, t0)) => (h0, t.max(t0)),
                    None => (h, t),
                };
                if h0 < WATER_LEVEL || !self.owns(q) {
                    continue;
                }
                let mut to = h0 + (y - h0) * t;
                // Never dug down to the water.
                if to < h0 {
                    to = to.max(DRY.min(h0));
                }
                if (to - h).abs() < 1e-4 {
                    continue;
                }
                if self.net.over_way(q, -WAY_CLEAR)
                    || lots.iter().any(|l| poly_distance(l, q) < LOT_CLEAR)
                    || sites.iter().any(|c| poly_distance(&c[..], q) < LOT_CLEAR)
                    || levees.iter().any(|l| dist(closest_on(l[0], l[1], q).0, q) < LEVEE_CLEAR)
                {
                    continue;
                }
                out.moves.push((k, to, h0, t));
                out.volume += (to - h).abs() * f.step * f.step;
            }
        }
        out.cost = (out.volume as f64 * EARTH_COST * price_index(self.year())).round();
        if out.cost > self.money {
            return Err(format!("Not enough money (${:.0} needed)", out.cost));
        }
        Ok(out)
    }

    /// Level the ground around p to height y (a step of a levelling drag):
    /// pays for it and clears the woods where the earth was moved. The
    /// ground is drawn again and the plots laid out again when the drag
    /// ends (`levelled`): drawing the whole ground again at every step
    /// would make a drag stutter. Returns what it cost (0 where it was
    /// level already).
    pub fn level_ground(&mut self, p: P, y: f32) -> Result<f64, String> {
        let plan = self.plan_level(p, y)?;
        if plan.moves.is_empty() {
            return Ok(0.0);
        }
        let g = &mut self.map.ground;
        for &(k, to, h0, t) in &plan.moves {
            g.height.v[k] = to;
            self.drag.0.insert(k, (h0, t));
        }
        let r = LEVEL_R + 0.5 * LEVEL_BLEND;
        g.woods.each_near(p, p, r, |q, w| {
            if dist(q, p) < r {
                *w = 0.0;
            }
        });
        self.money -= plan.cost;
        Ok(plan.cost)
    }

    /// A levelling drag is over: draw the ground again, and lay out the
    /// plots again on it (where it was too steep for them before, it may
    /// not be now).
    pub fn levelled(&mut self) {
        if self.drag.0.is_empty() {
            return;
        }
        self.drag.0.clear();
        self.map.ground.edits.0 += 1;
        self.refresh_plots();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    /// A town on a slope with a street across it, owning all its land.
    fn hillside() -> (Game, P) {
        let mut g = Game::new(1);
        g.money = 1e6;
        g.land.owned.clear();
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.utilities.levees.clear();
        let c = [crate::OX + 30.0, crate::OY + 30.0];
        for (k, h) in g.map.ground.height.v.iter_mut().enumerate() {
            let nx = (crate::SIZE[0] / crate::ground::STEP).round() as usize + 1;
            let z = (k / nx) as f32 * crate::ground::STEP;
            *h = 3.0 + 0.3 * (z - c[1]);
        }
        let plan = g.build_way(&straight([c[0] - 6.0, c[1]], [c[0] + 6.0, c[1]]), Way::Street, false);
        assert!(plan.problem.is_none(), "{:?}", plan.problem);
        (g, c)
    }

    #[test]
    fn a_drag_flattens_the_hillside_to_where_it_began_and_is_paid_for() {
        let (mut g, c) = hillside();
        let start = [c[0] - 2.0, c[1] + 3.0];
        let y = g.map.height(start);
        let road: Vec<f32> = g.net.profile(&g.map, 0).iter().map(|s| s.y).collect();
        let money = g.money;
        let mut spent = 0.0;
        for k in 0..=16 {
            spent += g.level_ground([start[0] + 0.25 * k as f32, start[1]], y).unwrap();
        }
        // Going back over it in the same drag moves nothing and costs
        // nothing (its eased edges don't creep into cliffs).
        let once = g.map.ground.height.v.clone();
        let mut again = 0.0;
        for k in (0..=16).rev() {
            again += g.level_ground([start[0] + 0.25 * k as f32, start[1]], y).unwrap();
        }
        assert_eq!(again, 0.0);
        assert_eq!(once, g.map.ground.height.v, "the ground scrubbed over again");
        g.levelled();
        assert!(spent > 0.0 && (g.money - (money - spent)).abs() < 1e-6, "paid {spent}");
        // Flat along the drag, and up to 0.7 either side of it.
        for k in 0..=8 {
            for dz in [-0.6, 0.0, 0.6] {
                let q = [start[0] + 0.5 * k as f32, start[1] + dz];
                assert!((g.map.height(q) - y).abs() < 0.02, "{} at {q:?}, not {y}", g.map.height(q));
            }
        }
        // Not past its reach, and the street as it was.
        assert!((g.map.height([start[0] + 2.0, start[1] + 2.0]) - (y + 0.6)).abs() < 0.02);
        let after: Vec<f32> = g.net.profile(&g.map, 0).iter().map(|s| s.y).collect();
        assert_eq!(road, after, "the street's grade");
        // A new drag over its middle only eases its edges a little more.
        let more = g.level_ground([start[0] + 2.0, start[1]], y).unwrap();
        g.levelled();
        assert!(more < spent / 5.0, "{more} more after {spent}");
        // Dearer in a later era.
        let mut late = hillside().0;
        late.month = 12 * (1960 - crate::game::START_YEAR) as u32;
        let early = g.plan_level([c[0] + 3.0, c[1] + 3.0], y).unwrap().cost;
        let later = late.plan_level([c[0] + 3.0, c[1] + 3.0], y).unwrap().cost;
        assert!(later > early * 1.8, "{early} then {later}");
    }

    #[test]
    fn it_leaves_buildings_roads_water_and_other_land_alone() {
        let (mut g, c) = hillside();
        // A house beside the street.
        let k = g.plots.iter().position(|p| dist(p.centre, [c[0], c[1] + 1.0]) < 1.0).expect("a plot beside the street");
        g.plots[k].building = Some(crate::plots::Building::new(crate::plots::BKind::Detached, 0));
        let foot = g.plots[k].poly.clone();
        let before: Vec<f32> = foot.iter().map(|&q| g.map.height(lerp(q, g.plots[k].centre, 0.2))).collect();
        let y = g.map.height([c[0], c[1] + 4.0]);
        for x in 0..=8 {
            let _ = g.level_ground([c[0] - 1.0 + 0.25 * x as f32, c[1] + 1.0], y);
        }
        let after: Vec<f32> = foot.iter().map(|&q| g.map.height(lerp(q, g.plots[k].centre, 0.2))).collect();
        assert_eq!(before, after, "the ground under the house");
        assert_eq!(g.plan_level(g.plots[k].centre, y).unwrap_err(), "Not under a building");
        assert_eq!(g.plan_level(c, y).unwrap_err(), "Not under a road or railway");
        // Water: none filled, and dry ground never dug down to it.
        for h in g.map.ground.height.v.iter_mut() {
            *h -= 3.5;
        }
        let wet: Vec<usize> = (0..g.map.ground.height.v.len()).filter(|&i| g.map.ground.height.v[i] < WATER_LEVEL).collect();
        assert!(!wet.is_empty());
        let shore = [c[0] + 3.0, c[1] + 2.5];
        assert!(!g.map.wet(shore));
        let _ = g.level_ground(shore, -1.0);
        assert!(wet.iter().all(|&i| g.map.ground.height.v[i] < WATER_LEVEL), "water filled");
        let now_wet = g.map.ground.height.v.iter().filter(|&&h| h < WATER_LEVEL).count();
        assert_eq!(now_wet, wet.len(), "dry ground dug down to the water");
        let deep = (0..g.map.ground.height.v.len()).find(|&i| g.map.ground.height.v[i] < -0.5).unwrap();
        let q = g.map.ground.height.pos(deep % g.map.ground.height.nx, deep / g.map.ground.height.nx);
        assert_eq!(g.plan_level(q, 1.0).unwrap_err(), "Not in the water");
        // Land the town doesn't own.
        g.land.owned = vec![false; crate::land::PW * crate::land::PH];
        assert!(g.plan_level(shore, 1.0).unwrap_err().starts_with("The town doesn't own"));
    }

    #[test]
    fn levelling_lays_plots_where_it_was_too_steep_and_undo_puts_the_hill_back() {
        let (mut g, c) = hillside();
        // Steeper than plots can go, beside the street.
        let nx = g.map.ground.height.nx;
        for (k, h) in g.map.ground.height.v.iter_mut().enumerate() {
            let z = (k / nx) as f32 * crate::ground::STEP;
            if z > c[1] + 0.9 {
                *h = 3.0 + 0.27 + 0.8 * (z - c[1] - 0.9);
            }
        }
        g.refresh_plots();
        let uphill = |g: &Game| g.plots.iter().filter(|p| p.centre[1] > c[1] && (p.centre[0] - c[0]).abs() < 2.0).count();
        assert_eq!(uphill(&g), 0, "plots on the steep side before");
        let mark = g.undo_mark();
        let y = g.net.profile(&g.map, 0)[0].y;
        for x in 0..=16 {
            for z in [1.3, 1.9] {
                g.level_ground([c[0] - 2.0 + 0.25 * x as f32, c[1] + z], y).unwrap();
            }
        }
        g.levelled();
        assert!(uphill(&g) > 0, "no plots laid on the levelled ground");
        let step = g.undo_step(mark, "levelling").expect("an undo step");
        let (edits, money) = (g.map.ground.edits.0, g.money);
        g.undo(step).unwrap();
        assert_eq!(uphill(&g), 0, "the plots after undoing");
        assert!(g.money > money && g.map.ground.edits.0 > edits);
    }
}
