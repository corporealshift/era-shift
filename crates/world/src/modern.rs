//! Keeping up with the times, as the tile game's modern.rs: services run
//! the technology they were built (or last refitted) with, fall behind as
//! new technology comes, and cost more to run each generation; streets are
//! dirt, setts or asphalt and can be paved; in the motor age dirt and setts
//! slow cars and put people off, and a town behind the times loses
//! families and trade.

use crate::era;
use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Seg, Way};
use crate::services::Service;

/// Technology levels and the years they arrive.
pub const TECH_YEARS: [i32; 7] = [1885, 1900, 1915, era::POSTWAR_YEAR, era::MODERN_YEAR, era::EDGE_YEAR, 2000];
pub const TOP_TECH: u8 = 6;
/// Share of its normal cover an outdated service gives, by eras behind.
pub const BEHIND_EFF: [f32; 3] = [1.0, 0.6, 0.3];
/// Upkeep multiplier by the technology a service runs.
pub const TECH_UPKEEP: [f64; 7] = [1.0, 1.1, 1.25, 1.45, 1.7, 1.95, 2.2];
/// Refit cost per era caught up, as a share of the build cost, and the
/// most a refit costs however far behind: always well under building new
/// (Kyle, 10 Dec: "refits should be cheaper for everything. not the full
/// price of building new"; it was the whole price for each era).
pub const MODERNISE_SHARE: f64 = 1.0 / 3.0;
pub const MODERNISE_MAX: f64 = 2.0 / 3.0;

/// What refitting something that cost `build` new costs, `steps` eras
/// behind (in 1885 dollars).
pub fn refit_price(build: f64, steps: u8) -> f64 {
    build * (MODERNISE_SHARE * steps as f64).min(MODERNISE_MAX)
}

pub const DIRT: u8 = 0;
pub const SETTS: u8 = 1;
pub const ASPHALT: u8 = 2;
pub const SURFACE_NAMES: [&str; 3] = ["dirt", "setts and macadam", "asphalt"];
/// Paving a unit of street to each surface: half what a new street costs
/// for setts, three quarters for asphalt. It was 60 and 90, half as much
/// again as the street and more (Kyle, in 1891: "it's _incredibly_
/// expensive to upgrade roads"; "upgrading a few tile stretch of road
/// costs me like $300").
pub const PAVE_COST: [f64; 3] = [0.0, 20.0, 30.0];
/// Upkeep a month per unit of street by surface, at full wages
/// (`Game::seg_upkeep` scales it by them). Paved streets were 0.7 and
/// 0.8: a 1932 town spent 40-45% of its income on them (Kyle chose
/// "both balance fixes on the budget": this and the wages).
pub const ROAD_UPKEEP: [f64; 3] = [0.4, 0.5, 0.55];
/// Motor age: road capacity and car speed by surface.
pub const SURFACE_CAPACITY: [f32; 3] = [0.7, 0.9, 1.0];
pub const SURFACE_CAR_COST: [f32; 3] = [1.4, 1.1, 1.0];
/// Motor age: desirability plots lose fronting dirt or setts.
pub const SURFACE_DESIR: [f32; 3] = [0.10, 0.03, 0.0];
/// Desirability homes and shops lose in a town fully behind the times.
pub const BACKWARD_DESIR: f32 = 0.10;

/// Services that modernise (the waterworks does, by its own rules).
pub fn modernises(s: Service) -> bool {
    matches!(s, Service::Police | Service::Fire | Service::School | Service::Hospital | Service::Park | Service::College | Service::Port | Service::Airport | Service::Depot | Service::FreightDepot)
}

/// The least technology a service counts as having: parks and colleges
/// change little before the war.
pub fn tech_floor(s: Service) -> u8 {
    if matches!(s, Service::Park | Service::College | Service::Airport) { 2 } else { 0 }
}

