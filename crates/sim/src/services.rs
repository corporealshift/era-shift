//! City services (police, fire, schools, college), the crime simulation and fires.
//!
//! Services are single-tile buildings that need a connected road and staff
//! (they are workplaces in the commute model). Their coverage is a response
//! time over the road network: horse-drawn before 1915, motorised after,
//! which is faster in free flow but slows down when streets jam.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::traffic::neighbors;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum SKind {
    Police,
    Fire,
    School,
    College,
    /// Harbour on the waterfront: freight, trade and an entrance to the town.
    Port,
    /// A small park: nicer streets, a little less crime.
    Park,
    /// Contains epidemics in crowded districts (from 1900).
    Hospital,
    /// Piped water along the streets: see `water`.
    Waterworks,
    /// Treats the sewage of the sewers beside it (from 1915): see `sewers`.
    SewageWorks,
    /// Stores and ships the farms' grain by the railway: see `farms`.
    GrainElevator,
    // Landmarks: these only arrive through special offers.
    SteelWorks,
    RailYard,
    Fairground,
    Asylum,
    /// A shopping mall (from 1956): see `malls`.
    Mall,
    /// What a dead mall becomes when redeveloped: homes over shops round a
    /// square.
    TownCentre,
}

impl SKind {
    /// Services the player can build.
    pub const ALL: [SKind; 10] = [SKind::Police, SKind::Fire, SKind::School, SKind::College, SKind::Port, SKind::Park, SKind::Hospital, SKind::Waterworks, SKind::SewageWorks, SKind::GrainElevator];

    /// Built only by accepting a special offer.
    pub fn landmark(self) -> bool {
        matches!(self, SKind::SteelWorks | SKind::RailYard | SKind::Fairground | SKind::Asylum)
    }

    /// Monthly income it brings the town (landmarks pay; services don't).
    pub fn income(self, staff: u16, fair_open: bool) -> f64 {
        match self {
            SKind::SteelWorks => staff as f64 * 0.3,
            SKind::RailYard => staff as f64 * 0.2,
            SKind::Asylum => 160.0,
            SKind::Fairground if fair_open => 450.0,
            _ => 0.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SKind::Police => "Police station",
            SKind::Fire => "Fire station",
            SKind::School => "School",
            SKind::College => "College",
            SKind::Port => "Port",
            SKind::Park => "Park",
            SKind::Hospital => "Hospital",
            SKind::Waterworks => "Waterworks",
            SKind::SewageWorks => "Sewage works",
            SKind::GrainElevator => "Grain elevator",
            SKind::SteelWorks => "Steel works",
            SKind::RailYard => "Rail yard",
            SKind::Fairground => "Fairground",
            SKind::Asylum => "State asylum",
            SKind::Mall => "Shopping mall",
            SKind::TownCentre => "Town centre",
        }
    }
    pub fn build_cost(self) -> f64 {
        match self {
            SKind::Police => 600.0,
            SKind::Fire => 900.0,
            SKind::School => 700.0,
            SKind::College => 3500.0,
            SKind::Port => 1500.0,
            SKind::Park => 250.0,
            SKind::Hospital => 2200.0,
            SKind::Waterworks => 1600.0,
            SKind::SewageWorks => 1800.0,
            SKind::GrainElevator => 1100.0,
            SKind::Mall => 6000.0,
            SKind::TownCentre => malls::REDEVELOP_COST,
            _ => 0.0,
        }
    }
    pub fn upkeep(self) -> f64 {
        match self {
            SKind::Police => 18.0,
            SKind::Fire => 22.0,
            SKind::School => 16.0,
            SKind::College => 50.0,
            SKind::Port => 15.0,
            SKind::Park => 4.0,
            SKind::Hospital => 35.0,
            SKind::Waterworks => 20.0,
            SKind::SewageWorks => 18.0,
            SKind::GrainElevator => 6.0,
            SKind::Mall => 30.0,
            SKind::TownCentre => 20.0,
            _ => 0.0,
        }
    }
    /// Staff it needs; a service works in proportion to the staff it gets.
    pub fn staff(self) -> u16 {
        match self {
            SKind::Police => 8,
            SKind::Fire => 12,
            SKind::School => 10,
            SKind::College => 40,
            SKind::Port => 20,
            SKind::Park => 2,
            SKind::Hospital => 25,
            SKind::Waterworks => 10,
            SKind::SewageWorks => 8,
            SKind::GrainElevator => 4,
            SKind::SteelWorks => 160,
            SKind::RailYard => 60,
            SKind::Fairground => 30,
            SKind::Asylum => 50,
            SKind::Mall => 80,
            SKind::TownCentre => 40,
        }
    }
    /// Response / catchment time in minutes over the road network.
    pub fn reach(self) -> f32 {
        match self {
            SKind::Police => 8.0,
            SKind::Fire => 6.0,
            SKind::School => 10.0,
            SKind::Hospital => 12.0,
            _ => 0.0,
        }
    }
}

