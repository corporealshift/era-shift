//! Water, sewers, floods and levees: the tile game's water.rs, sewers.rs
//! and floods.rs on the free world.
//!
//! Until the town builds a waterworks every home draws from a yard well,
//! fouled by floods, privies and mill waste; typhoid and cholera follow.
//! A waterworks pipes water along the roads (mains run under every road)
//! to plots it reaches within its length of main and can push water up
//! to; its technology (1885 pumping station, 1900 sand filters, 1915
//! chlorination) decides how far, how high and how clean. Sewers are laid
//! along road stretches; a network runs out at its lowest point by the
//! water, or into a sewage works (1915), and what it carries fouls the
//! water downstream (rivers flow east) or about a lake. Each April the
//! river may rise over the low ground near it, unless a levee stands
//! between; old timber bridges go with the flood, or rot.

use crate::game::Game;
use crate::geom::*;
use crate::ground::{line_distance, poly_distance};
use crate::net::{price_index, Bed, Way};
use crate::plots::{BKind, Zone};
use crate::route::Spot;
use crate::services::Service;

pub const WATER_TECH_YEARS: [i32; 4] = [1885, 1900, 1915, 1950];
/// The best of them.
pub const WATER_TOP: u8 = 3;
pub const WATER_TECH_NAMES: [&str; 4] = ["Pumping station and reservoir", "Sand filters and water tower", "Filtration and chlorination plant", "Electric booster pumps and high-pressure mains"];
/// Share of the waterborne risk the supply removes, by technology.
pub const WATER_QUALITY: [f32; 4] = [0.5, 0.8, 0.95, 0.97];
/// How high above the works' ground it can push water.
pub const WATER_HEAD: [f32; 4] = [0.7, 1.3, 1.7, 2.4];
/// Length of main (units along the roads) from the works.
pub const WATER_REACH: [f32; 4] = [10.0, 14.0, 18.0, 22.0];
/// People one fully staffed works can supply.
pub const WATER_CAPACITY: [f32; 4] = [2000.0, 3500.0, 6000.0, 12000.0];
pub const WATER_UPKEEP_EXTRA: [f64; 4] = [0.0, 8.0, 16.0, 26.0];
/// Months wells (and an open reservoir) stay foul after a flood.
pub const FOUL_WEEKS: u8 = crate::calendar::weeks_in(6) as u8;
/// Floodwater lies through April and May, gone when June comes.
pub const FLOOD_WEEKS: u8 = (crate::calendar::week_of_month(5) - crate::calendar::week_of_month(3)) as u8;
/// The part of the epidemic risk clean water can't remove.
pub const NOT_WATERBORNE: f32 = 0.35;

pub const SEWER_COST: f64 = 30.0;
pub const SEWER_UPKEEP: f64 = 0.15;
pub const SEWAGE_WORKS_YEAR: i32 = 1915;
/// People a fully staffed sewage works treats.
pub const SEWAGE_CAPACITY: f32 = 5000.0;
/// Share of treated sewage still reaching the water.
pub const TREATED_LEFT: f32 = 0.12;
/// Sewage (in people) that fouls an intake completely.
pub const SEWAGE_FOUL: f32 = 1500.0;
/// Units downstream for sewage in a river to halve.
pub const RIVER_HALF: f32 = 24.0;
/// Deep wells supply less than a river or lake.
pub const WELLS_CAPACITY: f32 = 0.65;
/// Share of the intake's sewage that gets through, by technology.
pub const INTAKE_PASS: [f32; 4] = [1.0, 0.5, 0.12, 0.08];
/// Sewers take the privies from beside the well, and ease crowding.
pub const SEWERED_WELL: f32 = 0.55;
pub const SEWERED_CROWD: f32 = 0.4;

/// Land lower than this above the water floods in an ordinary spring,
/// this far from the river.
pub const FLOOD_H: f32 = 0.35;
pub const FLOOD_REACH: f32 = 3.0;
pub const FLOOD_CHANCE: f32 = 0.3;
pub const LEVEE_COST: f64 = 60.0;
pub const LEVEE_UPKEEP: f64 = 0.3;
pub const FLOODPLAIN_PENALTY: f32 = 0.08;
pub const TIMBER_LIFE_YEARS: i32 = 30;

/// A body of water: the sea, a river, a lake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Sea,
    River(usize),
    Lake(usize),
}

/// Sewage reaching the water at a point, in people.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discharge {
    pub at: P,
    pub body: Body,
    pub people: f32,
    pub treated: bool,
}

/// The town's water works and records (saved with the game).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Utilities {
    /// Earthen levees: straight banks between two points.
    pub levees: Vec<[P; 2]>,
    pub floods_total: u32,
    pub flood_damage_total: u32,
    pub epidemics_total: u32,
    pub epidemics_water: u32,
    pub sewage_warned: bool,
    #[serde(skip)]
    pub discharges: Vec<Discharge>,
    /// The floodwater lying now, if the river is up (for drawing it: the
    /// rules go by each plot's own `flooded`).
    pub flood: Option<Floodwater>,
}

/// Floodwater over the low ground by a river: one level all over, out
/// to the flood's reach from the river, kept out by levees.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Floodwater {
    /// How high it stands (above the water line, as the ground's heights).
    pub level: f32,
    /// How far from a river's banks it reaches.
    pub reach: f32,
    /// How many more weeks it lies (as plots' `flooded`).
    #[serde(alias = "months")]
    pub weeks: u8,
}

