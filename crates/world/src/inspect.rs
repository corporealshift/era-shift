//! What the Info tool shows of a building: what it is, how it's doing,
//! and what's wrong with it and why. (Kyle: "it was hard for me to see at
//! first why my power plant had no workers".)

use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::{BKind, Zone};
use crate::route::{self, Graph, Search, Spot, CAR, COMMUTE_BUDGET, RIDE, WALK};
use crate::services::Service;

/// Missing service or hazard hurting a building, in priority order for map badges.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Need {
    Fire,
    Flooded,
    NoRoad,
    NoPower,
    FoulWater,
    NoWater,
    NoWorkers,
    /// A public building one era behind the times.
    Behind,
    /// Two or more eras behind, or a station crowded past its capacity
    /// that expanding would relieve.
    Behind2,
    /// A station crowded past its capacity that can't be expanded yet:
    /// another along the line would relieve it.
    Crowded,
}

impl Need {
    pub const ALL: [Need; 10] = [
        Need::Fire,
        Need::Flooded,
        Need::NoRoad,
        Need::NoPower,
        Need::FoulWater,
        Need::NoWater,
        Need::NoWorkers,
        Need::Behind,
        Need::Behind2,
        Need::Crowded,
    ];

    /// The public building's own state, not a service missing from it.
    pub fn upkeep(self) -> bool {
        matches!(self, Need::Behind | Need::Behind2 | Need::Crowded)
    }

    pub fn label(self) -> &'static str {
        match self {
            Need::Fire => "On fire",
            Need::Flooded => "Flooded",
            Need::NoRoad => "No road",
            Need::NoPower => "No power",
            Need::FoulWater => "Foul water",
            Need::NoWater => "No piped water",
            Need::NoWorkers => "Short of workers",
            Need::Behind => "One era behind",
            Need::Behind2 => "Badly behind the times",
            Need::Crowded => "Station crowded",
        }
    }

    pub fn color(self) -> [f32; 4] {
        match self {
            Need::Fire => [0.95, 0.25, 0.12, 1.0],
            Need::Flooded => [0.18, 0.56, 0.96, 1.0],
            Need::NoRoad => [0.92, 0.24, 0.28, 1.0],
            Need::NoPower => [0.98, 0.78, 0.12, 1.0],
            Need::FoulWater => [0.68, 0.34, 0.78, 1.0],
            Need::NoWater => [0.16, 0.68, 0.92, 1.0],
            Need::NoWorkers => [0.95, 0.56, 0.16, 1.0],
            Need::Behind => [0.93, 0.62, 0.10, 1.0],
            Need::Behind2 => [0.86, 0.20, 0.18, 1.0],
            Need::Crowded => [0.55, 0.30, 0.80, 1.0],
        }
    }
}

/// One floating warning marker on the map for a building missing a service it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildingNeed {
    pub pos: P,
    pub need: Need,
    pub plot: Option<usize>,
    pub site: Option<usize>,
    pub height: f32,
}

/// A building's (or a plot's) card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inspect {
    pub title: String,
    /// What's wrong and why, shown first.
    pub problems: Vec<String>,
    /// The rest: one fact a line.
    pub lines: Vec<String>,
    /// Its outline on the map.
    pub outline: Vec<P>,
    /// A road's card: its segment, and its edges along it (left and right
    /// points, in pairs), to outline it by (a curved road's outline isn't
    /// convex).
    pub road: Option<usize>,
    pub strip: Vec<[P; 2]>,
    /// A service's card: bringing it up to date, for the card's button.
    pub upgrade: Option<Upgrade>,
    /// A service's card: expanding it to its next size where it stands
    /// (`expand`), for the card's other button; and where it would stand.
    pub expand: Option<Upgrade>,
    pub expand_to: Option<[P; 4]>,
}

/// What a service's card offers to bring it up to date (Kyle: "you
/// should be able to upgrade services from the info screen").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Upgrade {
    /// The button's words: "Upgrade to motor engines, $420".
    pub label: String,
    /// Why it can't be done now: the button greyed out, this its tip.
    pub refused: Option<String>,
}

/// Who lives within a commute of a workplace, as the week's commute
/// would find them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    /// Its street is joined to the way into the valley (else no one
    /// comes).
    pub joined: bool,
    /// People who could come to work there (car owners by car, the rest
    /// on foot or by streetcar), and of them those out of work.
    pub workers: f32,
    pub jobless: f32,
    /// The nearest homes, in minutes (infinite: none anywhere).
    pub nearest: f32,
}

/// A note split into lines: "; " and new lines part them, each
/// starting with a capital.
fn lines_of(text: &str) -> Vec<String> {
    text.split('\n')
        // (The plant's own short-of-staff note: the card says why.)
        .filter(|l| !l.starts_with("Short of staff"))
        .flat_map(|l| l.split("; "))
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            // "$+40 a month", "$-14 a month": in words.
            if let Some(n) = l.strip_prefix("$+").or(l.strip_prefix("$-")).and_then(|r| r.strip_suffix(" a month")) {
                return format!("{} ${n} a month", if l.starts_with("$+") { "Makes" } else { "Loses" });
            }
            sentence(l)
        })
        .collect()
}

impl Game {
    /// The card for whatever stands at p: a service, or a plot (built
    /// on, zoned or bare).
    pub fn inspect(&self, p: P) -> Option<Inspect> {
        if let Some(k) = self.shed_at(p) {
            return Some(self.inspect_shed(k));
        }
        if let Some(k) = self.service_at(p) {
            return Some(self.inspect_site(k));
        }
        if let Some(k) = self.plot_at(p) {
            return Some(self.inspect_plot(k));
        }
        self.road_at(p).map(|s| self.inspect_road(s))
    }

    /// What the card's upgrade button offers for service k: a refit to
    /// the day's technology (a dead mall: redeveloping it), or why not;
    /// nothing for a service that never changes.
    pub fn upgrade_offer(&self, k: usize) -> Option<Upgrade> {
        let s = &self.services[k];
        if s.kind == Service::Mall {
            return Some(match self.plan_redevelop(k) {
                Ok(c) => Upgrade { label: format!("Redevelop as a town centre, ${c:.0}"), refused: None },
                Err(why) => Upgrade { label: "Redevelop as a town centre".into(), refused: Some(why) },
            });
        }
        if s.kind.is_landmark() || !(crate::modern::modernises(s.kind) || s.kind == Service::Waterworks) {
            return None;
        }
        let cost = self.modernise_cost(k);
        // Mid-sentence: "Upgrade to filtration and chlorination plant".
        let low = |t: &str| {
            let mut c = t.chars();
            c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
        };
        let next = low(crate::modern::tech_name(s.kind, self.tech_for(s.kind)));
        Some(match self.plan_modernise(k) {
            Ok((c, _)) => Upgrade { label: format!("Upgrade to {next}, ${c:.0}"), refused: None },
            Err(why) if cost > 0.0 => Upgrade { label: format!("Upgrade to {next}, ${cost:.0}"), refused: Some(why) },
            Err(why) => Upgrade { label: why.clone(), refused: Some(why) },
        })
    }

