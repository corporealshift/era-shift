//! Air travel: the commercial airport (from 1928) and the recreational
//! airfield (from 1975). An airport is a way into town and brings
//! visitors and business: its passengers want shops, and pay landing
//! fees. Its runway is loud, the jets loudest: homes beside it lose
//! appeal. Airlines (made up, as the town's shops are) fly from it, more
//! of them as it gets busy, and change with the eras. From 1946 the
//! federal government offers to pay half of a new airport.

use crate::game::Game;
use crate::geom::*;
use crate::plots::Zone;
use crate::services::{Service, Site};

pub const AIRPORT_YEAR: i32 = 1928;
pub const AIRFIELD_YEAR: i32 = 1975;
/// The federal grant: offered from 1946, lapsing in 1970.
pub const GRANT_YEAR: i32 = 1946;
pub const GRANT_END: i32 = 1970;
/// Landing fees a passenger (times the era's prosperity).
pub const FEE: f64 = 0.25;
/// Shop capacity a weekly passenger brings (visitors and business).
pub const AIR_SHOPS: f32 = 0.1;
/// Most appeal a home right beside a runway loses (shops half that).
pub const NOISE_DESIR: f32 = 0.12;
/// Fly-in living: homes near an airfield gain this, within its reach.
pub const FLYIN_DESIR: f32 = 0.03;
pub const FLYIN_REACH: f32 = 4.0;
/// Trips an airfield sees a resident a week.
pub const AIRFIELD_TRIPS: f32 = 0.006;
/// How far an airport's ground eases back to its own slope, and the most
/// its site may rise or fall before it's too much to level.
const FIELD_BANK: f32 = 0.6;
pub const FIELD_RELIEF: f32 = 0.6;