/// The nearest water within r of p: which body, and the nearest point of
/// it (roughly: p moved to the water's edge).
pub fn body_near(g: &Game, p: P, r: f32) -> Option<(Body, P)> {
    let w = &g.map.water;
    let mut best: Option<(f32, Body)> = None;
    let mut take = |d: f32, b: Body| {
        if d <= r && best.is_none_or(|x| d < x.0) {
            best = Some((d, b));
        }
    };
    if w.sea.len() >= 3 {
        take(w.sea_distance(p), Body::Sea);
    }
    for (k, rv) in w.rivers.iter().enumerate() {
        take(line_distance(&rv.line, p) - rv.width * 0.5, Body::River(k));
    }
    for (k, l) in w.lakes.iter().enumerate() {
        take(poly_distance(l, p), Body::Lake(k));
    }
    let (_, b) = best?;
    let at = match b {
        Body::River(k) => nearest_on_line(&w.rivers[k].line, p).0,
        _ => p,
    };
    Some((b, at))
}

/// The nearest point on a polyline to p, and how far along it (arc
/// length) that is.
pub fn nearest_on_line(line: &[P], p: P) -> (P, f32) {
    let (mut best, mut at, mut arc, mut acc) = (f32::MAX, p, 0.0, 0.0);
    for w in line.windows(2) {
        let d = sub(w[1], w[0]);
        let l2 = dot(d, d).max(1e-9);
        let t = (dot(sub(p, w[0]), d) / l2).clamp(0.0, 1.0);
        let q = add(w[0], mul(d, t));
        let e = dist(p, q);
        if e < best {
            (best, at, arc) = (e, q, acc + t * l2.sqrt());
        }
        acc += l2.sqrt();
    }
    (at, arc)
}

/// Where a waterworks draws: a river or lake beside it, or deep wells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intake {
    Fresh(Body, P),
    DeepWells,
}