    /// The card's upgrade button, for the service standing at p: its
    /// cost and what it runs now, or why not.
    pub fn upgrade_at(&mut self, p: P) -> Result<(f64, &'static str), String> {
        let k = self.service_at(p).ok_or("Nothing there to upgrade")?;
        match self.upgrade_offer(k) {
            None => Err(format!("A {} doesn't change with the times", self.services[k].kind.name().to_lowercase())),
            Some(Upgrade { refused: Some(why), .. }) => Err(why),
            Some(_) => self.modernise(k),
        }
    }

    /// The card for engine shed k (`loops`).
    pub fn inspect_shed(&self, k: usize) -> Inspect {
        let shed = self.sheds[k];
        let mut out = Inspect { title: "Engine shed".into(), outline: shed.outline().to_vec(), ..Default::default() };
        out.lines.push("A train runs in to the end of the line and the doors close behind it".into());
        out.lines.push("Inside, its engine is turned and put on the other end of the train; the doors open and it comes out engine first".into());
        out.lines.push(format!("Built {}; upkeep ${:.0} a month (railway)", shed.built, crate::loops::SHED_UPKEEP));
        out
    }

    /// The road segment at p (over it, or its sidewalk).
    pub fn road_at(&self, p: P) -> Option<usize> {
        self.net.nearest_on(p, 1.5, |s| s.way.is_road()).filter(|&(s, _, _, d)| d <= self.net.segs[s].way.half() + 0.05).map(|(s, ..)| s)
    }

