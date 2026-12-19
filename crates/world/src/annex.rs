//! Demand-driven piece-by-piece growth of railway depots, ports, and airports
//! (issue #13).
//!
//! When a passenger station, freight depot, port, or airport stays busy, its
//! operator proposes adding a new annex piece on nearby town land (an extra
//! passenger platform, a freight siding & goods shed, an extra quay berth or
//! dock warehouse, an airport terminal wing or second runway). The request
//! arrives as a standard offer with a 3D ghost preview, cost share, capacity
//! gain, and any buildings that would be cleared.

use crate::events::{Offer, OfferKind};
use crate::game::Game;
use crate::geom::*;
use crate::plots::{centroid, inside, shared, Zone, MAX_SLOPE};
use crate::preview::Loss;
use crate::rail::{Rail, DEPOT_REACH};
use crate::services::{Service, Site, PORT_MIN_STAFF, PORT_WATER};
use crate::water::wet;

/// Radius within which an annex attaches to its parent facility.
pub const RAIL_ANNEX_REACH: f32 = 10.0;
pub const PORT_ANNEX_REACH: f32 = 15.0;
pub const AIR_ANNEX_REACH: f32 = 14.0;

/// Maximum annexes of each facility type attached to one parent.
pub const MAX_ANNEXES: usize = 4;

/// Load ratio (demand / capacity) at which an operator asks to expand.
pub const GROW_THRESHOLD: f32 = 0.80;

/// Cooldowns in weeks (2 weeks ≈ 1 month): after accepting vs declining/lapsing.
pub const COOLDOWN_ACCEPT: u32 = 12;
pub const COOLDOWN_DECLINE: u32 = 26;

/// Base weekly capacity of a Port (industrial worker-equivalents) and each dock annex.
pub const PORT_BASE_CAP: f32 = 140.0;
pub const DOCK_BERTH_CAP: f32 = 120.0;
pub const DOCK_WAREHOUSE_CAP: f32 = 95.0;

/// Base weekly passenger capacity of an Airport and each airport annex.
pub const AIRPORT_BASE_CAP: f32 = 90.0;
pub const AIRPORT_WING_CAP: f32 = 75.0;
pub const AIRPORT_RUNWAY_CAP: f32 = 110.0;

/// Town share of an annex's construction cost (operator pays the rest).
pub const TOWN_SHARE: f64 = 0.50;

/// Capacity added by one rail annex (scaled slightly by technology era).
pub fn rail_annex_capacity(s: &Site) -> f32 {
    let era_scale = 1.0 + 0.18 * s.tech.min(6) as f32;
    match s.kind {
        Service::RailPlatform => 140.0 * era_scale,
        Service::FreightSiding => 180.0 * era_scale,
        _ => 0.0,
    }
}

/// Reach added by one rail annex to its parent station.
pub fn rail_annex_reach(kind: Service) -> f32 {
    match kind {
        Service::RailPlatform => 0.75,
        Service::FreightSiding => 0.80,
        _ => 0.0,
    }
}

/// Summary of a port's load, capacity, reach, and attached annexes.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortLoad {
    pub load: f32,
    pub capacity: f32,
    pub reach: f32,
    pub berths: usize,
    pub warehouses: usize,
}

impl PortLoad {
    pub fn ratio(&self) -> f32 {
        self.load / self.capacity.max(1.0)
    }

    pub fn eff(&self) -> f32 {
        let r = self.ratio();
        if r <= 1.0 { 1.0 } else { (1.0 / r).clamp(0.65, 1.0) }
    }
}

/// Summary of an airport's demand, capacity, and attached annexes.
#[derive(Clone, Copy, Debug, Default)]
pub struct AirportLoad {
    pub demand: f32,
    pub capacity: f32,
    pub wings: usize,
    pub runways: usize,
}

impl AirportLoad {
    pub fn ratio(&self) -> f32 {
        self.demand / self.capacity.max(1.0)
    }
}

/// A proposed expansion piece on nearby land, ready to turn into an `Offer`.
#[derive(Clone, Debug)]
pub struct GrowthProposal {
    pub kind: OfferKind,
    pub site: Site,
    pub cost: f64,
    pub clears: Loss,
    pub detail: String,
}

