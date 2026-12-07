//! Keeping up with the times.
//!
//! The town's services and streets are built to the standard of their day,
//! and the day moves on. Each service (police, fire, school, hospital,
//! port) carries the technology it was built or last modernised to: 1885,
//! 1900, 1915, 1945 or 1970 (the waterworks has its own table in `water`
//! and tops out at 1915's treatment plant). Falling
//! behind costs coverage, and an unmodernised fire or police station still
//! turns out with horses in the motor age. Modernising costs money twice:
//! the refit, and higher running costs for modern equipment.
//!
//! Streets start as dirt. Paving costs money and its upkeep is higher, but
//! in the motor age dirt streets clog, slow the cars and drag down the lots
//! along them.
//!
//! The intended tension: the player can't afford to keep everything
//! current, and the parts left behind decline.

use crate::*;

/// Technology levels and the years they arrive.
pub const TECH_YEARS: [i32; 7] = [START_YEAR, 1900, 1915, POSTWAR_YEAR, MODERN_YEAR, EDGE_YEAR, RETURN_YEAR];
/// The highest technology level.
pub const TOP_TECH: u8 = 6;
/// Share of its normal coverage an outdated service gives, by eras behind.
pub const BEHIND_EFF: [f32; 7] = [1.0, 0.6, 0.3, 0.2, 0.15, 0.12, 0.1];
/// Upkeep multiplier by the technology a service runs: each generation
/// costs more to run.
pub const TECH_UPKEEP: [f64; 7] = [1.0, 1.1, 1.25, 1.45, 1.7, 1.95, 2.2];
/// Refit cost per era caught up, as a share of the build cost.
pub const MODERNISE_SHARE: f64 = 1.0;

/// Road surfaces.
pub const DIRT: u8 = 0;
pub const SETTS: u8 = 1;
pub const ASPHALT: u8 = 2;
pub const SURFACE_NAMES: [&str; 3] = ["dirt", "setts and macadam", "asphalt"];
/// Paving a tile to each surface.
pub const PAVE_COST: [f64; 3] = [0.0, 60.0, 90.0];
/// Upkeep a month per (narrow) road tile by surface.
pub const ROAD_UPKEEP: [f64; 3] = [0.4, 0.7, 0.8];
/// Motor age: road capacity and car speed by surface.
pub const SURFACE_CAPACITY: [f32; 3] = [0.7, 0.9, 1.0];
pub const SURFACE_CAR_COST: [f32; 3] = [1.4, 1.1, 1.0];
/// Motor age: desirability lots lose fronting only dirt or setts.
pub const SURFACE_DESIR: [f32; 3] = [0.10, 0.03, 0.0];

/// Desirability homes and shops lose in a town that has fallen behind the
/// times (at `backwardness` 1): families and businesses prefer a modern town.
pub const BACKWARD_DESIR: f32 = 0.10;

/// Services that modernise (the waterworks does, by its own rules).
pub fn modernises(s: SKind) -> bool {
    matches!(s, SKind::Police | SKind::Fire | SKind::School | SKind::Hospital | SKind::Port | SKind::Park | SKind::College)
}

/// The technology a service counts as having at the least: parks and
/// colleges change little before the war, so they only start falling
/// behind in 1945.
pub fn tech_floor(s: SKind) -> u8 {
    if matches!(s, SKind::Park | SKind::College) { 2 } else { 0 }
}

/// What a service runs at each technology level.
pub fn tech_name(s: SKind, tech: u8) -> &'static str {
    let t = tech.min(TOP_TECH) as usize;
    match s {
        SKind::Fire => ["horse-drawn steam pumper", "fire alarm telegraph and ladder wagon", "motor fire engines", "radio-dispatched engines and ladder trucks", "computer dispatch and paramedics", "hazmat units and thermal cameras", "GPS dispatch and community paramedics"][t],
        SKind::Police => ["foot patrols", "telephone call boxes", "motor patrol cars", "two-way radio cars", "computer dispatch and 911", "community policing and in-car computers", "body cameras and data-led patrols"][t],
        SKind::School => ["one-room schoolhouse", "graded school", "high school with laboratories", "consolidated school with buses", "open-plan school with a gym and library", "magnet school with computer labs", "STEM academy with a laptop for every pupil"][t],
        SKind::Hospital => ["infirmary", "general hospital", "X-ray rooms and modern wards", "antibiotics and surgical wings", "intensive care and scanners", "regional medical centre with MRI", "outpatient clinics and telehealth"][t],
        SKind::Port => ["timber wharf", "steam cranes", "concrete quay and electric cranes", "diesel tugs and forklifts", "container cranes", "intermodal rail terminal", "automated container terminal"][t],
        SKind::Park => ["town green", "bandstand and promenade", "playground and ball fields", "playground and ball fields", "municipal pool", "sports complex and jogging trails", "greenway, skate park and splash pad"][t],
        SKind::College => ["college hall", "college hall", "college quadrangle", "state college with dormitories", "concrete campus and research labs", "computer centre and business school", "online courses and a tech incubator"][t],
        SKind::Waterworks => water::WATER_TECH_NAMES[t.min(2)],
        _ => "",
    }
}

impl World {
    /// The best technology available this year (0, 1 or 2).
    pub fn tech_now(&self) -> u8 {
        TECH_YEARS.iter().rposition(|&y| self.year() >= y).unwrap_or(0) as u8
    }

    /// The best technology a service can have this year (the waterworks
    /// stops at the 1915 treatment plant).
    pub fn tech_for(&self, s: SKind) -> u8 {
        if s == SKind::Waterworks { self.tech_now().min(2) } else { self.tech_now() }
    }