/// Dockworkers a port needs before it handles freight.
pub const PORT_MIN_STAFF: u16 = 5;

/// Year hospitals can be built.
pub const HOSPITAL_YEAR: i32 = 1900;
/// Residents one fully staffed hospital can look after.
pub const HOSPITAL_CAPACITY: f32 = 1500.0;

/// Minutes per road tile for horse-drawn wagons and foot patrols.
pub const HORSE_MIN: f32 = 0.6;
/// People one fully staffed police station can look after.
pub const POLICE_CAPACITY: f32 = 1000.0;
/// Pupils one fully staffed school can teach (a fifth of residents are children).
pub const SCHOOL_CAPACITY: f32 = 300.0;
/// Year schools start to matter.
pub const SCHOOL_YEAR: i32 = 1900;
/// Industrial jobs at which the town forms a fire department.
pub const FIRE_DEPT_JOBS: u32 = 150;
/// College endowment: the town must keep this many residents...
pub const COLLEGE_POP: u32 = 500;
/// ...with resident crime below this...
pub const COLLEGE_MAX_CRIME: f32 = 0.06;
/// ...for this many consecutive months.
pub const COLLEGE_MONTHS: u32 = 24;
/// Radius (tiles) of a college's influence on desirability.
pub const COLLEGE_RADIUS: i32 = 7;

fn ignition_base(k: BKind) -> f32 {
    match k {
        BKind::Mill => 0.0007,
        BKind::Factory => 0.0005,
        BKind::Tenement => 0.0003,
        BKind::Shop => 0.0002,
        BKind::Rowhouse => 0.00015,
        BKind::Store => 0.00012,
        BKind::Detached => 0.00006,
        BKind::Apartment => 0.00008, // fireproof concrete and steel
        BKind::Farm => 0.00006,      // a barn fire now and then
        BKind::Cottage => 0.00007,
        BKind::Townhouse => 0.00008,
        BKind::Garden => 0.00006,
        BKind::Tower | BKind::Office => 0.00005, // sprinklers and fire stairs
    }
}


fn combustible(k: BKind) -> f32 {
    match k {
        BKind::Rowhouse | BKind::Tenement => 1.0,
        BKind::Mill | BKind::Factory => 0.9,
        BKind::Shop | BKind::Store => 0.8,
        BKind::Detached => 0.3,
        BKind::Apartment => 0.25,
        BKind::Farm => 0.5,
        BKind::Cottage => 0.4,
        BKind::Townhouse => 0.35,
        BKind::Garden => 0.25,
        BKind::Tower | BKind::Office => 0.15,
    }
}

