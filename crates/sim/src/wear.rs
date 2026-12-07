//! Wear and repairs: streets and public buildings wear out.
//!
//! Every month each street wears (faster under heavy traffic) and each
//! service building wears with age. Repair crews undo it at a cost that
//! goes on the "Repairs" line. They follow the department budgets (F3/F4):
//! at full budget a worn street is soon put right, cut budgets let the
//! wear build up. Worn streets carry less traffic and drag down the lots
//! along them; a worn station or school covers less.

use crate::*;

/// Months for a quiet street to wear out with no repairs, by surface (busy
/// ones up to twice as fast): dirt ruts and needs grading every few years,
/// setts and asphalt last. And for a public building.
pub const ROAD_LIFE_MONTHS: [f32; 3] = [120.0, 300.0, 360.0];
pub const SERVICE_LIFE_MONTHS: f32 = 360.0;
/// Repairs a month at full budget, as a share of the month's wear: above
/// 1, so a full budget works off old wear.
pub const REPAIR_PACE: f32 = 1.25;
/// Cost of undoing a tile's wear in full (a road by surface).
pub const ROAD_REPAIR_COST: [f64; 3] = [15.0, 40.0, 55.0];
/// Repairing a public building in full, as a share of its build cost.
pub const SERVICE_REPAIR_SHARE: f64 = 0.4;
/// A fully worn street: capacity lost, extra car time, desirability lost
/// by the lots along it.
pub const WORN_CAPACITY: f32 = 0.35;
pub const WORN_CAR_COST: f32 = 0.5;
pub const WORN_DESIR: f32 = 0.08;
/// A fully worn public building loses this share of its coverage.
pub const WORN_SERVICE: f32 = 0.5;

impl World {
    /// What putting a fully worn tile right costs.
    pub fn repair_cost(&self, t: &Tile) -> f64 {
        match t.kind {
            Kind::Depot => 0.0,
            k if k.is_road() => {
                let surf = if t.wide || t.deck.is_some() { modern::ASPHALT } else { t.paved } as usize;
                let size = if t.wide { 1.5 } else { 1.0 } * if t.deck.is_some() { 2.0 } else { 1.0 };
                ROAD_REPAIR_COST[surf] * size
            }
            Kind::Service(s) if !s.landmark() => s.build_cost() * SERVICE_REPAIR_SHARE,
            _ => 0.0,
        }
    }

    /// This month's wear on a tile, what the crews undo, and what that costs.
    pub fn tile_wear(&self, t: &Tile) -> (f32, f32, f64) {
        let (dw, cost) = match t.kind {
            Kind::Depot => return (0.0, 0.0, 0.0),
            k if k.is_road() => {
                let busy = (t.vol / t.capacity()).clamp(0.0, 1.0);
                let surf = if t.wide || t.deck.is_some() { modern::ASPHALT } else { t.paved } as usize;
                let size = if t.wide { 1.5 } else { 1.0 } * if t.deck.is_some() { 2.0 } else { 1.0 };
                ((1.0 + busy) / ROAD_LIFE_MONTHS[surf], ROAD_REPAIR_COST[surf] * size)
            }
            Kind::Service(s) if !s.landmark() => (1.0 / SERVICE_LIFE_MONTHS, s.build_cost() * SERVICE_REPAIR_SHARE),
            _ => return (0.0, 0.0, 0.0),
        };
        let fixed = (t.wear + dw).min(dw * REPAIR_PACE * self.service_budget);
        (dw, fixed, fixed as f64 * cost)
    }

    /// Monthly: everything wears, the crews repair what the budget allows.
    pub(crate) fn wear_month(&mut self) {
        let before = self.worn_share();
        for i in 0..N {
            let (dw, fixed, _) = self.tile_wear(&self.tiles[i]);
            let t = &mut self.tiles[i];
            t.wear = (t.wear + dw - fixed).clamp(0.0, 1.0);
        }
        let after = self.worn_share();
        if before < 0.25 && after >= 0.25 {
            self.say("A quarter of the streets are badly worn: potholes, ruts and slow traffic. Restore the department budgets (F4) to put the repair crews back.");
        }
    }

    /// Share of streets more than half worn.
    pub fn worn_share(&self) -> f32 {
        let (mut worn, mut all) = (0.0, 0.0);
        for t in &self.tiles {
            if t.kind.is_road() && t.kind != Kind::Depot {
                all += 1.0;
                if t.wear > 0.5 {
                    worn += 1.0;
                }
            }
        }
        if all > 0.0 { worn / all } else { 0.0 }
    }

    /// Wear of the best street a lot fronts (0 if it fronts none).
    pub fn frontage_wear(&self, i: usize) -> f32 {
        self.frontage(i).map(|j| self.tiles[j].wear).reduce(f32::min).unwrap_or(0.0)
    }
}