/// Passengers a resident (or shop worker) makes a week in year y: the
/// airlines' growth from mail planes to jets.
pub fn air_trips(y: f32) -> f32 {
    const PTS: [(f32, f32); 6] = [(1928.0, 0.005), (1945.0, 0.02), (1960.0, 0.05), (1980.0, 0.08), (2000.0, 0.10), (2020.0, 0.11)];
    if y <= PTS[0].0 {
        return PTS[0].1;
    }
    for w in PTS.windows(2) {
        if y <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (y - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    PTS[PTS.len() - 1].1
}

/// What an airport at technology `tech` looks like (0 grass field, 1
/// paved runway and terminal, 2 jet terminal, 3 regional airport).
pub fn airport_look(tech: u8) -> u8 {
    tech.saturating_sub(2).min(3)
}

/// How far its noise carries, by look: props, then the loud early jets,
/// then quieter engines.
pub fn noise_reach(look: u8) -> f32 {
    [1.5, 2.0, 3.5, 2.5][look.min(3) as usize]
}

/// The made-up airlines, and the eras they'd name themselves in.
const STEMS: [&str; 12] = ["Larkspur", "Kestrel Coast", "Bluegill", "Thistledown", "Silver Heron", "Juniper Valley", "Sorrel", "Marigold", "Copperleaf", "Windrow", "Tallgrass", "Cloudberry"];
pub const AIRLINES: u8 = STEMS.len() as u8;

/// Airline `id`'s name in year y (the old firms' names change too).
pub fn airline_name(id: u8, y: i32) -> String {
    let stem = STEMS[(id % AIRLINES) as usize];
    let tail = if y < 1946 {
        ["Air Lines", "Aerial Transport", "Air Mail Company"][(id % 3) as usize]
    } else if y < 1980 {
        ["Airlines", "Airways", "Skyways"][(id % 3) as usize]
    } else {
        ["Air", "Airlines", "Express"][(id % 3) as usize]
    };
    format!("{stem} {tail}")
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AirBook {
    /// Last week: passengers through the airports, and the fees.
    pub passengers: f32,
    pub fees: f64,
    /// The airlines flying from the town now.
    pub carriers: Vec<u8>,
}

impl Site {
    /// The middle of its runway, end to end (an airport's back half).
    pub fn runway(&self) -> [P; 2] {
        let at = if self.kind == Service::Airfield { 0.6 } else { 0.68 };
        [lerp(self.corners[0], self.corners[3], at), lerp(self.corners[1], self.corners[2], at)]
    }
}

impl Game {
    /// Working airports: those with anyone to run them.
    pub fn airports(&self) -> impl Iterator<Item = (usize, &Site)> {
        self.services.iter().enumerate().filter(|(_, s)| s.kind == Service::Airport && s.staff > 0)
    }

    /// Raw passenger demand at airport k before terminal/runway capacity cap.
    pub fn airport_raw_passengers(&self, k: usize) -> f32 {
        let s = &self.services[k];
        if s.kind != Service::Airport {
            return 0.0;
        }
        let staffing = (s.staff as f32 / s.staff_needed().max(1) as f32).min(1.0);
        let eff = crate::modern::BEHIND_EFF[self.behind(k).min(2) as usize];
        let com: f32 = self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Com && !b.abandoned).map(|b| b.occ as f32).sum();
        let yf = self.year_f();
        (self.population() as f32 + com) * air_trips(yf) * crate::era::economy(yf) * staffing * eff
    }

    /// Passengers airport k carries a week (capped softly by terminal & runway
    /// capacity until expanded via wings and a second runway).
    pub fn airport_passengers(&self, k: usize) -> f32 {
        let raw = self.airport_raw_passengers(k);
        let cap = self.airport_capacity(k);
        if cap <= 0.0 || raw <= cap {
            raw
        } else {
            cap + (raw - cap) * 0.25
        }
    }

    /// Shop capacity the airports' passengers want, on top of the town's.
    pub fn air_shops(&self) -> f32 {
        self.air.passengers * AIR_SHOPS
    }

    /// Appeal a plot at c zoned z loses to runway noise, or gains (homes)
    /// from an airfield near by.
    pub fn air_desir(&self, c: P, z: Zone) -> f32 {
        let mut d = 0.0;
        for s in self.services.iter().filter(|s| matches!(s.kind, Service::Airport | Service::Airfield | Service::AirportRunway) && (s.staff > 0 || s.kind == Service::AirportRunway)) {
            let [a, b] = s.runway();
            let off = seg_distance(c, a, b);
            if s.kind == Service::Airfield {
                if z == Zone::Res && off < FLYIN_REACH {
                    d += FLYIN_DESIR * (1.0 - off / FLYIN_REACH);
                }
                continue;
            }
            let reach = noise_reach(airport_look(s.tech));
            if off < reach {
                let w = match z {
                    Zone::Res => 1.0,
                    Zone::Com => 0.5,
                    _ => 0.0,
                };
                let scale = if s.kind == Service::AirportRunway { 0.7 } else { 1.0 };
                d -= NOISE_DESIR * scale * w * (1.0 - off / reach);
            }
        }
        d
    }

    /// The week's flying: passengers, fees, which airlines fly.
    pub fn air_week(&mut self) {
        let y = self.year();
        if self.town.air_grant && y >= GRANT_END {
            self.town.air_grant = false;
            self.say("The federal airport grant has lapsed.");
        }
        let ks: Vec<usize> = self.airports().map(|(k, _)| k).collect();
        let pax: f32 = ks.iter().map(|&k| self.airport_passengers(k)).sum();
        let pop = self.population() as f32;
        let field: f32 = self
            .services
            .iter()
            .filter(|s| s.kind == Service::Airfield)
            .map(|s| pop * AIRFIELD_TRIPS * (s.staff as f32 / s.staff_needed().max(1) as f32).min(1.0))
            .sum();
        let prosper = crate::era::prosperity(self.year_f()) as f64;
        self.air.passengers = pax;
        self.air.fees = FEE * (pax + field) as f64 * prosper;
        // One airline, and another for each 150 passengers, up to four (or up
        // to six once expanded with extra wings & runways); the town's airlines
        // change every 15 years or so.
        let extra_slots: usize = ks.iter().map(|&k| {
            let (w, r) = self.airport_annexes(k);
            (w + r).min(2)
        }).sum::<usize>().min(2);
        let n = if ks.is_empty() { 0 } else { (1 + (pax / 150.0) as usize).min(4 + extra_slots) };
        let epoch = ((y - AIRPORT_YEAR).max(0) / 15) as u64;
        let mut want: Vec<u8> = Vec::new();
        let mut h = self.map.seed ^ epoch.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        while want.len() < n {
            h ^= h >> 31;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 29;
            let id = (h % AIRLINES as u64) as u8;
            if !want.contains(&id) {
                want.push(id);
            }
        }
        for &id in &want {
            if !self.air.carriers.contains(&id) {
                let first = self.air.carriers.is_empty();
                let name = airline_name(id, y);
                self.say(&if first { format!("{name} starts flights from the airport.") } else { format!("{name} now flies from the airport too.") });
            }
        }
        self.air.carriers = want;
    }

    /// A few words about airport or airfield k for the hover readout.
    pub fn air_info(&self, k: usize) -> String {
        let s = &self.services[k];
        let mut t = format!("{}: {}/{} staff", s.kind.name(), s.staff, s.staff_needed());
        if s.kind == Service::Airfield {
            t += "; light planes, and homes near it like the fly-in life";
            return t;
        }
        let pax = self.airport_passengers(k);
        let cap = self.airport_capacity(k);
        let (wings, runways) = self.airport_annexes(k);
        let fees = crate::calendar::weekly(FEE * pax as f64 * crate::era::prosperity(self.year_f()) as f64);
        let upkeep = crate::calendar::weekly(s.kind.upkeep() * crate::modern::TECH_UPKEEP[s.tech.min(crate::modern::TOP_TECH) as usize] * self.town.service_budget as f64);
        let m = crate::calendar::a_month;
        t += &format!("; {:.0} passengers a month (capacity {:.0}), ${:.0} in landing fees against ${:.0} upkeep", m(pax as f64), m(cap as f64), m(fees), m(upkeep));
        if wings + runways > 0 {
            t += &format!("; expansions: {wings} wing(s), {runways} extra runway(s)");
        }
        if !self.air.carriers.is_empty() {
            let names: Vec<String> = self.air.carriers.iter().map(|&id| airline_name(id, self.year())).collect();
            t += &format!("; flights by {}", names.join(", "));
        }
        t
    }

    /// Level a site (an airport's or airfield's, a county fairground's, a
    /// stadium's, a drive-in's) at its street's height, easing back into
    /// the ground round it.
    pub(crate) fn lay_field(&mut self, site: &Site) {
        let front = lerp(site.corners[0], site.corners[1], 0.5);
        let y = self.map.height(front);
        let poly = site.corners;
        let f = &self.map.ground.height;
        let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
        let i0 = ((lo[0] - FIELD_BANK) / f.step).floor().max(0.0) as usize;
        let j0 = ((lo[1] - FIELD_BANK) / f.step).floor().max(0.0) as usize;
        let i1 = (((hi[0] + FIELD_BANK) / f.step).ceil() as usize).min(f.nx - 1);
        let j1 = (((hi[1] + FIELD_BANK) / f.step).ceil() as usize).min(f.ny - 1);
        let mut set = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = f.pos(i, j);
                let d = crate::ground::poly_distance(&poly, p);
                if d >= FIELD_BANK || f.at(i, j) < crate::water::WATER_LEVEL || self.on_way(p, crate::game::VERGE) {
                    continue;
                }
                let t = if d <= 0.0 { 1.0 } else { 1.0 - d / FIELD_BANK };
                set.push((j * f.nx + i, t * t * (3.0 - 2.0 * t)));
            }
        }
        let f = &mut self.map.ground.height;
        for (k, t) in set {
            f.v[k] = (f.v[k] + (y - f.v[k]) * t).max(crate::water::WATER_LEVEL + 0.01);
        }
    }
}