impl World {
    /// Whether a service can be built yet, and if not, why.
    pub fn service_locked(&self, s: SKind) -> Option<String> {
        match s {
            SKind::Fire if !self.fire_unlocked => Some(format!(
                "Fire stations come with industry ({FIRE_DEPT_JOBS} mill jobs) or after the first big fire"
            )),
            SKind::School if self.year() < SCHOOL_YEAR => Some(format!("Schools unlock in {SCHOOL_YEAR}")),
            SKind::Hospital if self.year() < HOSPITAL_YEAR => Some(format!("Hospitals unlock in {HOSPITAL_YEAR}")),
            SKind::SewageWorks if self.year() < sewers::SEWAGE_WORKS_YEAR => Some(format!("Sewage works arrive in {}", sewers::SEWAGE_WORKS_YEAR)),
            SKind::Mall if self.year() < malls::MALL_YEAR => Some(format!("Shopping malls arrive in {}", malls::MALL_YEAR)),
            SKind::TownCentre => Some("Redevelop a dead mall to make a town centre (Mall tool on the mall)".into()),
            s if s.landmark() => Some("Landmarks only come through special offers".into()),
            SKind::College if !self.college_unlocked => Some(format!(
                "A benefactor endows a college once the town keeps {COLLEGE_POP}+ residents with crime under {:.0}% for {COLLEGE_MONTHS} months (now {} residents, {:.0}% crime, {}/{COLLEGE_MONTHS} months)",
                COLLEGE_MAX_CRIME * 100.0,
                self.stats.pop,
                self.stats.crime * 100.0,
                self.college_streak
            )),
            _ => None,
        }
    }

    /// Working ports on the network (freight and trade hubs). A port needs
    /// a few dockworkers before ships call.
    pub fn ports(&self) -> Vec<usize> {
        (0..N)
            .filter(|&i| {
                let t = &self.tiles[i];
                t.kind == Kind::Service(SKind::Port) && t.connected && t.staff >= PORT_MIN_STAFF
            })
            .collect()
    }

    /// Track the college endowment condition; called with each month's stats.
    pub(crate) fn college_progress(&mut self, st: &Stats) {
        if self.college_unlocked {
            return;
        }
        if st.pop >= COLLEGE_POP && st.crime < COLLEGE_MAX_CRIME {
            self.college_streak += 1;
        } else {
            self.college_streak = 0;
        }
        if self.college_streak >= COLLEGE_MONTHS {
            self.college_unlocked = true;
            self.say("A wealthy benefactor, impressed by this orderly, prosperous town, offers to endow a college. College unlocked (V).");
        }
    }

    /// How far the motor age has replaced horses for emergency services.
    fn motor_share(&self) -> f32 {
        ((self.year_f() - SHIFT_YEAR as f32) / 8.0).clamp(0.0, 1.0)
    }

    /// Road tiles reachable from a service within `limit` minutes.
    fn response(&self, src: usize, limit: f32) -> Vec<(usize, f32)> {
        // Only a modernised station turns out with motors.
        let m = if self.motorised(src) { self.motor_share() } else { 0.0 };
        // Horses labour up hills far more than engines do.
        let cost = |i: usize| (HORSE_MIN * (1.0 + 2.0 * self.grade(i).min(1.0)) * (1.0 - m) + self.net.car_cost[i] * m).min(3.0);
        let mut dist = vec![f32::INFINITY; N];
        let mut heap = BinaryHeap::new();
        for j in self.around(src) {
            if self.net.road[j] {
                dist[j] = 0.0;
                heap.push(Reverse((0u32, j as u32)));
            }
        }
        let mut out = Vec::new();
        while let Some(Reverse((c, i))) = heap.pop() {
            let i = i as usize;
            let d = c as f32 / 100.0;
            if d > dist[i] + 0.011 {
                continue;
            }
            out.push((i, dist[i]));
            for j in neighbors(i) {
                if self.net.road[j] {
                    let nd = dist[i] + cost(j);
                    if nd <= limit && nd < dist[j] {
                        dist[j] = nd;
                        heap.push(Reverse(((nd * 100.0) as u32, j as u32)));
                    }
                }
            }
        }
        out
    }

