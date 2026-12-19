//! A whole game played by rule, 1885 to 2020, to see how the free world
//! balances over the full run (milestone F). The player is careful but
//! plain: a street grid out from the road's end, land bought as the town
//! fills its own, zoning what the town wants, services as the people come,
//! everything kept up to date each January once it can be paid for, tax
//! nudged to keep the books level, bonds when the money runs out, and the
//! offers taken. No streetcars or expressways; parking lots. With
//! BALANCE_KERB=1, street parking too, wherever cars want it and the road
//! keeps room (a town comes out smaller for it on most maps: see the dev
//! log's street parking).
//!
//! BALANCE_EAGER=1 plays instead as a player who builds for its own sake
//! (see `eager`), matched to Kyle's own town around 1900; its rows add how
//! its building went each year (steps: built, short of money, land capped,
//! far enough ahead), what it spent, and the weeks of costs in hand.
//! `scripts/balance-pair.sh [MAP...]` runs both players side by side.
//!
//! `cargo test --release -p era-world --test balance -- --ignored --nocapture`
//! BALANCE_SEED picks the valley (default 1), played in its region
//! (BALANCE_CLASSIC=1: on the classic map, the valley's square alone); BALANCE_NOISE=k throws its dice
//! differently (to see what chance alone does); BALANCE_CSV writes the yearly
//! figures; BALANCE_SAVE writes the town at the end.

use era_world::calendar::WEEKS;
use era_world::game::Game;
use era_world::geom::*;
use era_world::net::Way;
use era_world::plots::Zone;
use era_world::services::{self, Service};
use std::collections::BTreeSet;

/// Between the north-south streets, and between the east-west ones.
const DX: f32 = 8.0;
const DZ: f32 = 3.0;
/// BALANCE_EAGER=1: a player who builds for its own sake, as players do,
/// after the pattern of Kyle's own town (1899-1902). Everything the plain
/// player does, and more besides while the books allow (the week's costs
/// under 87% of its income, as Kyle's were, and a few thousand in hand):
/// streets laid well ahead (about a hundred plots of frontage waiting),
/// zoning a little ahead (about eighteen plots waiting, farms among
/// them), services up to Kyle's (at 2,700 people: 9 fire, 7 waterworks,
/// 6 police, 3 schools, a hospital), streetcars along the middle, the
/// landmarks, and money spent down to a few thousand rather than saved.
fn eager() -> bool {
    std::env::var("BALANCE_EAGER").is_ok_and(|v| v == "1")
}

/// Money kept back from building.
fn reserve() -> f64 {
    static R: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *R.get_or_init(|| std::env::var("BALANCE_RESERVE").ok().and_then(|s| s.parse().ok()).unwrap_or(if eager() { 500.0 } else { 1500.0 }))
}

struct Player {
    origin: P,
    /// Grid corners joined to the roads, and grid streets built or given up.
    joined: BTreeSet<(i32, i32)>,
    tried: BTreeSet<(i32, i32, bool)>,
    streets: u32,
    bought: u32,
    events: Vec<String>,
    last: Option<(P, P)>,
    lots: u32,
    widened: u32,
    /// The year the last power plant went up.
    plant_year: i32,
    /// The share of the town with power when it was ordered.
    plant_lit: f32,
    /// The roads in asked of the county: where each ends, where a street
    /// is to join it to the town's, and the tries left to once it opens.
    roads_in: Vec<(P, P, u32)>,
    /// The last street or land wanted more money than there was.
    short: bool,
    /// Steps this year, for the eager player: built streets or land,
    /// wanted to but was short of money, wanted to but the era allows
    /// no more land, far enough ahead already.
    steps: [u32; 4],
}

/// A spot on the edge of the town's land for another road in, where the
/// county can lay one and a street can join it to the town's: the spot,
/// and where that street goes. Those nearest the town's streets first.
fn road_in_spot(g: &Game) -> Option<(P, P)> {
    let mut edge: Vec<(f32, P)> = Vec::new();
    let size = g.map.size();
    for x in 0..size[0] as usize {
        for y in 0..size[1] as usize {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            if !g.owns(p) || [[0.8, 0.0], [-0.8, 0.0], [0.0, 0.8], [0.0, -0.8]].iter().all(|d| g.owns(add(p, *d))) {
                continue;
            }
            if g.net.nearest_on(p, era_world::county::ROAD_APART, |s| s.county && s.way.is_road()).is_some() {
                continue;
            }
            if let Some((_, _, _, d)) = g.net.nearest_on(p, 10.0, |s| s.way.is_road() && !s.county) {
                edge.push((d, p));
            }
        }
    }
    edge.sort_by(|a, b| a.0.total_cmp(&b.0));
    edge.into_iter().take(80).find_map(|(_, p)| {
        let to = g.plan_road_in(p).ok()?.to;
        join_target(g, to).map(|t| (p, t))
    })
}

/// Where a street from `to` can join the town's streets: the nearest
/// point on them, or one of their corners near it.
fn join_target(g: &Game, to: P) -> Option<P> {
    let mut ts: Vec<P> = g.net.nearest_on(to, 12.0, |s| s.way.is_road() && !s.county).map(|x| x.2).into_iter().collect();
    let mut nodes: Vec<P> = g
        .net
        .segs
        .iter()
        .filter(|s| s.way.is_road() && !s.county)
        .flat_map(|s| [g.net.nodes[s.a].p, g.net.nodes[s.b].p])
        .filter(|&q| dist(q, to) < 12.0 && dist(q, to) > 0.5)
        .collect();
    nodes.sort_by(|a, b| dist(*a, to).total_cmp(&dist(*b, to)));
    nodes.dedup();
    ts.extend(nodes.into_iter().take(8));
    ts.into_iter().find(|&t| dist(t, to) > 0.5 && g.plan_way(&straight(to, t), Way::Street, false).0.problem.is_none())
}

/// The road in from the edge: the most traffic on any stretch of it over
/// what that stretch carries before it slows (by its surface, in the
/// motor age).
fn entry_load(g: &Game) -> f32 {
    let road = &g.map.road;
    let motor = g.year() >= era_world::era::SHIFT_YEAR;
    let on = |q: P| road.windows(2).any(|w| {
        let d = sub(w[1], w[0]);
        let t = (dot(sub(q, w[0]), d) / dot(d, d).max(1e-6)).clamp(0.0, 1.0);
        dist(q, add(w[0], mul(d, t))) < 0.3
    });
    (0..g.net.segs.len())
        .filter(|&s| g.net.segs[s].way.is_road() && on(eval(&g.net.bez(s), 0.5)))
        .map(|s| {
            let sg = &g.net.segs[s];
            let cap = era_world::route::capacity(sg.way) * if motor { era_world::modern::SURFACE_CAPACITY[sg.surface() as usize] } else { 1.0 };
            sg.vol / cap
        })
        .fold(0.0, f32::max)
}