    /// The best road surface available: setts any time, asphalt from 1915.
    pub fn surface_now(&self) -> u8 {
        if self.tech_now() >= 2 { ASPHALT } else { SETTS }
    }

    /// Eras a service is behind (0 when up to date or not a modernising service).
    pub fn behind(&self, i: usize) -> u8 {
        match self.tiles[i].kind {
            Kind::Service(s) if modernises(s) || s == SKind::Waterworks => self.tech_for(s).saturating_sub(self.tiles[i].tech.max(tech_floor(s))),
            _ => 0,
        }
    }

    /// Cost of bringing service `i` up to date (0 if it is).
    pub fn modernise_cost(&self, i: usize) -> f64 {
        let Kind::Service(s) = self.tiles[i].kind else { return 0.0 };
        let now = self.tech_for(s);
        let tech = self.tiles[i].tech.max(tech_floor(s));
        if tech >= now {
            return 0.0;
        }
        if s == SKind::Waterworks {
            water::WATER_UPGRADE_COST[now as usize]
        } else if modernises(s) {
            MODERNISE_SHARE * s.build_cost() * (now - tech) as f64
        } else {
            0.0
        }
    }

    /// Does a fire or police station turn out with motors?
    pub fn motorised(&self, i: usize) -> bool {
        self.tiles[i].tech >= 2
    }

    /// The best surface of the roads a lot fronts (None if it fronts none).
    pub fn frontage_surface(&self, i: usize) -> Option<u8> {
        self.frontage(i).filter(|&j| self.tiles[j].kind.is_road()).map(|j| self.road_surface(j)).max()
    }

    /// A road tile's surface (wide roads and raised decks are paved).
    pub fn road_surface(&self, i: usize) -> u8 {
        let t = &self.tiles[i];
        if t.wide || t.deck.is_some() { ASPHALT.max(t.paved) } else { t.paved }
    }

    /// How far the town has fallen behind (0 up to date .. 1): its services,
    /// weighted by how many eras behind, and in the motor age its streets.
    pub fn backwardness(&self) -> f32 {
        let (mut behind, mut svc) = (0.0f32, 0.0f32);
        let (mut bad, mut roads) = (0.0f32, 0.0f32);
        let want = self.surface_now();
        for i in 0..N {
            let t = &self.tiles[i];
            match t.kind {
                Kind::Service(s) if modernises(s) || s == SKind::Waterworks => {
                    svc += 1.0;
                    behind += (self.behind(i) as f32 / 2.0).min(1.0);
                }
                k if k.is_road() && k != Kind::Depot && t.connected => {
                    roads += 1.0;
                    if self.road_surface(i) < want {
                        bad += 1.0;
                    }
                }
                _ => {}
            }
        }
        let svc_part = if svc > 0.0 { behind / svc } else { 0.0 };
        let road_part = if self.era2() && roads > 0.0 { bad / roads } else { 0.0 };
        if self.era2() { 0.6 * svc_part + 0.4 * road_part } else { svc_part }
    }

    /// What it would cost to bring the whole town up to date, and what's behind:
    /// (cost, outdated services, unpaved or outdated road tiles, road tiles).
    pub fn modernise_bill(&self) -> (f64, u32, u32, u32) {
        let (mut cost, mut svc, mut bad, mut roads) = (0.0, 0u32, 0u32, 0u32);
        let want = self.surface_now();
        for i in 0..N {
            let c = self.modernise_cost(i);
            if c > 0.0 {
                cost += c;
                svc += 1;
            }
            if self.tiles[i].kind.is_road() && self.tiles[i].kind != Kind::Depot && self.tiles[i].connected {
                roads += 1;
                if self.road_surface(i) < want {
                    bad += 1;
                    cost += PAVE_COST[want as usize];
                }
            }
        }
        (cost, svc, bad, roads)
    }

    /// January news: what has fallen behind, and the bill.
    pub(crate) fn modern_month(&mut self) {
        if self.month % 12 != 0 {
            return;
        }
        let y = self.year();
        let new_tech = TECH_YEARS[1..].contains(&y);
        let reminder = y >= 1900 && (y - 1900) % 3 == 0;
        if !new_tech && !reminder {
            return;
        }
        if new_tech {
            let what = if y == 1900 {
                "1900: telephone call boxes for the police, fire alarm telegraphs, graded schools and general hospitals."
            } else {
                "1915: motor fire engines and patrol cars, high schools, asphalt streets. Horses can't keep up with motor traffic."
            };
            self.say(what);
        }
        let (cost, svc, bad, roads) = self.modernise_bill();
        if svc == 0 && bad * 10 < roads {
            return;
        }
        let mut parts = Vec::new();
        let mut by_kind: Vec<(SKind, u32)> = Vec::new();
        for i in 0..N {
            if let Kind::Service(s) = self.tiles[i].kind
                && self.modernise_cost(i) > 0.0
            {
                match by_kind.iter_mut().find(|(k, _)| *k == s) {
                    Some((_, n)) => *n += 1,
                    None => by_kind.push((s, 1)),
                }
            }
        }
        for (s, n) in by_kind {
            let name = s.name().to_lowercase();
            parts.push(format!("{n} {} out of date", if n == 1 { name } else { format!("{name}s") }));
        }
        if roads > 0 && bad > 0 {
            parts.push(format!("{}% of streets {}", bad * 100 / roads, if self.surface_now() == ASPHALT { "not yet asphalt" } else { "still dirt" }));
        }
        self.say(&format!(
            "Behind the times: {}. Bringing the town up to date would cost ${:.0} (use a service's tool on it to modernise; drag Road over a street to pave it).",
            parts.join(", "),
            cost
        ));
    }
}