    /// Recompute police, fire, school and college coverage on every lot.
    pub(crate) fn compute_services(&mut self) {
        for t in self.tiles.iter_mut() {
            t.police = 0.0;
            t.fire_cov = 0.0;
            t.school = 0.0;
            t.college = 0.0;
            t.park = 0.0;
            t.health = 0.0;
            t.landmark = 0.0;
        }
        self.landmark_effects();
        let stations: Vec<(usize, SKind)> = (0..N)
            .filter_map(|i| match self.tiles[i].kind {
                Kind::Service(s) if self.tiles[i].connected => Some((i, s)),
                _ => None,
            })
            .collect();
        let funded = self.service_eff();
        for (i, s) in stations {
            let t = &self.tiles[i];
            let staffing = if t.eff_jobs > 0 { t.staff as f32 / t.eff_jobs as f32 } else { 0.0 };
            // A cut budget means fewer patrols, shorter hours, bigger classes.
            let staffing = if finance::budgeted(s) { staffing * funded } else { staffing };
            // A run-down station or school does less.
            let staffing = staffing * (1.0 - wear::WORN_SERVICE * t.wear);
            if staffing <= 0.0 {
                continue;
            }
            if s == SKind::Port || s == SKind::Waterworks || s.landmark() {
                continue;
            }
            if s == SKind::Park {
                for (j, d) in within(i, 3) {
                    let v = staffing * (1.0 - d as f32 / 4.0);
                    self.tiles[j].park = self.tiles[j].park.max(v);
                }
                continue;
            }
            if s == SKind::College {
                for (j, d) in within(i, COLLEGE_RADIUS) {
                    let v = staffing * (1.0 - d as f32 / (COLLEGE_RADIUS + 1) as f32);
                    self.tiles[j].college = self.tiles[j].college.max(v);
                }
                continue;
            }
            // Only the services that answer calls cover lots by response time.
            if s.reach() <= 0.0 {
                continue;
            }
            // School buses (the 1945 generation on) bring pupils from further.
            let limit = if s == SKind::School && self.tiles[i].tech >= 3 { s.reach() * 1.5 } else { s.reach() };
            let reached = self.response(i, limit);
            // Lots served by each reached road tile.
            let mut lots: Vec<(usize, f32)> = Vec::new();
            for &(r, tm) in &reached {
                for l in neighbors(r) {
                    if self.tiles[l].building.is_some() || matches!(self.tiles[l].kind, Kind::Lot(_)) {
                        lots.push((l, tm));
                    }
                }
            }
            let load: f32 = {
                let mut seen = std::collections::HashSet::new();
                lots.iter()
                    .filter(|(l, _)| seen.insert(*l))
                    .filter_map(|(l, _)| self.tiles[*l].building.as_ref())
                    .map(|b| match (s, b.kind.zone()) {
                        (SKind::School, Zone::Res) => b.occ as f32 * 0.2,
                        (SKind::School, _) => 0.0,
                    (SKind::Hospital, Zone::Res) => b.occ as f32,
                    (SKind::Hospital, _) => 0.0,
                        _ => b.occ as f32,
                    })
                    .sum()
            };
            let eff = staffing
                * modern::BEHIND_EFF[self.behind(i).min(2) as usize]
                * match s {
                    SKind::Police => (POLICE_CAPACITY / load.max(1.0)).min(1.0),
                    SKind::School => (SCHOOL_CAPACITY / load.max(1.0)).min(1.0),
                    SKind::Hospital => (HOSPITAL_CAPACITY / load.max(1.0)).min(1.0),
                    _ => 1.0,
                };
            for (l, tm) in lots {
                let v = eff * (1.0 - 0.5 * tm / limit);
                let t = &mut self.tiles[l];
                let slot = match s {
                    SKind::Police => &mut t.police,
                    SKind::Fire => &mut t.fire_cov,
                    SKind::Hospital => &mut t.health,
                    _ => &mut t.school,
                };
                *slot = slot.max(v);
            }
        }
    }