/// What a service runs at each technology level.
pub fn tech_name(s: Service, tech: u8) -> &'static str {
    let t = tech.min(TOP_TECH) as usize;
    match s {
        Service::Fire => ["horse-drawn steam pumper", "fire alarm telegraph and ladder wagon", "motor fire engines", "radio-dispatched engines and ladder trucks", "computer dispatch and paramedics", "hazmat units and thermal cameras", "GPS dispatch and community paramedics"][t],
        Service::Police => ["foot patrols", "telephone call boxes", "motor patrol cars", "two-way radio cars", "computer dispatch and 911", "community policing and in-car computers", "body cameras and data-led patrols"][t],
        Service::School => ["one-room schoolhouse", "graded school", "high school with laboratories", "consolidated school with buses", "open-plan school with a gym and library", "magnet school with computer labs", "STEM academy with a laptop for every pupil"][t],
        Service::Hospital => ["infirmary", "general hospital", "X-ray rooms and modern wards", "antibiotics and surgical wings", "intensive care and scanners", "regional medical centre with MRI", "outpatient clinics and telehealth"][t],
        Service::Park => ["town green", "bandstand and promenade", "playground and ball fields", "playground and ball fields", "municipal pool", "sports complex and jogging trails", "greenway, skate park and splash pad"][t],
        Service::College => ["college hall", "college hall", "college quadrangle", "state college with dormitories", "concrete campus and research labs", "computer centre and business school", "online courses and a tech incubator"][t],
        Service::Port => ["timber wharf", "steam cranes", "concrete quay and electric cranes", "diesel tugs and forklifts", "container cranes", "intermodal rail terminal", "automated container terminal"][t],
        Service::Airport => ["grass field", "grass field", "grass field and hangars", "paved runways and a terminal", "jet runway and terminal", "regional airport and parking garage", "regional airport with jet bridges"][t],
        Service::Depot => ["wayside passenger depot", "brick junction station", "interurban passenger station", "suburban commuter station", "regional passenger hub", "commuter rail terminal", "modern transit station"][t],
        Service::FreightDepot => ["timber goods shed", "expanded freight house", "brick goods station", "motor-rail transfer depot", "regional freight yard", "intermodal rail depot", "automated container hub"][t],
        Service::Waterworks => crate::utilities::WATER_TECH_NAMES[t.min(crate::utilities::WATER_TOP as usize)],
        Service::Power => crate::power::PLANTS[(tech as usize).min(crate::power::PLANTS.len() - 1)].name,
        _ => "",
    }
}

/// The technology available in `year`.
pub fn tech_in(year: i32) -> u8 {
    TECH_YEARS.iter().rposition(|&y| year >= y).unwrap_or(0) as u8
}

/// The best surface there is in `year`: setts any time, asphalt from 1915.
pub fn surface_in(year: i32) -> u8 {
    if year >= era::SHIFT_YEAR { ASPHALT } else { SETTS }
}

impl Seg {
    /// What it's laid with: what it was built with, or paved since.
    pub fn surface(&self) -> u8 {
        let base = match self.way {
            Way::Lane => {
                if self.built >= 1930 { SETTS } else { DIRT } // macadam
            }
            Way::Street => match self.built {
                ..1895 => DIRT,
                ..1915 => SETTS,
                _ => ASPHALT,
            },
            Way::Avenue | Way::Boulevard => {
                if self.built < 1915 { SETTS } else { ASPHALT }
            }
            Way::Expressway | Way::Rail => ASPHALT,
        };
        base.max(self.paved)
    }
}

/// One service that can be brought up to date (`Game::upgrade_list`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpgradeItem {
    pub k: usize,
    pub cost: f64,
    pub behind: u8,
    /// A station past its capacity (expanding it relieves it).
    pub crowded: bool,
    /// People living and working within its reach.
    pub served: u32,
}

/// What Upgrade all would do: `can` of the `all` waiting for `cost`, of
/// `total` for every one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UpgradePlan {
    pub all: usize,
    pub can: usize,
    pub cost: f64,
    pub total: f64,
}

impl Game {
    pub fn tech_now(&self) -> u8 {
        tech_in(self.year())
    }

    /// The best a service can have this year.
    pub fn tech_for(&self, s: Service) -> u8 {
        match s {
            Service::Waterworks => self.water_tech(),
            Service::Power => self.plant_now(),
            // A small depot can always be expanded at least one tier if the town outgrows it.
            Service::Depot | Service::FreightDepot => self.tech_now().max(1),
            _ => self.tech_now(),
        }
    }