fn corner(pl: &Player, i: i32, j: i32) -> P {
    [pl.origin[0] + i as f32 * DX, pl.origin[1] + j as f32 * DZ]
}

fn d2(a: P, b: P) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// The middle of what's built (or the road's end).
fn middle(g: &Game, or: P) -> P {
    let built: Vec<P> = g.plots.iter().filter(|p| p.building.is_some()).map(|p| p.centre).collect();
    if built.is_empty() {
        return or;
    }
    let n = built.len() as f32;
    [built.iter().map(|p| p[0]).sum::<f32>() / n, built.iter().map(|p| p[1]).sum::<f32>() / n]
}

/// Plots on the town's land with nothing zoned or built, nearest p first.
fn open_plots(g: &Game, p: P) -> Vec<usize> {
    let mut ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].zone.is_none() && g.plots[k].building.is_none() && !g.plots[k].parking && !g.plots[k].green && g.owns(g.plots[k].centre)).collect();
    ks.sort_by(|&a, &b| d2(g.plots[a].centre, p).total_cmp(&d2(g.plots[b].centre, p)));
    ks
}

fn depot(g: &Game) -> Option<P> {
    g.services.iter().find(|s| s.kind == Service::FreightDepot).map(|s| s.centre())
}

/// Put a service on the free plot nearest p that takes it.
fn place(g: &mut Game, s: Service, p: P) -> Option<f64> {
    let mut ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].building.is_none() && g.owns(g.plots[k].centre)).collect();
    ks.sort_by(|&a, &b| d2(g.plots[a].centre, p).total_cmp(&d2(g.plots[b].centre, p)));
    for k in ks.into_iter().take(80) {
        let c = g.plots[k].centre;
        if services::place(g, s, c).is_ok() {
            return g.build_service(s, c).ok();
        }
    }
    None
}

/// A park on the empty plot nearest p, apart from the parks there are
/// (the Park tool lays parks on plots).
fn green(g: &mut Game, p: P) -> Option<f64> {
    let parks: Vec<P> = g.plots.iter().filter(|q| q.green).map(|q| q.centre).collect();
    let mut ks: Vec<usize> = (0..g.plots.len())
        .filter(|&k| g.plots[k].building.is_none() && !g.plots[k].parking && !g.plots[k].green && parks.iter().all(|&q| d2(q, g.plots[k].centre) > 2.5 * 2.5))
        .collect();
    ks.sort_by(|&a, &b| d2(g.plots[a].centre, p).total_cmp(&d2(g.plots[b].centre, p)));
    ks.into_iter().take(80).find_map(|k| g.make_green(k).ok())
}

/// A power plant of this kind on the free plot nearest p that takes it,
/// away from homes where it can be (for the smoke), keeping `reserve`.
fn plant(g: &mut Game, kind: u8, p: P, reserve: f64) -> Option<f64> {
    let homes = |g: &Game, c: P| g.plots.iter().filter(|q| q.building.is_some_and(|b| b.kind.zone() == Zone::Res) && d2(q.centre, c) < 25.0).count();
    // Out of the middle (4 to 16 units) where fewest live, else anywhere.
    let mut ks: Vec<(bool, usize, f32, usize)> = (0..g.plots.len())
        .filter(|&k| g.plots[k].building.is_none() && g.owns(g.plots[k].centre))
        .map(|k| {
            let d = d2(g.plots[k].centre, p);
            (!(16.0..256.0).contains(&d), homes(g, g.plots[k].centre), d, k)
        })
        .collect();
    ks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    for (_, _, _, k) in ks.into_iter().take(250) {
        let c = g.plots[k].centre;
        if let Ok((_, cost)) = services::place_as(g, Service::Power, kind, c) {
            if cost + reserve > g.money {
                return None;
            }
            return g.build_plant(kind, c).ok();
        }
    }
    None
}

/// An airport or airfield on free plots at the edge of town, away from
/// p and where fewest live (for the noise), keeping `reserve`.
fn airfield(g: &mut Game, kind: Service, p: P, reserve: f64) -> Option<f64> {
    let homes = |g: &Game, c: P| g.plots.iter().filter(|q| q.building.is_some_and(|b| b.kind.zone() == Zone::Res) && d2(q.centre, c) < 36.0).count();
    let mut ks: Vec<(usize, f32, usize)> = (0..g.plots.len()).filter(|&k| g.plots[k].building.is_none() && g.owns(g.plots[k].centre)).map(|k| (homes(g, g.plots[k].centre), d2(g.plots[k].centre, p), k)).collect();
    ks.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    for (_, _, k) in ks.into_iter().take(300) {
        let c = g.plots[k].centre;
        if let Ok((_, cost)) = services::place(g, kind, c) {
            if cost + reserve > g.money {
                return None;
            }
            return g.build_service(kind, c).ok();
        }
    }
    None
}