    /// Crime is a stock per building that grows from pressure and is held
    /// down by policing. Pressure: idle (unemployed) residents, empty and
    /// neglected buildings to hide in, goods to steal, crowding, and crime
    /// already nearby (it spreads). Relief: occupied buildings watching the
    /// street, schools keeping youths busy, police deterring.
    pub(crate) fn update_crime(&mut self) {
        let school_matters = ((self.year_f() - SCHOOL_YEAR as f32) / 15.0).clamp(0.0, 1.0);
        let prev: Vec<f32> = self.tiles.iter().map(|t| t.crime_level).collect();
        for i in 0..N {
            let t = &self.tiles[i];
            let Some(b) = &t.building else {
                self.tiles[i].crime_level = prev[i] * 0.8;
                continue;
            };
            let (mut w, mut c) = (0.0f32, 0.0f32);
            for (j, d) in within(i, 2) {
                if j != i && self.tiles[j].building.is_some() {
                    let wt = 1.0 / d as f32;
                    w += wt;
                    c += wt * prev[j];
                }
            }
            let nearby = if w > 0.0 { c / w } else { 0.0 };
            let (vac, unemp, neglect, eyes) = if b.abandoned {
                (1.0, 0.0, 1.0, 0.0)
            } else {
                let occ = b.occ as f32 / b.cap.max(1) as f32;
                let unemp = if b.kind.zone() == Zone::Res && b.occ > 0 {
                    1.0 - t.employed as f32 / b.occ as f32
                } else {
                    0.0
                };
                (1.0 - occ, unemp, 1.0 - b.condition, occ)
            };
            let targets = match b.kind.zone() {
                Zone::Com => 0.12,
                Zone::Ind => 0.05,
                Zone::Res | Zone::Farm => 0.0,
            };
            let crowding = if b.kind == BKind::Tenement { 0.06 } else { 0.0 };
            let pressure = 0.45 * unemp + 0.3 * vac * vac + 0.3 * neglect * neglect + targets + crowding
                + 0.4 * nearby
                - 0.12 * eyes
                - 0.12 * t.school * school_matters
                - 0.06 * t.park;
            let target = (pressure * (1.0 - 0.6 * t.police)).clamp(0.0, 1.0);
            self.tiles[i].crime_level = prev[i] + 0.12 * (target - prev[i]);
        }
    }

    /// Annual chance (0..1) of a fire starting in the building on tile `i`.
    pub fn fire_risk(&self, i: usize) -> f32 {
        let monthly = self.ignition(i);
        1.0 - (1.0 - monthly).powi(12)
    }

    fn ignition(&self, i: usize) -> f32 {
        let t = &self.tiles[i];
        let Some(b) = &t.building else { return 0.0 };
        if b.fire > 0 || b.ruin {
            return 0.0;
        }
        if b.abandoned {
            return 0.001 + 0.003 * t.crime_level; // vagrants and arson
        }
        let mut industry = 0.0;
        for (j, _) in within(i, 4) {
            if let Some(bj) = &self.tiles[j].building
                && bj.kind.zone() == Zone::Ind
            {
                industry += bj.occ as f32;
            }
        }
        for (j, _) in within(i, 5) {
            if self.tiles[j].kind == Kind::Service(SKind::SteelWorks) {
                industry += self.tiles[j].staff as f32 * 1.5;
            }
        }
        ignition_base(b.kind) * (1.4 - b.condition) * (1.0 + industry / 120.0) + 0.001 * t.crime_level
    }

