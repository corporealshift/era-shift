//! Crime and fires on the free world, as in the tile game (services.rs
//! update_crime, ignition, fires, fire_week, dispatch), with distances
//! between plot centres standing in for tile steps.

use crate::era;
use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::{BKind, Zone};
use crate::route::{self, Graph, Search, CAR};
use crate::services::Service;

/// The fire department forms once mills employ this many.
pub const FIRE_DEPT_JOBS: u32 = 150;
pub const SCHOOL_YEAR: f32 = 1900.0;

/// Plots near each other: for every plot with a building, the others
/// with buildings within `r` of its centre, and how far.
pub fn neighbours(g: &Game, r: f32) -> Vec<Vec<(usize, f32)>> {
    let near = Near::new(g, r);
    crate::par::map(g.plots.len(), 512, |k| near.of(g, k))
}

/// The fire stations' ways to everywhere they reach: by horse, and (from
/// 1915) by motor; each staffed station, where it sets out, and whether
/// it has motors.
struct Crews {
    horse: Graph,
    motor: Option<Graph>,
    ways: Vec<(usize, route::Spot, bool, Search)>,
}

/// The plots with buildings by where they stand, to find each one's
/// neighbours as they're wanted (`neighbours`, a plot at a time). It holds
/// while the same plots have buildings.
pub struct Near {
    r: f32,
    cell: f32,
    lo: (i32, i32),
    size: (usize, usize),
    /// Where each cell's plots start in `plots` (and the last ones end).
    from: Vec<u32>,
    plots: Vec<u32>,
}

impl Near {
    pub fn new(g: &Game, r: f32) -> Near {
        let cell = r.max(0.5);
        let key = |p: P| ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32);
        let built: Vec<(u32, (i32, i32))> = g.plots.iter().enumerate().filter(|(_, p)| p.building.is_some()).map(|(k, p)| (k as u32, key(p.centre))).collect();
        let lo = built.iter().fold((i32::MAX, i32::MAX), |l, b| (l.0.min(b.1 .0), l.1.min(b.1 .1)));
        let hi = built.iter().fold((i32::MIN, i32::MIN), |h, b| (h.0.max(b.1 .0), h.1.max(b.1 .1)));
        let size = if built.is_empty() { (0, 0) } else { ((hi.0 - lo.0) as usize + 1, (hi.1 - lo.1) as usize + 1) };
        // Counted, then each put in its place (in order within a cell).
        let at = |c: (i32, i32)| (c.0 - lo.0) as usize * size.1 + (c.1 - lo.1) as usize;
        let mut from = vec![0u32; size.0 * size.1 + 1];
        for &(_, c) in &built {
            from[at(c) + 1] += 1;
        }
        for i in 1..from.len() {
            from[i] += from[i - 1];
        }
        let mut next = from.clone();
        let mut plots = vec![0u32; built.len()];
        for &(k, c) in &built {
            let n = &mut next[at(c)];
            plots[*n as usize] = k;
            *n += 1;
        }
        Near { r, cell, lo, size, from, plots }
    }

    /// Plot k's neighbours with buildings, and how far (none if it has no
    /// building).
    pub fn of(&self, g: &Game, k: usize) -> Vec<(usize, f32)> {
        let mut out = Vec::new();
        let p = &g.plots[k];
        if p.building.is_none() {
            return out;
        }
        let (cx, cy) = ((p.centre[0] / self.cell).floor() as i32 - self.lo.0, (p.centre[1] / self.cell).floor() as i32 - self.lo.1);
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                if x < 0 || y < 0 || x as usize >= self.size.0 || y as usize >= self.size.1 {
                    continue;
                }
                let c = x as usize * self.size.1 + y as usize;
                for &j in &self.plots[self.from[c] as usize..self.from[c + 1] as usize] {
                    let j = j as usize;
                    let d = dist(p.centre, g.plots[j].centre);
                    if j != k && d <= self.r {
                        out.push((j, d));
                    }
                }
            }
        }
        out
    }
}