    /// The card for road segment s: its traffic, how fast it goes, what
    /// slows it, and its upkeep. (Kyle picked "Info on roads": a street's
    /// traffic, speed and what's queuing on it.)
    pub fn inspect_road(&self, s: usize) -> Inspect {
        let net = &self.net;
        let g = net.segs[s];
        let bez = net.bez(s);
        let h = g.way.half();
        let n = 12;
        let strip: Vec<[P; 2]> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                let (p, d) = (eval(&bez, t), norm(tangent(&bez, t)));
                [add(p, mul(left(d), h)), add(p, mul(right(d), h))]
            })
            .collect();
        let outline: Vec<P> = strip.iter().map(|e| e[0]).chain(strip.iter().rev().map(|e| e[1])).collect();
        let mut out = Inspect { outline, road: Some(s), strip, ..Default::default() };
        let raised = net.raised(s);
        out.title = if g.county {
            format!("{} (the county's)", g.way.name())
        } else if raised {
            format!("{} (raised)", g.way.name())
        } else {
            g.way.name().to_string()
        };
        // How the month's commute and trucks found it.
        let motor = self.year() >= crate::era::SHIFT_YEAR;
        let surf = g.surface() as usize;
        let (cap_f, rough) = if motor { (crate::modern::SURFACE_CAPACITY[surf], crate::modern::SURFACE_CAR_COST[surf]) } else { (1.0, 1.0) };
        let cap = crate::route::capacity_of(&g) * cap_f * (1.0 - crate::wear::WORN_CAPACITY * g.wear);
        let jam = crate::route::congestion_factor(g.vol, cap);
        // What a road carries is counted a tick; the card says a month.
        let a_month = |x: f32| crate::calendar::a_month(x as f64);
        let worn = 1.0 + crate::wear::WORN_CAR_COST * g.wear;
        let slow = jam * rough * worn;
        if !motor {
            out.lines.push(format!("No motor traffic yet (cars and lorries come from {}): people walk to work or ride the streetcar, and goods go by rail", crate::era::SHIFT_YEAR));
        } else if g.vol < 0.5 {
            out.lines.push(format!("Hardly any traffic: no one drives to work this way and no lorry comes through (it carries {:.0} car trips a month before it slows)", a_month(cap)));
        } else {
            let mut l = format!("{:.0} car trips a month", a_month(g.vol));
            if g.trucks >= 0.5 {
                l += &format!(" ({:.0} of them lorries)", g.trucks);
            }
            l += &format!("; it carries {:.0} before it slows", a_month(cap));
            out.lines.push(l);
        }
        if jam >= 1.5 {
            let mut p = format!(
                "Jammed: {:.1} times the traffic it carries, so it queues and takes {jam:.1} times as long along it. Commutes through it run long, and jobs past it fall out of reach",
                g.vol / cap
            );
            if !g.county {
                p += if g.kerb.on() { ". Taking up its parking, a wider road, another way round or a streetcar line would take the load" } else { ". A wider road, another way round or a streetcar line would take the load" };
            } else if let Some((to, y)) = crate::county::next_widening(g.way) {
                let n = to.name().to_lowercase();
                p += &if y <= self.year() { format!(". The county widens it to {} {n} in January, if nothing stands in the way", if n.starts_with('a') { "an" } else { "a" }) } else { format!(". The county widens it to {} {n} from {y}", if n.starts_with('a') { "an" } else { "a" }) };
            }
            out.problems.push(p);
        } else if jam >= 1.05 {
            out.lines.push(format!("Busy: traffic slows ({jam:.1} times as long along it)"));
        }
        let speed = 100.0 / slow;
        if slow < 1.02 {
            out.lines.push("Speed: traffic goes at its full speed".into());
        } else {
            let mut why = Vec::new();
            if jam >= 1.02 {
                why.push("the traffic");
            }
            if rough > 1.0 {
                why.push(if surf == crate::modern::DIRT as usize { "the dirt surface" } else { "the setts" });
            }
            if worn > 1.02 {
                why.push("the wear");
            }
            out.lines.push(format!("Speed: {speed:.0}% of its full speed, for {}", join_and(&why)));
        }
        if g.tram && g.bus {
            out.lines.push(format!("A streetcar and bus line: {:.0} rides along it a month, of the {:.0} it has room for{}", a_month(g.riders), a_month(crate::needs::LINE_ROOM), if jam >= 1.5 { ", slowed by the jam too" } else { "" }));
        } else if g.tram {
            out.lines.push(format!("A streetcar line: {:.0} rides along it a month, of the {:.0} it has room for{}", a_month(g.riders), a_month(crate::needs::LINE_ROOM), if jam >= 1.5 { ", slowed by the jam too" } else { "" }));
        } else if g.bus {
            out.lines.push(format!("A bus line: {:.0} rides along it a month, of the {:.0} it has room for{}", a_month(g.riders), a_month(crate::needs::LINE_ROOM), if jam >= 1.5 { ", slowed by the jam too" } else { "" }));
        }
        let k = g.kerb;
        if k.on() {
            let mut l = format!("{}: {} spaces, {:.0} taken; it takes {:.0}% of what the road carries", sentence(&k.describe()), k.spaces, k.taken(), (1.0 - k.capacity_factor(g.way)) * 100.0);
            if k.meters {
                l += &format!("; the meters bring ${:.1} a month", k.taken() as f64 * crate::kerb::METER_FEE * crate::era::prosperity(self.year_f()) as f64);
            }
            out.lines.push(l);
            if k.want > k.spaces as f32 + 0.5 {
                out.lines.push(format!("{:.0} cars want to park along it, more than its spaces", k.want));
            }
        } else if self.year() >= crate::kerb::KERB_YEAR && crate::kerb::Style::Parallel.fits(g.way) && !g.county && !raised {
            out.lines.push("No street parking (Shift+P lays it)".into());
        }
        if g.way != Way::Expressway && !raised {
            out.lines.push(sentence(&format!("{} surface{}", crate::modern::SURFACE_NAMES[surf], if g.sewer { ", a sewer under it" } else { "" })));
        }
        let pr = net.profile(&self.map, s);
        if let Some((span, clear)) = crate::net::Net::bridge_metrics_of(&pr) {
            let bk = net.resolved_bridge(s, &pr);
            out.lines.push(format!("{} bridge: span {:.1} units, clearance {:.1} units", bk.name(), span, clear));
        }
        let tun_len: f32 = pr.windows(2).filter(|w| w[0].bed == crate::net::Bed::Tunnel).map(|w| w[1].s - w[0].s).sum();
        if tun_len > 0.1 {
            out.lines.push(format!("Tunnelled stretch: {:.1} units underground", tun_len));
        }
        if g.wear >= 0.35 {
            out.problems.push(format!("Worn: {:.0}% (potholes and ruts slow it and it carries less). Repairs in the budget keep the streets up", g.wear * 100.0));
        } else if g.wear > 0.1 {
            out.lines.push(format!("Wear {:.0}% (repairs in the budget keep it up)", g.wear * 100.0));
        }
        if !g.county {
            out.lines.push(format!("${:.1} a month to keep up this stretch", self.seg_upkeep(net, s)));
        } else {
            let steps: Vec<String> = crate::county::WIDEST.iter().map(|(y, w)| format!("{} {} from {y}", if w.name().starts_with('A') { "an" } else { "a" }, w.name().to_lowercase())).collect();
            out.lines.push(format!("The county keeps it up: it paves it as the eras come, and widens it when it's busy ({})", steps.join(", ")));
        }
        out
    }

    /// A service's line in the side panel (and the start of its card):
    /// what it is, its staff, and what it does or costs.
    pub fn site_summary(&self, k: usize) -> String {
        let s = &self.services[k];
        if s.kind == Service::Power {
            self.plant_info(k)
        } else if matches!(s.kind, Service::Airport | Service::Airfield) {
            let mut t = self.air_info(k);
            let behind = self.behind(k);
            if behind > 0 {
                t += &format!("; OUT OF DATE, {:.0}% of its flights: its tool again refits it for ${:.0}", crate::modern::BEHIND_EFF[behind.min(2) as usize] * 100.0, self.modernise_cost(k));
            }
            t
        } else if s.kind.is_landmark() {
            let mut t = self.landmark_info(k);
            if s.kind == Service::GrandStation {
                let rail = crate::rail::Rail::new(self);
                if let Some(load) = rail.station_load(self, k) {
                    let pct = (load.ratio() * 100.0).round();
                    if load.ratio() > 1.0 {
                        t += &format!("; Crowded: {:.0} / {:.0} passenger capacity ({pct:.0}%) — build another passenger station along the line", load.passengers, load.capacity);
                    } else {
                        t += &format!("; Passengers: {:.0} / {:.0} capacity ({pct:.0}%)", load.passengers, load.capacity);
                    }
                }
            }
            t
        } else if s.kind == Service::Depot {
            let rail = crate::rail::Rail::new(self);
            let load = rail.station_load(self, k);
            let live = load.is_some();
            let street = crate::route::spot_near(&self.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6).is_some();
            let tier = crate::modern::tech_name(Service::Depot, s.tech);
            let mut t = format!(
                "{}: {} ({tier})",
                s.name(),
                match (live, street) {
                    (true, true) => "brings newcomers and commuters into town, and boosts nearby shops",
                    (true, false) => "on live track, but no street reaches its front yet — connect a street for passengers",
                    (false, _) => "the track here doesn't reach the map's edge",
                }
            );
            if let Some(load) = load {
                let pct = (load.ratio() * 100.0).round();
                if load.ratio() > 1.0 {
                    t += &format!("; Crowded: {:.0} / {:.0} passenger capacity ({pct:.0}%) — the railway may ask for land to expand", load.passengers, load.capacity);
                } else {
                    t += &format!("; Passengers: {:.0} / {:.0} capacity ({pct:.0}%)", load.passengers, load.capacity);
                }
                let n_annex = self.rail_annexes_of(k).len();
                if n_annex > 0 {
                    t += &format!("; expansions: {n_annex} extra platform(s)");
                }
            }
            t
        } else if s.kind == Service::FreightDepot {
            let rail = crate::rail::Rail::new(self);
            let load = rail.station_load(self, k);
            let live = load.is_some();
            let tier = crate::modern::tech_name(Service::FreightDepot, s.tech);
            let mut t = format!(
                "{}: {} ({tier})",
                s.name(),
                if live {
                    "ships goods from nearby mills and farms (noisy for homes right beside it)"
                } else {
                    "the track here doesn't reach the map's edge"
                }
            );
            if let Some(load) = load {
                let pct = (load.ratio() * 100.0).round();
                if load.ratio() > 1.0 {
                    t += &format!("; Crowded: {:.0} / {:.0} freight capacity ({pct:.0}%) — the railway may ask for land to add a siding", load.freight, load.capacity);
                } else {
                    t += &format!("; Freight: {:.0} / {:.0} capacity ({pct:.0}%), reach {:.1}", load.freight, load.capacity, load.reach);
                }
                let n_annex = self.rail_annexes_of(k).len();
                if n_annex > 0 {
                    t += &format!("; expansions: {n_annex} freight siding(s)");
                }
            }
            t
        } else if s.kind == Service::Port {
            let mut t = format!("{}: {}/{} staff", s.name(), s.staff, s.staff_needed());
            if let Some(pl) = self.port_load(k) {
                let pct = (pl.ratio() * 100.0).round();
                t += &format!("; shipping load {:.0} / {:.0} ({pct:.0}%), reach {:.1}", pl.load, pl.capacity, pl.reach);
                if pl.berths + pl.warehouses > 0 {
                    t += &format!("; expansions: {} berth(s), {} warehouse(s)", pl.berths, pl.warehouses);
                }
            } else {
                t += "; needs at least 5 dockworkers before ships call";
            }
            t
        } else if s.kind.is_annex() {
            let role = match s.kind {
                Service::RailPlatform => "adds extra passenger capacity and reach to its neighbouring railway station",
                Service::FreightSiding => "adds extra freight capacity and reach to its neighbouring freight depot",
                Service::DockBerth => "adds an extra waterfront shipping berth and extends port reach",
                Service::DockWarehouse => "adds dockside cargo storage and extends port reach",
                Service::AirportWing => "adds concourse gates, passenger capacity, and airline slots to the airport",
                Service::AirportRunway => "adds a second runway, flight capacity, and airline slots to the airport",
                _ => "",
            };
            format!("{}: {}/{} staff; {role}", s.name(), s.staff, s.staff_needed())
        } else if s.kind == Service::Garage {
            let parks = self.parks();
            let taken = parks.iter().find(|p| p.site == Some(k)).map_or(0.0, |p| p.taken);
            format!(
                "{}: {taken:.0} of {:.0} spaces taken by the tall buildings within {:.0} units; full, its fees pay {:.0}% of its upkeep",
                s.kind.name(),
                crate::needs::GARAGE_CARS,
                crate::needs::GARAGE_REACH,
                crate::needs::GARAGE_FEES * 100.0
            )
        } else {
            use crate::modern::*;
            let mut t = format!("{}: {}/{} staff", s.name(), s.staff, s.staff_needed());
            t += &s.serves_note();
            if modernises(s.kind) || s.kind == Service::Waterworks {
                t += &format!("; runs {}", tech_name(s.kind, s.tech.max(tech_floor(s.kind))));
                let behind = self.behind(k);
                if behind > 0 {
                    t += &format!("; OUT OF DATE, cover {:.0}%: its tool again refits it for ${:.0}", BEHIND_EFF[behind.min(2) as usize] * 100.0, self.modernise_cost(k));
                }
            }
            t
        }
    }

    /// What service k costs the town a week to keep up (at the services
    /// budget), as the week's books have it.
    pub fn site_upkeep(&self, k: usize) -> f64 {
        let s = &self.services[k];
        let f = if crate::modern::modernises(s.kind) { crate::modern::TECH_UPKEEP[s.tech.min(crate::modern::TOP_TECH) as usize] } else { self.civic_upkeep(s.kind) };
        let keep = if s.kind == Service::Garage { crate::needs::garage_keep(&self.parks(), k) } else { 1.0 };
        crate::calendar::weekly(s.upkeep() * f * keep * self.town.service_budget as f64)
    }

    /// Who lives within a commute of a workplace whose front is at
    /// `front` (the middle of the edge on its street) and its middle at
    /// `centre` (where its drivers look to park).
    pub fn reach_of(&self, front: P, centre: P) -> Option<Reach> {
        let spot = route::spot_near(&self.net, front, 1.6)?;
        let reach = self.reachable();
        let mut r = Reach { joined: reach[spot.seg], nearest: f32::INFINITY, ..Default::default() };
        if !r.joined {
            return Some(r);
        }
        let cs = crate::era::car_share(self.year_f());
        let era2 = self.year() >= crate::era::SHIFT_YEAR;
        let parking = self.car_ready_at(centre, Some(spot.seg));
        let g = Graph::new(&self.net, route::CAR_MIN, true);
        let mut seeds = Vec::new();
        route::seeds_from(&g, spot, if cs > 0.0 { &[WALK, CAR, RIDE] } else { &[WALK, RIDE] }, &mut seeds);
        let s = Search::run(&g, &seeds, COMMUTE_BUDGET * 4.0);
        let at = |hs: Spot| -> (f32, f32) {
            let (mut tt, _, _) = s.transit_to_spot(&g, hs);
            let mut tc = if cs > 0.0 { s.to_spot(&g, hs, CAR).0 } else { f32::INFINITY };
            if hs.seg == spot.seg {
                let d = (hs.f - spot.f).abs();
                tt = tt.min(d * g.cost[spot.seg][WALK]);
                if cs > 0.0 {
                    tc = tc.min(d * g.cost[spot.seg][CAR]);
                }
            }
            if era2 && !parking {
                tc += crate::sim::PARKING_PENALTY;
            }
            (tt, tc)
        };
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Res || b.occ == 0 || b.abandoned {
                continue;
            }
            // (As the commute finds homes: on a street joined to the way in.)
            let Some(hs) = route::spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6).filter(|hs| reach[hs.seg]) else { continue };
            let (tt, tc) = at(hs);
            r.nearest = r.nearest.min(tt.min(tc));
            let idle = b.occ.saturating_sub(p.st.employed) as f32;
            if tt <= COMMUTE_BUDGET {
                r.workers += b.occ as f32;
                r.jobless += idle;
            } else if tc <= COMMUTE_BUDGET {
                // Only those with cars; and they look for work first, so
                // those out of work here are the ones without.
                r.workers += b.occ as f32 * cs;
            }
        }
        Some(r)
    }

    /// Why a workplace whose front is at `front` is `short` workers
    /// short, from who lives within a commute of it. (Each month every
    /// household takes the nearest work it can: a workplace gets those
    /// with no nearer job.)
    /// `first`: it's one of the town's services, which hire before other
    /// work.
    pub fn short_why(&self, front: P, centre: P, short: u16, first: bool) -> String {
        let Some(r) = self.reach_of(front, centre) else {
            return "It isn't on a street, so no one can get to work there.".into();
        };
        if !r.joined {
            return "Its street isn't joined by road to the way into the valley, so no one can get there to work. Join it up.".into();
        }
        if r.workers < 0.5 {
            let by = if crate::era::car_share(self.year_f()) > 0.05 { "on foot, by streetcar or by car" } else { "on foot or by streetcar" };
            return if r.nearest.is_finite() {
                format!(
                    "No one lives within a commute of it: the nearest homes are {:.0} minutes away, and people go at most {:.0} minutes to work ({by}). Zone homes near it, or run a streetcar line or better roads to it from where people live.",
                    r.nearest, COMMUTE_BUDGET
                )
            } else {
                format!("No one lives within a commute of it ({:.0} minutes {by}), and no homes are anywhere near. Zone homes near it.", COMMUTE_BUDGET)
            };
        }
        // Who has the people near it: the town's other services (they hire
        // first, the oldest first), or for other work also the jobs nearer
        // their homes.
        let (taken, how) = if first {
            ("work for the town's other services", "the town's services hire before other work, the oldest first. Zone homes near it")
        } else {
            (
                "work nearer home or for the town's services",
                "the town's services hire first, then people take the nearest work they can, so it gets only those left over. Zone homes near it, so it's the nearest work for more people",
            )
        };
        if r.jobless >= 0.5 {
            let mut t = format!("{:.0} people out of work live within a commute of it: people look for work twice a month, and they may start here then.", r.jobless);
            if r.jobless < short as f32 {
                t += &format!(" The rest of the {:.0} within a commute of it {taken}: {how}.", r.workers - r.jobless);
            }
            return t;
        }
        format!("The {:.0} people who live within a commute of it all {taken}: {how}.", r.workers)
    }

    /// What a shop, office or mill (plot k) has to offer this week, as the
    /// month's commute counts it.
    pub(crate) fn offer_of(&self, k: usize) -> Option<crate::sim::Offer> {
        let p = &self.plots[k];
        let spot = route::spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6)?;
        let yf = self.year_f();
        let rail = crate::rail::Rail::new(self);
        let loads = rail.station_loads(self);
        let depots: Vec<(P, f32, f32)> = loads
            .iter()
            .filter(|(_, l)| l.is_freight)
            .map(|&(j, l)| (self.services[j].centre(), l.reach, l.freight_eff()))
            .collect();
        let pass_stations: Vec<(P, f32)> = loads
            .iter()
            .filter(|(_, l)| l.is_passenger && l.has_street)
            .map(|&(j, _)| {
                let s = &self.services[j];
                let scale = if s.kind == Service::GrandStation { 2.0 } else { s.further() };
                (s.centre(), scale)
            })
            .collect();
        let near: Vec<(usize, f32)> = (0..self.plots.len())
            .filter(|&j| j != k && self.plots[j].building.is_some())
            .map(|j| (j, dist(p.centre, self.plots[j].centre)))
            .filter(|&(_, d)| d <= 8.0)
            .collect();
        let t = crate::sim::Trade { depots: &depots, pass_stations: &pass_stations, ports: &self.ports(), by_road: &self.reach_from(false), econ: crate::era::economy(yf), ts: crate::era::truck_share(yf) };
        Some(self.offer(k, spot, &t, &near))
    }

    /// A shop's, office's or mill's jobs: how many there are this week, what holds
    /// them back, and why they aren't filled.
    fn work_card(&self, k: usize, out: &mut Inspect) {
        let p = &self.plots[k];
        let Some(b) = p.building else { return };
        let Some(o) = self.offer_of(k) else { return };
        // The month's jobs (worked out afresh in a town saved before they
        // were kept).
        let jobs = if p.st.jobs > 0 || b.occ == 0 { p.st.jobs } else { (o.jobs.round() as u16).clamp(b.occ, b.cap) };
        out.lines.push(format!("{jobs} jobs on offer now (room for {}), {} of them filled", b.cap, b.occ));
        if (jobs as f32) < 0.8 * b.cap as f32 {
            let mut why = Vec::new();
            if b.zone() == Zone::Ind {
                let ts = crate::era::truck_share(self.year_f());
                if o.freight < 0.05 {
                    why.push(if ts < 0.05 {
                        format!("Its goods can't get away: no railway depot or port within {:.0} of it. Build a depot on a railway near it", crate::rail::DEPOT_REACH)
                    } else {
                        format!("Its goods can't get away: no depot or port within {:.0}, and its street isn't joined to the way out for lorries", crate::rail::DEPOT_REACH)
                    });
                } else if o.freight < 0.95 {
                    let (by, hint) = match (o.rail || o.port, o.road) {
                        (true, true) => (if o.rail { "rail and lorry" } else { "ship and lorry" }, ""),
                        (true, false) if ts < 0.05 => (if o.rail { "rail" } else { "ship" }, ""),
                        (true, false) => (if o.rail { "rail" } else { "ship" }, ". Lorries could take the rest: its street needs joining to the way out"),
                        _ => ("lorry", ". A railway depot or port near it would take the rest"),
                    };
                    why.push(format!("Its goods get away by {by} at {:.0}%{hint}", o.freight * 100.0));
                }
                if b.condition < 0.9 {
                    why.push(format!("Run down (condition {:.0}%): it does less trade", b.condition * 100.0));
                }
            } else if b.kind == BKind::Office {
                if o.appeal < 0.95 {
                    why.push(format!("Employers take {:.0}% of its floors: a better street would fill the rest (desirability {:.2})", o.appeal * 100.0, p.st.desir));
                }
            } else {
                let room = o.people / (o.shops * 5.0).max(1.0);
                if room < 0.95 {
                    why.push(format!(
                        "Few customers: {:.0} {} near it, enough to keep {:.0}% of its counters and its neighbours' busy. Zone homes near it",
                        o.people,
                        if o.people.round() == 1.0 { "person lives" } else { "people live" },
                        room * 100.0
                    ));
                }
                if o.appeal < 0.95 {
                    why.push(format!("Its street draws shoppers at {:.0}% (desirability {:.2})", o.appeal * 100.0, p.st.desir));
                }
            }
            if o.econ < 0.95 {
                why.push(format!("Hard times: trade at {:.0}%", o.econ * 100.0));
            }
            out.problems.extend(why);
        }
        if b.occ < jobs {
            out.problems.push(format!("Short of workers: {} of its {jobs} jobs filled.", b.occ));
            out.problems.push(self.short_why(lerp(p.front[0], p.front[1], 0.5), p.centre, jobs - b.occ, false));
        }
    }

    /// The card for service k.
    pub fn inspect_site(&self, k: usize) -> Inspect {
        let s = &self.services[k];
        let mut out = Inspect { outline: s.corners.to_vec(), ..Default::default() };
        out.title = match s.kind {
            Service::Power => crate::power::PLANTS[s.tech.min(crate::power::WIND) as usize].name.to_string(),
            Service::WaterTower => format!("{} water tower", self.town_name()),
            _ => s.name().to_string(),
        };
        // The summary, less its name (the title).
        let summary = self.site_summary(k);
        let body = summary.split_once(": ").map_or(summary.as_str(), |(_, b)| b);
        for l in lines_of(body) {
            if l.starts_with("OUT OF DATE") || l.starts_with("The town wants") || l.starts_with("Crowded") {
                out.problems.push(l);
            } else {
                out.lines.push(l);
            }
        }
        // The card has its own button for a refit.
        for l in out.problems.iter_mut() {
            if l.starts_with("OUT OF DATE") {
                *l = l.replace("its tool again refits it", "Upgrade below refits it");
            }
        }
        out.upgrade = self.upgrade_offer(k);
        out.expand = self.expand_offer(k);
        out.expand_to = self.plan_expand(k).ok().map(|e| e.site.corners);
        let need = s.staff_needed();
        if need > 0 && s.kind.hires_first() {
            out.lines.push("A town service: it hires before shops, mills and other work".into());
        }
        if need > 0 {
            let crew = s.crew();
            if crew < need && s.staffing() < 0.95 {
                out.problems.insert(0, format!("Short of staff: {} of the {need} it needs, so it works at {:.0}%.", crew, s.staffing() * 100.0));
                out.problems.insert(1, self.short_why(lerp(s.corners[0], s.corners[1], 0.5), s.centre(), need - crew, s.kind.hires_first()));
            } else if let Some(r) = self.reach_of(lerp(s.corners[0], s.corners[1], 0.5), s.centre()) {
                out.lines.push(format!("{:.0} people live within a commute of it", r.workers));
            }
        }
        if s.kind != Service::Power && !s.private {
            let up = self.site_upkeep(k);
            if up > 0.5 && !out.lines.iter().any(|l| l.contains("a month")) {
                out.lines.push(format!("${:.0} a month to keep up", crate::calendar::a_month(up)));
            }
        }
        if s.wear > 0.1 {
            out.lines.push(format!("Wear {:.0}% (repairs in the budget keep it up)", s.wear * 100.0));
        }
        out
    }

    /// The card for plot k.
    /// What holds plot k's desirability down most, for its card, when it
    /// is under a half (Kyle: "buildings with 0.00 desirability should say
    /// why their desirability is low").
    pub fn held_down(&self, k: usize) -> Option<String> {
        let p = &self.plots[k];
        let zone = p.building.map(|b| b.zone()).or(p.zone)?;
        if p.st.desir >= 0.5 {
            return None;
        }
        let abandoned = p.building.is_some_and(|b| b.abandoned);
        let parts: Vec<String> = p.st.drags.iter().filter(|d| d.0 != 0).map(|&(w, x)| format!("{} (\u{2212}{x:.2})", crate::sim::Drag::from_u8(w).says(zone, abandoned))).collect();
        let list = match parts.len() {
            // A town saved before the week's sums kept them.
            0 if p.st.drags == <[(u8, f32); 3]>::default() => return Some("What holds it down shows once half a month has passed".into()),
            0 => return None,
            1 => parts[0].clone(),
            n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
        };
        Some(format!("Held down most by {list}"))
    }

    pub fn inspect_plot(&self, k: usize) -> Inspect {
        let p = &self.plots[k];
        let s = p.st;
        let mut out = Inspect { outline: p.poly.clone(), ..Default::default() };
        let Some(b) = p.building else {
            // Bare, zoned, a park or a parking lot: its side-panel line.
            let info = self.plot_info(k);
            let mut it = info.lines();
            out.title = it.next().unwrap_or_default().to_string();
            if p.zone.is_some() && !s.linked {
                out.problems.push("No road from here to the way into the valley: nothing will be built".into());
            } else if p.zone.is_some() {
                out.lines.push("Waiting for a builder: they come when the town wants more of this kind".into());
            }
            if p.zone.is_some() {
                out.lines.push(format!("Desirability {:.2}, land value {:.2}", s.desir, s.land_value));
                out.lines.extend(self.held_down(k));
                out.lines.extend(self.tall_lines(k));
            }
            return out;
        };
        out.title = format!("{} (level {})", b.name(), b.level);
        if b.fire > 0 {
            out.problems.push("On fire".into());
        } else if b.ruin {
            out.problems.push("Burned out: the ruin is cleared after about six months".into());
        } else if b.abandoned {
            let left = Game::pulled_down_at(k).saturating_sub(b.idle) as u32;
            let when = if left > crate::calendar::WEEKS { format!("in about {} years", (left as f32 / crate::calendar::WEEKS as f32).round()) } else { format!("within {}", crate::calendar::months_text(left.max(1))) };
            out.problems.push(format!("Abandoned: it stood empty until it fell to ruin, and it draws crime to the streets around it. Someone may take it on when the town wants homes, shops or work and its street is lived in; if not, it is pulled down {when}. Bulldoze it to clear the plot now (the plot keeps its zone)"));
        }
        if !s.linked {
            out.problems.push("No road from here to the way into the valley: no one can get here".into());
        }
        let res = b.zone() == Zone::Res;
        if res || b.kind == crate::plots::BKind::Farmstead {
            out.lines.push(format!("{} of {} people", b.occ, b.cap));
        }
        if b.floors > 3 && !b.kind.wealthy() {
            let on = if b.plots() > 1.0 { format!(", on {:.0} plots' ground", b.plots()) } else { String::new() };
            out.lines.push(format!("{} floors{on}", b.floors));
        }
        if b.loft {
            out.lines.push("Converted brick lofts: a historic mill given new life as housing".into());
        } else if b.rooming {
            out.lines.push("Filtered into a rooming house: holds more residents at lower rents".into());
        }
        if b.roomy_now() {
            out.lines.push("Roomy: on its deep plot it runs on back into the yard, with a third more room".into());
        }
        if res && self.year() >= crate::era::SHIFT_YEAR && self.home_garage(k) {
            let flats = matches!(b.kind, crate::plots::BKind::Tenement | crate::plots::BKind::Apartment | crate::plots::BKind::Garden | crate::plots::BKind::Tower);
            out.lines.push(format!("{} on its deep plot: it suits cars", if flats { "A car park behind" } else { "A garage out back" }));
        }
        if res && b.occ > 0 {
            out.lines.push(format!("{} working ({} drive), {} minutes to work", s.employed, s.cars, crate::route::show_minutes(s.commute)));
            let idle = b.occ.saturating_sub(s.employed);
            if idle > 0 {
                out.problems.push(format!(
                    "{idle} out of work: no open job within a commute ({:.0} minutes), or newly moved in (people look for work twice a month)",
                    COMMUTE_BUDGET
                ));
            }
        }
        if matches!(b.zone(), Zone::Com | Zone::Ind) && !b.abandoned && b.fire == 0 {
            self.work_card(k, &mut out);
        }
        if b.kind == crate::plots::BKind::Farmstead {
            let crop = format!("{:?}", self.crop(k)).to_lowercase();
            out.lines.push(format!("A {crop} plot: feeds {:.0} people (soil {:.2})", self.farm_output(k), self.soil(p.centre)));
            if s.crop_lost {
                out.problems.push("The flood ruined this year's crop".into());
            }
        }
        match self.level_blocker(k) {
            None if b.level < 3 => out.lines.push(format!(
                "Improving: {} of the {} it takes to reach the next level",
                crate::calendar::months_text(b.streak),
                crate::calendar::months_text(crate::sim::LEVEL_WEEKS[(b.level - 1) as usize])
            )),
            Some("needs more residents" | "needs more workers") => {
                let who = if res { "people living" } else { "people working" };
                out.problems.push(format!("Next level: needs more {who} here (it's {:.0}% full)", b.occupancy() * 100.0));
            }
            Some(why) if !matches!(why, "top level" | "abandoned" | "on fire" | "burned out" | "farms grow by machinery, not levels") => out.problems.push(format!("Next level: {why}")),
            _ => {}
        }
        out.lines.push(format!("Desirability {:.2}, land value {:.2}, access {:.2}", s.desir, s.land_value, s.access));
        out.lines.extend(self.held_down(k));
        out.lines.extend(self.tall_lines(k));
        out.lines.push(format!("Near: police {:.1}, fire {:.1}, school {:.1}, health {:.1}, park {:.1}", s.police, s.fire, s.school, s.health, s.park));
        let mut ills = Vec::new();
        if s.crime > 0.02 {
            ills.push(format!("crime {:.0}%", s.crime * 100.0));
        }
        if s.pollution > 0.05 {
            ills.push(format!("pollution {:.2}", s.pollution));
        }
        ills.push(format!("fire risk {:.1}% a year", self.fire_risk(k) * 100.0));
        out.lines.push(sentence(&ills.join(", ")));
        // Power, water and drains.
        let mut u = Vec::new();
        if self.services.iter().any(|x| x.kind == Service::Power) {
            u.push(if s.power >= 0.99 {
                "power".to_string()
            } else if s.power > 0.0 {
                format!("power {:.0}% (brownouts)", s.power * 100.0)
            } else {
                "no power".to_string()
            });
        }
        u.push(if s.water > 0.0 { format!("piped water {:.0}% ({:.0}% safe)", s.water * 100.0, s.water_q * 100.0) } else { "a yard well".into() });
        if s.sewered {
            u.push("on the sewer".into());
        }
        out.lines.push(sentence(&u.join(", ")));
        if self.services.iter().any(|x| x.kind == Service::Power) && s.power <= 0.0 {
            out.problems.push("No power: no plant's lines reach it. Build a power plant near it".into());
        }
        if s.fouled > 0 {
            out.problems.push("The well is foul".into());
        }
        if s.sick > 0 {
            out.problems.push("Sickness here".into());
        }
        if s.flooded > 0 {
            out.problems.push("Flooded".into());
        }
        let fm = lerp(p.front[0], p.front[1], 0.5);
        if let Some(sp) = route::spot_near(&self.net, fm, 1.6) {
            let sg = &self.net.segs[sp.seg];
            let mut t = format!("The street is {}", crate::modern::SURFACE_NAMES[sg.surface() as usize]);
            if sg.wear > 0.3 {
                t += &format!(", {:.0}% worn", sg.wear * 100.0);
            }
            out.lines.push(t);
        }
        out
    }

    /// The highest-priority missing service or hazard hurting plot `k`, if any.
    pub fn plot_need(&self, k: usize) -> Option<Need> {
        let p = &self.plots[k];
        let b = p.building?;
        if b.ruin || b.abandoned {
            return None;
        }
        let s = &p.st;
        if b.fire > 0 {
            return Some(Need::Fire);
        }
        if s.flooded > 0 {
            return Some(Need::Flooded);
        }
        if !s.linked {
            return Some(Need::NoRoad);
        }
        if b.kind == BKind::Farmstead {
            return None;
        }
        if (self.power_matters(b.zone()) > 0.05 || self.services.iter().any(|sv| sv.kind == Service::Power)) && s.power < 0.05 {
            return Some(Need::NoPower);
        }
        if s.fouled > 0 || s.sick > 0 {
            return Some(Need::FoulWater);
        }
        if self.year() >= crate::era::SHIFT_YEAR && b.zone() == Zone::Res && s.water < 0.05 {
            return Some(Need::NoWater);
        }
        if matches!(b.zone(), Zone::Com | Zone::Ind) && s.jobs >= 4 && (b.occ as f32) < (s.jobs as f32) * 0.5 {
            return Some(Need::NoWorkers);
        }
        None
    }

    /// The highest-priority missing service or staffing shortage on service site `k`.
    pub fn site_need(&self, k: usize, reach: &[bool], crowded: &[usize]) -> Option<Need> {
        let s = &self.services[k];
        if s.private {
            return None;
        }
        if s.kind.staff() > 0 {
            let front = lerp(s.corners[0], s.corners[1], 0.5);
            let linked = route::spot_near(&self.net, front, 1.6).is_some_and(|sp| reach[sp.seg]);
            if !linked {
                return Some(Need::NoRoad);
            }
        }
        if s.staff_needed() > 0 && s.staffing() < 0.5 {
            return Some(Need::NoWorkers);
        }
        let behind = self.behind(k);
        if crowded.contains(&k) {
            return Some(if behind > 0 { Need::Behind2 } else { Need::Crowded });
        }
        match behind {
            0 => None,
            1 => Some(Need::Behind),
            _ => Some(Need::Behind2),
        }
    }

    /// All buildings currently missing a needed service or suffering a hazard.
    pub fn building_needs(&self) -> Vec<BuildingNeed> {
        let reach = self.reachable();
        let crowded = self.crowded_stations();
        let mut out = Vec::new();
        for (k, p) in self.plots.iter().enumerate() {
            if let Some(need) = self.plot_need(k)
                && let Some(b) = p.building
            {
                let over = if matches!(b.kind, BKind::Mill | BKind::Factory) { 0.9 } else { 0.65 };
                let height = over + b.floors as f32 * 0.16;
                out.push(BuildingNeed { pos: p.centre, need, plot: Some(k), site: None, height });
            }
        }
        for (k, s) in self.services.iter().enumerate() {
            if let Some(need) = self.site_need(k, &reach, &crowded) {
                let height = if s.kind == Service::Power { 1.8 } else { 1.1 };
                out.push(BuildingNeed { pos: s.centre(), need, plot: None, site: Some(k), height });
            }
        }
        out
    }

    /// Counts of buildings missing each needed service, in priority order.
    pub fn needs_summary(&self) -> Vec<(Need, usize)> {
        let needs = self.building_needs();
        let mut counts = [0usize; Need::ALL.len()];
        for n in needs {
            counts[n.need as usize] += 1;
        }
        Need::ALL.into_iter().filter(|n| !n.upkeep()).filter_map(|n| (counts[n as usize] > 0).then_some((n, counts[n as usize]))).collect()
    }
}