    /// Fires, month by month. A fire starts in one building; each month it
    /// burns, the people inside flee, it may spread to neighbours (old and
    /// wooden ones catch more readily) and the crews may put it out. A
    /// building that burns down is left as a roofless shell until it is
    /// cleared (two years, or bulldoze it).
    pub(crate) fn fires(&mut self, st: &mut Stats) {
        let ind_jobs: u32 = self
            .tiles
            .iter()
            .filter(|t| t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Ind))
            .map(|t| t.building.as_ref().unwrap().occ as u32)
            .sum();
        if !self.fire_unlocked && ind_jobs >= FIRE_DEPT_JOBS {
            self.fire_unlocked = true;
            self.say("Industry brings fire risk: mills and crowded tenements burn. Fire stations are now available (X).");
        }
        // Old ruins are cleared away.
        for i in 0..N {
            let t = &mut self.tiles[i];
            if t.burn == 1 && t.building.as_ref().is_some_and(|b| b.ruin) {
                t.building = None;
            }
            t.burn = t.burn.saturating_sub(1);
        }
        let report = self.fire_month();
        st.burned += report.ruined;
        self.burned_total += report.ruined;
        for (i, saved) in report.ended {
            let (x, y) = (i % W, i / W);
            if saved {
                self.say(&format!("Fire at ({x},{y}) is out; the building is damaged but standing."));
            } else {
                self.say(&format!("Building at ({x},{y}) burned out."));
            }
        }
        if report.displaced > 0 {
            self.housing_demand += report.displaced as f32;
        }
        if !self.fire_unlocked && report.ruined >= 3 {
            self.fire_unlocked = true;
            self.say("After the blaze the council can fund fire stations (X).");
        }
        // New outbreaks.
        // Stoves and lamps burn hardest in winter.
        let season = winter_fire_factor(self.month);
        for i in 0..N {
            let p = self.ignition(i) * season;
            if p <= 0.0 || self.rand() >= p {
                continue;
            }
            st.fires += 1;
            self.fires_total += 1;
            let (x, y) = (i % W, i / W);
            // Spotted early: neighbours with buckets put it out. Anything
            // bigger needs the fire department to come.
            if self.rand() < 0.3 {
                if let Some(b) = self.tiles[i].building.as_mut() {
                    b.condition = (b.condition - 0.1).max(0.0);
                }
                self.tiles[i].burn = self.tiles[i].burn.max(4);
                self.say(&format!("Fire at ({x},{y}) put out in time."));
                continue;
            }
            let name = self.tiles[i].building.as_ref().map(|b| b.kind.name()).unwrap_or("building");
            self.say(&format!("FIRE! A {} at ({x},{y}) is burning.", name.to_lowercase()));
            self.set_alight(i);
        }
    }

    /// Set the building on `i` alight (for scenarios and screenshots).
    pub fn start_fire(&mut self, i: usize) {
        self.set_alight(i);
    }

    fn set_alight(&mut self, i: usize) {
        let ok = self.tiles[i].building.as_ref().is_some_and(|b| b.fire == 0 && !b.ruin);
        if !ok {
            return;
        }
        let crew = self.dispatch(i);
        let b = self.tiles[i].building.as_mut().unwrap();
        b.fire = 1;
        b.crew = crew;
    }

    /// The staffed fire station that can reach lot `i` soonest along the
    /// roads, and how many months its crew takes to get there (1-4).
    pub fn dispatch(&self, i: usize) -> Option<(u32, u8)> {
        let reach = SKind::Fire.reach();
        let mut best: Option<(u32, f32)> = None;
        for st in 0..N {
            let t = &self.tiles[st];
            if t.kind != Kind::Service(SKind::Fire) || !t.connected || t.staff == 0 {
                continue;
            }
            let kerb: Vec<usize> = neighbors(i).collect();
            let tm = self
                .response(st, reach)
                .into_iter()
                .filter(|(r, _)| kerb.contains(r))
                .map(|(_, tm)| tm)
                .fold(f32::INFINITY, f32::min);
            if tm.is_finite() && best.is_none_or(|(_, b)| tm < b) {
                best = Some((st as u32, tm));
            }
        }
        best.map(|(st, tm)| (st, 1 + (tm * 3.0 / reach).floor().min(3.0) as u8))
    }

    /// Buildings on fire right now.
    pub fn burning(&self) -> impl Iterator<Item = usize> + '_ {
        (0..N).filter(|&i| self.tiles[i].building.as_ref().is_some_and(|b| b.fire > 0))
    }

    /// One month of every fire in town.
    fn fire_month(&mut self) -> FireReport {
        let mut r = FireReport::default();
        let burning: Vec<usize> = self.burning().collect();
        let mut catch = Vec::new();
        for c in burning {
            let here = self.tiles[c].fire_cov;
            let b = self.tiles[c].building.as_mut().unwrap();
            // The crew fights it once it has arrived; until then only volunteers.
            let arrived = b.crew.is_some_and(|(_, eta)| b.fire > eta);
            let cov = if arrived { here } else { 0.0 };
            let kind = b.kind;
            // Everyone gets out.
            if kind.zone() == Zone::Res && !b.abandoned {
                r.displaced += b.occ as u32;
            }
            b.occ = 0;
            b.abandoned = true;
            // The fire does its damage; crews slow it.
            b.condition -= (0.18 + 0.14 * combustible(kind)) * (1.0 - 0.5 * cov);
            b.fire += 1;
            if b.condition <= 0.02 {
                b.condition = 0.0;
                b.fire = 0;
                b.ruin = true;
                b.level = 1;
                b.cap = b.level_cap();
                self.tiles[c].burn = 24;
                self.tiles[c].employed = 0;
                self.tiles[c].eff_jobs = 0;
                r.ruined += 1;
                r.ended.push((c, false));
            }
            // Sparks and heat reach the neighbours, and sometimes cross a narrow street.
            let (x, y) = ((c % W) as i32, (c / W) as i32);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (2, 0), (-2, 0), (0, 2), (0, -2)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let j = ny as usize * W + nx as usize;
                let Some(bj) = &self.tiles[j].building else { continue };
                if bj.fire > 0 || bj.ruin {
                    continue;
                }
                let mut p = 0.2 * combustible(kind).max(0.5) * combustible(bj.kind) * (1.4 - bj.condition);
                if dx.abs() == 2 || dy.abs() == 2 {
                    let mid = ((y + dy / 2) as usize) * W + (x + dx / 2) as usize;
                    let m = &self.tiles[mid];
                    if m.kind != Kind::Road || m.wide {
                        continue; // wide roads and railways are firebreaks
                    }
                    p *= 0.25;
                }
                if arrived {
                    p *= 1.0 - 0.85 * self.tiles[j].fire_cov; // the crew wets down the neighbours
                }
                if self.rand() < p {
                    catch.push(j);
                }
            }
            // Crews: volunteers at first, a station's engines when one covers it.
            let roll = self.rand();
            let b = self.tiles[c].building.as_mut().unwrap();
            if !b.ruin && roll < 0.22 + 0.7 * cov {
                b.fire = 0;
                b.abandoned = b.condition < 0.08;
                self.tiles[c].burn = 12;
                r.ended.push((c, true));
            }
        }
        for j in catch {
            self.set_alight(j);
        }
        r
    }

    /// Start a fire on `i` and let it run its course without the early
    /// catch. Returns (buildings burned out, residents displaced).
    pub fn ignite(&mut self, i: usize) -> (u32, u32) {
        self.ignite_with(i, None)
    }

    /// `ignite`, optionally with a crew already on its way (station, months).
    pub fn ignite_with(&mut self, i: usize, crew: Option<(u32, u8)>) -> (u32, u32) {
        self.set_alight(i);
        if let Some(c) = crew
            && let Some(b) = self.tiles[i].building.as_mut()
        {
            b.crew = Some(c);
        }
        let (mut lost, mut displaced) = (0, 0);
        for _ in 0..60 {
            if self.burning().next().is_none() {
                break;
            }
            let r = self.fire_month();
            lost += r.ruined;
            displaced += r.displaced;
        }
        (lost, displaced)
    }

}