fn ignition_base(k: BKind) -> f32 {
    match k {
        BKind::Mill => 0.0007,
        BKind::Factory => 0.0005,
        BKind::Tenement => 0.0003,
        BKind::Shop => 0.0002,
        BKind::Rowhouse => 0.00015,
        BKind::Store => 0.00012,
        BKind::Detached => 0.00006,
        BKind::Farmstead => 0.00006,
        BKind::Cottage => 0.00007,
        BKind::Apartment => 0.00008, // fireproof concrete and steel
        BKind::Townhouse => 0.00008,
        BKind::Garden => 0.00006,
        BKind::Tower | BKind::Office => 0.00005, // sprinklers and fire stairs
    }
}

/// How readily a building catches from a neighbour (0..1).
fn combustible(k: BKind) -> f32 {
    match k {
        BKind::Rowhouse | BKind::Tenement => 1.0,
        BKind::Mill | BKind::Factory => 0.9,
        BKind::Shop | BKind::Store => 0.8,
        BKind::Detached => 0.3,
        BKind::Farmstead => 0.5,
        BKind::Cottage => 0.4,
        BKind::Apartment | BKind::Garden => 0.25,
        BKind::Townhouse => 0.35,
        BKind::Tower | BKind::Office => 0.15,
    }
}

/// Stoves and lamps burn hardest in winter.
pub fn winter_fire_factor(month: u32) -> f32 {
    const F: [f32; 12] = [1.5, 1.4, 1.1, 0.9, 0.8, 0.75, 0.75, 0.8, 0.9, 1.0, 1.2, 1.5];
    F[(month % 12) as usize] / 1.05
}

#[derive(Default)]
struct FireReport {
    ruined: u32,
    displaced: u32,
    /// (plot, saved?) for fires that ended this week.
    ended: Vec<(usize, bool)>,
}

impl Game {
    /// Why a service can't be built yet (None: it can).
    pub fn service_locked(&self, s: Service) -> Option<String> {
        match s {
            Service::Fire if !self.town.fire_unlocked => Some(format!("Fire stations come with industry ({FIRE_DEPT_JOBS} mill jobs) or after the first big fire")),
            Service::School if self.year() < SCHOOL_YEAR as i32 => Some(format!("Schools unlock in {}", SCHOOL_YEAR as i32)),
            Service::Hospital if self.year() < 1900 => Some("Hospitals unlock in 1900".into()),
            Service::Power if self.year() < crate::power::POWER_YEAR => Some(format!("Electric power comes in {}", crate::power::POWER_YEAR)),
            Service::Airport if self.year() < crate::air::AIRPORT_YEAR => Some(format!("Airports come in {}", crate::air::AIRPORT_YEAR)),
            Service::Airfield if self.year() < crate::air::AIRFIELD_YEAR => Some(format!("Airfields for light planes come in {}", crate::air::AIRFIELD_YEAR)),
            Service::SewageWorks if self.year() < crate::utilities::SEWAGE_WORKS_YEAR => Some(format!("Sewage works come in {}", crate::utilities::SEWAGE_WORKS_YEAR)),
            Service::Mall if self.year() < crate::malls::MALL_YEAR => Some(format!("Shopping malls arrive in {}", crate::malls::MALL_YEAR)),
            Service::Garage if self.year() < crate::needs::GARAGE_YEAR => Some(format!("Parking garages come in {}", crate::needs::GARAGE_YEAR)),
            Service::TownCentre => Some("Redevelop a dead mall to make a town centre (the Mall tool on it)".into()),
            s if s.is_landmark() => self.landmark_locked(s),
            Service::College if !self.town.college_unlocked => {
                use crate::services::{COLLEGE_MAX_CRIME, COLLEGE_WEEKS, COLLEGE_POP};
                let st = &self.town.stats;
                Some(format!(
                    "A benefactor endows a college once the town keeps {COLLEGE_POP}+ residents with crime under {:.0}% for {} (now {} residents, {:.0}% crime, {} of it so far)",
                    crate::calendar::months_text(COLLEGE_WEEKS),
                    COLLEGE_MAX_CRIME * 100.0,
                    st.pop,
                    st.crime * 100.0,
                    crate::calendar::months_text(self.town.college_streak)
                ))
            }
            _ => None,
        }
    }

