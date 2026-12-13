//! Wear and repairs, as the tile game's wear.rs: every month each street
//! wears (faster under heavy traffic, slower for a good surface) and each
//! public building wears with age. Repair crews undo it as the services'
//! budget allows, at a cost. Worn streets carry less and slow cars, and
//! drag down the plots along them; a worn station or school covers less.

use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Way};

/// Weeks for a quiet street to wear out unrepaired, by surface (busy ones
/// up to twice as fast); and for a public building.
pub const ROAD_LIFE_WEEKS: [f32; 3] = [
    crate::calendar::weeks_in(120) as f32,
    crate::calendar::weeks_in(300) as f32,
    crate::calendar::weeks_in(360) as f32,
];
pub const SERVICE_LIFE_WEEKS: f32 = crate::calendar::weeks_in(360) as f32;
/// Repairs a week at full budget, as a share of the week's wear.
pub const REPAIR_PACE: f32 = 1.25;
/// Undoing a unit of street's wear in full, by surface.
pub const ROAD_REPAIR_COST: [f64; 3] = [15.0, 40.0, 55.0];
/// Repairing a public building in full, as a share of its cost.
pub const SERVICE_REPAIR_SHARE: f64 = 0.4;
/// A fully worn street: capacity lost, extra car time, desirability lost.
pub const WORN_CAPACITY: f32 = 0.35;
pub const WORN_CAR_COST: f32 = 0.5;
pub const WORN_DESIR: f32 = 0.08;
/// A fully worn public building loses this share of its cover.
pub const WORN_SERVICE: f32 = 0.5;

impl Game {
    /// Weekly: everything wears; the crews repair what the budget allows.
    /// Returns what the repairs cost.
    pub(crate) fn wear_week(&mut self) -> f64 {
        let before = self.worn_share();
        let pace = REPAIR_PACE * self.dept_budget(crate::finance::Dept::Works);
        let pi = price_index(self.year());
        let mut cost = 0.0;
        for s in 0..self.net.segs.len() {
            let g = self.net.segs[s];
            if !g.way.is_road() || g.county {
                continue;
            }
            let bz = self.net.bez(s);
            if !self.town_pays(eval(&bz, 0.5)) {
                continue;
            }
            let surf = g.surface() as usize;
            let busy = (g.vol / crate::route::capacity(g.way)).clamp(0.0, 1.0);
            let dw = (1.0 + busy) / ROAD_LIFE_WEEKS[surf];
            let fixed = (g.wear + dw).min(dw * pace);
            let lanes = match g.way {
                Way::Avenue => 1.5,
                Way::Boulevard => 2.0,
                Way::Expressway => 3.0,
                _ => 1.0,
            } * if self.net.raised(s) { 2.0 } else { 1.0 };
            cost += fixed as f64 * ROAD_REPAIR_COST[surf] * length(&bz) as f64 * lanes * pi;
            self.net.segs[s].wear = (g.wear + dw - fixed).clamp(0.0, 1.0);
        }
        // (The electric company keeps up its own plant.)
        for site in self.services.iter_mut().filter(|s| !s.private) {
            let dw = 1.0 / SERVICE_LIFE_WEEKS;
            let fixed = (site.wear + dw).min(dw * pace);
            cost += fixed as f64 * site.cost() * SERVICE_REPAIR_SHARE * pi;
            site.wear = (site.wear + dw - fixed).clamp(0.0, 1.0);
        }
        let after = self.worn_share();
        if before < 0.25 && after >= 0.25 {
            self.say("A quarter of the streets are badly worn: potholes, ruts and slow traffic. Restore the services' budget to put the repair crews back.");
        }
        cost
    }

    /// Share of the town's streets (by length) more than half worn.
    pub fn worn_share(&self) -> f32 {
        let (mut worn, mut all) = (0.0, 0.0);
        for (s, g) in self.net.segs.iter().enumerate() {
            if g.way.is_road() && !g.county {
                let l = length(&self.net.bez(s));
                all += l;
                if g.wear > 0.5 {
                    worn += l;
                }
            }
        }
        if all > 0.0 { worn / all } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::straight;

    #[test]
    fn streets_wear_when_the_budget_is_cut() {
        let run = |budget: f32| {
            let mut g = Game::open(9);
            g.money = 1e7;
            let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
            g.build_way(&straight([x, y], [x + 12.0, y]), Way::Street, false);
            g.town.service_budget = budget;
            let mut cost = 0.0;
            for _ in 0..crate::calendar::weeks_in(120) {
                cost += g.wear_week();
            }
            (g.worn_share(), cost)
        };
        let (full, paid) = run(1.0);
        let (cut, saved) = run(0.0);
        assert!(full < 0.01 && paid > 0.0, "{full} {paid}");
        assert!(cut > 0.9 && saved == 0.0, "{cut} {saved}");
    }

    #[test]
    fn works_department_controls_repairs_independently_of_safety() {
        use crate::finance::Dept;
        let run = |works: f32, safety: f32| {
            let mut g = Game::open(9);
            g.money = 1e7;
            let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
            g.build_way(&straight([x, y], [x + 12.0, y]), Way::Street, false);
            if safety < 0.9 {
                g.adjust_dept_budget(Dept::Safety, -2);
            }
            if works < 0.9 {
                g.adjust_dept_budget(Dept::Works, -2);
            }
            let mut cost = 0.0;
            for _ in 0..crate::calendar::weeks_in(24) {
                cost += g.wear_week();
            }
            (g.net.segs.last().unwrap().wear, cost)
        };
        let (w_full, c_full) = run(1.0, 0.5);
        let (w_half, c_half) = run(0.5, 1.0);
        assert!(w_full < 0.01 && c_full > c_half, "works=1.0 repaired cleanly even with safety=0.5: {w_full} {c_full} vs {w_half} {c_half}");
        assert!(w_half > w_full, "works=0.5 allowed wear to accumulate: {w_half} vs {w_full}");
    }
}