/// Distance from p to the segment a-b.
fn seg_distance(p: P, a: P, b: P) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-6)).clamp(0.0, 1.0);
    dist(p, add(a, mul(ab, t)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::{BKind, Building};

    /// A town on one long street, homes all along it, money to spend.
    fn street(year: i32) -> (Game, P) {
        let mut g = Game::open(9);
        g.money = 1e7;
        g.year_set(year);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 30.0, y]), Way::Street, false);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = 10;
            p.building = Some(b);
        }
        (g, [x, y])
    }

    /// An airport (or airfield) beside the street near p, clearing the
    /// houses in its way; where it went.
    fn build(g: &mut Game, kind: Service, p: P) -> Result<usize, String> {
        for pl in g.plots.iter_mut() {
            if dist(pl.centre, p) < 5.5 {
                pl.building = None;
            }
        }
        g.build_service(kind, p)?;
        Ok(g.services.len() - 1)
    }

    #[test]
    fn an_airport_comes_in_1928_levels_its_field_and_carries_more_as_the_eras_pass() {
        let (mut g, [x, y]) = street(1927);
        let at = [x + 15.0, y + 1.5];
        assert!(build(&mut g, Service::Airport, at).unwrap_err().contains("1928"));
        g.year_set(1930);
        let k = build(&mut g, Service::Airport, at).unwrap();
        let s = g.services[k].clone();
        assert_eq!(s.kind.width(), 8.0);
        // The field is level.
        let hs: Vec<f32> = [0.2f32, 0.5, 0.8].iter().flat_map(|&u| [0.2f32, 0.8].map(|v| lerp(lerp(s.corners[0], s.corners[1], u), lerp(s.corners[3], s.corners[2], u), v))).map(|p| g.map.height(p)).collect();
        let (lo, hi) = hs.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(hi - lo < 0.02, "{hs:?}");
        // Nobody flies from an airport with no staff.
        assert_eq!(g.airport_passengers(k), 0.0);
        g.services[k].staff = g.services[k].staff_needed();
        let early = g.airport_passengers(k);
        assert!(early > 0.0);
        g.services[k].tech = crate::modern::tech_in(1975);
        g.year_set(1975);
        let jets = g.airport_passengers(k);
        assert!(jets > 5.0 * early, "{early} {jets}");
        g.air_week();
        assert!(g.air.fees > 0.0 && !g.air.carriers.is_empty());
        assert!(g.air_info(k).contains(&airline_name(g.air.carriers[0], 1975)));
        // Passengers want shops.
        assert!(g.air_shops() > 0.0);
    }

    #[test]
    fn runway_noise_puts_homes_off_and_an_airfield_draws_them() {
        let (mut g, [x, y]) = street(1975);
        let k = build(&mut g, Service::Airport, [x + 15.0, y + 1.5]).unwrap();
        let [a, b] = g.services[k].runway();
        let beside = add(lerp(a, b, 0.5), mul(sub(g.services[k].corners[3], g.services[k].corners[0]), 0.6));
        assert_eq!(g.air_desir(beside, Zone::Res), 0.0, "quiet with nobody flying");
        g.services[k].staff = 1;
        let loud = g.air_desir(beside, Zone::Res);
        assert!(loud < -0.05, "{loud}");
        assert!(g.air_desir(beside, Zone::Com) > loud);
        assert_eq!(g.air_desir(beside, Zone::Ind), 0.0);
        assert_eq!(g.air_desir(add(beside, [0.0, 10.0]), Zone::Res), 0.0, "far off");
        // The airfield (1975): homes near it gain.
        let (mut g, [x, y]) = street(1976);
        let k = build(&mut g, Service::Airfield, [x + 15.0, y + 1.0]).unwrap();
        g.services[k].staff = g.services[k].staff_needed();
        let c = g.services[k].centre();
        assert!(g.air_desir(add(c, [0.0, 2.0]), Zone::Res) > 0.0);
        assert_eq!(g.air_desir(add(c, [0.0, 2.0]), Zone::Com), 0.0);
    }

    #[test]
    fn the_federal_grant_pays_half_an_airport() {
        use crate::events::OfferKind;
        let (mut g, [x, y]) = street(1950);
        g.town.stats.pop = 2000;
        g.offers.made = OfferKind::ALL.iter().copied().filter(|&k| k != OfferKind::AirportGrant).collect();
        g.week = g.week.next_multiple_of(3); // offers come every third week
        g.offers_week();
        assert_eq!(g.offers.open.as_ref().map(|o| o.kind), Some(OfferKind::AirportGrant));
        g.accept_offer();
        assert!(g.town.air_grant);
        let at = [x + 15.0, y + 1.5];
        for pl in g.plots.iter_mut() {
            if dist(pl.centre, at) < 5.5 {
                pl.building = None;
            }
        }
        let full = (Service::Airport.cost() * crate::net::price_index(1950)).round();
        let (_, cost) = crate::services::place(&g, Service::Airport, at).unwrap();
        assert!((cost - full / 2.0).abs() < 2.0, "{cost} {full}");
        let money = g.money;
        g.build_service(Service::Airport, at).unwrap();
        assert!((money - g.money - cost).abs() < 1.0);
        assert!(!g.town.air_grant, "spent");
        // It lapses in 1970.
        g.town.air_grant = true;
        g.year_set(1970);
        g.air_week();
        assert!(!g.town.air_grant);
    }
}