    /// Eras service k is behind (0 when up to date, or not one that
    /// modernises).
    pub fn behind(&self, k: usize) -> u8 {
        let s = &self.services[k];
        if modernises(s.kind) || s.kind == Service::Waterworks {
            self.tech_for(s.kind).saturating_sub(s.tech.max(tech_floor(s.kind)))
        } else {
            0
        }
    }

    /// What bringing service k up to date costs (0 if it is).
    pub fn modernise_cost(&self, k: usize) -> f64 {
        let s = &self.services[k];
        let now = self.tech_for(s.kind);
        let tech = s.tech.max(tech_floor(s.kind));
        if tech >= now {
            return 0.0;
        }
        let c = if s.kind == Service::Waterworks || modernises(s.kind) {
            refit_price(s.cost(), now - tech)
        } else {
            0.0
        };
        (c * price_index(self.year())).round()
    }

    /// Check a refit of service k: its cost and what it will run.
    pub fn plan_modernise(&self, k: usize) -> Result<(f64, &'static str), String> {
        let s = &self.services[k];
        if s.kind.is_landmark() {
            return Err(format!("The {} never needs bringing up to date", s.kind.name().to_lowercase()));
        }
        if !modernises(s.kind) && s.kind != Service::Waterworks {
            return Err(format!("A {} doesn't modernise", s.kind.name().to_lowercase()));
        }
        let cost = self.modernise_cost(k);
        if cost <= 0.0 {
            return Err(format!("Up to date: {}", tech_name(s.kind, s.tech.max(tech_floor(s.kind)))));
        }
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok((cost, tech_name(s.kind, self.tech_for(s.kind))))
    }

    /// Refit service k with this year's technology.
    pub fn modernise(&mut self, k: usize) -> Result<(f64, &'static str), String> {
        if self.services[k].kind == Service::Mall {
            return self.redevelop(k).map(|c| (c, "Town centre"));
        }
        let r = self.plan_modernise(k)?;
        self.services[k].tech = self.tech_for(self.services[k].kind);
        self.money -= r.0;
        Ok(r)
    }

    /// The stations past their capacity (service indices).
    pub fn crowded_stations(&self) -> Vec<usize> {
        crate::rail::Rail::new(self).station_loads(self).into_iter().filter(|(_, l)| l.ratio() > 1.0).map(|(k, _)| k).collect()
    }

    /// The services that can be brought up to date, most wanted first:
    /// crowded stations, then the furthest behind, then those serving the
    /// most people. (Kyle: "it's really hard to see which services need
    /// to upgrade. and an 'upgrade all' button would be useful".)
    pub fn upgrade_list(&self) -> Vec<UpgradeItem> {
        let crowded = self.crowded_stations();
        let mut out: Vec<UpgradeItem> = (0..self.services.len())
            .filter_map(|k| {
                let s = &self.services[k];
                if s.kind == Service::Mall || s.kind.is_landmark() {
                    return None;
                }
                let cost = self.modernise_cost(k);
                if cost <= 0.0 {
                    return None;
                }
                // Those living and working round it (its reach is in
                // minutes, so a fixed neighbourhood stands in).
                let r = 6.0;
                let c = s.centre();
                let served = self
                    .plots
                    .iter()
                    .filter(|p| dist(p.centre, c) <= r)
                    .filter_map(|p| p.building)
                    .filter(|b| !b.abandoned)
                    .map(|b| b.occ as u32)
                    .sum();
                Some(UpgradeItem { k, cost, behind: self.behind(k), crowded: crowded.contains(&k), served })
            })
            .collect();
        out.sort_by(|a, b| b.crowded.cmp(&a.crowded).then(b.behind.cmp(&a.behind)).then(b.served.cmp(&a.served)));
        out
    }

    /// The money Upgrade all leaves in hand: about a month of the town's
    /// costs.
    pub fn upgrade_reserve(&self) -> f64 {
        self.town.stats.expenses * crate::calendar::WEEKS as f64 / 12.0
    }