impl Game {
    /// Count rail annexes attached to station `k` (assigned to their nearest live station of matching mode).
    pub fn rail_annexes_of(&self, k: usize) -> Vec<usize> {
        let Some(parent) = self.services.get(k) else { return Vec::new() };
        let want = if parent.kind.is_passenger_station() {
            Service::RailPlatform
        } else if parent.kind.is_freight_station() {
            Service::FreightSiding
        } else {
            return Vec::new();
        };
        let peers: Vec<usize> = self
            .services
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if want == Service::RailPlatform {
                    s.kind.is_passenger_station()
                } else {
                    s.kind.is_freight_station()
                }
            })
            .map(|(i, _)| i)
            .collect();
        self.services
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == want)
            .filter(|(_, s)| {
                peers
                    .iter()
                    .copied()
                    .min_by(|&a, &b| dist(self.services[a].centre(), s.centre()).total_cmp(&dist(self.services[b].centre(), s.centre())))
                    == Some(k)
                    && dist(parent.centre(), s.centre()) <= RAIL_ANNEX_REACH
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Count dock annexes attached to port `k`: `(berths, warehouses)`.
    pub fn port_annexes(&self, k: usize) -> (usize, usize) {
        let Some(port) = self.services.get(k).filter(|s| s.kind == Service::Port) else {
            return (0, 0);
        };
        let ports: Vec<usize> = self.services.iter().enumerate().filter(|(_, s)| s.kind == Service::Port).map(|(i, _)| i).collect();
        let mut berths = 0;
        let mut warehouses = 0;
        for s in &self.services {
            if !matches!(s.kind, Service::DockBerth | Service::DockWarehouse) {
                continue;
            }
            let nearest = ports.iter().copied().min_by(|&a, &b| dist(self.services[a].centre(), s.centre()).total_cmp(&dist(self.services[b].centre(), s.centre())));
            if nearest == Some(k) && dist(port.centre(), s.centre()) <= PORT_ANNEX_REACH {
                if s.kind == Service::DockBerth {
                    berths += 1;
                } else {
                    warehouses += 1;
                }
            }
        }
        (berths, warehouses)
    }

    /// Live shipping load, capacity, and effective reach for port `k`.
    pub fn port_load(&self, k: usize) -> Option<PortLoad> {
        let s = self.services.get(k)?;
        if s.kind != Service::Port || s.staff < PORT_MIN_STAFF {
            return None;
        }
        let (berths, warehouses) = self.port_annexes(k);
        let reach = (DEPOT_REACH + (berths as f32) * 1.1 + (warehouses as f32) * 0.9).min(DEPOT_REACH + 4.5);
        let capacity = PORT_BASE_CAP + berths as f32 * DOCK_BERTH_CAP + warehouses as f32 * DOCK_WAREHOUSE_CAP;
        let c = s.centre();
        let mut load = 0.0f32;
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            if b.abandoned || b.occ == 0 {
                continue;
            }
            if b.zone() == Zone::Ind && dist(c, p.centre) <= reach {
                load += b.occ as f32;
            } else if b.zone() == Zone::Farm && dist(c, p.centre) <= reach + 2.0 {
                load += b.occ as f32 * 0.4;
            }
        }
        Some(PortLoad { load, capacity, reach, berths, warehouses })
    }

    /// Count airport annexes attached to airport `k`: `(wings, runways)`.
    pub fn airport_annexes(&self, k: usize) -> (usize, usize) {
        let Some(ap) = self.services.get(k).filter(|s| s.kind == Service::Airport) else {
            return (0, 0);
        };
        let aps: Vec<usize> = self.services.iter().enumerate().filter(|(_, s)| s.kind == Service::Airport).map(|(i, _)| i).collect();
        let mut wings = 0;
        let mut runways = 0;
        for s in &self.services {
            if !matches!(s.kind, Service::AirportWing | Service::AirportRunway) {
                continue;
            }
            let nearest = aps.iter().copied().min_by(|&a, &b| dist(self.services[a].centre(), s.centre()).total_cmp(&dist(self.services[b].centre(), s.centre())));
            if nearest == Some(k) && dist(ap.centre(), s.centre()) <= AIR_ANNEX_REACH {
                if s.kind == Service::AirportWing {
                    wings += 1;
                } else {
                    runways += 1;
                }
            }
        }
        (wings, runways)
    }

    /// Weekly passenger capacity of airport `k` (base + attached wings & runways).
    pub fn airport_capacity(&self, k: usize) -> f32 {
        let Some(s) = self.services.get(k).filter(|s| s.kind == Service::Airport) else {
            return 0.0;
        };
        let look = crate::air::airport_look(s.tech) as f32;
        let (wings, runways) = self.airport_annexes(k);
        AIRPORT_BASE_CAP * (1.0 + 0.25 * look) + wings as f32 * AIRPORT_WING_CAP + runways as f32 * AIRPORT_RUNWAY_CAP
    }

    /// Live demand vs capacity summary for airport `k`.
    pub fn airport_load(&self, k: usize) -> Option<AirportLoad> {
        let s = self.services.get(k)?;
        if s.kind != Service::Airport || s.staff == 0 {
            return None;
        }
        let (wings, runways) = self.airport_annexes(k);
        let demand = self.airport_raw_passengers(k);
        let capacity = self.airport_capacity(k);
        Some(AirportLoad { demand, capacity, wings, runways })
    }

    /// Check if any busy railway depot, freight depot, port, or airport wants
    /// to expand onto nearby town land this week.
    pub fn facility_growth_proposal(&self) -> Option<GrowthProposal> {
        let cooled = |k: OfferKind| self.offers.growth_cooldown.iter().any(|&(ok, until)| ok == k && self.week < until);

        // 1. Busy passenger railway stations.
        if !cooled(OfferKind::GrowDepot) {
            let rail = Rail::new(self);
            let mut best: Option<(f32, usize)> = None;
            for (k, load) in rail.station_loads(self) {
                if load.is_passenger && load.has_street && load.ratio() >= GROW_THRESHOLD && self.rail_annexes_of(k).len() < MAX_ANNEXES {
                    if best.is_none_or(|(r, _)| load.ratio() > r) {
                        best = Some((load.ratio(), k));
                    }
                }
            }
            if let Some((ratio, k)) = best
                && let Some((site, clears)) = self.find_rail_annex_site(k, Service::RailPlatform)
            {
                return self.build_growth_proposal(OfferKind::GrowDepot, site, clears, ratio);
            }
        }

        // 2. Busy freight depots.
        if !cooled(OfferKind::GrowFreight) {
            let rail = Rail::new(self);
            let mut best: Option<(f32, usize)> = None;
            for (k, load) in rail.station_loads(self) {
                if load.is_freight && load.ratio() >= GROW_THRESHOLD && self.rail_annexes_of(k).len() < MAX_ANNEXES {
                    if best.is_none_or(|(r, _)| load.ratio() > r) {
                        best = Some((load.ratio(), k));
                    }
                }
            }
            if let Some((ratio, k)) = best
                && let Some((site, clears)) = self.find_rail_annex_site(k, Service::FreightSiding)
            {
                return self.build_growth_proposal(OfferKind::GrowFreight, site, clears, ratio);
            }
        }

        // 3. Busy ports.
        if !cooled(OfferKind::GrowPort) {
            let mut best: Option<(f32, usize, PortLoad)> = None;
            for k in 0..self.services.len() {
                if let Some(pl) = self.port_load(k)
                    && pl.ratio() >= GROW_THRESHOLD
                    && pl.berths + pl.warehouses < MAX_ANNEXES
                    && best.is_none_or(|(r, _, _)| pl.ratio() > r)
                {
                    best = Some((pl.ratio(), k, pl));
                }
            }
            if let Some((ratio, k, pl)) = best {
                // Alternate berth and warehouse (prefer berth first, fall back to warehouse if waterfront is full).
                let order = if pl.berths <= pl.warehouses {
                    [Service::DockBerth, Service::DockWarehouse]
                } else {
                    [Service::DockWarehouse, Service::DockBerth]
                };
                for piece in order {
                    if let Some((site, clears)) = self.find_port_annex_site(k, piece) {
                        return self.build_growth_proposal(OfferKind::GrowPort, site, clears, ratio);
                    }
                }
            }
        }

        // 4. Busy airports.
        if !cooled(OfferKind::GrowAirport) {
            let mut best: Option<(f32, usize, AirportLoad)> = None;
            for k in 0..self.services.len() {
                if let Some(al) = self.airport_load(k)
                    && al.ratio() >= GROW_THRESHOLD
                    && al.wings + al.runways < MAX_ANNEXES
                    && best.is_none_or(|(r, _, _)| al.ratio() > r)
                {
                    best = Some((al.ratio(), k, al));
                }
            }
            if let Some((ratio, k, al)) = best {
                // First add a terminal wing, then a second runway, then alternate.
                let order = if al.wings <= al.runways {
                    [Service::AirportWing, Service::AirportRunway]
                } else {
                    [Service::AirportRunway, Service::AirportWing]
                };
                for piece in order {
                    if let Some((site, clears)) = self.find_airport_annex_site(k, piece) {
                        return self.build_growth_proposal(OfferKind::GrowAirport, site, clears, ratio);
                    }
                }
            }
        }
        None
    }

    fn build_growth_proposal(&self, kind: OfferKind, site: Site, clears: Loss, ratio: f32) -> Option<GrowthProposal> {
        let cost = (site.kind.cost() * TOWN_SHARE * crate::net::price_index(self.year())).round();
        // Don't pester a broke town with expansion requests it can't fund.
        if self.money < cost * 0.5 {
            return None;
        }
        let piece_name = site.kind.name().to_lowercase();
        let gain = match site.kind {
            Service::RailPlatform => format!("+{:.0} passenger capacity and wider reach", rail_annex_capacity(&site)),
            Service::FreightSiding => format!("+{:.0} freight capacity, wider reach, and {} rail jobs", rail_annex_capacity(&site), site.kind.staff()),
            Service::DockBerth => format!("+{DOCK_BERTH_CAP:.0} shipping capacity, wider port reach, and {} dock jobs", site.kind.staff()),
            Service::DockWarehouse => format!("+{DOCK_WAREHOUSE_CAP:.0} warehouse capacity, wider port reach, and {} jobs", site.kind.staff()),
            Service::AirportWing => format!("+{AIRPORT_WING_CAP:.0} passenger capacity, +1 airline slot, and {} jobs", site.kind.staff()),
            Service::AirportRunway => format!("+{AIRPORT_RUNWAY_CAP:.0} flight capacity, +1 airline slot, and {} jobs", site.kind.staff()),
            _ => String::new(),
        };
        let mut detail = format!(
            "Running at {:.0}% load. Adds a {piece_name} ({gain}). Town share: ${cost:.0} (operator pays half)",
            ratio * 100.0
        );
        if let Some(loss_txt) = clears.text() {
            detail += &format!("; {loss_txt}");
        }
        Some(GrowthProposal { kind, site, cost, clears, detail })
    }

    /// Turn a `GrowthProposal` into an open `Offer`.
    pub fn growth_offer_now(&self) -> Option<Offer> {
        let p = self.facility_growth_proposal()?;
        Some(Offer {
            kind: p.kind,
            site: Some(p.site),
            line: None,
            week: self.week,
            cost: p.cost,
            detail: p.detail,
        })
    }

    /// Validate a candidate annex footprint (town-owned, on-map, gentle slope,
    /// clear of ways and other services; waterfront check if `waterfront`).
    /// Returns cleared buildings as a `Loss`, or `None` if invalid.
    fn annex_onto(&self, corners: &[P; 4], waterfront: bool) -> Option<Loss> {
        let pts: Vec<P> = (0..=6)
            .flat_map(|i| {
                (0..=6).map(move |j| {
                    let (u, v) = (0.06 + 0.88 * j as f32 / 6.0, 0.06 + 0.88 * i as f32 / 6.0);
                    lerp(lerp(corners[0], corners[1], u), lerp(corners[3], corners[2], u), v)
                })
            })
            .collect();
        if pts.iter().any(|&x| !self.map.ground.inside(x)) {
            return None;
        }
        if !pts.iter().all(|&x| self.owns(x)) {
            return None;
        }
        if waterfront {
            // Front half must be dry; back edge must reach water.
            let front_mid = lerp(corners[0], corners[1], 0.5);
            if wet(&self.map.ground, front_mid) {
                return None;
            }
            let back_mid = lerp(corners[2], corners[3], 0.5);
            let into = norm(sub(back_mid, front_mid));
            let reaches_water = (0..=4).any(|k| wet(&self.map.ground, add(back_mid, mul(into, k as f32 * (PORT_WATER * 0.35)))));
            if !reaches_water {
                return None;
            }
        } else if pts.iter().any(|&x| wet(&self.map.ground, x)) {
            return None;
        }
        if self.map.ground.slope(centroid(corners)) > MAX_SLOPE {
            return None;
        }
        let on_way = |x: P| self.net.nearest_on(x, 1.5, |_| true).is_some_and(|(s, _, _, d)| d < self.net.segs[s].way.half() - 0.02);
        if pts.iter().any(|&x| on_way(x)) {
            return None;
        }
        if self.services.iter().any(|o| shared(&o.corners, corners) > 0.02) {
            return None;
        }
        let mut clears = Loss::default();
        for p in self.plots.iter().filter(|p| annex_in_the_way(p, corners)) {
            if let Some(b) = p.building {
                clears.add(p.zone, b.occ);
            }
        }
        Some(clears)
    }

    /// Find the best adjacent site along the railway for a `RailPlatform` or `FreightSiding`.
    fn find_rail_annex_site(&self, parent_idx: usize, piece: Service) -> Option<(Site, Loss)> {
        let parent = &self.services[parent_idx];
        let [c0, c1, _, c3] = parent.corners;
        let along = norm(sub(c1, c0));
        let back = norm(sub(c3, c0));
        let pw = dist(c0, c1);
        let pd = dist(c0, c3);
        let (w, d) = (piece.width(), piece.depth());
        let pc = parent.centre();
        let tech = self.tech_for(parent.kind);

        let mut best: Option<((u32, u32, i32), Site, Loss)> = None;
        let mut try_rect = |f0: P, along_v: P, back_v: P, face: P| {
            let f1 = add(f0, mul(along_v, w));
            let corners = [f0, f1, add(f1, mul(back_v, d)), add(f0, mul(back_v, d))];
            let cc = centroid(&corners);
            if dist(cc, pc) > RAIL_ANNEX_REACH - 0.5 {
                return;
            }
            // Must stay close to live railway track.
            if self.net.nearest_on(cc, crate::rail::DEPOT_TRACK + 1.0, |s| s.way == crate::net::Way::Rail).is_none() {
                return;
            }
            if let Some(clears) = self.annex_onto(&corners, false) {
                let rank = (clears.buildings, clears.residents + clears.jobs, (dist(cc, pc) * 100.0) as i32);
                if best.as_ref().is_none_or(|(r, _, _)| rank < *r) {
                    let site = Site {
                        kind: piece,
                        corners,
                        face,
                        staff: 0,
                        tech,
                        size: 0,
                        fouled: 0,
                        wear: 0.0,
                        private: false,
                        crew_kept: false,
                        sanatorium: false,
                        access: 0.0,
                    };
                    best = Some((rank, site, clears));
                }
            }
        };

        // Try left and right along the same side of the track (touching or stepping past existing annexes).
        for step in [0.06f32, 2.15, 4.25, 6.35] {
            // Right of parent (+along)
            let f0_r = add(add(c1, mul(along, step)), mul(back, (pd - d).max(0.0)));
            try_rect(f0_r, along, back, parent.face);
            // Left of parent (-along)
            let f0_l = add(sub(c0, mul(along, step + w)), mul(back, (pd - d).max(0.0)));
            try_rect(f0_l, along, back, parent.face);
        }
        // Also try across the railway track (mirrored face) for an island/opposite siding.
        let across_shift = pd + 2.0 * crate::services::STATION_OFF + d;
        for shift_along in [0.0f32, pw * 0.5, -pw * 0.5, pw + 0.1, -(w + 0.1)] {
            let f0 = add(add(c0, mul(along, shift_along)), mul(back, across_shift));
            try_rect(f0, along, mul(back, -1.0), mul(parent.face, -1.0));
        }

        best.map(|(_, s, l)| (s, l))
    }

    /// Find the best adjacent site for a `DockBerth` (along waterfront) or `DockWarehouse` (inland beside port).
    fn find_port_annex_site(&self, parent_idx: usize, piece: Service) -> Option<(Site, Loss)> {
        let parent = &self.services[parent_idx];
        let [c0, c1, _, c3] = parent.corners;
        let along = norm(sub(c1, c0));
        let back = norm(sub(c3, c0));
        let (w, d) = (piece.width(), piece.depth());
        let pc = parent.centre();
        let waterfront = piece == Service::DockBerth;
        let tech = parent.tech;

        let mut best: Option<((u32, u32, i32), Site, Loss)> = None;
        let mut try_rect = |f0: P, along_v: P, back_v: P, face: P| {
            let f1 = add(f0, mul(along_v, w));
            let corners = [f0, f1, add(f1, mul(back_v, d)), add(f0, mul(back_v, d))];
            let cc = centroid(&corners);
            if dist(cc, pc) > PORT_ANNEX_REACH - 0.5 {
                return;
            }
            if let Some(clears) = self.annex_onto(&corners, waterfront) {
                let rank = (clears.buildings, clears.residents + clears.jobs, (dist(cc, pc) * 100.0) as i32);
                if best.as_ref().is_none_or(|(r, _, _)| rank < *r) {
                    let site = Site {
                        kind: piece,
                        corners,
                        face,
                        staff: 0,
                        tech,
                        size: 0,
                        fouled: 0,
                        wear: 0.0,
                        private: false,
                        crew_kept: false,
                        sanatorium: false,
                        access: 0.0,
                    };
                    best = Some((rank, site, clears));
                }
            }
        };

        if waterfront {
            for step in [0.45f32, 3.90, 7.35, 10.80] {
                for in_off in [-0.3f32, 0.0, 0.3] {
                    let f0_r = add(add(c1, mul(along, step)), mul(back, in_off));
                    try_rect(f0_r, along, back, parent.face);
                    let f0_l = add(sub(c0, mul(along, step + w)), mul(back, in_off));
                    try_rect(f0_l, along, back, parent.face);
                }
            }
        } else {
            // Warehouse: beside the port on dry land, or across the waterfront street.
            for step in [0.08f32, 2.2, 4.4, 6.6] {
                for b_off in [0.0f32, -1.2, -2.4] {
                    try_rect(add(add(c1, mul(along, step)), mul(back, b_off)), along, back, parent.face);
                    try_rect(add(sub(c0, mul(along, step + w)), mul(back, b_off)), along, back, parent.face);
                }
            }
            // Directly across the street in front of the port.
            for shift in [-2.2f32, 0.0, 2.2] {
                let f0 = add(add(c0, mul(along, shift)), mul(parent.face, 1.35 + d));
                try_rect(f0, along, mul(parent.face, -1.0), mul(parent.face, -1.0));
            }
        }

        best.map(|(_, s, l)| (s, l))
    }

    /// Find the best adjacent site for an `AirportWing` or `AirportRunway`.
    fn find_airport_annex_site(&self, parent_idx: usize, piece: Service) -> Option<(Site, Loss)> {
        let parent = &self.services[parent_idx];
        let [c0, c1, _, c3] = parent.corners;
        let along = norm(sub(c1, c0));
        let back = norm(sub(c3, c0));
        let pw = dist(c0, c1);
        let pd = dist(c0, c3);
        let (w, d) = (piece.width(), piece.depth());
        let pc = parent.centre();
        let tech = parent.tech;

        let mut best: Option<((u32, u32, i32), Site, Loss)> = None;
        let mut try_rect = |f0: P, along_v: P, back_v: P, face: P| {
            let f1 = add(f0, mul(along_v, w));
            let corners = [f0, f1, add(f1, mul(back_v, d)), add(f0, mul(back_v, d))];
            let cc = centroid(&corners);
            if dist(cc, pc) > AIR_ANNEX_REACH - 0.5 {
                return;
            }
            if let Some(clears) = self.annex_onto(&corners, false) {
                let rank = (clears.buildings, clears.residents + clears.jobs, (dist(cc, pc) * 100.0) as i32);
                if best.as_ref().is_none_or(|(r, _, _)| rank < *r) {
                    let site = Site {
                        kind: piece,
                        corners,
                        face,
                        staff: 0,
                        tech,
                        size: 0,
                        fouled: 0,
                        wear: 0.0,
                        private: false,
                        crew_kept: false,
                        sanatorium: false,
                        access: 0.0,
                    };
                    best = Some((rank, site, clears));
                }
            }
        };

        if piece == Service::AirportRunway {
            // Parallel second runway behind the main runway, or offset beside it.
            for b_off in [pd + 0.15, pd + 1.35, pd + 2.55] {
                for a_off in [(pw - w) * 0.5, 0.0, pw - w, -1.5, pw - w + 1.5] {
                    try_rect(add(add(c0, mul(along, a_off)), mul(back, b_off)), along, back, parent.face);
                }
            }
            // Extending off either end of the airfield.
            for gap in [0.15f32, 1.5] {
                try_rect(add(add(c1, mul(along, gap)), mul(back, pd - d)), along, back, parent.face);
                try_rect(add(sub(c0, mul(along, gap + w)), mul(back, pd - d)), along, back, parent.face);
            }
        } else {
            // Terminal wing / hangar apron: flanking the terminal front or behind the apron.
            for gap in [0.10f32, 3.25] {
                try_rect(add(c1, mul(along, gap)), along, back, parent.face);
                try_rect(sub(c0, mul(along, gap + w)), along, back, parent.face);
            }
            for a_off in [0.0f32, (pw - w) * 0.5, pw - w] {
                try_rect(add(add(c0, mul(along, a_off)), mul(back, pd + 0.12)), along, back, parent.face);
                try_rect(add(add(c0, mul(along, a_off)), mul(parent.face, 1.35 + d)), along, mul(parent.face, -1.0), mul(parent.face, -1.0));
            }
        }

        best.map(|(_, s, l)| (s, l))
    }

    /// Record a cooldown for a growth offer kind (after accept, decline, or lapse).
    pub(crate) fn set_growth_cooldown(&mut self, kind: OfferKind, weeks: u32) {
        let until = self.week + weeks;
        if let Some(entry) = self.offers.growth_cooldown.iter_mut().find(|(k, _)| *k == kind) {
            entry.1 = until;
        } else {
            self.offers.growth_cooldown.push((kind, until));
        }
    }
}