    /// Crime is a stock per building that grows from pressure and is held
    /// down by policing. Pressure: idle residents, empty and neglected
    /// buildings, goods to steal, crowding, crime nearby (it spreads).
    /// Relief: occupied buildings watching the street, schools, parks,
    /// police. Then each plot's crime as felt around it.
    pub(crate) fn update_crime(&mut self) {
        let school_matters = ((self.year_f() - SCHOOL_YEAR) / 15.0).clamp(0.0, 1.0);
        let prev: Vec<f32> = self.plots.iter().map(|p| p.st.crime_level).collect();
        let near2 = Near::new(self, 2.0);
        let levels = crate::par::map(self.plots.len(), 512, |k| {
            let p = &self.plots[k];
            let Some(b) = p.building else { return prev[k] * 0.8 };
            let (mut w, mut c) = (0.0f32, 0.0f32);
            for (j, d) in near2.of(self, k) {
                let wt = 1.0 / d.max(1.0);
                w += wt;
                c += wt * prev[j];
            }
            let nearby = if w > 0.0 { c / w } else { 0.0 };
            let (vac, unemp, neglect, eyes) = if b.abandoned {
                (1.0, 0.0, 1.0, 0.0)
            } else {
                let occ = b.occupancy();
                let unemp = if b.zone() == Zone::Res && b.occ > 0 { 1.0 - p.st.employed as f32 / b.occ as f32 } else { 0.0 };
                (1.0 - occ, unemp, 1.0 - b.condition, occ)
            };
            let targets = match b.zone() {
                Zone::Com => 0.12,
                Zone::Ind => 0.05,
                Zone::Res | Zone::Farm => 0.0,
            };
            let crowding = if b.kind == BKind::Tenement { 0.06 } else { 0.0 };
            let pressure = 0.45 * unemp + 0.3 * vac * vac + 0.3 * neglect * neglect + targets + crowding + 0.4 * nearby
                - 0.12 * eyes
                - 0.12 * p.st.school * school_matters
                - 0.06 * p.st.park;
            let target = (pressure * (1.0 - 0.6 * p.st.police)).clamp(0.0, 1.0);
            prev[k] + 0.12 * (target - prev[k])
        });
        for (p, level) in self.plots.iter_mut().zip(levels) {
            p.st.crime_level = level;
        }
        // As felt: the neighbourhood's average within 3 (weighted to the
        // nearest), this plot's own included.
        let near3 = Near::new(self, 3.0);
        let felt = crate::par::map(self.plots.len(), 512, |k| {
            let own = self.plots[k].building.is_some().then_some(self.plots[k].st.crime_level);
            let (mut w, mut c) = (own.map_or(0.0, |_| 1.0), own.unwrap_or(0.0));
            for (j, d) in near3.of(self, k) {
                let wt = 1.0 / (1.0 + d.max(1.0));
                w += wt;
                c += wt * self.plots[j].st.crime_level;
            }
            if w > 0.0 { c / w } else { 0.0 }
        });
        for (p, crime) in self.plots.iter_mut().zip(felt) {
            p.st.crime = crime;
        }
    }

