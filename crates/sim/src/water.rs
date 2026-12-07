//! Water supply and the diseases of bad water.
//!
//! Before the town builds a waterworks every home draws from a yard well
//! with a hand pump. Wells are fouled by floods, by privies in crowded
//! districts and by mill waste, and typhoid and cholera follow. A waterworks
//! pipes water along the streets (the mains run under the roads) to the
//! lots it can reach and push water up to. What it can do depends on the
//! technology of the day it was built or last upgraded:
//!
//! - 1885 pumping station and open reservoir: unfiltered river water.
//! - 1900 slow sand filters and an iron water tower: more head, cleaner.
//! - 1915 filtration and chlorination plant with a concrete standpipe.
//!
//! Building the Waterworks tool on an existing waterworks upgrades it.

use std::collections::VecDeque;

use crate::traffic::neighbors;
use crate::*;

pub const WATER_TECH_YEARS: [i32; 3] = [START_YEAR, 1900, 1915];
pub const WATER_TECH_NAMES: [&str; 3] = ["Pumping station and reservoir", "Sand filters and water tower", "Filtration and chlorination plant"];
/// Share of the waterborne risk the supply removes, by technology.
pub const WATER_QUALITY: [f32; 3] = [0.5, 0.8, 0.95];
/// How high above the works' ground it can push water (world units).
pub const WATER_HEAD: [f32; 3] = [0.7, 1.3, 1.7];
/// Length of main (road tiles) from the works.
pub const WATER_REACH: [u32; 3] = [10, 14, 18];
/// People one fully staffed works can supply.
pub const WATER_CAPACITY: [f32; 3] = [2000.0, 3500.0, 6000.0];
/// Upgrading to each technology.
pub const WATER_UPGRADE_COST: [f64; 3] = [0.0, 1400.0, 2200.0];
/// Extra monthly upkeep over the base service upkeep, by technology.
pub const WATER_UPKEEP_EXTRA: [f64; 3] = [0.0, 8.0, 16.0];
/// Months wells (and an open reservoir) stay foul after a flood.
pub const FOUL_MONTHS: u8 = 6;
/// Part of the epidemic risk that doesn't come from the water (diphtheria,
/// influenza): clean water can't remove it.
pub const NOT_WATERBORNE: f32 = 0.35;

impl World {
    /// Lay out supply: each staffed waterworks reaches lots along its mains
    /// up to its head; `water` is how well a lot is supplied (0..1) and
    /// `water_q` how safe that water is.
    pub(crate) fn compute_water(&mut self) {
        for t in self.tiles.iter_mut() {
            t.water = 0.0;
            t.water_q = 0.0;
        }
        let works: Vec<usize> = (0..N)
            .filter(|&i| self.tiles[i].kind == Kind::Service(SKind::Waterworks) && self.tiles[i].connected)
            .collect();
        for w in works {
            let t = &self.tiles[w];
            let staffing = if t.eff_jobs > 0 { t.staff as f32 / t.eff_jobs as f32 } else { 0.0 };
            if staffing <= 0.0 {
                continue;
            }
            let tech = t.tech.min(2) as usize;
            let top = self.ground(w) + WATER_HEAD[tech];
            // A flood over the works fouls an open reservoir; filters cope
            // better, and chlorine nearly always.
            let quality = if t.fouled > 0 { [0.1, 0.5, 0.85][tech] } else { WATER_QUALITY[tech] };
            // Sewage in the river or lake it draws from, less what the
            // filters and chlorine take out.
            let quality = quality * (1.0 - 0.9 * self.intake_sewage(w) * sewers::INTAKE_PASS[tech]);
            let capacity = WATER_CAPACITY[tech] * if self.intake(w) == sewers::Intake::DeepWells { sewers::WELLS_CAPACITY } else { 1.0 };
            // Mains: breadth-first along roads from the works' frontage.
            let mut dist = vec![u32::MAX; N];
            let mut q = VecDeque::new();
            for j in self.around(w) {
                if self.tiles[j].kind.is_road() {
                    dist[j] = 1;
                    q.push_back(j);
                }
            }
            let mut mains = Vec::new();
            while let Some(i) = q.pop_front() {
                mains.push(i);
                if dist[i] >= WATER_REACH[tech] {
                    continue;
                }
                for j in neighbors(i) {
                    if dist[j] == u32::MAX && self.tiles[j].kind.is_road() {
                        dist[j] = dist[i] + 1;
                        q.push_back(j);
                    }
                }
            }
            let mut lots: Vec<usize> = Vec::new();
            for &r in &mains {
                for l in neighbors(r) {
                    let t = &self.tiles[l];
                    let lot = t.building.is_some() || matches!(t.kind, Kind::Lot(_) | Kind::Service(_) | Kind::Annex(_));
                    if lot && l != w && self.anchor(l) != w && self.ground(l) <= top && !lots.contains(&l) {
                        lots.push(l);
                    }
                }
            }
            let load: f32 = lots
                .iter()
                .filter_map(|&l| self.tiles[l].building.as_ref())
                .map(|b| if b.kind.zone() == Zone::Res { b.occ as f32 } else { b.occ as f32 * 0.4 })
                .sum();
            let eff = staffing * (capacity / load.max(1.0)).min(1.0);
            for &l in &lots {
                let t = &mut self.tiles[l];
                if eff > t.water || (eff >= t.water * 0.95 && quality > t.water_q) {
                    t.water = eff;
                    t.water_q = quality;
                }
            }
            // Mains themselves (for hydrants, and the overlay).
            for &r in &mains {
                if self.ground(r) <= top + 0.3 {
                    let t = &mut self.tiles[r];
                    t.water = t.water.max(eff);
                }
            }
            // Hydrant pressure helps the fire brigade.
            for &l in &lots {
                let t = &mut self.tiles[l];
                t.fire_cov = (t.fire_cov * (1.0 + 0.3 * t.water)).min(1.0);
            }
        }
    }