/// With a capital first letter.
/// "a", "a and b", "a, b and c".
fn join_and(v: &[&str]) -> String {
    match v {
        [] => String::new(),
        [a] => a.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    #[test]
    fn lines_part_on_semicolons_and_start_with_capitals() {
        assert_eq!(lines_of("a: b; c d\ne; $-14 a month\nShort of staff: x; y"), vec!["A: b", "C d", "E", "Loses $14 a month"]);
    }

    #[test]
    fn a_roads_card_tells_its_traffic_its_speed_and_why_it_jams() {
        // Kyle picked "Info on roads": a street's traffic, speed and
        // what's queuing on it (the last, live, is the game's to add).
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 30.0, y]), Way::Street, false);
        g.year_set(1935);
        // (As the sim's commuting test: power and paving aside.)
        g.town.power_from = 3000.0;
        for sg in g.net.segs.iter_mut() {
            sg.paved = crate::modern::ASPHALT;
        }
        let a = g.plot_at([x + 2.5, y + 0.9]).or(g.plot_at([x + 2.5, y - 0.9])).unwrap();
        g.zone_side(a, Some(Zone::Res));
        let b = (0..g.plots.len()).find(|&k| g.plots[k].street == g.plots[a].street && g.plots[k].left != g.plots[a].left).unwrap();
        g.zone_side(b, Some(Zone::Ind));
        for _ in 0..60 {
            g.week_tick();
        }
        // Clicked on the street: its card, outlined along it.
        let mid = [x + 15.0, y];
        let card = g.inspect(mid).unwrap();
        println!("{card:#?}");
        let s = card.road.expect("a road's card");
        assert_eq!(card.title, "Street");
        assert_eq!(card.strip.len(), 13);
        assert_eq!(card.outline.len(), 26);
        let sg = g.net.segs[s];
        assert!(sg.vol > 1.0, "{}", sg.vol);
        assert!(card.lines[0].starts_with(&format!("{:.0} car trips a month", crate::calendar::a_month(sg.vol as f64))), "{card:?}");
        assert!(card.lines.iter().any(|l| l.starts_with("Speed: ")), "{card:?}");
        assert!(card.lines.iter().any(|l| l.contains("a month to keep up")), "{card:?}");
        // Lorries are counted apart: some of the traffic, never more.
        assert!(g.net.segs.iter().all(|x| x.trucks <= x.vol + 1e-3));
        assert!(g.net.segs.iter().any(|x| x.trucks > 0.1), "no lorries");
        // Jammed: it says so first, and why it's slow.
        g.net.segs[s].vol = 4.0 * crate::route::capacity(Way::Street);
        let card = g.inspect_road(s);
        println!("{card:#?}");
        assert!(card.problems[0].starts_with("Jammed: 4.0 times the traffic it carries"), "{card:?}");
        assert!(card.lines.iter().any(|l| l.starts_with("Speed: ") && l.contains("for the traffic")), "{card:?}");
        // Off the road and any plot: nothing.
        assert!(g.inspect([x + 15.0, y + 8.0]).is_none_or(|c| c.road.is_none()));
        // Before the motor age: no motor traffic, and why.
        g.year_set(1900);
        let card = g.inspect_road(s);
        assert!(card.lines[0].starts_with("No motor traffic yet"), "{card:?}");
    }

    #[test]
    fn the_cards_jobs_are_the_commutes() {
        // A shop's or mill's jobs on its card are those the month's
        // commute offered: no more are ever filled.
        let mut g = Game::open(9);
        g.money = 1e7;
        g.year_set(1905);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 30.0, y]), Way::Street, false);
        for k in 0..g.plots.len() {
            let c = g.plots[k].centre;
            if (c[1] - y).abs() < 2.0 && c[0] > x && c[0] < x + 30.0 {
                let z = [Zone::Res, Zone::Res, Zone::Com, Zone::Ind][k % 4];
                g.zone_plot(k, Some(z));
            }
        }
        let mut seen = 0;
        for _ in 0..48 {
            g.week_tick();
            for k in 0..g.plots.len() {
                let Some(b) = g.plots[k].building else { continue };
                if matches!(b.kind.zone(), Zone::Com | Zone::Ind) && !b.abandoned {
                    let jobs = g.plots[k].st.jobs;
                    assert!(b.occ <= jobs, "{} has {} working of {jobs} jobs", b.name(), b.occ);
                    // The card's reasons are worked out as the commute
                    // offers jobs: from the town after the month, near what
                    // it offered then.
                    let now = g.offer_of(k).unwrap().jobs;
                    assert!((now - jobs as f32).abs() <= 0.25 * b.cap as f32 + 1.0, "{} offered {jobs}, now {now}", b.name());
                    seen += 1;
                }
            }
        }
        assert!(seen > 20, "{seen}");
        let k = (0..g.plots.len()).find(|&k| g.plots[k].building.is_some_and(|b| matches!(b.kind.zone(), Zone::Com | Zone::Ind))).unwrap();
        let card = g.inspect_plot(k);
        println!("{card:#?}");
        assert!(card.lines.iter().any(|l| l.contains("jobs on offer now")), "{card:?}");
    }

    #[test]
    fn a_power_plant_far_from_homes_says_why_it_has_no_staff() {
        // Kyle's power plant: built where no one lives within a commute.
        // (At real speeds 40 minutes on foot is over 200 units, more than
        // the classic map: so on a flat one 512 across, before cars, the
        // plant 236 units down the street from the homes.)
        let mut map = crate::Map::flat(9, [512.0, 512.0]);
        map.road = vec![[0.0, 256.0], [100.0, 256.0]];
        let mut g = Game::on(map);
        g.own_all();
        g.money = 1e7;
        g.year_set(1905);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 240.0, y]), Way::Street, false);
        for k in 0..g.plots.len() {
            let c = g.plots[k].centre;
            if (c[1] - y).abs() < 2.0 && c[0] > x && c[0] < x + 6.0 {
                g.zone_plot(k, Some(Zone::Res));
            }
        }
        // (There's no work here, so they're gone again within the year.)
        for _ in 0..10 {
            g.week_tick();
        }
        let side = if g.service_at([x + 236.0, y + 1.5]).is_none() && g.plot_at([x + 236.0, y + 1.5]).is_some() { 1.5 } else { -1.5 };
        g.build_service(Service::Power, [x + 236.0, y + side]).unwrap();
        g.week_tick();
        let k = g.services.iter().position(|s| s.kind == Service::Power).unwrap();
        let card = g.inspect(g.services[k].centre()).unwrap();
        println!("{card:#?}");
        assert!(card.problems[0].starts_with("Short of staff"), "{card:?}");
        assert!(card.problems[1].starts_with("No one lives within a commute"), "{card:?}");
        assert!(!card.lines.iter().any(|l| l.contains("Build homes")), "{card:?}");
        // A home: who lives there and how they get on.
        let h = (0..g.plots.len()).find(|&k| g.plots[k].building.is_some_and(|b| b.kind.zone() == Zone::Res && b.occ > 0)).unwrap();
        let home = g.inspect(g.plots[h].centre).unwrap();
        println!("{home:#?}");
        assert!(home.title.contains("level"), "{home:?}");
        assert!(home.lines.iter().any(|l| l.contains("people")), "{home:?}");
        // Off its street, nothing reaches it.
        let mut cut = g.clone();
        let s = cut.net.nearest_on(lerp(cut.services[k].corners[0], cut.services[k].corners[1], 0.5), 1.6, |_| true).unwrap().0;
        cut.net.remove_seg(s);
        let why = cut.short_why(lerp(cut.services[k].corners[0], cut.services[k].corners[1], 0.5), cut.services[k].centre(), 18, true);
        assert!(why.starts_with("It isn't on a street") || why.starts_with("Its street isn't joined"), "{why}");
    }

    #[test]
    fn building_needs_flag_missing_power_water_roads_and_workers() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 20.0, y]), Way::Street, false);
        g.year_set(1930);
        let mut iter = (0..g.plots.len()).filter(|&k| g.owns(g.plots[k].centre) && (g.plots[k].centre[1] - y).abs() < 2.0);
        let p_power = iter.next().unwrap();
        let p_water = iter.next().unwrap();
        let p_foul = iter.next().unwrap();
        let p_road = iter.next().unwrap();

        g.plots[p_power].building = Some(crate::plots::Building::new(BKind::Cottage, 0));
        g.plots[p_power].st.linked = true;
        g.plots[p_power].st.power = 0.0;
        assert_eq!(g.plot_need(p_power), Some(Need::NoPower));

        g.plots[p_water].building = Some(crate::plots::Building::new(BKind::Cottage, 0));
        g.plots[p_water].st.linked = true;
        g.plots[p_water].st.power = 1.0;
        g.plots[p_water].st.water = 0.0;
        assert_eq!(g.plot_need(p_water), Some(Need::NoWater));

        g.plots[p_foul].building = Some(crate::plots::Building::new(BKind::Cottage, 0));
        g.plots[p_foul].st.linked = true;
        g.plots[p_foul].st.power = 1.0;
        g.plots[p_foul].st.fouled = 1;
        assert_eq!(g.plot_need(p_foul), Some(Need::FoulWater));

        g.plots[p_road].building = Some(crate::plots::Building::new(BKind::Shop, 0));
        g.plots[p_road].st.linked = false;
        assert_eq!(g.plot_need(p_road), Some(Need::NoRoad));

        let summary = g.needs_summary();
        assert!(summary.contains(&(Need::NoPower, 1)));
        assert!(summary.contains(&(Need::NoWater, 1)));
        assert!(summary.contains(&(Need::FoulWater, 1)));
        assert!(summary.contains(&(Need::NoRoad, 1)));
    }
}