    /// Upgrade all: bring services up to date, most wanted first, as far
    /// as the money goes, keeping about a month of costs in hand and
    /// never borrowing (one too dear is passed over for cheaper ones
    /// further down). What it did, and what it spent.
    pub fn upgrade_all(&mut self) -> (Vec<usize>, f64) {
        let keep = self.upgrade_reserve();
        let (mut done, mut spent) = (Vec::new(), 0.0);
        for it in self.upgrade_list() {
            if self.money - it.cost < keep {
                continue;
            }
            if let Ok((c, _)) = self.modernise(it.k) {
                done.push(it.k);
                spent += c;
            }
        }
        (done, spent)
    }

    /// What Upgrade all would do now: how many of how many, for how much.
    pub fn upgrade_all_plan(&self) -> UpgradePlan {
        let keep = self.upgrade_reserve();
        let list = self.upgrade_list();
        let mut money = self.money;
        let mut plan = UpgradePlan { all: list.len(), total: list.iter().map(|i| i.cost).sum(), ..Default::default() };
        for it in &list {
            if money - it.cost >= keep {
                money -= it.cost;
                plan.can += 1;
                plan.cost += it.cost;
            }
        }
        plan
    }

    /// Does fire or police service k turn out with motors?
    pub fn motorised(&self, k: usize) -> bool {
        self.services[k].tech >= 2
    }