    /// Weekly chance of a fire starting in the building on plot k.
    fn ignition(&self, k: usize, near4: &[(usize, f32)]) -> f32 {
        let p = &self.plots[k];
        let Some(b) = p.building else { return 0.0 };
        if b.fire > 0 || b.ruin {
            return 0.0;
        }
        if b.abandoned {
            return 0.001 + 0.003 * p.st.crime_level; // vagrants and arson
        }
        let industry: f32 = near4.iter().filter_map(|&(j, _)| self.plots[j].building).filter(|bj| bj.zone() == Zone::Ind).map(|bj| bj.occ as f32).sum::<f32>()
            + if b.zone() == Zone::Ind { b.occ as f32 } else { 0.0 }
            // A steel works' furnaces endanger its neighbours.
            + self.services.iter().filter(|s| s.kind == Service::SteelWorks && dist(s.centre(), p.centre) <= 5.0).map(|s| s.staff as f32 * 1.5).sum::<f32>();
        ignition_base(b.kind) * (1.4 - b.condition) * (1.0 + industry / 120.0) + 0.001 * p.st.crime_level
    }

    /// Annual chance (0..1) of a fire on plot k.
    pub fn fire_risk(&self, k: usize) -> f32 {
        let monthly = self.ignition(k, &Near::new(self, 4.0).of(self, k));
        1.0 - (1.0 - monthly).powi(12)
    }

    /// The staffed fire station that reaches plot k soonest by road, and
    /// how many months its crew takes to get there (1 to 4).
    pub fn dispatch(&self, k: usize) -> Option<(u32, u8)> {
        self.dispatch_by(k, &self.crews())
    }

    /// Every staffed fire station's way to everywhere it reaches.
    fn crews(&self) -> Crews {
        // Horse-drawn pumpers until a station is refitted with motors
        // (1915 on).
        let horse = Graph::new(&self.net, route::HORSE_MIN, false);
        let motor = (self.year() >= era::SHIFT_YEAR).then(|| Graph::new(&self.net, route::CAR_MIN, false));
        let stations: Vec<usize> = (0..self.services.len()).filter(|&s| self.services[s].kind == Service::Fire && self.services[s].staff > 0).collect();
        let ways = crate::par::map(stations.len(), 2, |i| {
            let (s, site) = (stations[i], &self.services[stations[i]]);
            let sp = route::spot_near(&self.net, lerp(site.corners[0], site.corners[1], 0.5), 1.6)?;
            let by_motor = motor.is_some() && self.motorised(s);
            let g = motor.as_ref().filter(|_| by_motor).unwrap_or(&horse);
            let mut seeds = Vec::new();
            route::seeds_from(g, sp, &[CAR], &mut seeds);
            Some((s, sp, by_motor, Search::run(g, &seeds, site.reach())))
        });
        Crews { horse, motor, ways: ways.into_iter().flatten().collect() }
    }