fn segments_cross(a: P, b: P, c: P, d: P) -> bool {
    let o = |p: P, q: P, r: P| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

impl Game {
    /// The technology a works built now gets.
    pub fn water_tech(&self) -> u8 {
        WATER_TECH_YEARS.iter().rposition(|&y| self.year() >= y).unwrap_or(0) as u8
    }

    pub fn intake(&self, k: usize) -> Intake {
        let c = self.services[k].centre();
        match body_near(self, c, 2.0) {
            Some((b, at)) if b != Body::Sea => Intake::Fresh(b, at),
            _ => Intake::DeepWells,
        }
    }

    /// Sewage (in people) reaching water drawn from `body` at `at`.
    pub fn sewage_at(&self, body: Body, at: P) -> f32 {
        if body == Body::Sea {
            return 0.0;
        }
        self.utilities
            .discharges
            .iter()
            .filter(|d| d.body == body)
            .map(|d| match body {
                Body::River(k) => {
                    // Only what comes from upstream, thinning as it goes.
                    let line = &self.map.water.rivers[k].line;
                    let (a, b) = (nearest_on_line(line, at).1, nearest_on_line(line, d.at).1);
                    if b > a { 0.0 } else { d.people * 0.5f32.powf((a - b) / RIVER_HALF) }
                }
                _ => d.people / (1.0 + dist(at, d.at) / 12.0),
            })
            .sum()
    }

    /// How fouled by sewage the water a works draws is (0 clean .. 1).
    pub fn intake_sewage(&self, k: usize) -> f32 {
        match self.intake(k) {
            Intake::Fresh(b, at) => (self.sewage_at(b, at) / SEWAGE_FOUL).min(1.0),
            Intake::DeepWells => 0.0,
        }
    }

    /// Lay a sewer along the road stretch at p: (segment, cost) or why not.
    pub fn plan_sewer(&self, p: P) -> Result<(usize, f64), String> {
        let s = self.tram_seg_at(p).ok_or("Sewers run under a road")?;
        if !self.owns(eval(&self.net.bez(s), 0.5)) {
            return Err("The town doesn't own that land".into());
        }
        if self.net.segs[s].sewer {
            return Err("There's a sewer under this stretch".into());
        }
        let cost = (length(&self.net.bez(s)) as f64 * SEWER_COST * price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok((s, cost))
    }

    pub fn lay_sewer(&mut self, p: P) -> Result<f64, String> {
        let (s, cost) = self.plan_sewer(p)?;
        self.net.segs[s].sewer = true;
        self.money -= cost;
        Ok(cost)
    }

    /// The road stretch at p, if a sewer runs under it.
    pub fn sewer_at(&self, p: P) -> Option<usize> {
        self.tram_seg_at(p).filter(|&s| self.net.segs[s].sewer)
    }

    /// Digging up the sewer under the stretch at p (nothing to pay and
    /// nothing back): the segment and the upkeep it saves a month, or why
    /// not.
    pub fn plan_dig_sewer(&self, p: P) -> Result<(usize, f64), String> {
        let s = self.sewer_at(p).ok_or("There's no sewer under this stretch")?;
        if !self.owns(eval(&self.net.bez(s), 0.5)) {
            return Err("The town doesn't own that land".into());
        }
        Ok((s, length(&self.net.bez(s)) as f64 * SEWER_UPKEEP))
    }

    pub fn dig_sewer(&mut self, p: P) -> Result<f64, String> {
        let (s, saved) = self.plan_dig_sewer(p)?;
        self.net.segs[s].sewer = false;
        Ok(saved)
    }

    /// A levee from a to b on dry land: its cost, or why not.
    pub fn plan_levee(&self, a: P, b: P) -> Result<f64, String> {
        let l = dist(a, b);
        if l < 0.5 {
            return Err("Drag it out along the bank".into());
        }
        if !self.owns(a) || !self.owns(b) {
            return Err("The town doesn't own that land".into());
        }
        if (0..=8).any(|k| self.map.wet(lerp(a, b, k as f32 / 8.0))) {
            return Err("Levees stand on the bank, not in the water".into());
        }
        let cost = (l as f64 * LEVEE_COST * price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    pub fn build_levee(&mut self, a: P, b: P) -> Result<f64, String> {
        let cost = self.plan_levee(a, b)?;
        self.utilities.levees.push([a, b]);
        self.money -= cost;
        Ok(cost)
    }

    /// Upgrade the waterworks k to the day's technology: the cost, or why
    /// not.
    pub fn plan_upgrade(&self, k: usize) -> Result<f64, String> {
        let s = &self.services[k];
        if s.kind != Service::Waterworks {
            return Err("Only a waterworks can be upgraded".into());
        }
        let t = self.water_tech();
        if s.tech >= t {
            return Err(format!("Already {}", WATER_TECH_NAMES[s.tech.min(WATER_TOP) as usize].to_lowercase()));
        }
        let cost = (crate::modern::refit_price(s.cost(), t - s.tech) * price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    pub fn upgrade_works(&mut self, k: usize) -> Result<f64, String> {
        let cost = self.plan_upgrade(k)?;
        self.services[k].tech = self.water_tech();
        self.money -= cost;
        Ok(cost)
    }

    /// Which segments carry each sewer network, which plots are on a
    /// working sewer, and where the sewage goes.
    pub(crate) fn compute_sewers(&mut self, spots: &[Option<Spot>], site_spots: &[Option<Spot>]) {
        self.utilities.discharges.clear();
        for p in self.plots.iter_mut() {
            p.st.sewered = false;
        }
        let net = &self.net;
        let ways = net.ways();
        let n = net.segs.len();
        let mut group = vec![usize::MAX; n];
        let mut groups = 0;
        for s0 in 0..n {
            if group[s0] != usize::MAX || !net.segs[s0].sewer {
                continue;
            }
            let mut stack = vec![s0];
            group[s0] = groups;
            while let Some(s) = stack.pop() {
                for node in [net.segs[s].a, net.segs[s].b] {
                    for t in ways.ends[node].iter().map(|e| e.seg) {
                        if group[t] == usize::MAX && net.segs[t].sewer {
                            group[t] = groups;
                            stack.push(t);
                        }
                    }
                }
            }
            groups += 1;
        }
        for k in 0..groups {
            let segs: Vec<usize> = (0..n).filter(|&s| group[s] == k).collect();
            let works: Vec<usize> = (0..self.services.len()).filter(|&j| self.services[j].kind == Service::SewageWorks && self.services[j].staff > 0 && site_spots[j].is_some_and(|sp| group[sp.seg] == k)).collect();
            // Else it runs out at its lowest point by the water.
            let outfall = segs
                .iter()
                .flat_map(|&s| [self.net.segs[s].a, self.net.segs[s].b])
                .map(|nd| self.net.nodes[nd].p)
                .filter_map(|p| body_near(self, p, 1.5).map(|b| (p, b)))
                .min_by(|a, b| self.map.height(a.0).total_cmp(&self.map.height(b.0)));
            if works.is_empty() && outfall.is_none() {
                continue;
            }
            let mut people = 0.0;
            for j in 0..self.plots.len() {
                if spots[j].is_some_and(|sp| group[sp.seg] == k)
                    && let Some(b) = self.plots[j].building
                {
                    self.plots[j].st.sewered = true;
                    people += if b.zone() == Zone::Res { b.occ as f32 } else { b.occ as f32 * 0.4 };
                }
            }
            if works.is_empty() {
                let (_, (body, at)) = outfall.unwrap();
                self.utilities.discharges.push(Discharge { at, body, people, treated: false });
            }
            // Works on one system share what it brings by their room.
            let caps: Vec<f32> = works.iter().map(|&j| SEWAGE_CAPACITY * self.services[j].room() * self.services[j].staffing()).collect();
            let all: f32 = caps.iter().sum();
            for (&j, &cap) in works.iter().zip(&caps) {
                let share = people * cap / all.max(1.0);
                let left = share.min(cap) * TREATED_LEFT + (share - cap).max(0.0);
                if let Some((body, at)) = body_near(self, self.services[j].centre(), 3.0) {
                    self.utilities.discharges.push(Discharge { at, body, people: left, treated: true });
                }
            }
        }
    }

    /// Each staffed waterworks supplies the plots along its mains (within
    /// its length of main and below its head); hydrants help the fire
    /// brigade.
    pub(crate) fn compute_water(&mut self, spots: &[Option<Spot>], site_spots: &[Option<Spot>]) {
        for p in self.plots.iter_mut() {
            p.st.water = 0.0;
            p.st.water_q = 0.0;
            (p.st.served.known, p.st.served.pressure) = (true, 0.0);
        }
        let g = crate::route::Graph::new(&self.net, 1.0, false);
        // What each works can give the plots on its mains: how much of
        // what they want, how clean, and how much of a tall building's
        // height its pumps reach.
        let each: Vec<usize> = (0..self.services.len()).filter(|&w| self.services[w].kind == Service::Waterworks).collect();
        let works = crate::par::map(each.len(), 2, |i| {
            let w = each[i];
            let site = &self.services[w];
            let sp = site_spots[w]?;
            let staffing = (site.staff as f32 / site.staff_needed() as f32).min(1.0);
            if staffing <= 0.0 {
                return None;
            }
            let tech = site.tech.min(WATER_TOP) as usize;
            let top = self.map.height(site.centre()) + WATER_HEAD[tech];
            let quality = if site.fouled > 0 { [0.1, 0.5, 0.85, 0.9][tech] } else { WATER_QUALITY[tech] };
            let quality = quality * (1.0 - 0.9 * self.intake_sewage(w) * INTAKE_PASS[tech]);
            let capacity = WATER_CAPACITY[tech] * if self.intake(w) == Intake::DeepWells { WELLS_CAPACITY } else { 1.0 } * site.room();
            // Length of main along the roads (walking cost is by length).
            let mut seeds = Vec::new();
            crate::route::seeds_from(&g, sp, &[crate::route::WALK], &mut seeds);
            let reach = WATER_REACH[tech] * site.further() * crate::route::WALK_MIN;
            let s = crate::route::Search::run(&g, &seeds, reach);
            let mut lots = Vec::new();
            for (k, p) in self.plots.iter().enumerate() {
                let Some(ps) = spots[k] else { continue };
                if p.building.is_none() {
                    continue;
                }
                let mut d = s.to_spot(&g, ps, crate::route::WALK).0;
                if ps.seg == sp.seg {
                    d = d.min((ps.f - sp.f).abs() * g.cost[sp.seg][crate::route::WALK]);
                }
                if d <= reach && self.map.height(p.centre) <= top {
                    lots.push(k);
                }
            }
            let load: f32 = lots.iter().filter_map(|&k| self.plots[k].building).map(|b| if b.zone() == Zone::Res { b.occ as f32 } else { b.occ as f32 * 0.4 }).sum();
            let eff = staffing * (capacity / load.max(1.0)).min(1.0);
            Some((eff, quality, crate::needs::behind_height(self.behind(w)), lots))
        });
        let mut works: Vec<(f32, f32, f32, Vec<usize>)> = works.into_iter().flatten().collect();
        // A plot draws on the cleanest first, and on the next for what it
        // still lacks: works side by side share a crowded downtown.
        works.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (eff, quality, height, lots) in works {
            for k in lots {
                let st = &mut self.plots[k].st;
                let more = eff.min(1.0 - st.water);
                if more > 0.0 {
                    st.water_q = (st.water_q * st.water + quality * more) / (st.water + more);
                    st.water += more;
                    st.served.pressure += height * more;
                }
            }
        }
        for p in self.plots.iter_mut() {
            p.st.fire = (p.st.fire * (1.0 + 0.3 * p.st.water)).min(1.0);
        }
    }

    /// How bad plot k's drinking water is: 1 for an ordinary yard well,
    /// more for a fouled or crowded one, little for treated mains water.
    pub fn water_risk(&self, k: usize, near2: &[(usize, f32)]) -> f32 {
        let st = &self.plots[k].st;
        let mut well = 1.0;
        if st.fouled > 0 {
            well *= 3.0;
        }
        let mills = near2.iter().filter(|&&(j, _)| self.plots[j].building.is_some_and(|b| !b.loft && matches!(b.kind, BKind::Mill | BKind::Factory))).count();
        if mills >= 2 {
            well *= 1.25;
        }
        if st.sewered {
            well *= SEWERED_WELL;
        }
        st.water * (1.0 - st.water_q) + (1.0 - st.water) * well
    }

    pub fn epidemic_risk(&self, k: usize, near2: &[(usize, f32)]) -> f32 {
        let p = &self.plots[k];
        let Some(b) = p.building else { return 0.0 };
        if b.abandoned || b.zone() != Zone::Res || b.occ == 0 {
            return 0.0;
        }
        let base = match b.kind {
            BKind::Tenement => 0.0010,
            BKind::Rowhouse => 0.00025,
            BKind::Apartment => 0.0002,
            _ => 0.00005,
        };
        let y = self.year_f();
        let medicine = if y < 1900.0 { 1.0 } else if y < crate::era::SHIFT_YEAR as f32 { 0.6 } else { 0.35 };
        let crowded = near2.iter().filter(|&&(j, _)| self.plots[j].building.is_some_and(|b| b.kind == BKind::Tenement && b.occupancy() > 0.8)).count() as f32;
        let crowd = if p.st.sewered { SEWERED_CROWD } else { 1.0 } * crowded;
        let water = NOT_WATERBORNE + (1.0 - NOT_WATERBORNE) * self.water_risk(k, near2);
        base * b.occupancy() * medicine * (1.0 + 0.25 * crowd) * (1.0 - 0.85 * p.st.health) * water
    }

    /// Typhoid, cholera, diphtheria, influenza: outbreaks kill or drive
    /// out residents within 3 units and leave a stigma for a year;
    /// hospitals contain them.
    pub(crate) fn epidemics(&mut self, rand: &mut dyn FnMut() -> f32) -> u32 {
        for p in self.plots.iter_mut() {
            p.st.sick = p.st.sick.saturating_sub(1);
        }
        let near2 = crate::hazards::Near::new(self, 2.0);
        let near3 = crate::hazards::Near::new(self, 3.0);
        // (An outbreak empties homes, so the chances round it are worked
        // out again.)
        let chance = crate::par::map(self.plots.len(), 512, |k| self.epidemic_risk(k, &near2.of(self, k)));
        let mut stale = vec![false; self.plots.len()];
        let mut n = 0;
        for k in 0..self.plots.len() {
            let p = if stale[k] { self.epidemic_risk(k, &near2.of(self, k)) } else { chance[k] };
            if p <= 0.0 || rand() >= p {
                continue;
            }
            n += 1;
            let mut lost = 0u32;
            for (j, d) in near3.of(self, k).into_iter().chain(std::iter::once((k, 0.0))) {
                stale[j] = true;
                for (i, _) in near2.of(self, j) {
                    stale[i] = true;
                }
                let health = self.plots[j].st.health;
                let pl = &mut self.plots[j];
                pl.st.sick = 12;
                if let Some(b) = pl.building.as_mut()
                    && b.zone() == Zone::Res
                {
                    let f = 0.3 * (1.0 - 0.8 * health) * (1.0 - d / 4.0);
                    let gone = (b.occ as f32 * f).round() as u16;
                    b.occ -= gone.min(b.occ);
                    lost += gone as u32;
                }
            }
            self.utilities.epidemics_total += 1;
            let wr = self.water_risk(k, &near2.of(self, k));
            let waterborne = wr * (1.0 - NOT_WATERBORNE) > NOT_WATERBORNE * 0.9;
            let name = if waterborne {
                ["Typhoid", "Cholera"][k % 2]
            } else if self.year() < 1918 {
                "Diphtheria"
            } else {
                "Influenza"
            };
            self.utilities.epidemics_water += waterborne as u32;
            let st = &self.plots[k].st;
            let bad_intake = self.utilities.discharges.iter().any(|d| !d.treated) && (0..self.services.len()).any(|w| self.services[w].kind == Service::Waterworks && self.intake_sewage(w) > 0.15);
            let hint = if waterborne && st.fouled > 0 {
                " Floodwater fouled the wells. A waterworks would pipe clean water in."
            } else if waterborne && st.water < 0.3 {
                " The wells are to blame: a waterworks would pipe clean water in."
            } else if waterborne && bad_intake {
                " The waterworks is drawing sewage from upstream: run the sewer out downstream of its intake, or treat the sewage."
            } else if waterborne {
                " The town's water is unsafe: upgrade the waterworks when filtration comes."
            } else if st.health < 0.2 {
                " A hospital would contain the next one."
            } else {
                ""
            };
            let at = self.place_name(self.plots[k].centre);
            self.say(&format!("{name} outbreak near {at}: {lost} residents died or fled.{hint}"));
        }
        n
    }

    /// Which plots a flood of this reach and rise covers: low ground near
    /// the river, unless a levee stands between it and the water.
    pub fn floodplain(&self, reach: f32, rise: f32) -> Vec<bool> {
        let rivers = &self.map.water.rivers;
        let boxes: Vec<([f32; 2], [f32; 2], f32)> = rivers
            .iter()
            .map(|rv| {
                let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                for q in &rv.line {
                    lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                    hi = [hi[0].max(q[0]), hi[1].max(q[1])];
                }
                (lo, hi, rv.width * 0.5 + reach)
            })
            .collect();
        self.plots
            .iter()
            .map(|p| {
                if self.map.height(p.centre) >= FLOOD_H + rise {
                    return false;
                }
                rivers.iter().zip(&boxes).any(|(rv, &(lo, hi, pad))| {
                    if p.centre[0] < lo[0] - pad || p.centre[0] > hi[0] + pad || p.centre[1] < lo[1] - pad || p.centre[1] > hi[1] + pad {
                        return false;
                    }
                    let d = line_distance(&rv.line, p.centre) - rv.width * 0.5;
                    if d <= 0.0 || d > reach {
                        return false;
                    }
                    if self.utilities.levees.is_empty() {
                        return true;
                    }
                    let (at, _) = nearest_on_line(&rv.line, p.centre);
                    !self.utilities.levees.iter().any(|l| segments_cross(p.centre, at, l[0], l[1]))
                })
            })
            .collect()
    }

    /// The floodwater lying now. A game saved before floods recorded it
    /// has only its flooded plots to go by: a flood that reached land
    /// above the ordinary flood line was a great one.
    pub fn floodwater(&self) -> Option<Floodwater> {
        if self.utilities.flood.is_some() {
            return self.utilities.flood;
        }
        let wet: Vec<&crate::plots::Plot> = self.plots.iter().filter(|p| p.st.flooded > 0).collect();
        let weeks = wet.iter().map(|p| p.st.flooded).max()?;
        let great = wet.iter().any(|p| self.map.height(p.centre) >= FLOOD_H);
        Some(if great { Floodwater { level: FLOOD_H + 0.25, reach: FLOOD_REACH + 2.0, weeks } } else { Floodwater { level: FLOOD_H, reach: FLOOD_REACH, weeks } })
    }

    /// Whether floodwater reaches `p`, whatever the ground's height there:
    /// within its reach of a river's banks (or in the river), and not cut
    /// off from it by a levee (as `floodplain` judges plots).
    pub fn flood_reaches(&self, fw: &Floodwater, p: P) -> bool {
        self.map.water.rivers.iter().any(|rv| {
            let pad = rv.width * 0.5 + fw.reach;
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for q in &rv.line {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
            if p[0] < lo[0] - pad || p[0] > hi[0] + pad || p[1] < lo[1] - pad || p[1] > hi[1] + pad {
                return false;
            }
            if line_distance(&rv.line, p) - rv.width * 0.5 > fw.reach {
                return false;
            }
            if self.utilities.levees.is_empty() {
                return true;
            }
            let (at, _) = nearest_on_line(&rv.line, p);
            !self.utilities.levees.iter().any(|l| segments_cross(p, at, l[0], l[1]))
        })
    }

    /// Each April the river may rise.
    pub(crate) fn floods(&mut self, rand: &mut dyn FnMut() -> f32) {
        for p in self.plots.iter_mut() {
            p.st.flooded = p.st.flooded.saturating_sub(1);
        }
        if let Some(f) = self.utilities.flood.as_mut() {
            f.weeks = f.weeks.saturating_sub(1);
            if f.weeks == 0 {
                self.utilities.flood = None;
            }
        }
        if self.month_begins() != Some(3) || self.map.water.rivers.is_empty() || self.year() < crate::game::START_YEAR + 2 {
            return;
        }
        if rand() >= FLOOD_CHANCE {
            return;
        }
        let severe = rand() < 0.3;
        self.flood_now(severe, rand);
    }

    /// The river rises now: floodwater lies a couple of months, damages
    /// buildings and drives residents out, fouls the wells and a works it
    /// reaches, and can carry off an old timber bridge.
    pub fn flood_now(&mut self, severe: bool, rand: &mut dyn FnMut() -> f32) {
        let (reach, rise) = if severe { (FLOOD_REACH + 2.0, 0.25) } else { (FLOOD_REACH, 0.0) };
        let plain = self.floodplain(reach, rise);
        self.utilities.flood = Some(Floodwater { level: FLOOD_H + rise, reach, weeks: FLOOD_WEEKS });
        let wet: Vec<P> = (0..self.plots.len()).filter(|&k| plain[k]).map(|k| self.plots[k].centre).collect();
        let near1 = crate::hazards::neighbours(self, 1.2);
        let (mut damaged, mut displaced) = (0u32, 0u32);
        for k in 0..self.plots.len() {
            if !plain[k] {
                continue;
            }
            for &(j, _) in &near1[k] {
                let f = &mut self.plots[j].st.fouled;
                *f = (*f).max(FOUL_WEEKS - FLOOD_WEEKS);
            }
            let p = &mut self.plots[k];
            p.st.fouled = FOUL_WEEKS;
            p.st.flooded = FLOOD_WEEKS;
            if p.building.is_some_and(|b| b.kind == BKind::Farmstead) {
                p.st.crop_lost = true;
            }
            if let Some(b) = p.building.as_mut() {
                b.condition = (b.condition - if severe { 0.3 } else { 0.18 }).max(0.0);
                let out = (b.occ as f32 * if severe { 0.35 } else { 0.2 }).round() as u16;
                b.occ -= out.min(b.occ);
                displaced += out as u32;
                damaged += 1;
            }
        }
        // A park takes the water and is none the worse for it.
        for s in self.services.iter_mut().filter(|s| s.kind != Service::Park) {
            if wet.iter().any(|&q| dist(q, s.centre()) < 1.5) {
                s.fouled = FOUL_WEEKS;
            }
        }
        // Old timber over the river goes with the ice and the current.
        let year = self.year();
        let lost: Vec<P> = (0..self.net.segs.len())
            .filter(|&s| self.timber_bridge(s) && year - self.net.segs[s].built > TIMBER_LIFE_YEARS * 3 / 5)
            .filter(|_| rand() < if severe { 0.6 } else { 0.25 })
            .map(|s| eval(&self.net.bez(s), 0.5))
            .collect();
        for &p in &lost {
            self.wash_out(p);
        }
        self.utilities.floods_total += 1;
        self.utilities.flood_damage_total += damaged;
        let mut msg = format!("{} spring flood: the river came up over the low ground. {damaged} building(s) damaged, {displaced} residents flooded out.", if severe { "A great" } else { "A" });
        if !lost.is_empty() {
            msg += &format!(" The flood carried off {} old timber bridge(s).", lost.len());
        }
        if self.utilities.floods_total == 1 {
            msg += " Levees along the bank, or building on higher ground, keep the water out.";
        }
        self.say(&msg);
    }

    /// A timber bridge or trestle: built before iron came in, over water
    /// or on a deck.
    pub fn timber_bridge(&self, s: usize) -> bool {
        let sg = &self.net.segs[s];
        sg.built < 1900 && sg.way != Way::Rail && self.net.profile(&self.map, s).iter().any(|q| q.bed != Bed::Ground)
    }

    /// The way at p falls in (a span washed out or rotten).
    fn wash_out(&mut self, p: P) {
        if let Some((s, ..)) = self.net.nearest_on(p, 0.5, |_| true) {
            self.net.remove_seg(s);
            self.refresh_plots();
        }
    }

    /// Each July: timber trestles past their life may be closed as unsafe.
    pub(crate) fn bridges_age(&mut self, rand: &mut dyn FnMut() -> f32) {
        if self.month_begins() != Some(6) {
            return;
        }
        let year = self.year();
        let old: Vec<usize> = (0..self.net.segs.len()).filter(|&s| self.timber_bridge(s) && year - self.net.segs[s].built > TIMBER_LIFE_YEARS - 5).collect();
        let fell: Vec<P> = old.iter().filter(|&&s| year - self.net.segs[s].built > TIMBER_LIFE_YEARS && rand() < 0.35).map(|&s| eval(&self.net.bez(s), 0.5)).collect();
        if let Some(&p) = fell.first() {
            let at = self.place_name(p);
            for &q in &fell {
                self.wash_out(q);
            }
            self.say(&format!("A rotten timber trestle gave way at {at}. Build it again: iron or concrete lasts."));
        } else if let Some(&s) = old.first() {
            let at = self.place_name(eval(&self.net.bez(s), 0.5));
            self.say(&format!("The timber bridge at {at} is getting old; it will need rebuilding before long."));
        }
    }

    /// Weekly: foul water drains away; news of new water technology and
    /// of sewage reaching an intake.
    pub(crate) fn water_week(&mut self) {
        for p in self.plots.iter_mut() {
            p.st.fouled = p.st.fouled.saturating_sub(1);
        }
        for s in self.services.iter_mut() {
            s.fouled = s.fouled.saturating_sub(1);
        }
        let tech = self.water_tech();
        if self.new_year() && tech > 0 && self.year() == WATER_TECH_YEARS[tech as usize] {
            let behind = self.services.iter().any(|s| s.kind == Service::Waterworks && s.tech < tech);
            let what = match tech {
                1 => "Slow sand filters and iron water towers: cleaner water, pushed higher up the hills.",
                2 => "Chlorination: filtered, treated water all but ends typhoid.",
                _ => "Electric booster pumps and high-pressure mains: one works supplies twice the people, and reaches the top of the tallest towers.",
            };
            let hint = if behind { " Click your waterworks with the Waterworks tool to upgrade it." } else { "" };
            self.say(&format!("{}: {what}{hint}", WATER_TECH_YEARS[tech as usize]));
        }
        if !self.utilities.sewage_warned
            && let Some(w) = (0..self.services.len()).find(|&w| self.services[w].kind == Service::Waterworks && self.intake_sewage(w) > 0.15)
        {
            self.utilities.sewage_warned = true;
            let at = self.place_name(self.services[w].centre());
            let fix = if self.year() >= SEWAGE_WORKS_YEAR {
                "Run the sewers out below the intake, or treat the sewage at a sewage works."
            } else {
                "Run the sewers out downstream of the intake (rivers flow east), or sand filters and chlorine will help when they come."
            };
            self.say(&format!("The waterworks at {at} is drinking the town's sewage from upstream. {fix}"));
        }
    }

    /// Upkeep of sewers, levees and modern waterworks, reckoned a month.
    pub fn utilities_upkeep(&self) -> f64 {
        let sewers: f64 = self.net.segs.iter().enumerate().filter(|(_, s)| s.sewer).map(|(s, _)| length(&self.net.bez(s)) as f64 * SEWER_UPKEEP).sum();
        let levees: f64 = self.utilities.levees.iter().map(|l| dist(l[0], l[1]) as f64 * LEVEE_UPKEEP).sum();
        let works: f64 = self.services.iter().filter(|s| s.kind == Service::Waterworks).map(|s| WATER_UPKEEP_EXTRA[s.tech.min(WATER_TOP) as usize]).sum();
        sewers + levees + works
    }

    /// Share of residents with piped water, and on a working sewer.
    pub fn water_shares(&self) -> (f32, f32) {
        let (mut water, mut sewer, mut all) = (0.0f32, 0.0f32, 0.0f32);
        for p in &self.plots {
            if let Some(b) = p.building
                && b.zone() == Zone::Res
            {
                all += b.occ as f32;
                water += b.occ as f32 * p.st.water.min(1.0);
                sewer += b.occ as f32 * p.st.sewered as u8 as f32;
            }
        }
        if all > 0.0 { (water / all, sewer / all) } else { (0.0, 0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    fn river_game() -> Game {
        (1..40).map(Game::open).find(|g| !g.map.water.rivers.is_empty()).expect("a map with a river")
    }

    #[test]
    fn sewage_runs_downstream_in_a_river() {
        let mut g = river_game();
        let line = g.map.water.rivers[0].line.clone();
        let (a, b) = (line[40], line[80]);
        g.utilities.discharges.push(Discharge { at: a, body: Body::River(0), people: 1000.0, treated: false });
        assert!(g.sewage_at(Body::River(0), b) > 100.0, "downstream gets it");
        assert_eq!(g.sewage_at(Body::River(0), line[20]), 0.0, "upstream doesn't");
        assert!(g.sewage_at(Body::River(0), line[42]) > g.sewage_at(Body::River(0), b), "it thins");
    }

    #[test]
    fn a_waterworks_pipes_water_along_its_mains() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 40.0, y]), Way::Street, false);
        for k in 0..g.plots.len() {
            g.zone_plot(k, Some(Zone::Res));
        }
        let side = if g.service_at([x + 2.0, y + 1.2]).is_none() && crate::services::place(&g, Service::Waterworks, [x + 2.0, y + 1.2]).is_ok() { 1.2 } else { -1.2 };
        g.build_service(Service::Waterworks, [x + 2.0, y + side]).unwrap();
        for _ in 0..36 {
            g.week_tick();
        }
        let piped = |near: bool| g.plots.iter().filter(|p| p.building.is_some() && ((p.centre[0] - x) < 8.0) == near && (p.centre[0] - x > 20.0 || near)).map(|p| p.st.water).fold(0.0, f32::max);
        assert!(piped(true) > 0.3, "near the works: {}", piped(true));
        assert_eq!(piped(false), 0.0, "past the end of the main");
        let (water, _) = g.water_shares();
        assert!(water > 0.0 && water < 1.0);
    }

    #[test]
    fn a_sewer_can_be_dug_up_again() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 10.0, y]), Way::Street, false);
        let at = [x + 5.0, y];
        assert!(g.dig_sewer(at).is_err(), "nothing to dig up yet");
        let before = g.utilities_upkeep();
        g.lay_sewer(at).unwrap();
        assert!(g.sewer_at(at).is_some());
        assert!(g.utilities_upkeep() > before);
        let money = g.money;
        let saved = g.dig_sewer(at).unwrap();
        assert!(saved > 0.0);
        assert!(g.sewer_at(at).is_none());
        assert_eq!(g.money, money, "free to dig up, nothing back");
        assert!((g.utilities_upkeep() - before).abs() < 1e-9);
        // And it can be laid again.
        g.lay_sewer(at).unwrap();
    }

    #[test]
    fn a_levee_keeps_the_flood_off_the_low_ground() {
        let mut g = river_game();
        g.money = 1e7;
        // A street along the river a little off its bank.
        let rv = g.map.water.rivers[0].clone();
        let (p0, p1) = (rv.line[50], rv.line[60]);
        let d = norm(sub(p1, p0));
        let n = left(d);
        let off = rv.width * 0.5 + 2.4;
        let side = if !g.map.wet(add(lerp(p0, p1, 0.5), mul(n, off))) { 1.0 } else { -1.0 };
        let a = add(p0, mul(n, side * off));
        let b = add(p1, mul(n, side * off));
        g.build_way(&straight(a, b), Way::Street, false);
        let low: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].centre.iter().all(|v| v.is_finite())).collect();
        let before = g.floodplain(FLOOD_REACH + 2.0, 0.25);
        let n_before = low.iter().filter(|&&k| before[k]).count();
        if n_before == 0 {
            panic!("no low ground by the river"); // (the map has none here)
        }
        // The levee along the bank, between the street and the water.
        let lv = rv.width * 0.5 + 0.6;
        g.build_levee(add(p0, mul(n, side * lv)), add(p1, mul(n, side * lv))).unwrap();
        let after = g.floodplain(FLOOD_REACH + 2.0, 0.25);
        let n_after = low.iter().filter(|&&k| after[k]).count();
        assert!(n_after < n_before, "{n_after} vs {n_before}");
        // And a flood damages what it reaches.
        let mut r = 0.5f32;
        let mut rand = || {
            r = (r * 9.7).fract();
            r
        };
        g.flood_now(true, &mut rand);
        assert_eq!(g.utilities.floods_total, 1);
    }

    #[test]
    fn a_flood_fouls_the_services_it_reaches_but_not_a_park() {
        // A park takes the water: the use for the low ground.
        let mut g = river_game();
        g.money = 1e7;
        let rv = g.map.water.rivers[0].clone();
        let (p0, p1) = (rv.line[50], rv.line[60]);
        let n = left(norm(sub(p1, p0)));
        let off = rv.width * 0.5 + 2.4;
        let side = if !g.map.wet(add(lerp(p0, p1, 0.5), mul(n, off))) { 1.0 } else { -1.0 };
        g.build_way(&straight(add(p0, mul(n, side * off)), add(p1, mul(n, side * off))), Way::Street, false);
        let plain = g.floodplain(FLOOD_REACH + 2.0, 0.25);
        let low: Vec<P> = (0..g.plots.len()).filter(|&k| plain[k]).map(|k| g.plots[k].centre).collect();
        assert!(low.len() >= 4, "no low ground by the river");
        let mut built = Vec::new();
        for kind in [Service::Park, Service::Police] {
            if let Some(&q) = low.iter().find(|&&q| g.build_service(kind, q).is_ok()) {
                built.push((kind, q));
            }
        }
        assert_eq!(built.len(), 2, "{built:?}");
        let mut r = 0.5f32;
        let mut rand = || {
            r = (r * 9.7).fract();
            r
        };
        g.flood_now(true, &mut rand);
        let fouled = |kind| g.services.iter().find(|s| s.kind == kind).unwrap().fouled;
        assert!(fouled(Service::Police) > 0);
        assert_eq!(fouled(Service::Park), 0);
    }

    #[test]
    fn floodwater_lies_at_one_level_for_two_months_and_not_behind_a_levee() {
        // Kyle: floods should be one level for every building, and show
        // on streets and bare ground too: the water is the flood's, not
        // each plot's.
        let mut g = river_game();
        assert_eq!(g.floodwater(), None);
        let mut r = 0.5f32;
        let mut rand = || {
            r = (r * 9.7).fract();
            r
        };
        g.flood_now(false, &mut rand);
        let fw = g.floodwater().unwrap();
        assert_eq!((fw.level, fw.reach, fw.weeks), (FLOOD_H, FLOOD_REACH, FLOOD_WEEKS));
        // It reaches out from the river, past where any plot is.
        let rv = g.map.water.rivers[0].clone();
        let (p0, p1) = (rv.line[50], rv.line[60]);
        let n = left(norm(sub(p1, p0)));
        let near = add(p0, mul(n, rv.width * 0.5 + 1.0));
        let far = add(p0, mul(n, rv.width * 0.5 + FLOOD_REACH + 0.5));
        assert!(g.flood_reaches(&fw, near) && !g.flood_reaches(&fw, far));
        // A levee between it and the river keeps it off.
        g.money = 1e7;
        let lv = rv.width * 0.5 + 0.5;
        g.build_levee(sub(add(p0, mul(n, lv)), mul(norm(sub(p1, p0)), 2.0)), add(add(p0, mul(n, lv)), mul(norm(sub(p1, p0)), 2.0))).unwrap();
        assert!(!g.flood_reaches(&fw, near));
        // It lies through April and May, gone in June, with the plots'.
        // (Risen in April's first week, as floods do.)
        g.date_set(1890, 3);
        for _ in 1..FLOOD_WEEKS {
            g.week += 1;
            g.floods(&mut || 0.99);
        }
        assert_eq!(g.floodwater().map(|f| f.weeks), Some(1));
        assert_eq!(g.month_of_year(), 4, "still lying in the last week of May");
        g.week += 1;
        g.floods(&mut || 0.99);
        assert_eq!(g.floodwater(), None);
        assert_eq!(g.month_of_year(), 5);
        assert!(g.plots.iter().all(|p| p.st.flooded == 0));
    }

    #[test]
    fn a_game_saved_mid_flood_before_floods_were_recorded_still_shows_one() {
        let mut g = river_game();
        assert!(!g.plots.is_empty());
        let k = (0..g.plots.len()).min_by(|&a, &b| g.map.height(g.plots[a].centre).total_cmp(&g.map.height(g.plots[b].centre))).unwrap();
        g.plots[k].st.flooded = 1;
        assert_eq!(g.floodwater().map(|f| (f.level, f.weeks)), Some((if g.map.height(g.plots[k].centre) >= FLOOD_H { FLOOD_H + 0.25 } else { FLOOD_H }, 1)));
    }
}