#[derive(Default)]
struct FireReport {
    ruined: u32,
    displaced: u32,
    /// (tile, saved?) for fires that ended this month.
    ended: Vec<(usize, bool)>,
}

impl World {
    /// Desirability that landmarks add or take away around them.
    fn landmark_effects(&mut self) {
        let era2 = self.era2();
        let fair_open = self.fair_until.is_some();
        for i in 0..N {
            let Kind::Service(s) = self.tiles[i].kind else { continue };
            let (r, amount) = match s {
                // Once cars come, the yard is a barrier and an eyesore.
                SKind::RailYard if era2 => (2, -0.15),
                SKind::Fairground if fair_open => (6, 0.12),
                SKind::Fairground => (3, -0.12), // the derelict fairground
                SKind::Asylum => (4, -0.25),
                _ => continue,
            };
            for (j, d) in within(i, r) {
                self.tiles[j].landmark += amount * (1.0 - d as f32 / (r + 1) as f32);
            }
        }
    }

    /// Monthly chance of an epidemic starting in this home.
    pub fn epidemic_risk(&self, i: usize) -> f32 {
        let t = &self.tiles[i];
        let Some(b) = &t.building else { return 0.0 };
        if b.abandoned || b.kind.zone() != Zone::Res || b.occ == 0 {
            return 0.0;
        }
        let base = match b.kind {
            BKind::Tenement => 0.0010,
            BKind::Rowhouse => 0.00025,
            BKind::Apartment => 0.0002,
            _ => 0.00005,
        };
        // Medicine and sanitation improve over the years.
        let y = self.year_f();
        let medicine = if y < 1900.0 { 1.0 } else if y < SHIFT_YEAR as f32 { 0.6 } else { 0.35 };
        let crowd = if t.sewered { sewers::SEWERED_CROWD } else { 1.0 } * within(i, 2).filter(|(j, _)| self.tiles[*j].building.as_ref().is_some_and(|b| b.kind == BKind::Tenement && b.occupancy() > 0.8)).count() as f32;
        let water = water::NOT_WATERBORNE + (1.0 - water::NOT_WATERBORNE) * self.water_risk(i);
        base * b.occupancy() * medicine * (1.0 + 0.25 * crowd) * (1.0 - 0.85 * t.health) * water
    }