fn annex_in_the_way(p: &crate::plots::Plot, corners: &[P; 4]) -> bool {
    let c = centroid(corners);
    let r = corners.iter().map(|&q| dist(q, c)).fold(0.0f32, f32::max) + 4.0;
    if dist(p.centre, c) > r {
        return false;
    }
    p.building_land().is_some_and(|f| shared(&f, corners) > 0.05 || (shared(&p.poly, corners) > 0.05 && crate::plots::cut_clear(p, corners).is_none()))
        || (p.building.is_some() && inside(corners, p.centre))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::{BKind, Building};

    #[test]
    fn crowded_passenger_and_freight_depots_propose_annexes_and_gain_capacity() {
        let mut g = Game::flat(11, [96.0, 96.0]);
        g.money = 1e6;
        g.year_set(1910);
        // Live railway across the map + a parallel street right at the depot fronts.
        assert_eq!(g.build_way(&straight([0.5, 48.0], [95.5, 48.0]), Way::Rail, false).problem, None);
        assert_eq!(g.build_way(&straight([20.0, 45.5], [76.0, 45.5]), Way::Street, false).problem, None);
        g.build_service(Service::Depot, [44.0, 46.5]).expect("passenger depot");
        g.build_service(Service::FreightDepot, [56.0, 46.5]).expect("freight depot");
        // Fill plots with dense homes and mills so both depots exceed 80% load.
        for (i, p) in g.plots.iter_mut().enumerate() {
            if i % 2 == 0 {
                let mut b = Building::new(BKind::Tenement, 0);
                (b.cap, b.occ) = (180, 180);
                (p.building, p.zone) = (Some(b), Some(Zone::Res));
            } else {
                let mut b = Building::new(BKind::Mill, 0);
                (b.cap, b.occ) = (80, 80);
                (p.building, p.zone) = (Some(b), Some(Zone::Ind));
            }
        }
        let rail = Rail::new(&g);
        let pass_idx = g.services.iter().position(|s| s.kind == Service::Depot).unwrap();
        let freight_idx = g.services.iter().position(|s| s.kind == Service::FreightDepot).unwrap();
        let cap_pass_before = rail.station_load(&g, pass_idx).unwrap().capacity;
        let cap_freight_before = rail.station_load(&g, freight_idx).unwrap().capacity;

        // Proposal triggers for the crowded passenger depot first.
        let offer = g.growth_offer_now().expect("growth offer proposed");
        assert_eq!(offer.kind, OfferKind::GrowDepot);
        assert!(offer.cost > 0.0 && offer.detail.contains("passenger platform"));
        g.offers.open = Some(offer);
        let money_before = g.money;
        g.accept_offer();
        assert!(g.money < money_before, "town paid its matching share");
        assert!(g.services.iter().any(|s| s.kind == Service::RailPlatform));
        let cap_pass_after = Rail::new(&g).station_load(&g, pass_idx).unwrap().capacity;
        assert!(cap_pass_after > cap_pass_before + 100.0, "{cap_pass_after} vs {cap_pass_before}");

        // Next proposal (while GrowDepot is on cooldown) triggers for the crowded freight depot!
        let offer2 = g.growth_offer_now().expect("freight growth offer proposed");
        assert_eq!(offer2.kind, OfferKind::GrowFreight);
        g.offers.open = Some(offer2);
        g.accept_offer();
        assert!(g.services.iter().any(|s| s.kind == Service::FreightSiding));
        let cap_freight_after = Rail::new(&g).station_load(&g, freight_idx).unwrap().capacity;
        assert!(cap_freight_after > cap_freight_before + 140.0, "{cap_freight_after} vs {cap_freight_before}");
    }

    #[test]
    fn busy_airport_proposes_wing_then_second_runway_and_decline_sets_cooldown() {
        let mut g = Game::flat(12, [96.0, 96.0]);
        g.money = 1e6;
        g.year_set(1970);
        assert_eq!(g.build_way(&straight([20.0, 48.0], [76.0, 48.0]), Way::Avenue, false).problem, None);
        g.build_service(Service::Airport, [48.0, 46.2]).expect("airport");
        let ap_idx = g.services.iter().position(|s| s.kind == Service::Airport).unwrap();
        g.services[ap_idx].staff = g.services[ap_idx].staff_needed();
        // Big city population so airport demand exceeds base capacity.
        for p in g.plots.iter_mut().take(30) {
            let mut b = Building::new(BKind::Tenement, 3);
            (b.cap, b.occ) = (160, 160);
            (p.building, p.zone) = (Some(b), Some(Zone::Res));
        }
        let cap0 = g.airport_capacity(ap_idx);
        let offer = g.growth_offer_now().expect("airport growth offer");
        assert_eq!(offer.kind, OfferKind::GrowAirport);
        assert_eq!(offer.site.as_ref().unwrap().kind, Service::AirportWing);
        // Declining puts it on cooldown and leaves services unchanged.
        g.offers.open = Some(offer);
        g.decline_offer();
        assert!(g.growth_offer_now().is_none(), "cooldown blocks immediate re-ask");
        // Advance past cooldown -> asks again; accept wing, then later accept second runway!
        g.week += COOLDOWN_DECLINE;
        let offer1 = g.growth_offer_now().expect("asks again after cooldown");
        g.offers.open = Some(offer1);
        g.accept_offer();
        assert!(g.services.iter().any(|s| s.kind == Service::AirportWing));
        assert!(g.airport_capacity(ap_idx) > cap0 + 50.0);
        g.week += COOLDOWN_ACCEPT;
        let offer2 = g.growth_offer_now().expect("proposes second runway next");
        assert_eq!(offer2.site.as_ref().unwrap().kind, Service::AirportRunway);
        g.offers.open = Some(offer2);
        g.accept_offer();
        assert!(g.services.iter().any(|s| s.kind == Service::AirportRunway));
        assert!(g.airport_capacity(ap_idx) > cap0 + 160.0);
    }

    #[test]
    fn busy_port_proposes_berth_and_warehouse_and_expands_shipping_capacity() {
        let mut g = Game::flat(13, [96.0, 96.0]);
        g.money = 1e6;
        g.year_set(1915);
        // Carve a waterfront shoreline along z >= 52.
        let h = &mut g.map.ground.height;
        for j in 0..h.ny {
            for i in 0..h.nx {
                let z = j as f32 * h.step;
                if z >= 52.0 {
                    h.set(i, j, -0.8);
                }
            }
        }
        assert_eq!(g.build_way(&straight([20.0, 49.0], [76.0, 49.0]), Way::Street, false).problem, None);
        g.build_service(Service::Port, [48.0, 50.6]).expect("port on waterfront");
        let port_idx = g.services.iter().position(|s| s.kind == Service::Port).unwrap();
        g.services[port_idx].staff = g.services[port_idx].staff_needed();
        // Mills near the waterfront push the port past 80% load.
        for p in g.plots.iter_mut().filter(|p| dist(p.centre, [48.0, 50.6]) < 5.5).take(8) {
            let mut b = Building::new(BKind::Mill, 0);
            (b.cap, b.occ) = (40, 40);
            (p.building, p.zone) = (Some(b), Some(Zone::Ind));
        }
        let pl0 = g.port_load(port_idx).expect("port load");
        assert!(pl0.ratio() >= GROW_THRESHOLD, "port busy: {pl0:?}");
        let offer1 = g.growth_offer_now().expect("port berth offer");
        assert_eq!(offer1.kind, OfferKind::GrowPort);
        assert_eq!(offer1.site.as_ref().unwrap().kind, Service::DockBerth);
        g.offers.open = Some(offer1);
        g.accept_offer();
        assert!(g.services.iter().any(|s| s.kind == Service::DockBerth));
        let pl1 = g.port_load(port_idx).unwrap();
        assert!(pl1.capacity > pl0.capacity + 100.0 && pl1.reach > pl0.reach);
    }
}