    /// `dispatch`, by the crews' ways.
    fn dispatch_by(&self, k: usize, crews: &Crews) -> Option<(u32, u8)> {
        let reach = Service::Fire.reach();
        let p = &self.plots[k];
        let to = route::spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6)?;
        let mut best: Option<(u32, f32)> = None;
        for &(s, sp, by_motor, ref srch) in &crews.ways {
            let g = crews.motor.as_ref().filter(|_| by_motor).unwrap_or(&crews.horse);
            let mut t = srch.to_spot(g, to, CAR).0;
            if to.seg == sp.seg {
                t = t.min((to.f - sp.f).abs() * g.cost[sp.seg][CAR]);
            }
            if t <= reach && best.is_none_or(|(_, b)| t < b) {
                best = Some((s as u32, t));
            }
        }
        best.map(|(s, t)| (s, 1 + (t * 3.0 / reach).floor().min(3.0) as u8))
    }

    /// Plots with a building on fire.
    pub fn burning(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.plots.len()).filter(|&k| self.plots[k].building.is_some_and(|b| b.fire > 0))
    }

    /// Set the building on plot k alight (also for shots and tests).
    pub fn start_fire(&mut self, k: usize) {
        self.start_fire_by(k, &mut None);
    }

    /// `start_fire`, with the crews' ways if they've been worked out (and
    /// if not, they are now: the roads and stations stay as they are while
    /// a week's fires start).
    fn start_fire_by(&mut self, k: usize, crews: &mut Option<Crews>) {
        let ok = self.plots[k].building.is_some_and(|b| b.fire == 0 && !b.ruin);
        if !ok {
            return;
        }
        let crew = self.dispatch_by(k, crews.get_or_insert_with(|| self.crews()));
        let b = self.plots[k].building.as_mut().unwrap();
        b.fire = 1;
        b.crew = crew;
    }

    /// Whether fire on plot a can reach plot b at distance d, and how much
    /// less readily: next door, or across a narrow street (wide roads and
    /// the railway are firebreaks).
    fn fire_path(&self, a: usize, b: usize, d: f32) -> Option<f32> {
        let mid = lerp(self.plots[a].centre, self.plots[b].centre, 0.5);
        let way = self.net.nearest_on(mid, 1.0, |_| true).filter(|&(s, _, _, dd)| dd <= self.net.segs[s].way.half());
        match way {
            Some((s, ..)) => {
                let w = self.net.segs[s].way;
                (matches!(w, Way::Lane | Way::Street) && !self.net.raised(s) && d <= 2.6).then_some(0.25)
            }
            None => (d <= 1.6).then_some(1.0),
        }
    }

    /// One month of every fire in town: the people inside flee, the fire
    /// does its damage and may spread, the crews may put it out.
    fn fire_week(&mut self, rng: &mut impl FnMut() -> f32, crews: &mut Option<Crews>) -> FireReport {
        let mut r = FireReport::default();
        let burning: Vec<usize> = self.burning().collect();
        if burning.is_empty() {
            return r;
        }
        let near = Near::new(self, 2.6);
        let mut catch = Vec::new();
        for c in burning {
            // If a fire station was built or staffed after the fire began, dispatch a crew now!
            if self.plots[c].building.is_some_and(|b| b.crew.is_none()) {
                let crew = self.dispatch_by(c, crews.get_or_insert_with(|| self.crews()));
                if let Some(b) = self.plots[c].building.as_mut() {
                    b.crew = crew;
                }
            }
            let here = self.plots[c].st.fire;
            let b = self.plots[c].building.as_mut().unwrap();
            // The crew fights it once it has arrived; until then only volunteers.
            let arrived = b.crew.is_some_and(|(_, eta)| b.fire > eta);
            let cov = if arrived { here.max(0.55) } else { 0.0 };
            let kind = b.kind;
            if kind.zone() == Zone::Res && !b.abandoned {
                r.displaced += b.occ as u32;
            }
            b.occ = 0;
            b.abandoned = true;
            b.condition -= (0.18 + 0.14 * combustible(kind)) * (1.0 - 0.5 * cov);
            b.fire += 1;
            if b.condition <= 0.02 {
                b.condition = 0.0;
                b.fire = 0;
                b.ruin = true;
                b.level = 1;
                b.cap = b.level_cap();
                self.plots[c].st.burn = 24;
                self.plots[c].st.employed = 0;
                r.ruined += 1;
                r.ended.push((c, false));
            }
            for (j, d) in near.of(self, c) {
                let Some(bj) = self.plots[j].building else { continue };
                if bj.fire > 0 || bj.ruin {
                    continue;
                }
                let Some(f) = self.fire_path(c, j, d) else { continue };
                let mut p = 0.2 * combustible(kind).max(0.5) * combustible(bj.kind) * (1.4 - bj.condition) * f;
                if arrived {
                    p *= 1.0 - 0.85 * self.plots[j].st.fire; // the crew wets down the neighbours
                }
                if rng() < p {
                    catch.push(j);
                }
            }
            let roll = rng();
            let b = self.plots[c].building.as_mut().unwrap();
            if !b.ruin && roll < 0.22 + 0.7 * cov {
                b.fire = 0;
                b.abandoned = b.condition < 0.08;
                self.plots[c].st.burn = 12;
                r.ended.push((c, true));
            }
        }
        for j in catch {
            self.start_fire_by(j, crews);
        }
        r
    }

    /// Fires, month by month: the department forms with industry, old
    /// ruins are cleared, fires burn on, and new ones break out.
    pub(crate) fn fires(&mut self, st: &mut crate::sim::Stats, rng: &mut impl FnMut() -> f32) {
        let ind_jobs: u32 = self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Ind).map(|b| b.occ as u32).sum();
        if !self.town.fire_unlocked && ind_jobs >= FIRE_DEPT_JOBS {
            self.town.fire_unlocked = true;
            self.say("Industry brings fire risk: mills and crowded tenements burn. Fire stations are now available.");
        }
        for p in self.plots.iter_mut() {
            if p.st.burn == 1 && p.building.is_some_and(|b| b.ruin) {
                p.building = None;
            }
            p.st.burn = p.st.burn.saturating_sub(1);
        }
        let mut crews = None;
        let report = self.fire_week(rng, &mut crews);
        st.burned += report.ruined;
        self.town.burned_total += report.ruined;
        for (k, saved) in report.ended {
            let at = self.place_name(self.plots[k].centre);
            self.say(&if saved { format!("The fire at {at} is out; the building is damaged but standing.") } else { format!("The building at {at} burned out.") });
        }
        self.town.housing_demand += report.displaced as f32;
        if !self.town.fire_unlocked && report.ruined >= 3 {
            self.town.fire_unlocked = true;
            self.say("After the blaze the council can fund fire stations.");
        }
        let season = winter_fire_factor(self.month_of_year());
        // (A fire breaking out changes nothing the others' chances go by.)
        let near4 = Near::new(self, 4.0);
        let chance = crate::par::map(self.plots.len(), 512, |k| self.ignition(k, &near4.of(self, k)) * season);
        for (k, p) in chance.into_iter().enumerate() {
            if p <= 0.0 || rng() >= p {
                continue;
            }
            st.fires += 1;
            self.town.fires_total += 1;
            let at = self.place_name(self.plots[k].centre);
            // Spotted early: neighbours with buckets put it out.
            if rng() < 0.3 {
                if let Some(b) = self.plots[k].building.as_mut() {
                    b.condition = (b.condition - 0.1).max(0.0);
                }
                self.plots[k].st.burn = self.plots[k].st.burn.max(4);
                self.say(&format!("A fire at {at} was put out in time."));
                continue;
            }
            let name = self.plots[k].building.map(|b| b.name()).unwrap_or("building");
            self.say(&format!("FIRE! A {} at {at} is burning.", name.to_lowercase()));
            self.start_fire_by(k, &mut crews);
        }
    }

    /// Start a fire on plot k and let it run its course without the early
    /// catch. Returns (buildings burned out, residents displaced).
    pub fn ignite(&mut self, k: usize, seed: u64) -> (u32, u32) {
        let mut s = seed;
        let mut rng = move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 40) as f32 / (1u64 << 24) as f32
        };
        self.start_fire(k);
        let (mut lost, mut displaced) = (0, 0);
        for _ in 0..60 {
            if self.burning().next().is_none() {
                break;
            }
            let r = self.fire_week(&mut rng, &mut None);
            lost += r.ruined;
            displaced += r.displaced;
        }
        (lost, displaced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::Building;

    /// A street of tenements on both sides (and, with `wide`, the far side
    /// across an avenue instead).
    fn row(way: Way) -> (Game, Vec<usize>, Vec<usize>) {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.year_set(1905);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 12.0, y]), way, false);
        let a = g.plot_at([x + 6.0, y + way.half() + 0.4]).or(g.plot_at([x + 6.0, y - way.half() - 0.4])).unwrap();
        let (st, side) = (g.plots[a].street, g.plots[a].left);
        let near: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].street == st && g.plots[k].left == side).collect();
        let far: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].street == st && g.plots[k].left != side).collect();
        for &k in near.iter().chain(&far) {
            let mut b = Building::new(BKind::Tenement, 0);
            b.occ = 30;
            b.condition = 0.5;
            g.plots[k].building = Some(b);
        }
        (g, near, far)
    }

    #[test]
    fn fires_spread_along_a_row_and_crews_hold_them() {
        // Without a fire station, over many tries a fire takes neighbours
        // with it; with one next door, far fewer.
        let mut lost_alone = 0;
        let mut lost_crewed = 0;
        for seed in 0..12 {
            let (mut g, near, _) = row(Way::Street);
            let mid = near[near.len() / 2];
            lost_alone += g.ignite(mid, seed).0;
            let (mut g, near, far) = row(Way::Street);
            g.town.fire_unlocked = true;
            let mid = near[near.len() / 2];
            // A station across the street, staffed, covering the row.
            let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
            let far_side = if g.plots[mid].centre[1] > y { y - 1.2 } else { y + 1.2 };
            for &k in &far {
                if dist(g.plots[k].centre, [x + 3.0, far_side]) < 2.0 {
                    g.plots[k].building = None;
                }
            }
            g.build_service(Service::Fire, [x + 3.0, far_side]).unwrap();
            g.services[0].staff = Service::Fire.staff();
            for p in g.plots.iter_mut() {
                p.st.fire = 0.9;
            }
            lost_crewed += g.ignite(mid, seed).0;
        }
        assert!(lost_alone > 12, "a row of tenements goes up together: {lost_alone}");
        assert!(lost_crewed * 2 < lost_alone, "{lost_crewed} vs {lost_alone}");
    }

    #[test]
    fn avenues_and_the_railway_are_firebreaks() {
        // Over many fires on one side, how many buildings across the way
        // burn out.
        let across = |way: Way| {
            (0..16)
                .map(|seed| {
                    let (mut g, near, far) = row(way);
                    g.ignite(near[near.len() / 2], seed);
                    far.iter().filter(|&&k| g.plots[k].building.unwrap().ruin).count()
                })
                .sum::<usize>()
        };
        assert_eq!(across(Way::Avenue), 0, "nothing burns across an avenue");
        assert!(across(Way::Street) > 0, "sparks cross a narrow street");
    }

    #[test]
    fn idle_and_empty_streets_breed_crime_that_police_hold_down() {
        let (mut g, near, far) = row(Way::Street);
        for &k in near.iter().chain(&far) {
            g.plots[k].st.employed = 0;
        }
        for _ in 0..24 {
            g.update_crime();
        }
        let bad = g.plots[near[2]].st.crime_level;
        assert!(bad > 0.3, "{bad}");
        for p in g.plots.iter_mut() {
            p.st.police = 1.0;
        }
        for _ in 0..24 {
            g.update_crime();
        }
        let held = g.plots[near[2]].st.crime_level;
        assert!(held < bad * 0.6, "{held} vs {bad}");
        assert!(g.plots[near[2]].st.crime > 0.0);
    }

    #[test]
    fn burned_out_ruins_are_cleared_after_two_years() {
        let (mut g, near, _) = row(Way::Street);
        let k = near[1];
        let mut b = g.plots[k].building.unwrap();
        b.ruin = true;
        b.abandoned = true;
        g.plots[k].building = Some(b);
        g.plots[k].st.burn = 24;
        let mut st = crate::sim::Stats::default();
        let mut r = || 0.99f32;
        for _ in 0..23 {
            g.fires(&mut st, &mut r);
        }
        assert!(g.plots[k].building.is_some());
        g.fires(&mut st, &mut r);
        assert!(g.plots[k].building.is_none());
    }
}