    /// Typhoid, cholera, influenza: outbreaks in crowded districts kill or
    /// drive out residents and leave a stigma for a year. Hospitals contain them.
    pub(crate) fn epidemics(&mut self, st: &mut Stats) {
        for t in self.tiles.iter_mut() {
            t.sick = t.sick.saturating_sub(1);
        }
        let _ = st;
        for i in 0..N {
            let p = self.epidemic_risk(i);
            if p <= 0.0 || self.rand() >= p {
                continue;
            }
            let mut lost = 0u32;
            for (j, d) in within(i, 3) {
                let health = self.tiles[j].health;
                let t = &mut self.tiles[j];
                t.sick = 12;
                if let Some(b) = t.building.as_mut()
                    && b.kind.zone() == Zone::Res
                {
                    let f = 0.3 * (1.0 - 0.8 * health) * (1.0 - d as f32 / 4.0);
                    let gone = (b.occ as f32 * f).round() as u16;
                    b.occ -= gone;
                    lost += gone as u32;
                }
            }
            self.epidemics_total += 1;
            // Bad water makes it typhoid or cholera; otherwise the
            // diphtheria or influenza that clean water can't stop.
            let wr = self.water_risk(i);
            let waterborne = wr * (1.0 - water::NOT_WATERBORNE) > water::NOT_WATERBORNE * 0.9;
            let name = if waterborne {
                ["Typhoid", "Cholera"][(i % 2) as usize]
            } else if self.year() < 1918 {
                "Diphtheria"
            } else {
                "Influenza"
            };
            self.epidemics_water += waterborne as u32;
            let hint = if waterborne && self.tiles[i].fouled > 0 {
                " Floodwater fouled the wells. A waterworks (G) would pipe clean water in."
            } else if waterborne && self.tiles[i].water < 0.3 {
                " The wells are to blame: a waterworks (G) would pipe clean water in."
            } else if waterborne && self.discharges.iter().any(|d| !d.treated) && (0..N).any(|w| self.tiles[w].kind == Kind::Service(SKind::Waterworks) && self.intake_sewage(w) > 0.15) {
                " The waterworks is drawing sewage from upstream: move the sewer outfall downstream of its intake, or treat the sewage."
            } else if waterborne {
                " The town's water is unsafe: upgrade the waterworks (G) when filtration comes."
            } else if self.tiles[i].health < 0.2 {
                " A hospital (M) would contain the next one."
            } else {
                ""
            };
            let (x, y) = (i % W, i / W);
            self.say(&format!("{name} outbreak near ({x},{y}): {lost} residents died or fled.{hint}"));
        }
    }
}

/// How much likelier fires are this month (stoves in winter, open windows in
/// summer); averages 1 over the year.
pub fn winter_fire_factor(month: u32) -> f32 {
    const F: [f32; 12] = [1.5, 1.4, 1.1, 0.9, 0.8, 0.75, 0.75, 0.8, 0.9, 1.0, 1.2, 1.5];
    F[(month % 12) as usize] / 1.05
}