    /// The street segment to pave at p, and what paving it costs.
    pub fn plan_pave(&self, p: P) -> Result<(usize, u8, f64), String> {
        let s = self.net.nearest_on(p, 1.0, |s| s.way.is_road()).ok_or("Click a street to pave it")?.0;
        let g = &self.net.segs[s];
        let bz = self.net.bez(s);
        if g.county {
            return Err("The county keeps that road".into());
        }
        if !self.owns_line(&bz) {
            return Err("The town doesn't own that land (buy it with the Land tool)".into());
        }
        let want = surface_in(self.year());
        if g.surface() >= want {
            return Err(format!("Already {}", SURFACE_NAMES[g.surface() as usize]));
        }
        let lanes = match g.way {
            Way::Avenue => 1.5,
            Way::Boulevard => 2.0,
            _ => 1.0,
        };
        let cost = (length(&bz) as f64 * PAVE_COST[want as usize] * lanes * price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok((s, want, cost))
    }

    /// Pave the street at p with the best surface there is.
    pub fn pave(&mut self, p: P) -> Result<(f64, &'static str), String> {
        let (s, want, cost) = self.plan_pave(p)?;
        self.net.segs[s].paved = want;
        self.money -= cost;
        Ok((cost, SURFACE_NAMES[want as usize]))
    }

    /// How far the town has fallen behind (0 up to date .. 1): its
    /// services, by eras behind, and in the motor age its streets.
    pub fn backwardness(&self) -> f32 {
        let (mut behind, mut svc) = (0.0f32, 0.0f32);
        for k in 0..self.services.len() {
            let s = self.services[k].kind;
            // Depots feel real crowding from station traffic rather than calendar backwardness.
            if (modernises(s) && !matches!(s, Service::Depot | Service::FreightDepot)) || s == Service::Waterworks {
                svc += 1.0;
                behind += (self.behind(k) as f32 / 2.0).min(1.0);
            }
        }
        let svc_part = if svc > 0.0 { behind / svc } else { 0.0 };
        if self.year() < era::SHIFT_YEAR {
            return svc_part;
        }
        let (bad, all) = self.unpaved();
        let road_part = if all > 0.0 { bad / all } else { 0.0 };
        0.6 * svc_part + 0.4 * road_part
    }

    /// The length of the town's streets not yet up to date, and of all of
    /// them.
    pub fn unpaved(&self) -> (f32, f32) {
        let want = surface_in(self.year());
        let (mut bad, mut all) = (0.0, 0.0);
        for (s, g) in self.net.segs.iter().enumerate() {
            if !g.way.is_road() || g.county || g.way == Way::Lane {
                continue;
            }
            let l = length(&self.net.bez(s));
            all += l;
            if g.surface() < want {
                bad += l;
            }
        }
        (bad, all)
    }

    /// January news: new technology, and what has fallen behind.
    pub(crate) fn modern_week(&mut self) {
        if !self.new_year() {
            return;
        }
        let y = self.year();
        let new_tech = TECH_YEARS[1..].contains(&y);
        let reminder = y >= 1900 && (y - 1900) % 3 == 0;
        if !new_tech && !reminder {
            return;
        }
        if new_tech {
            let what = match y {
                1900 => "1900: telephone call boxes for the police, fire alarm telegraphs, graded schools and general hospitals.",
                1915 => "1915: motor fire engines and patrol cars, high schools, asphalt streets. Horses can't keep up with motor traffic.",
                1945 => "1945: two-way radio cars, consolidated schools with buses, antibiotics. The old stations look tired.",
                1970 => "1970: computer dispatch and 911, intensive care, open-plan schools and municipal pools.",
                1985 => "1985: medical centres, magnet schools, in-car computers.",
                _ => "2000: telehealth, laptops for every pupil, greenways and splash pads.",
            };
            self.say(what);
        }
        let mut by_kind: Vec<(Service, u32)> = Vec::new();
        let mut cost = 0.0;
        for k in 0..self.services.len() {
            let c = self.modernise_cost(k);
            if c > 0.0 {
                cost += c;
                let s = self.services[k].kind;
                match by_kind.iter_mut().find(|(t, _)| *t == s) {
                    Some((_, n)) => *n += 1,
                    None => by_kind.push((s, 1)),
                }
            }
        }
        let (bad, all) = self.unpaved();
        let want = surface_in(y);
        if want == ASPHALT {
            let pi = price_index(y);
            cost += bad as f64 * PAVE_COST[ASPHALT as usize] * pi;
        }
        if by_kind.is_empty() && bad * 10.0 < all {
            return;
        }
        let mut parts: Vec<String> = by_kind
            .iter()
            .map(|(s, n)| {
                let name = s.name().to_lowercase();
                format!("{n} {} out of date", if *n == 1 { name } else { format!("{name}s") })
            })
            .collect();
        if all > 0.0 && bad > 0.0 {
            parts.push(format!("{:.0}% of streets {}", bad * 100.0 / all, if want == ASPHALT { "not yet asphalt" } else { "still dirt" }));
        }
        self.say(&format!(
            "Behind the times: {}. Bringing the town up to date would cost ${cost:.0} (use a service's tool on it to modernise; the Pave tool on a street to pave it).",
            parts.join(", ")
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::straight;

    #[test]
    fn a_refit_costs_a_third_of_new_an_era_and_never_as_much_as_new() {
        assert!((refit_price(900.0, 1) - 300.0).abs() < 1e-9);
        assert!((refit_price(900.0, 2) - 600.0).abs() < 1e-9);
        assert!((refit_price(900.0, 5) - 600.0).abs() < 1e-9);
        assert_eq!(refit_price(900.0, 0), 0.0);
    }

    #[test]
    fn a_service_is_upgraded_from_its_card() {
        // Kyle: "you should be able to upgrade services from the info
        // screen".
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1890);
        g.build_way(&straight([x, y], [x + 12.0, y]), Way::Street, false);
        let at = [x + 4.0, y + 1.5];
        g.build_service(Service::Police, at).unwrap();
        let k = g.services.len() - 1;
        let p = g.services[k].centre();
        let card = g.inspect(p).unwrap();
        let up = card.upgrade.expect("a police station has an upgrade button");
        assert!(up.refused.as_deref().is_some_and(|w| w.starts_with("Up to date")), "{up:?}");
        assert!(g.upgrade_at(p).is_err());
        g.year_set(1916);
        let card = g.inspect(p).unwrap();
        let up = card.upgrade.unwrap();
        assert!(up.refused.is_none() && up.label.starts_with("Upgrade to motor"), "{up:?}");
        assert!(card.problems.iter().any(|l| l.contains("Upgrade below")), "{:?}", card.problems);
        // Short of money: greyed out, with the price and why.
        let cost = g.modernise_cost(k);
        g.money = cost - 1.0;
        let up = g.inspect(p).unwrap().upgrade.unwrap();
        assert!(up.refused.as_deref().is_some_and(|w| w.starts_with("Not enough money")) && up.label.contains(&format!("${cost:.0}")), "{up:?}");
        g.money = 1e7;
        let mark = g.undo_mark();
        let (paid, what) = g.upgrade_at(p).unwrap();
        assert!((paid - cost).abs() < 1e-6 && what.contains("motor") && g.motorised(k) && g.behind(k) == 0);
        // Undone (Ctrl+Z, as the card's button does it): the money back,
        // the old equipment again; then done once more.
        let step = g.undo_step(mark, "upgrade").expect("an upgrade can be undone");
        g.undo(step).unwrap();
        assert!((g.money - 1e7).abs() < 1e-6 && g.behind(k) == 2, "money {} behind {}", g.money, g.behind(k));
        g.upgrade_at(p).unwrap();
        // Up to date again: greyed out.
        assert_eq!(g.upgrade_offer(k).map(|u| u.refused.is_some()), Some(true));
    }

    #[test]
    fn upgrade_all_goes_as_far_as_the_money_and_keeps_a_month_in_hand() {
        // Kyle: "an 'upgrade all' button would be useful".
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1890);
        g.build_way(&straight([x, y], [x + 30.0, y]), Way::Street, false);
        for i in 0..3 {
            g.build_service(Service::Police, [x + 4.0 + 9.0 * i as f32, y + 1.5]).unwrap();
        }
        assert!(g.upgrade_list().is_empty(), "nothing behind in 1890");
        g.year_set(1916);
        let list = g.upgrade_list();
        assert_eq!(list.len(), 3, "{list:?}");
        assert!(list.iter().all(|i| i.behind == 2 && i.cost > 0.0));
        let each = list[0].cost;
        // Money for two and the month's reserve, not three.
        g.town.stats.expenses = 400.0;
        let keep = g.upgrade_reserve();
        assert!(keep > 0.0);
        g.money = keep + 2.0 * each + each / 2.0;
        let plan = g.upgrade_all_plan();
        assert_eq!((plan.all, plan.can), (3, 2), "{plan:?}");
        assert!((plan.cost - 2.0 * each).abs() < 1e-6 && (plan.total - 3.0 * each).abs() < 1e-6);
        let (done, spent) = g.upgrade_all();
        assert_eq!(done.len(), 2);
        assert!((spent - plan.cost).abs() < 1e-6 && g.money >= keep, "spent {spent}, left {}", g.money);
        assert_eq!(g.upgrade_list().len(), 1);
        // Short of everything: nothing done, nothing borrowed.
        g.money = keep;
        let debt = g.debt();
        assert_eq!(g.upgrade_all_plan().can, 0);
        assert!(g.upgrade_all().0.is_empty() && g.money == keep && g.debt() == debt);
        // Money enough: the last one too, and the list is empty.
        g.money = 1e7;
        assert_eq!(g.upgrade_all().0.len(), 1);
        assert!(g.upgrade_list().is_empty());
    }

    #[test]
    fn services_fall_behind_and_streets_get_paved() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1890);
        g.build_way(&straight([x, y], [x + 12.0, y]), Way::Street, false);
        let mid = [x + 6.0, y];
        let s = g.net.nearest_on(mid, 1.0, |s| s.way == Way::Street).unwrap().0;
        assert_eq!(g.net.segs[s].surface(), DIRT);
        g.build_service(Service::Police, [x + 4.0, y + 1.5]).unwrap();
        let k = g.services.len() - 1;
        assert_eq!(g.behind(k), 0);
        g.year_set(1916);
        assert_eq!(g.behind(k), 2, "two eras behind by 1916");
        let before = g.backwardness();
        assert!(before > 0.5, "{before}");
        let money = g.money;
        let (cost, what) = g.modernise(k).unwrap();
        assert!(cost > 0.0 && g.money < money && what.contains("motor"));
        assert!(g.motorised(k) && g.behind(k) == 0);
        let (cost, what) = g.pave(mid).unwrap();
        assert!(cost > 0.0 && what == "asphalt");
        assert!(g.net.segs.iter().filter(|g| g.way == Way::Street).any(|g| g.surface() == ASPHALT));
        assert!(g.backwardness() < before);
        assert!(g.pave(mid).is_err(), "already asphalt");
    }
}