impl Player {
    /// The next grid street: the nearest to the road's end, on the town's
    /// own dry land, joined to what's built. Built if it can be paid for.
    fn street(&mut self, g: &mut Game) -> Option<f64> {
        let mut cands: Vec<(f32, i32, i32, bool)> = Vec::new();
        for &(i, j) in &self.joined {
            for (di, dj, along) in [(1, 0, true), (-1, 0, true), (0, 1, false), (0, -1, false)] {
                let (a, b) = ((i, j), (i + di, j + dj));
                let key = if along { (a.0.min(b.0), a.1, true) } else { (a.0, a.1.min(b.1), false) };
                if self.tried.contains(&key) {
                    continue;
                }
                let (pa, pb) = (corner(self, a.0, a.1), corner(self, b.0, b.1));
                let mid = lerp(pa, pb, 0.5);
                if !(g.owns(pa) && g.owns(pb) && g.owns(mid)) {
                    continue;
                }
                cands.push((d2(mid, self.origin), key.0, key.1, key.2));
            }
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        cands.dedup_by_key(|c| (c.1, c.2, c.3));
        for (_, i, j, along) in cands {
            let (pa, pb) = if along { (corner(self, i, j), corner(self, i + 1, j)) } else { (corner(self, i, j), corner(self, i, j + 1)) };
            let wet = (0..=8).any(|k| g.map.wet(lerp(pa, pb, k as f32 / 8.0)));
            let b = straight(pa, pb);
            let (plan, _, _) = g.plan_way(&b, Way::Street, false);
            if wet || plan.problem.is_some() {
                self.tried.insert((i, j, along));
                continue;
            }
            if plan.cost + reserve() > g.money {
                self.short = true;
                return None;
            }
            let plan = g.build_way(&b, Way::Street, false);
            self.last = Some((pa, pb));
            self.tried.insert((i, j, along));
            if plan.problem.is_none() {
                self.joined.insert((i, j));
                self.joined.insert(if along { (i + 1, j) } else { (i, j + 1) });
                self.streets += 1;
                return Some(plan.cost);
            }
        }
        None
    }

    /// Buy a start square's worth of land off a side of the town's land
    /// (a square as wide as the start square, off the middle or either
    /// end of the side), mostly dry, nearest the road's end, if it can be
    /// paid for.
    fn buy(&mut self, g: &mut Game) -> Option<f64> {
        let (s0, s1) = g.map.start_square();
        let side = s1[0] - s0[0];
        let most = g.land_allowance();
        let mut cands: Vec<(f32, P, P)> = Vec::new();
        for r in g.land.rects.clone() {
            let (lo, hi) = (r[0], r[1]);
            for along in [0.0f32, 0.5, 1.0] {
                // Each side: its edge, the way out, and where along it.
                let x = lo[0] + (hi[0] - lo[0]) * along;
                let z = lo[1] + (hi[1] - lo[1]) * along;
                let h = side / 2.0;
                for (a, b) in [
                    ([hi[0], z - h], [hi[0] + side, z + h]),
                    ([lo[0], z - h], [lo[0] - side, z + h]),
                    ([x - h, hi[1]], [x + h, hi[1] + side]),
                    ([x - h, lo[1]], [x + h, lo[1] - side]),
                ] {
                    let plan = g.plan_land(a, b);
                    if plan.new_area < 0.75 * most || plan.problem.as_deref().is_some_and(|w| w.contains("touching") || w.contains("already")) {
                        continue;
                    }
                    let [rl, rh] = plan.rect;
                    let new = (0..49)
                        .map(|q| [rl[0] + (rh[0] - rl[0]) * ((q % 7) as f32 + 0.5) / 7.0, rl[1] + (rh[1] - rl[1]) * ((q / 7) as f32 + 0.5) / 7.0])
                        .filter(|&p| !g.owns(p))
                        .collect::<Vec<P>>();
                    let dry = new.iter().filter(|&&p| !g.map.wet(p)).count();
                    if new.is_empty() || dry * 10 < new.len() * 7 {
                        continue;
                    }
                    cands.push((d2(lerp(rl, rh, 0.5), self.origin), a, b));
                }
            }
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        let &(_, a, b) = cands.first()?;
        let plan = g.plan_land(a, b);
        if plan.problem.as_deref().is_some_and(|w| !w.contains("money")) {
            return None;
        }
        if plan.cost + reserve() > g.money {
            self.short = true;
            return None;
        }
        let cost = g.buy_land(a, b).ok()?;
        self.bought += 1;
        Some(cost)
    }
}

#[derive(Default, Clone)]
struct Year {
    year: i32,
    pop: u32,
    housing: u32,
    jobs: u32,
    jobless: f32,
    vacant: f32,
    money: f64,
    net: f64,
    tax: f32,
    demand: [f32; 3],
    buildings: usize,
    plots: usize,
    streets: u32,
    land: u32,
    services: usize,
    behind: usize,
    unpaved: f32,
    worn: f32,
    bonds: f64,
    crime: f32,
    commute: f32,
    car: f32,
    lots: u32,
    widened: u32,
    waiting: [usize; 3],
    open: usize,
    desir: f32,
    low: f32,
    moves: (u32, u32),
    power: f32,
    /// Power's money over the year: sales less the plants' costs, and
    /// what was spent building plants.
    pnet: f64,
    /// The road in: the most traffic on any stretch of it, over what it
    /// carries before it slows.
    entry: f32,
    steps: [u32; 4],
    growth: era_world::growth::Growth,
    unfilled: u32,
    capex: f64,
    /// Weeks of the town's costs it has in hand.
    bank: f32,
    events: String,
}

#[test]
#[ignore]
fn balance_1885_to_2020() {
    let seed: u64 = std::env::var("BALANCE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    // BALANCE_CLASSIC=1: the classic map, the start square on its own.
    let mut g = if std::env::var("BALANCE_CLASSIC").is_ok_and(|v| v == "1") { Game::classic(seed) } else { Game::new(seed) };
    // BALANCE_NOISE=k: the same valley with other luck (the ticks' dice are
    // thrown from the map's seed), to see how far a town varies by chance.
    if let Some(k) = std::env::var("BALANCE_NOISE").ok().and_then(|s| s.parse::<u64>().ok()) {
        g.map.seed ^= k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    let origin = *g.map.road.last().unwrap();
    let mut pl = Player { origin, joined: BTreeSet::from([(0, 0)]), tried: BTreeSet::new(), streets: 0, bought: 0, events: Vec::new(), last: None, lots: 0, widened: 0, plant_year: 0, plant_lit: 0.0, roads_in: Vec::new(), short: false, steps: [0; 4] };
    let eager = eager();
    let mut year_start = g.money;
    let mut years: Vec<Year> = Vec::new();
    let mut nets: Vec<f64> = Vec::new();
    let mut pnet = 0.0f64;
    let t0 = std::time::Instant::now();
    let trace = std::env::var("BALANCE_TRACE").is_ok();
    // BALANCE_NO_POWER: a town that never has power (no plants, and the
    // electric company turned away).
    let no_power = std::env::var("BALANCE_NO_POWER").is_ok();
    // BALANCE_LANDMARKS=1: build one of each landmark once the town can afford it.
    let landmarks = std::env::var("BALANCE_LANDMARKS").is_ok();
    // BALANCE_KERB=1: street parking where cars want it.
    let kerb = std::env::var("BALANCE_KERB").is_ok_and(|v| v == "1");
    // The first streets before the clock starts.
    for _ in 0..4 {
        pl.street(&mut g);
    }
    loop {
        let year = g.year();
        if year > 2020 || g.credit.collapsed.is_some() {
            break;
        }
        if g.week % 3 == 0 {
            if no_power && g.offers.open.as_ref().is_some_and(|o| o.kind == era_world::events::OfferKind::PowerFranchise) {
                g.decline_offer();
            } else if g.offers.open.is_some() {
                g.accept_offer();
                if let Some(l) = g.log.last() {
                    pl.events.push(format!("offer: {l}"));
                }
            }
            if g.money < 0.0 && g.bond_refused().is_none() {
                g.issue_bond();
                pl.events.push("bond".into());
            }
            // A depot by the railway, first of all.
            if depot(&g).is_none() {
                let line: Vec<P> = g.map.rail.clone();
                let mut spots: Vec<P> = Vec::new();
                for w in line.windows(2) {
                    // 20 a stretch, or one every 6.4 units along a longer
                    // one than the classic map's (a region's).
                    let len = dist(w[0], w[1]);
                    let n = if len <= 130.0 { 20 } else { (len / 6.4).ceil() as usize };
                    for k in 0..n {
                        spots.push(lerp(w[0], w[1], k as f32 / n as f32));
                    }
                }
                spots.sort_by(|a, b| d2(*a, origin).total_cmp(&d2(*b, origin)));
                if let Some(&near) = spots.first() {
                    if place(&mut g, Service::FreightDepot, near).is_some() {
                        pl.events.push("freight depot".into());
                    }
                    let _ = place(&mut g, Service::Depot, near);
                }
            }
            let st = g.town.stats.clone();
            let mid = middle(&g, origin);
            // Services as the people come.
            let wants: [(Service, u32, u32); 6] = [
                (Service::Police, 250, 1500),
                (Service::School, 400, 1200),
                (Service::Fire, 600, 1500),
                (Service::Park, 800, 1000),
                (Service::Hospital, 2000, 3000),
                (Service::Waterworks, 1500, 100_000),
            ];
            for (s, from, per) in wants {
                let have = if s == Service::Park { g.green_parks().len() } else { g.services.iter().filter(|x| x.kind == s).count() } as u32;
                let need = if st.pop < from { 0 } else { 1 + (st.pop - from) / per };
                if have < need && g.service_locked(s).is_none() && g.money > 3000.0 + reserve() {
                    if let Some(c) = if s == Service::Park { green(&mut g, mid) } else { place(&mut g, s, mid) } {
                        pl.events.push(format!("{} ${c:.0}", s.name()));
                    }
                }
            }
            // The eager player's extra building waits on the books: the
            // week's costs under 87% of its income, and money in hand.
            let roomy = eager && st.expenses < 0.87 * st.income && g.money > 5000.0;
            if roomy {
                // Services up to Kyle's: one per so many people.
                for (s, per) in [(Service::Fire, 300u32), (Service::Waterworks, 400), (Service::Police, 450), (Service::School, 900), (Service::Hospital, 2700), (Service::Park, 600)] {
                    let have = if s == Service::Park { g.green_parks().len() } else { g.services.iter().filter(|x| x.kind == s).count() } as u32;
                    if have < st.pop / per && g.service_locked(s).is_none() && g.money > 5000.0 && g.town.stats.expenses < 0.87 * g.town.stats.income {
                        if let Some(c) = if s == Service::Park { green(&mut g, mid) } else { place(&mut g, s, mid) } {
                            pl.events.push(format!("{} ${c:.0}", s.name()));
                        }
                        break;
                    }
                }
            }
            // One landmark a year at most, once the town is a good size and has the money.
            if (landmarks || eager) && st.pop >= 2500 {
                for s in era_world::civic::LANDMARKS {
                    // A historic district: painted over the plots within five
                    // units of the middle (what its marker reached once),
                    // when the town could have afforded the marker.
                    let district = s == Service::HistoricDistrict;
                    let price = if district { 500.0 } else { s.cost() } * era_world::net::price_index(year);
                    let have = if district { g.plots.iter().any(|p| p.historic) } else { g.services.iter().any(|x| x.kind == s) };
                    if have || g.service_locked(s).is_some() || g.money < 3.0 * price + reserve() || st.expenses > st.income {
                        continue;
                    }
                    if district {
                        let ks: Vec<usize> = (0..g.plots.len()).filter(|&k| era_world::geom::dist(g.plots[k].centre, mid) <= 5.0).collect();
                        let c: f64 = ks.into_iter().filter_map(|k| g.paint_historic(k, true).ok()).sum();
                        if c > 0.0 {
                            pl.events.push(format!("{} ${c:.0}", s.name()));
                            break;
                        }
                        continue;
                    }
                    let near = if s == Service::GrandStation { depot(&g).unwrap_or(mid) } else { mid };
                    if let Some(c) = place(&mut g, s, near) {
                        pl.events.push(format!("{} ${c:.0}", s.name()));
                        break;
                    }
                }
            }
            // Power: a plant before going without it matters, another when
            // the grid runs short or buildings are left dark.
            if year >= 1897 && !no_power && g.service_locked(Service::Power).is_none() {
                let plants = g.services.iter().filter(|x| x.kind == Service::Power).count();
                let short = g.power.capacity > 0.0 && g.power.load > 0.9 * g.power.capacity;
                let dark: Vec<P> = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.occ > 0) && p.st.power < 0.5).map(|p| p.centre).collect();
                let lit = plants > 0 && g.power_share() >= 0.6;
                // If the last one hardly lit anything more, another won't
                // either: leave it some years. (It used to order one every
                // year, and towns of 450 to 600 people went broke on them.)
                let helped = plants == 0 || short || g.power_share() >= pl.plant_lit + 0.1 || year >= pl.plant_year + 8;
                // Wait for the last plant to be working, one a year at most
                // (the electric company's may never find hands: it doesn't
                // hold the town back from building its own).
                let working = g.services.iter().filter(|x| x.kind == Service::Power && !x.private).all(|x| 2 * x.staff >= x.staff_needed());
                if (plants == 0 || short || !lit) && helped && working && year > pl.plant_year {
                    // The biggest knot of dark buildings.
                    let at = if !short && !dark.is_empty() && plants > 0 {
                        *dark.iter().max_by_key(|&&p| dark.iter().filter(|&&q| d2(p, q) < 36.0).count()).unwrap()
                    } else {
                        mid
                    };
                    let kind = g.plant_now();
                    let lit_now = if plants == 0 { 0.0 } else { g.power_share() };
                    if let Some(c) = plant(&mut g, kind, at, 1000.0 + reserve()) {
                        pl.plant_year = year;
                        pl.plant_lit = lit_now;
                        pl.events.push(format!("{} plant ${c:.0}", era_world::power::PLANTS[kind as usize].short));
                    }
                }
            }
            // An airport once the town is big enough to fill one; an
            // airfield once it's a fair size.
            for (kind, from) in [(Service::Airport, 4000u32), (Service::Airfield, 2500)] {
                if g.service_locked(kind).is_none() && st.pop >= from && !g.services.iter().any(|x| x.kind == kind) && g.money > 3000.0 + reserve() {
                    if let Some(c) = airfield(&mut g, kind, mid, 3000.0 + reserve()) {
                        pl.events.push(format!("{} ${c:.0}", kind.name()));
                    }
                }
            }
            // The electric company bought out once the town can well afford it.
            if year >= 1905 {
                if let Some(k) = (0..g.services.len()).find(|&k| g.services[k].private) {
                    if g.plan_buyout(k).is_ok_and(|c| c + 5000.0 + reserve() < g.money) {
                        if let Ok(c) = g.buy_out(k) {
                            pl.events.push(format!("bought out the electric company ${c:.0}"));
                        }
                    }
                }
            }
            // A plant left idle by bigger ones comes down (once the lines
            // carry across the town).
            if year >= 1925 && year > pl.plant_year {
                let ps: Vec<usize> = (0..g.services.len()).filter(|&k| g.services[k].kind == Service::Power && !g.services[k].private).collect();
                let cap = |k: usize| era_world::power::PLANTS[g.services[k].tech as usize].capacity;
                if let Some(&k) = ps.iter().filter(|&&k| g.power.capacity - cap(k) >= 1.3 * g.power.load && g.power.out.get(k).copied().unwrap_or(0.0) < 0.5 * cap(k)).min_by(|&&a, &&b| cap(a).total_cmp(&cap(b))) {
                    let c = g.services[k].centre();
                    g.bulldoze_at(c);
                    pl.plant_year = year;
                    pl.events.push("plant pulled down".into());
                }
            }
            // Sewers under the streets once there's piped water.
            if g.services.iter().any(|x| x.kind == Service::Waterworks) && g.money > 8000.0 {
                let mut laid = 0;
                let ss: Vec<usize> = (0..g.net.segs.len()).filter(|&s| g.net.segs[s].way.is_road() && !g.net.segs[s].county && !g.net.segs[s].sewer).collect();
                for s in ss {
                    if laid >= 3 || g.money < 8000.0 {
                        break;
                    }
                    let p = eval(&g.net.bez(s), 0.5);
                    if g.lay_sewer(p).is_ok() {
                        laid += 1;
                    }
                }
            }
            // The motor age: the worst jams widened first, two a quarter.
            if year >= era_world::era::SHIFT_YEAR {
                let mut jams: Vec<(f32, usize)> = (0..g.net.segs.len())
                    .filter(|&s| g.net.segs[s].way.is_road() && !g.net.segs[s].county)
                    .map(|s| (g.net.segs[s].vol / era_world::route::capacity_of(&g.net.segs[s]), s))
                    .filter(|j| j.0 > if eager { 1.0 } else { 1.5 })
                    .collect();
                jams.sort_by(|a, b| b.0.total_cmp(&a.0));
                let ps: Vec<P> = jams.iter().map(|&(_, s)| eval(&g.net.bez(s), 0.5)).collect();
                let mut n = 0;
                for p in ps {
                    if n >= if eager { 4 } else { 2 } {
                        break;
                    }
                    if let Ok(w) = g.plan_widen(p) {
                        if w.cost + 1000.0 + reserve() < g.money && g.widen(p).is_ok() {
                            pl.widened += 1;
                            n += 1;
                        }
                    }
                }
                // Streetcar track nobody rides any more comes up.
                let t = &g.town.stats;
                if year >= 1925 && (t.transit_trips as f32) < 0.05 * (t.walk_trips + t.car_trips + t.transit_trips).max(1) as f32 {
                    let ps: Vec<P> = (0..g.net.segs.len()).filter(|&s| g.net.segs[s].tram).map(|s| eval(&g.net.bez(s), 0.5)).collect();
                    let mut lifted = 0;
                    for p in ps {
                        if g.toggle_tram(p).is_ok() {
                            lifted += 1;
                        }
                    }
                    if lifted > 0 {
                        pl.events.push(format!("lifted {lifted} tram"));
                    }
                }
            }
            // The motor age: a parking lot within reach of each shop and
            // mill that has none, a few a quarter.
            if year >= era_world::era::SHIFT_YEAR {
                let mut made = 0;
                for k in 0..g.plots.len() {
                    if made >= 6 || g.money < 3000.0 + reserve() {
                        break;
                    }
                    let p = &g.plots[k];
                    if !p.building.is_some_and(|b| (matches!(b.kind.zone(), Zone::Com | Zone::Ind) || b.kind.car_obsolete()) && !b.abandoned && b.occ > 0) {
                        continue;
                    }
                    let (c, fm) = (p.centre, lerp(p.front[0], p.front[1], 0.5));
                    let front = g.net.nearest_on(fm, 1.6, |s| s.way.is_road()).map(|x| x.0);
                    if g.car_ready_at(c, front) {
                        continue;
                    }
                    let reach = era_world::plots::PARKING_REACH - 0.2;
                    let mut lots: Vec<usize> = (0..g.plots.len()).filter(|&j| d2(g.plots[j].centre, c) <= reach * reach && g.plots[j].building.is_none() && !g.plots[j].parking && !g.plots[j].green).collect();
                    lots.sort_by(|&a, &b| (g.plots[a].zone.is_some(), d2(g.plots[a].centre, c)).partial_cmp(&(g.plots[b].zone.is_some(), d2(g.plots[b].centre, c))).unwrap());
                    if let Some(&j) = lots.first() {
                        if g.make_parking(j).is_ok() {
                            made += 1;
                            pl.lots += 1;
                        }
                    }
                }
            }
            // Street parking, a few a quarter, where cars want to park
            // and the road would still carry its traffic: both sides if
            // one won't do, meters from 1935 where it fills.
            if kerb && year >= era_world::kerb::KERB_YEAR {
                use era_world::kerb::Style;
                let mut want: Vec<(f32, usize)> = (0..g.net.segs.len())
                    .filter(|&s| !g.net.segs[s].kerb.on() && !g.net.segs[s].county && matches!(g.net.segs[s].way, Way::Street | Way::Avenue | Way::Boulevard) && g.net.segs[s].kerb.want >= 4.0)
                    .map(|s| (g.net.segs[s].kerb.want, s))
                    .collect();
                want.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut laid = 0;
                for (w, s) in want {
                    if laid >= 3 || g.money < 2000.0 + reserve() {
                        break;
                    }
                    let seg = g.net.segs[s];
                    let style = if seg.way == Way::Street { Style::Parallel } else { Style::Diagonal };
                    let b = g.net.bez(s);
                    let (c, d) = (eval(&b, 0.5), norm(tangent(&b, 0.5)));
                    let side = add(c, mul(left(d), 0.2));
                    let Ok(one) = g.plan_kerb(side, style, false, false) else { continue };
                    let both = (one.kerb.spaces as f32) < w;
                    let meters = year >= era_world::kerb::METER_YEAR && w >= 0.6 * one.kerb.spaces as f32 * if both { 2.0 } else { 1.0 };
                    let Ok(plan) = g.plan_kerb(side, style, both, meters) else { continue };
                    if seg.vol > 0.8 * plan.carries.1 || plan.take_up {
                        continue;
                    }
                    if g.lay_kerb(side, style, both, meters).is_ok() {
                        laid += 1;
                    }
                }
                if laid > 0 {
                    pl.events.push(format!("parked {laid}"));
                }
            }
            // Zone what the town wants; mills only where the railway can
            // take their goods until the lorries come.
            let dep = depot(&g).unwrap_or(origin);
            let rail_only = era_world::era::truck_share(g.year_f()) < 0.3;
            let depots: Vec<P> = g.services.iter().filter(|s| s.kind == Service::FreightDepot).map(|s| s.centre()).collect();
            let reach = era_world::rail::DEPOT_REACH - 0.5;
            for (i, z, n) in [(0, Zone::Res, 8), (1, Zone::Com, 3), (2, Zone::Ind, 3)] {
                if st.demand[i] <= 0.2 {
                    continue;
                }
                let near = [mid, origin, dep][i];
                let ks: Vec<usize> = open_plots(&g, near)
                    .into_iter()
                    .filter(|&k| z != Zone::Ind || !rail_only || depots.iter().any(|&d| d2(d, g.plots[k].centre) <= reach * reach))
                    .take(n)
                    .collect();
                if z == Zone::Ind && rail_only && ks.is_empty() && st.demand[2] > 0.5 && g.money > 4000.0 + reserve() {
                    // Another depot down the line, on the town's land, away from the others.
                    let mut spots: Vec<P> = Vec::new();
                    for w in g.map.rail.windows(2) {
                        for k in 0..20 {
                            spots.push(lerp(w[0], w[1], k as f32 / 20.0));
                        }
                    }
                    // Where the line runs by the town as built (owning the
                    // whole start square, it could put one anywhere on it).
                    let built: Vec<P> = g.plots.iter().filter(|q| q.building.is_some()).map(|q| q.centre).collect();
                    spots.retain(|&p| g.owns(p) && depots.iter().all(|&d| d2(d, p) > (1.6 * reach).powi(2)) && built.iter().any(|&q| d2(q, p) <= reach * reach));
                    spots.sort_by(|a, b| d2(*a, mid).total_cmp(&d2(*b, mid)));
                    if let Some(&p) = spots.first() {
                        if place(&mut g, Service::FreightDepot, p).is_some() {
                            pl.events.push("another freight depot".into());
                        }
                    }
                }
                for k in ks {
                    g.zone_plot(k, Some(z));
                }
            }
            if roomy {
                // A little ahead of the town: zone up to eight a step
                // while fewer than eighteen zoned plots wait, by Kyle's
                // mix (homes 55%, farms 20%, mills 15%, shops 10%); farms
                // on the open plots furthest out.
                let waiting = g.plots.iter().filter(|p| p.zone.is_some() && p.building.is_none() && !p.parking && !p.green).count();
                let zones = [Zone::Res, Zone::Farm, Zone::Ind, Zone::Com];
                let share = [0.55f32, 0.2, 0.15, 0.1];
                let mut counts = zones.map(|z| g.plots.iter().filter(|p| p.zone == Some(z)).count() as f32);
                let mut open = open_plots(&g, mid);
                for _ in 0..8usize.min(18usize.saturating_sub(waiting)) {
                    if g.money < reserve() || open.is_empty() {
                        break;
                    }
                    let total = counts.iter().sum::<f32>().max(1.0);
                    let mut order: Vec<usize> = (0..4).collect();
                    order.sort_by(|&a, &b| (share[b] - counts[b] / total).total_cmp(&(share[a] - counts[a] / total)));
                    let mut done = false;
                    for i in order {
                        let pick = if zones[i] == Zone::Farm {
                            Some(open.len() - 1)
                        } else if zones[i] == Zone::Ind {
                            open.iter().position(|&k| !rail_only || depots.iter().any(|&d| d2(d, g.plots[k].centre) <= reach * reach))
                        } else {
                            Some(0)
                        };
                        if let Some(j) = pick {
                            let k = open.remove(j);
                            if g.zone_plot(k, Some(zones[i])).is_some() {
                                counts[i] += 1.0;
                            }
                            done = true;
                            break;
                        }
                    }
                    if !done {
                        break;
                    }
                }
            }
            // Room to grow: a street when the open plots run low, land
            // when the streets run out of it.
            let open = open_plots(&g, origin).len();
            if eager {
                // Streets well ahead: as the plain player when the open
                // plots run low, and two a step besides while fewer than
                // a hundred wait and the books allow; land when they've
                // filled what's owned.
                if open >= 100 {
                    pl.steps[3] += 1;
                } else {
                    let books = |g: &Game| g.money > 5000.0 && g.town.stats.expenses < 0.87 * g.town.stats.income;
                    pl.short = false;
                    let mut built = 0;
                    while built < 2 && (open < 24 && built == 0 || books(&g)) && pl.street(&mut g).is_some() {
                        built += 1;
                    }
                    if built == 0 && !books(&g) && open >= 24 {
                        pl.short = true;
                    }
                    if built == 0
                        && !pl.short
                        && (open < 8 || books(&g))
                        && let Some(c) = pl.buy(&mut g)
                    {
                        pl.events.push(format!("land ${c:.0}"));
                        built += 1;
                    }
                    pl.steps[if built > 0 { 0 } else if pl.short { 1 } else { 2 }] += 1;
                }
                // Streetcars along the streets nearest the middle, one
                // street of track for every 200 people.
                let tracked = g.net.segs.iter().filter(|s| s.tram).count() as u32;
                if tracked < st.pop / 200 && roomy {
                    let mut ss: Vec<(f32, P)> = (0..g.net.segs.len())
                        .filter(|&s| g.net.segs[s].way.is_road() && !g.net.segs[s].county && !g.net.segs[s].tram)
                        .map(|s| {
                            let c = eval(&g.net.bez(s), 0.5);
                            (d2(c, mid), c)
                        })
                        .collect();
                    ss.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let mut laid = 0;
                    for (_, c) in ss.into_iter().take(10) {
                        if laid >= 2 || g.money < 5000.0 {
                            break;
                        }
                        if g.toggle_tram(c).is_ok() {
                            laid += 1;
                        }
                    }
                }
            } else if open < 24 {
                let nb = g.plots.iter().filter(|p| p.building.is_some()).count();
                let built = pl.street(&mut g);
                let nb2 = g.plots.iter().filter(|p| p.building.is_some()).count();
                if nb2 + 2 < nb {
                    pl.events.push(format!("street {:?} took {} buildings", pl.last, nb - nb2));
                }
                if built.is_none() && open < 8 {
                    if let Some(c) = pl.buy(&mut g) {
                        pl.events.push(format!("land ${c:.0}"));
                    }
                }
            }
            // Another road in as soon as the county allows it, joined to
            // the town's streets once it opens.
            if g.week.is_multiple_of(12)
                && g.road_in_locked().is_none()
                && g.money > 3000.0 + reserve()
                && let Some((p, t)) = road_in_spot(&g)
            {
                let to = g.plan_road_in(p).map(|x| x.to);
                if let (Ok(c), Ok(to)) = (g.ask_road_in(p), to) {
                    pl.events.push(format!("road in ${c:.0}"));
                    pl.roads_in.push((to, t, 6));
                }
            }
            let asked: Vec<P> = g.roads_in.asked.iter().map(|a| a.to).collect();
            for r in pl.roads_in.iter_mut().filter(|r| r.2 > 0 && !asked.contains(&r.0)) {
                let t = if g.build_way(&straight(r.0, r.1), Way::Street, false).problem.is_none() { Some(r.1) } else { join_target(&g, r.0) };
                if t.is_some_and(|t| t == r.1 || g.build_way(&straight(r.0, t), Way::Street, false).problem.is_none()) {
                    pl.events.push("road in joined".into());
                    r.2 = 0;
                } else {
                    r.2 -= 1;
                }
            }
        }
        // Each January: tax by the year's books, and bring everything up
        // to date if it can be paid for.
        if g.new_year() && g.week > 0 {
            let year_net: f64 = nets.iter().rev().take(WEEKS as usize).sum();
            // Tax up a point only when the books are short and the money's
            // low; back down when it's plentiful.
            if year_net < 0.0 && g.money < 5000.0 && g.town.tax_pct < 12.0 {
                g.adjust_tax(1.0);
            } else if year_net > 0.0 && g.money > 60_000.0 && g.town.tax_pct > 10.0 {
                g.adjust_tax(-1.0);
            }
            if year >= 1900 {
                // Up to half of what's spare a year on keeping up.
                let floor = if eager {
                    5000.0
                } else if year >= era_world::era::SHIFT_YEAR { (0.5 * (g.money + 10_000.0)).max(10_000.0) } else { 0.5 * (g.money + 5000.0 + reserve()) };
                let want = era_world::modern::surface_in(year);
                let fix: Vec<P> = (0..g.net.segs.len()).filter(|&s| g.net.segs[s].way.is_road() && !g.net.segs[s].county && g.net.segs[s].surface() < want).map(|s| eval(&g.net.bez(s), 0.5)).collect();
                for p in fix {
                    if g.money < floor {
                        break;
                    }
                    let _ = g.pave(p);
                }
                for k in 0..g.services.len() {
                    if g.money < floor {
                        break;
                    }
                    let _ = g.modernise(k);
                }
            }
            let st = &g.town.stats;
            let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
            let (unpaved, all) = g.unpaved();
            let y = Year {
                year: g.year() - 1,
                pop: st.pop,
                housing: st.housing,
                jobs: st.jobs,
                jobless: if st.pop > 0 { 1.0 - st.employed as f32 / st.pop.max(1) as f32 } else { 0.0 },
                vacant: if st.housing > 0 { 1.0 - st.pop as f32 / st.housing as f32 } else { 0.0 },
                money: g.money,
                net: nets.iter().rev().take(WEEKS as usize).sum::<f64>() / WEEKS as f64,
                tax: g.town.tax_pct,
                demand: st.demand,
                buildings: g.plots.iter().filter(|p| p.building.is_some()).count(),
                plots: g.plots.len(),
                streets: pl.streets,
                land: pl.bought,
                services: g.services.len(),
                behind: (0..g.services.len()).filter(|&k| g.modernise_cost(k) > 0.0).count(),
                unpaved: if all > 0.0 { unpaved / all } else { 0.0 },
                worn: g.worn_share(),
                bonds: g.credit.bonds.iter().map(|b| b.owed).sum(),
                crime: st.crime,
                commute: st.avg_commute,
                car: st.car_trips as f32 / trips,
                lots: pl.lots,
                widened: pl.widened,
                waiting: [Zone::Res, Zone::Com, Zone::Ind].map(|z| g.plots.iter().filter(|p| p.zone == Some(z) && p.building.is_none()).count()),
                open: open_plots(&g, origin).len(),
                desir: {
                    let (mut d, mut n) = (0.0, 0.0);
                    for p in g.plots.iter() {
                        if let Some(b) = p.building.filter(|b| b.kind.zone() == Zone::Res && b.occ > 0) {
                            d += p.st.desir * b.occ as f32;
                            n += b.occ as f32;
                        }
                    }
                    d / n.max(1.0)
                },
                low: {
                    let occ = |lowonly: bool| g.plots.iter().filter(|p| !lowonly || p.st.desir < 0.3).filter_map(|p| p.building.filter(|b| b.kind.zone() == Zone::Res)).map(|b| b.occ as f32).sum::<f32>();
                    occ(true) / occ(false).max(1.0)
                },
                moves: (st.arrivals, st.departures),
                power: g.power_share(),
                pnet: std::mem::take(&mut pnet),
                entry: entry_load(&g),
                steps: std::mem::take(&mut pl.steps),
                growth: g.town.growth,
                unfilled: st.open_jobs,
                capex: {
                    let ops: f64 = nets.iter().rev().take(WEEKS as usize).sum();
                    let c = year_start + ops - g.money;
                    year_start = g.money;
                    c
                },
                bank: (g.money / st.expenses.max(1.0)) as f32,
                events: std::mem::take(&mut pl.events).join("; "),
            };
            years.push(y);
        }
        if g.new_year() && std::env::var("BALANCE_SAVE_AT").is_ok_and(|ys| ys.split(',').any(|y| y.trim().parse::<i32>() == Ok(g.year()))) {
            std::fs::write(format!("{}-{}.sav", std::env::var("BALANCE_SAVE").unwrap_or("balance".into()), g.year()), g.encode()).unwrap();
        }
        let before = g.money;
        let (logn, nb) = (g.log.len(), g.plots.iter().filter(|p| p.building.is_some()).count());
        let st = era_world::prof!("(the whole tick)", g.week_tick());
        pnet += g.power_net();
        nets.push(g.money - before);
        let nb2 = g.plots.iter().filter(|p| p.building.is_some()).count();
        if trace {
            println!("  {} w{} pop {} bldgs {}->{} fires {} floods {} epi {} merged {} lvl {} | {}", g.year(), g.week % WEEKS, st.pop, nb, nb2, st.fires, st.floods, st.epidemics, st.merged, st.levelled, g.log[logn.min(g.log.len())..].join(" / "));
        }
    }
    println!("{:>4} {:>5} {:>5} {:>5} {:>4} {:>4} {:>8} {:>6} {:>4} {:>15} {:>5} {:>4} {:>4} {:>3} {:>3} {:>4} {:>4} {:>7} {:>4} {:>4} {:>4} {:>4} {:>3} {:>11} {:>4} {:>4} {:>4} {:>7} {:>4} {:>6} {:>5}  steps:built/short/capped/ahead capex:spent bank:weeks draws:a year served:share short:of sites wanted:mills+offices unfilled:jobs", "year", "pop", "homes", "jobs", "jbl%", "vac%", "money", "net/tk", "tax", "demand h/s/m", "bldgs", "strt", "land", "svc", "old", "unpv", "worn", "bonds", "crim", "comm", "car", "lots", "wid", "wait r/c/i", "open", "dsr", "low%", "in/out", "pwr", "pnet", "in×");
    for y in &years {
        println!(
            "{:>4} {:>5} {:>5} {:>5} {:>4.0} {:>4.0} {:>8.0} {:>6.0} {:>4.0} {:>5.2}/{:>4.2}/{:>4.2} {:>5} {:>4} {:>4} {:>3} {:>3} {:>4.0} {:>4.0} {:>7.0} {:>4.1} {:>4.0} {:>4.0} {:>4} {:>3} {:>3}/{:>3}/{:>3} {:>4} {:>4.2} {:>4.0} {:>3}/{:>3} {:>4.0} {:>6.0} {:>5.1} steps:{}/{}/{}/{} capex:{:.0} bank:{:.0} draws:{:.1}% served:{:.2} short:{} sites wanted:{:.0}+{:.0} unfilled:{}  {}",
            y.year, y.pop, y.housing, y.jobs, y.jobless * 100.0, y.vacant * 100.0, y.money, y.net, y.tax, y.demand[0], y.demand[1], y.demand[2], y.buildings, y.streets, y.land, y.services, y.behind, y.unpaved * 100.0, y.worn * 100.0, y.bonds, y.crime * 100.0, y.commute, y.car * 100.0, y.lots, y.widened, y.waiting[0], y.waiting[1], y.waiting[2], y.open, y.desir, y.low * 100.0, y.moves.0, y.moves.1, y.power * 100.0, y.pnet, y.entry, y.steps[0], y.steps[1], y.steps[2], y.steps[3], y.capex, y.bank, y.growth.rate * 100.0, y.growth.covered, y.growth.short.map_or("-", |k| era_world::growth::WANTED[k as usize]), y.growth.waiting[0], y.growth.waiting[1], y.unfilled, y.events
        );
    }
    println!("ended {} ({:?}) in {:.0} s; collapsed: {:?}", g.year(), g.week, t0.elapsed().as_secs_f32(), g.credit.collapsed);
    let parked: Vec<_> = g.net.segs.iter().filter(|s| s.kerb.on()).map(|s| s.kerb).collect();
    println!(
        "street parking: {} roads, {} spaces, {:.0} taken; meters ${:.1} a month",
        parked.len(),
        parked.iter().map(|k| k.spaces as u32).sum::<u32>(),
        parked.iter().map(|k| k.taken()).sum::<f32>(),
        g.meter_income()
    );
    if let Ok(path) = std::env::var("BALANCE_CSV") {
        let mut out = String::from("year,pop,housing,jobs,jobless,vacant,money,net,tax,demand_h,demand_s,demand_m,buildings,plots,streets,land,services,behind,unpaved,worn,bonds,crime,commute,car,events\n");
        for y in &years {
            out += &format!(
                "{},{},{},{},{:.3},{:.3},{:.0},{:.1},{:.3},{:.2},{:.2},{:.2},{},{},{},{},{},{},{:.3},{:.3},{:.0},{:.3},{:.1},{:.3},\"{}\"\n",
                y.year, y.pop, y.housing, y.jobs, y.jobless, y.vacant, y.money, y.net, y.tax, y.demand[0], y.demand[1], y.demand[2], y.buildings, y.plots, y.streets, y.land, y.services, y.behind, y.unpaved, y.worn, y.bonds, y.crime, y.commute, y.car, y.events.replace('"', "'")
            );
        }
        std::fs::write(path, out).unwrap();
    }
    // With the `prof` feature, where the time went.
    #[cfg(feature = "prof")]
    {
        let mut parts = era_world::prof::take();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (name, secs) in parts.iter().take(20) {
            eprintln!("prof {name}: {secs:.1} s");
        }
    }
    if let Ok(path) = std::env::var("BALANCE_SAVE") {
        std::fs::write(path, g.encode()).unwrap();
    }
}