    /// How bad this home's drinking water is: 1 for an ordinary yard well,
    /// more for a fouled or crowded one, little for treated mains water.
    pub fn water_risk(&self, i: usize) -> f32 {
        let t = &self.tiles[i];
        let mut well = 1.0;
        if t.fouled > 0 {
            well *= 3.0; // floodwater in the well
        }
        // Mill waste in the ground water.
        let mills = within(i, 2)
            .filter(|(j, _)| self.tiles[*j].building.as_ref().is_some_and(|b| matches!(b.kind, BKind::Mill | BKind::Factory)))
            .count();
        if mills >= 2 {
            well *= 1.25;
        }
        // Sewers take the privies away from beside the well.
        if t.sewered {
            well *= sewers::SEWERED_WELL;
        }
        let piped = 1.0 - t.water_q;
        t.water * piped + (1.0 - t.water) * well
    }

    /// Monthly: foul water drains away; announce new water technology.
    pub(crate) fn water_month(&mut self) {
        for t in self.tiles.iter_mut() {
            t.fouled = t.fouled.saturating_sub(1);
        }
        let tech = self.tech_for(SKind::Waterworks);
        if self.month % 12 == 0 && tech > 0 && self.year() == WATER_TECH_YEARS[tech as usize] {
            let behind = self.tiles.iter().any(|t| t.kind == Kind::Service(SKind::Waterworks) && t.tech < tech);
            let what = if tech == 1 {
                "Slow sand filters and iron water towers: cleaner water, pushed higher up the hills."
            } else {
                "Chlorination: filtered, treated water all but ends typhoid."
            };
            let hint = if behind { " Use the Waterworks tool (G) on your waterworks to upgrade it." } else { "" };
            self.say(&format!("{}: {what}{hint}", WATER_TECH_YEARS[tech as usize]));
        }
    }

    /// Floodwater gets into the wells it covers and those beside it, and
    /// into a waterworks it reaches.
    pub(crate) fn foul_wells(&mut self, plain: &[u8]) {
        for i in 0..N {
            if plain[i] > 0 {
                for (j, d) in within(i, 1) {
                    let f = if d == 0 { FOUL_MONTHS } else { FOUL_MONTHS - 2 };
                    self.tiles[j].fouled = self.tiles[j].fouled.max(f);
                }
            }
        }
    }

    /// Extra upkeep of modern waterworks.
    pub fn water_upkeep_extra(&self) -> f64 {
        self.tiles
            .iter()
            .filter(|t| t.kind == Kind::Service(SKind::Waterworks))
            .map(|t| WATER_UPKEEP_EXTRA[t.tech.min(2) as usize])
            .sum()
    }

    /// Share of residents with piped water.
    pub fn water_served(&self) -> f32 {
        let (mut served, mut all) = (0.0f32, 0.0f32);
        for t in &self.tiles {
            if let Some(b) = &t.building
                && b.kind.zone() == Zone::Res
            {
                served += b.occ as f32 * t.water.min(1.0);
                all += b.occ as f32;
            }
        }
        if all > 0.0 { served / all } else { 0.0 }
    }
}
