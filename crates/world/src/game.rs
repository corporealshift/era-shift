//! A game on the free world: the land, the ways built on it, the town's
//! money and the date. (Plots, buildings and the sim join it in later
//! milestones.)

use crate::calendar::WEEKS;
use crate::geom::*;
use crate::ground::Field;
use crate::net::*;
use crate::water::wet;
use crate::Map;

pub const START_YEAR: i32 = 1885;
/// What a new town starts with. It was $20,000 (Kyle: "maybe a good
/// solution is to reduce the amount of money the game starts with? I'm
/// not _making_ a lot of money but i have 13k in the bank").
pub const START_MONEY: f64 = 10_000.0;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Game {
    pub map: Map,
    pub net: Net,
    pub money: f64,
    /// Ticks since January of `START_YEAR` (see `calendar`).
    #[serde(alias = "month")]
    pub week: u32,
    #[serde(default)]
    pub plots: Vec<crate::plots::Plot>,
    #[serde(default)]
    pub services: Vec<crate::services::Site>,
    #[serde(default)]
    pub town: crate::sim::Town,
    /// News for the player, oldest first.
    #[serde(default)]
    pub log: Vec<String>,
    /// Levees and the records of floods and epidemics.
    #[serde(default)]
    pub utilities: crate::utilities::Utilities,
    #[serde(default)]
    pub farm_book: crate::farms::FarmBook,
    /// The land the town owns.
    #[serde(default)]
    pub land: crate::land::Land,
    /// Bonds, warnings, the creditors.
    #[serde(default)]
    pub credit: crate::finance::Credit,
    /// Special offers made, taken and running.
    #[serde(default)]
    pub offers: crate::events::Offers,
    /// Weekly records and yearly books.
    #[serde(default)]
    pub history: crate::records::History,
    /// The town's own number, so a save slot can tell whether it holds this
    /// town or another (0 until the front end gives it one).
    #[serde(default)]
    pub town_id: u64,
    /// How the ground was laid (`GROUND_LAID` now; saves from before get
    /// what's new when they load: ports' quays).
    #[serde(default)]
    pub ground_laid: u8,
    /// Last week's grid: load, capacity, each plant's output, the money.
    #[serde(default)]
    pub power: crate::power::PowerBook,
    #[serde(default)]
    pub air: crate::air::AirBook,
    /// Engine sheds over the ends of railway lines (`loops`).
    #[serde(default)]
    pub sheds: Vec<crate::loops::Shed>,
    /// The roads in the town has asked the county for, built and being
    /// built (`county`).
    #[serde(default)]
    pub roads_in: crate::county::RoadsIn,
    /// A levelling drag under way (not saved).
    #[serde(skip)]
    pub drag: crate::earth::Drag,
    /// Where each plot met the roads last tick, kept while the ways and the
    /// plots stand as they did (not saved; see `near::Kept`).
    #[serde(skip)]
    pub(crate) fronts_kept: crate::near::Kept,
    /// The plots each stretch of street was laid out with last (not
    /// saved; see `plots::LaidKept`).
    #[serde(skip)]
    pub(crate) laid_kept: crate::plots::LaidKept,
}

/// Words with their first letter small, to follow on from others.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

/// See `Game::ground_laid`: 1 since ports have quays.
pub const GROUND_LAID: u8 = 1;
/// How far a way's bed reaches past its edges, level with it.
pub const VERGE: f32 = 0.08;
/// Over how far beyond that the ground eases back to its own slope.
pub const BANK: f32 = 0.9;
/// How far past its verge the ground beside a way lies level with it, of
/// `BANK` (`Game::settle`).
pub const BED_FLAT: f32 = 0.38;
/// How far below or above the land beside it a way's bed may lie before
/// a retaining wall at its verge holds the land back, at its own height
/// (`Game::settle`): a bank any deeper would be steeper than plots and
/// services may stand on (`plots::MAX_SLOPE`).
pub const WALL: f32 = 0.15;
/// Options chosen when laying a way (raised deck, deep plots, bridge style,
/// tunnel preference).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WayOpts {
    pub raised: bool,
    pub deep: bool,
    pub bridge: BridgeKind,
    pub tunnel: bool,
}

/// What building a way would do: its length on the ground, over water/valleys,
/// on a deck, and through tunnels, its price, and why it can't be built (if it
/// can't).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub length: f32,
    pub bridge: f32,
    pub deck: f32,
    pub tunnel: f32,
    pub cost: f64,
    pub problem: Option<String>,
    /// The heights the way's ends would stand at above the ground.
    pub elev: (f32, f32),
    /// The earth its cuttings and embankments would move (cubic units;
    /// paid for in `cost`).
    pub earth: f32,
    /// Where it's too steep, if that's why it can't be built (points along
    /// it, for the preview).
    pub steep: Vec<P>,
    /// Resolved bridge style if the planned way includes a bridge or deck.
    pub bridge_kind: BridgeKind,
    /// Longest bridged span (units) and maximum clearance height above the
    /// riverbed / valley floor (units).
    pub bridge_span: f32,
    pub bridge_height: f32,
}

impl Game {
    /// A new game in the valley for `seed`, with the railway across it and
    /// the road in from the west edge already there.
    /// A new game in the region for `seed` (`Map::region`).
    pub fn new(seed: u64) -> Game {
        Game::on(Map::region(seed))
    }

    /// A new game in the region for `seed` with player-chosen map options.
    pub fn new_with(seed: u64, opts: crate::mapgen::MapGenOptions) -> Game {
        Game::on(Map::region_with(seed, opts))
    }

    /// A new game on the classic map for `seed`, the start square on its
    /// own (tests).
    pub fn classic(seed: u64) -> Game {
        Game::on(Map::new(seed))
    }

    /// A new game on flat dry land `size` units across, owning all of it
    /// (tests, at any size).
    pub fn flat(seed: u64, size: crate::geom::P) -> Game {
        let mut g = Game::on(Map::flat(seed, size));
        g.own_all();
        g
    }

    /// A new game on the map given: the town owns its start square, and the
    /// railway and the road in are laid.
    pub fn on(map: Map) -> Game {
        let mut g = Game { map, net: Net::default(), money: START_MONEY, week: 0, plots: Vec::new(), services: Vec::new(), town: Default::default(), log: Vec::new(), utilities: Default::default(), farm_book: Default::default(), land: Default::default(), credit: Default::default(), offers: Default::default(), history: Default::default(), town_id: 0, ground_laid: GROUND_LAID, power: Default::default(), air: Default::default(), sheds: Vec::new(), roads_in: Default::default(), drag: Default::default(), fronts_kept: Default::default(), laid_kept: Default::default() };
        g.own_start();
        let rail = g.map.rail.clone();
        let road = g.map.road.clone();
        for (line, way) in [(rail, Way::Rail), (road, Way::Lane)] {
            let n = line.len();
            if n < 2 {
                continue;
            }
            // Compute smooth Catmull-Rom tangents at interior waypoints so terrain-following
            // county railways and roads sweep gently through valleys instead of kinking sharply.
            // (2-point classic lines reduce identically to `straight(a, b)`.)
            let tang = |i: usize| -> P {
                if n == 2 {
                    norm(sub(line[1], line[0]))
                } else if i == 0 {
                    norm(sub(line[1], line[0]))
                } else if i + 1 == n {
                    norm(sub(line[n - 1], line[n - 2]))
                } else {
                    let t0 = norm(sub(line[i], line[i - 1]));
                    let t1 = norm(sub(line[i + 1], line[i]));
                    let s = add(t0, t1);
                    if len(s) > 1e-4 { norm(s) } else { t1 }
                }
            };
            for i in 0..n - 1 {
                let (a, b) = (line[i], line[i + 1]);
                let d = dist(a, b);
                let bez = if n == 2 {
                    straight(a, b)
                } else {
                    let ta = tang(i);
                    let tb = tang(i + 1);
                    let h = d * 0.30;
                    [a, add(a, mul(ta, h)), sub(b, mul(tb, h)), b]
                };
                let laid = g.net.clone();
                let segs = g.net.add_way(bez, way, (0.0, 0.0), START_YEAR);
                for &s in &segs {
                    g.net.segs[s].county = true;
                    // Allow county rail/road segments crossing sharp mountain ridges to bore tunnels cleanly.
                    if g.map.beyond.as_ref().is_some_and(|b| b.is_regional()) {
                        g.net.segs[s].tunnel = true;
                    }
                }
                g.net.lay_nodes(&g.map, &segs, &laid);
                g.settle(&segs);
            }
        }
        g.refresh_plots();
        g.history.last_money = Some(g.money);
        g
    }

    /// Tell the player something.
    pub fn say(&mut self, msg: &str) {
        self.log.push(msg.to_string());
        if self.log.len() > 60 {
            self.log.remove(0);
        }
    }

    /// Where a point lies, for messages (valley coordinates).
    pub fn place_name(&self, p: crate::geom::P) -> String {
        let o = self.map.valley().0;
        format!("({:.0}, {:.0})", p[0] - o[0], p[1] - o[1])
    }

    pub fn year(&self) -> i32 {
        START_YEAR + (self.week / WEEKS) as i32
    }

    /// The year with the weeks as a fraction.
    pub fn year_f(&self) -> f32 {
        START_YEAR as f32 + self.week as f32 / WEEKS as f32
    }

    /// Set the date to the first week of a year (for tests and screenshots).
    pub fn year_set(&mut self, y: i32) {
        self.week = (y - START_YEAR).max(0) as u32 * WEEKS;
    }

    /// Set the date to the first week of month m (0 = January) of year y.
    pub fn date_set(&mut self, y: i32, m: u32) {
        self.week = crate::calendar::week_of_month((y - START_YEAR).max(0) as u32 * 12 + m.min(11));
    }

    /// The month of the year, 0 (January) to 11.
    pub fn month_of_year(&self) -> u32 {
        crate::calendar::month_of(self.week)
    }

    /// In the first week of a month, which month of the year (0 = January):
    /// for what happens once a month or once a year, now a tick is a week.
    pub fn month_begins(&self) -> Option<u32> {
        crate::calendar::month_begins(self.week).then(|| self.month_of_year())
    }

    /// The first week of the year.
    pub fn new_year(&self) -> bool {
        self.week.is_multiple_of(WEEKS)
    }

    /// The month of the year with its fraction (0..12), for the seasons.
    pub fn season(&self) -> f32 {
        crate::calendar::season(self.week)
    }

    /// The ways buildable now.
    pub fn ways_now(&self) -> Vec<Way> {
        Way::ALL.into_iter().filter(|w| w.from_year() <= self.year()).collect()
    }

    /// The height above the ground a way drawn to p would stand at: that
    /// of a node it lands on, the ground where it lands on a way on the
    /// ground, else a deck's if `raised`.
    pub fn end_elev(&self, p: P, way: Way, raised: bool) -> f32 {
        if let Some(n) = self.net.nearest_node(p, EPS * 2.0, |g| g.way.is_road() == way.is_road()) {
            return self.net.nodes[n].elev;
        }
        if self.net.nearest_on(p, EPS * 2.0, |g| g.way.is_road() == way.is_road()).is_some() {
            let (s, t, _, _) = self.net.nearest_on(p, EPS * 2.0, |g| g.way.is_road() == way.is_road()).unwrap();
            let g = self.net.segs[s];
            let (ea, eb) = (self.net.nodes[g.a].elev, self.net.nodes[g.b].elev);
            return ea + (eb - ea) * t;
        }
        if raised { DECK_HEIGHT } else { 0.0 }
    }

    /// What building `way` along curve `b` would cost and whether it can be
    /// built, and the network it would make.
    pub fn plan_way(&self, b: &Bez, way: Way, raised: bool) -> (Plan, Net, Vec<usize>) {
        self.plan_way_deep(b, way, raised, false)
    }

    /// `plan_way`, the road's plots deep (`plots::DEEP`) if `deep`.
    pub fn plan_way_deep(&self, b: &Bez, way: Way, raised: bool, deep: bool) -> (Plan, Net, Vec<usize>) {
        self.plan_way_opts(b, way, WayOpts { raised, deep, ..Default::default() })
    }

    /// `plan_way` with full way options (raised deck, deep plots, bridge style,
    /// tunnel toggle).
    pub fn plan_way_opts(&self, b: &Bez, way: Way, opts: WayOpts) -> (Plan, Net, Vec<usize>) {
        self.plan_way_by(b, way, opts, false)
    }

    /// `plan_way_opts`, by the county (`county`): on its own land, and at
    /// its own cost, so neither the town's land nor its money is asked
    /// after (see `county::Game::plan_road_in`).
    pub(crate) fn plan_way_by(&self, b: &Bez, way: Way, opts: WayOpts, county: bool) -> (Plan, Net, Vec<usize>) {
        let (raised, deep) = (opts.raised, opts.deep);
        let year = self.year();
        let elev = (self.end_elev(b[0], way, raised), self.end_elev(b[3], way, raised));
        let mut plan = Plan { elev, ..Default::default() };
        let mut net = self.net.clone();
        let fail = |mut p: Plan, why: String| {
            p.problem = Some(why);
            p
        };
        if way.from_year() > year {
            return (fail(plan, format!("{}s arrive in {}", way.name(), way.from_year())), net, vec![]);
        }
        if !county && !self.owns_line(b) {
            return (fail(plan, "The town doesn't own that land (buy it with the Land tool)".into()), net, vec![]);
        }
        if b.iter().any(|&q| !self.map.on_map(q)) {
            return (fail(plan, "That runs off the map".into()), net, vec![]);
        }
        let r = min_radius(b);
        let need = way.min_radius(year);
        if r < need {
            return (fail(plan, format!("Too sharp a bend for a {} in {year} (radius {r:.1}, at least {need:.1})", way.name().to_lowercase())), net, vec![]);
        }
        if (elev.0 == 0.0 && wet(&self.map.ground, b[0])) || (elev.1 == 0.0 && wet(&self.map.ground, b[3])) {
            return (fail(plan, "A way can't end in the water".into()), net, vec![]);
        }
        // A railway meets another only along it: it leaves it or joins it
        // at a switch, or runs on from the end of a line (`track`).
        if way == Way::Rail && elev == (0.0, 0.0) {
            for (p, d) in [(b[0], norm(tangent(b, 0.0))), (b[3], norm(tangent(b, 1.0)))] {
                if !crate::rail::on_edge(self.map.size(), p) && !crate::track::joins_along(&self.net, p, d) {
                    return (fail(plan, "A railway joins another only along it, at a switch".into()), net, vec![]);
                }
                if let Some(n) = self.net.nearest_node(p, EPS, |s| s.way == Way::Rail)
                    && self.net.ends(n).iter().any(|e| self.net.segs[e.seg].way != Way::Rail)
                {
                    return (fail(plan, "A switch can't stand on a level crossing".into()), net, vec![]);
                }
            }
        }
        // Where a railway leaves a line at a switch, the two run side by
        // side a while as they part: not along it.
        let (from_a, from_b) = if way == Way::Rail { crate::track::switch_reach(&self.net, b, 0.35) } else { (0.0, 0.0) };
        let total = length(b);
        // Along an existing way (rather than across it) is refused.
        let along = (1..20).any(|i| {
            let t = i as f32 / 20.0;
            if t * total < from_a || (1.0 - t) * total < from_b {
                return false;
            }
            let q = eval(b, t);
            let d = norm(tangent(b, t));
            self.net.nearest_on(q, 0.3, |_| true).is_some_and(|(s, ts, _, _)| {
                let e = norm(tangent(&self.net.bez(s), ts));
                ts > 0.01 && ts < 0.99 && cross(d, e).abs() < 0.25 && !self.net.raised(s) == (elev == (0.0, 0.0))
            })
        });
        if along {
            return (fail(plan, "That runs along an existing way".into()), net, vec![]);
        }
        let segs = net.add_way(*b, way, elev, year);
        net.lay_nodes(&self.map, &segs, &self.net);
        let can_tunnel = year >= way.tunnel_year();
        for &s in &segs {
            if deep && way.is_road() {
                net.segs[s].deep = true;
            }
            net.segs[s].bridge = opts.bridge;
            if opts.tunnel && can_tunnel {
                net.segs[s].tunnel = true;
            }
        }
        if segs.is_empty() {
            return (fail(plan, "Nothing new to build there".into()), net, segs);
        }
        // A junction tilts with the land only so far: where the land is
        // steeper than plots or services may stand on, there's no laying
        // one (said before how steep the ways from it would be).
        if !county {
            let mut at: Vec<usize> = segs.iter().flat_map(|&s| [net.segs[s].a, net.segs[s].b]).filter(|&n| net.nodes[n].elev == 0.0).collect();
            at.sort_unstable();
            at.dedup();
            for &n in &at {
                let fall = len(net.nodes[n].tilt);
                if net.ends(n).len() >= 3 && fall > crate::plots::MAX_SLOPE {
                    plan.steep = vec![net.nodes[n].p];
                    return (fail(plan, format!("The land is too steep for a junction here ({:.0}%; {:.0}% at most)", fall * 100.0, crate::plots::MAX_SLOPE * 100.0)), net, segs);
                }
            }
        }
        let mut struct_cost = 0.0f64;
        for &s in &segs {
            // If this graded way hits a ridge deeper than `MAX_CUT` and tunnels
            // have arrived for this way kind, automatically bore a tunnel.
            if !net.raised(s) && !county && can_tunnel && !net.segs[s].tunnel {
                let pr0 = net.profile(&self.map, s);
                let max_cut = pr0.iter().filter(|q| q.bed == Bed::Ground && !wet(&self.map.ground, q.p)).map(|q| q.ground - q.y).fold(0.0f32, f32::max);
                if max_cut > MAX_CUT {
                    net.segs[s].tunnel = true;
                }
            }
            let pr = net.profile(&self.map, s);
            let (mut s_bridge, mut s_deck, mut s_tunnel) = (0.0f32, 0.0f32, 0.0f32);
            for w in pr.windows(2) {
                let ds = w[1].s - w[0].s;
                match w[0].bed {
                    Bed::Bridge => {
                        plan.bridge += ds;
                        s_bridge += ds;
                    }
                    Bed::Deck => {
                        plan.deck += ds;
                        s_deck += ds;
                    }
                    Bed::Tunnel => {
                        plan.tunnel += ds;
                        s_tunnel += ds;
                    }
                    Bed::Ground => {}
                }
                plan.length += ds;
            }
            if s_tunnel <= 1e-3 {
                net.segs[s].tunnel = false;
            }
            if let Some((span, clear)) = Net::bridge_metrics_of(&pr) {
                if !county {
                    match opts.bridge.check(span, clear, year, way) {
                        Ok(resolved) => {
                            net.segs[s].bridge = resolved;
                            plan.bridge_kind = resolved;
                            plan.bridge_span = plan.bridge_span.max(span);
                            plan.bridge_height = plan.bridge_height.max(clear);
                        }
                        Err(why) => return (fail(plan, why), net, segs),
                    }
                } else {
                    let resolved = net.resolved_bridge(s, &pr);
                    net.segs[s].bridge = resolved;
                    plan.bridge_kind = resolved;
                    plan.bridge_span = plan.bridge_span.max(span);
                    plan.bridge_height = plan.bridge_height.max(clear);
                }
                let mult = net.segs[s].bridge.cost_mult();
                struct_cost += s_bridge as f64 * (way.cost() + BRIDGE_EXTRA * mult * (1.0 + 0.35 * clear as f64));
                struct_cost += s_deck as f64 * (way.cost() + DECK_EXTRA * mult * (1.0 + 0.25 * clear as f64));
            } else {
                net.segs[s].bridge = BridgeKind::Auto;
            }
            if s_tunnel > 0.0 {
                let era_mult = if year < 1955 { 1.25 } else { 1.0 };
                struct_cost += s_tunnel as f64 * (way.cost() + TUNNEL_EXTRA * era_mult);
            }
            if net.raised(s) {
                let (ya, yb) = (pr[0].y, pr[pr.len() - 1].y);
                let l = pr[pr.len() - 1].s;
                let grade = if net.segs[s].graded { way.grade() } else { MAX_GRADE };
                if (yb - ya).abs() > grade * 1.05 * l {
                    let need = (yb - ya).abs() / grade;
                    return (fail(plan, format!("Too steep: a ramp this high needs {need:.0} units or more")), net, segs);
                }
            } else if !county {
                // (The county lays its roads in as the land lies.)
                if let Some(st) = net.too_steep(&self.map, s) {
                    plan.steep = st.at;
                    return (fail(plan, st.why), net, segs);
                }
            }
            plan.earth += net.earthwork(&self.map, s);
            if let Some(why) = too_close(&net, s) {
                return (fail(plan, why), net, segs);
            }
            // Not through a service (raised ways and high bridges pass over,
            // tunnels pass under).
            if !net.raised(s) {
                let h = way.half();
                let blocks = |x: &Sample| x.bed == Bed::Ground || (x.bed == Bed::Bridge && x.y - x.ground < 1.0);
                let hit = pr.iter().filter(|x| blocks(x)).any(|x| {
                    let d = norm(tangent(&net.bez(s), x.t));
                    [0.0, h, -h].iter().any(|&o| self.service_at(add(x.p, mul(left(d), o))).is_some())
                });
                if hit {
                    return (fail(plan, "A service stands in the way (bulldoze it first)".into()), net, segs);
                }
                let shed = pr.iter().filter(|x| blocks(x)).any(|x| {
                    let d = norm(tangent(&net.bez(s), x.t));
                    [0.0, h, -h].iter().any(|&o| self.shed_at(add(x.p, mul(left(d), o))).is_some())
                });
                if shed {
                    return (fail(plan, "An engine shed stands in the way (bulldoze it first)".into()), net, segs);
                }
            }
        }
        // Its junctions with the ways it meets take up some of their length
        // (each lies on its junction's plane across it): those laid to a
        // grade must still keep to it (as the county lays its ways, the
        // land as it lies, those aren't held to it).
        if !county {
            let mut met: Vec<usize> = segs.iter().flat_map(|&s| [net.segs[s].a, net.segs[s].b]).flat_map(|n| net.ends(n)).map(|e| e.seg).filter(|t| !segs.contains(t) && !net.segs[*t].county).collect();
            met.sort_unstable();
            met.dedup();
            for t in met {
                if let Some(st) = net.too_steep(&self.map, t) {
                    let name = net.segs[t].way.name().to_lowercase();
                    let why = match st.why.strip_prefix("Too steep: ") {
                        Some(rest) => format!("Too steep where it meets the {name} there: {rest}"),
                        None => format!("Where it meets the {name} there: {}", lower_first(&st.why)),
                    };
                    plan.steep = st.at;
                    return (fail(plan, why), net, segs);
                }
            }
        }
        let ground = (plan.length - plan.bridge - plan.deck - plan.tunnel).max(0.0) as f64;
        let earth = plan.earth as f64 * crate::earth::EARTH_COST;
        plan.cost = (ground * way.cost() + struct_cost + earth) * price_index(year);
        plan.cost = plan.cost.round();
        if !county && plan.cost > self.money {
            let c = plan.cost;
            return (fail(plan, format!("Not enough money (${c:.0} needed)")), net, segs);
        }
        (plan, net, segs)
    }

    /// Build a way if it can be built; the plan says what happened.
    pub fn build_way(&mut self, b: &Bez, way: Way, raised: bool) -> Plan {
        self.build_way_deep(b, way, raised, false)
    }

    /// `build_way`, the road's plots deep if `deep`.
    pub fn build_way_deep(&mut self, b: &Bez, way: Way, raised: bool, deep: bool) -> Plan {
        self.build_way_opts(b, way, WayOpts { raised, deep, ..Default::default() })
    }

    /// Build a way with full options (raised deck, deep plots, bridge style,
    /// tunnel toggle).
    pub fn build_way_opts(&mut self, b: &Bez, way: Way, opts: WayOpts) -> Plan {
        let (plan, net, segs) = crate::prof!("build: plan", self.plan_way_opts(b, way, opts));
        if plan.problem.is_none() {
            self.net = net;
            self.money -= plan.cost;
            crate::prof!("build: settle", self.settle(&segs));
            self.refresh_plots();
        }
        plan
    }

    /// Take away the way nearest p (within its width); a quarter of its
    /// price back. Returns what was taken.
    pub fn bulldoze_at(&mut self, p: P) -> Option<Way> {
        // Only on the town's own land.
        if !self.owns(p) {
            return None;
        }
        // An engine shed goes before the line under it (a quarter back).
        if let Some(k) = self.shed_at(p) {
            self.money += self.shed_salvage(k);
            self.sheds.remove(k);
            self.refresh_plots();
            return None;
        }
        // A service or a building there goes first (a quarter back for a
        // service; the plot keeps its zone).
        let on_way = self.net.nearest_on(p, 1.2, |_| true).is_some_and(|(s, _, _, d)| d <= self.net.segs[s].way.half() + 0.1);
        if !on_way {
            if let Some(k) = self.service_at(p) {
                // The electric company's plant isn't the town's to pull down.
                if self.services[k].private {
                    return None;
                }
                let site = self.services.remove(k);
                self.money += 0.25 * site.cost();
                self.refresh_plots();
                return None;
            }
            if let Some(k) = self.plot_at(p).filter(|&k| self.plots[k].building.is_some()) {
                self.plots[k].building = None;
                return None;
            }
            // A park or a parking lot goes back to an empty plot.
            if let Some(k) = self.plot_at(p).filter(|&k| self.plots[k].green || self.plots[k].parking) {
                (self.plots[k].green, self.plots[k].parking) = (false, false);
                return None;
            }
        }
        let (s, _, _, d) = self.net.nearest_on(p, 1.2, |_| true)?;
        let way = self.net.segs[s].way;
        if d > way.half() + 0.1 || self.net.segs[s].county {
            return None;
        }
        let l = length(&self.net.bez(s)) as f64;
        self.money += 0.25 * l * way.cost();
        self.net.remove_seg(s);
        self.prune_sheds();
        self.refresh_plots();
        Some(way)
    }

    /// Lay new segments' beds: level the ground under them to their
    /// profile (embankments where they're raised from it), and clear the
    /// woods off them. (What the rules see; the ground as drawn is made
    /// to meet the ways exactly by `redraw_ground`.)
    pub fn settle(&mut self, segs: &[usize]) {
        for &s in segs {
            if s >= self.net.segs.len() {
                continue;
            }
            let way = self.net.segs[s].way;
            let pr = self.net.profile_as_laid(&self.map, s);
            let h = way.half() + VERGE;
            // Each run of it on the ground.
            let mut k = 0;
            while k + 1 < pr.len() {
                if pr[k].bed != Bed::Ground || pr[k + 1].bed != Bed::Ground {
                    k += 1;
                    continue;
                }
                let mut e = k + 1;
                while e + 1 < pr.len() && pr[e + 1].bed == Bed::Ground {
                    e += 1;
                }
                let line: Vec<(P, f32)> = pr[k..=e].iter().map(|q| (q.p, q.y)).collect();
                // Level out a little past its verge, easing back to the
                // land by `BANK` beyond; but on a side where it's cut or
                // banked deeper than `WALL` there (`Net::walls`), a wall at
                // its verge holds the land beyond at its own height.
                let walls = walls(&self.map, &self.net, s, &pr[k..=e], h);
                let cut_ends = [k > 0, e + 1 < pr.len()];
                self.map.ground.lay_bed_cut(&line, h, BED_FLAT, BANK - BED_FLAT, cut_ends, |i, left| !walls[i][left as usize]);
                k = e;
            }
            let woods = &mut self.map.ground.woods;
            for w in pr.windows(2) {
                let lo = [w[0].p[0].min(w[1].p[0]), w[0].p[1].min(w[1].p[1])];
                let hi = [w[0].p[0].max(w[1].p[0]), w[0].p[1].max(w[1].p[1])];
                let line = [w[0].p, w[1].p];
                woods.each_near(lo, hi, h + 1.0, |q, v| {
                    if crate::ground::line_distance(&line, q) < h + 0.6 {
                        *v = 0.0;
                    }
                });
            }
        }
    }

    /// Lay the quays of ports in saves from before ports had them.
    pub(crate) fn lay_ground_again(&mut self) {
        for k in 0..self.services.len() {
            if self.services[k].kind == crate::services::Service::Port {
                let site = self.services[k].clone();
                self.lay_quay(&site);
            }
        }
        self.ground_laid = GROUND_LAID;
    }

    /// Where ways lie: 1 within a way's width (and `margin` more), else 0,
    /// sampled every half unit (for keeping trees and props off them).
    pub fn way_mask(&self, margin: f32) -> Field {
        let mut f = Field::new(self.map.size(), 0.5, 0.0);
        for s in 0..self.net.segs.len() {
            let h = self.net.segs[s].way.half() + margin;
            let sm = samples(&self.net.bez(s));
            for w in sm.windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let lo = [a[0].min(b[0]), a[1].min(b[1])];
                let hi = [a[0].max(b[0]), a[1].max(b[1])];
                f.each_near(lo, hi, h, |q, v| {
                    if crate::ground::line_distance(&[a, b], q) < h {
                        *v = 1.0;
                    }
                });
            }
        }
        f
    }

    /// Whether p is on a way (within its width plus `margin`).
    pub fn on_way(&self, p: P, margin: f32) -> bool {
        self.net.nearest_on(p, 2.0, |_| true).is_some_and(|(s, _, _, d)| d < self.net.segs[s].way.half() + margin)
    }
}

/// A new segment running alongside another way at the same level, closer
/// than their widths allow (away from where they meet).
/// Where segment s's bed (its profile `pr`, `h` its half width with its
/// verge) has a retaining wall at its verge, at each sample, on its right
/// and its left: where it's cut or banked more than `WALL` into the land
/// there, `BED_FLAT` out from its verge (as `Game::settle` lays it: so the
/// same before its bed's laid in the ground and after). Not where that's
/// another way's bed or bank (but for those it meets: where they lie
/// level with it, it isn't cut in): the ground between them climbs from
/// one to the other. None along a way laid before grades (`Seg::graded`):
/// those keep their banks, as they were drawn.
pub fn walls(map: &Map, net: &Net, s: usize, pr: &[Sample], h: f32) -> Vec<[bool; 2]> {
    let n = pr.len();
    let sg = net.segs[s];
    if !sg.graded {
        return vec![[false; 2]; n];
    }
    let other = |q: P| {
        net.nearest_on(q, 3.0, |o| o.a != sg.a && o.a != sg.b && o.b != sg.a && o.b != sg.b)
            .is_some_and(|(t, _, _, d)| d < net.segs[t].way.half() + VERGE + BANK)
    };
    let mut w: Vec<[bool; 2]> = (0..n)
        .map(|k| {
            let d = norm(sub(pr[(k + 1).min(n - 1)].p, pr[k.saturating_sub(1)].p));
            let mut w = [false; 2];
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let q = add(pr[k].p, mul(left(d), sign * (h + BED_FLAT)));
                let qh = map.height(q);
                w[side] = map.ground.inside(q) && (qh - pr[k].y).abs() > WALL && (!wet(&map.ground, q) || pr[k].y > qh + WALL) && !other(q);
            }
            w
        })
        .collect();
    // Each wall runs on unbroken: across a gap of a sample or two, and
    // not at all for less than three.
    let runs = |w: &[[bool; 2]], side: usize| -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut k = 0;
        while k < n {
            if w[k][side] {
                let s = k;
                while k + 1 < n && w[k + 1][side] {
                    k += 1;
                }
                out.push((s, k));
            }
            k += 1;
        }
        out
    };
    for side in 0..2 {
        for r in runs(&w, side).windows(2) {
            if r[1].0 - r[0].1 <= 3 {
                (r[0].1..r[1].0).for_each(|k| w[k][side] = true);
            }
        }
        for (s, e) in runs(&w, side) {
            if e - s < 2 {
                (s..=e).for_each(|k| w[k][side] = false);
            }
        }
    }
    w
}

pub fn too_close(net: &Net, s: usize) -> Option<String> {
    let g = net.segs[s];
    let raised = net.raised(s);
    let b = net.bez(s);
    let l = length(&b);
    // Only a way whose box comes within its limit of this one's box can
    // come that close (a curve lies inside its box); each is sampled once.
    // The same ways are tried in the same order as going through them all.
    let (lo, hi) = crate::net::bbox(&b);
    // (segment, its box, its samples, how far from each end of this one
    // the two run side by side out of a switch)
    type Near = (usize, (P, P), Vec<(f32, P)>, (f32, f32));
    let sm = samples(&b);
    // A railway leaving another at a switch runs beside it until they
    // part: how far from that end of this one they do (0 elsewhere, and
    // where they never part).
    let parting = |o: usize, osm: &[(f32, P)], at_a: bool| -> f32 {
        let h = net.segs[o];
        let n = if at_a { g.a } else { g.b };
        if g.way != Way::Rail || h.way != Way::Rail || (h.a != n && h.b != n) {
            return 0.0;
        }
        if dot(net.dir_from(End { seg: s, at_a }), net.dir_from(End { seg: o, at_a: h.a == n })) < crate::track::SWITCH_DOT {
            return 0.0;
        }
        let lim = (g.way.half() + h.way.half()) * 0.85;
        let order: Vec<usize> = if at_a { (0..sm.len()).collect() } else { (0..sm.len()).rev().collect() };
        for k in order {
            let (t, p) = sm[k];
            let gone = if at_a { t * l } else { (1.0 - t) * l };
            if gone > crate::track::SWITCH_MAX {
                break;
            }
            if osm.windows(2).map(|w| dist(closest_on(w[0].1, w[1].1, p).0, p)).fold(f32::MAX, f32::min) >= lim {
                return gone;
            }
        }
        0.0
    };
    let cand: Vec<Near> = net
        .segs
        .iter()
        .enumerate()
        .filter(|&(o, h)| {
            let (ol, oh) = crate::net::bbox(&net.bez(o));
            let lim = (g.way.half() + h.way.half()) * 0.85;
            o != s && net.raised(o) == raised && ol[0] - lim <= hi[0] && oh[0] + lim >= lo[0] && ol[1] - lim <= hi[1] && oh[1] + lim >= lo[1]
        })
        .map(|(o, _)| {
            let ob = net.bez(o);
            let osm = samples(&ob);
            let part = (parting(o, &osm, true), parting(o, &osm, false));
            (o, crate::net::bbox(&ob), osm, part)
        })
        .collect();
    for &(t, p) in &sm {
        let along = t * l;
        for (o, (ol, oh), osm, part) in &cand {
            let h = net.segs[*o];
            let lim = (g.way.half() + h.way.half()) * 0.85;
            if p[0] < ol[0] - lim || p[0] > oh[0] + lim || p[1] < ol[1] - lim || p[1] > oh[1] + lim {
                continue;
            }
            // Near a node the two share, or where they cross, it's a junction.
            let shared = [g.a, g.b].iter().any(|n| [h.a, h.b].contains(n) && dist(net.nodes[*n].p, p) < lim + 1.2);
            if shared {
                continue;
            }
            if along < lim + 0.6 || l - along < lim + 0.6 || along < part.0 || l - along < part.1 {
                // At its ends a way may touch another (it joins it).
                continue;
            }
            let near = osm.windows(2).map(|w| closest_on(w[0].1, w[1].1, p)).map(|(q, _)| dist(q, p)).fold(f32::MAX, f32::min);
            if near < lim {
                return Some(format!("Too close alongside a {}", h.way.name().to_lowercase()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game on flat land shaped by `f`, in `year`, with money to spare.
    fn shaped(year: i32, f: impl Fn(P) -> f32) -> Game {
        let mut g = Game::flat(1, [64.0, 64.0]);
        crate::net::tests::shape(&mut g.map, f);
        g.week = (year - START_YEAR) as u32 * WEEKS;
        g.money = 1e9;
        g
    }

    #[test]
    fn each_kind_of_way_keeps_to_its_grade_and_says_so() {
        // A hillside rising 12% to the east.
        let mut g = shaped(1920, |p| 0.12 * p[0]);
        let up = straight([10.0, 20.0], [25.0, 20.0]);
        let plan = |g: &Game, way: Way| g.plan_way(&up, way, false).0;
        let p = plan(&g, Way::Avenue);
        assert_eq!(p.problem.as_deref(), Some("Too steep: 12% here; an avenue can climb 10%"));
        assert!(!p.steep.is_empty());
        assert_eq!(plan(&g, Way::Rail).problem.as_deref(), Some("Too steep: 12% here; a railway can climb 4%"));
        // A street may climb it, and across the slope an avenue may run.
        assert_eq!(g.build_way(&up, Way::Street, false).problem, None);
        assert!(g.net.segs.iter().all(|s| s.graded));
        assert_eq!(g.build_way(&straight([20.0, 10.0], [20.0, 30.0]), Way::Avenue, false).problem, None);
        // The street can't be widened into an avenue.
        let w = g.plan_widen([15.0, 20.0]).unwrap_err();
        assert!(w.starts_with("Too steep: "), "{w}");
    }

    #[test]
    fn a_junction_tilts_with_the_land_and_the_streets_climb_on_through_it() {
        // A street climbing just under its grade, then an avenue across it:
        // lying level, the junction would take up some of the street's
        // climb, steeper either side of it.
        let mut g = shaped(1920, |p| 0.145 * p[0]);
        assert_eq!(g.build_way(&straight([10.0, 20.0], [18.0, 20.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([15.0, 10.0], [15.0, 30.0]), Way::Avenue, false).problem, None);
        let n = g.net.nearest_node([15.0, 20.0], 0.05, |_| true).unwrap();
        let t = g.net.tilt(n);
        assert!((t[0] - 0.145).abs() < 0.01 && t[1].abs() < 0.01, "{t:?}");
        for s in 0..g.net.segs.len() {
            let gr = g.net.segs[s].way.grade();
            for w in g.net.profile(&g.map, s).windows(2) {
                let up = (w[1].y - w[0].y).abs() / (w[1].s - w[0].s);
                assert!(up <= gr + 1e-3, "{:?} climbs {up} at {:?}", g.net.segs[s].way, w[0].p);
            }
        }
        // Tilting both ways, as the land does, where no way's too steep.
        let mut g = shaped(1920, |p| 0.08 * p[0] + 0.12 * p[1]);
        assert_eq!(g.build_way(&straight([10.0, 20.0], [30.0, 20.0]), Way::Avenue, false).problem, None);
        assert_eq!(g.build_way(&straight([20.0, 12.0], [20.0, 28.0]), Way::Street, false).problem, None);
        let t = g.net.tilt(g.net.nearest_node([20.0, 20.0], 0.05, |_| true).unwrap());
        assert!((t[0] - 0.08).abs() < 0.01 && (t[1] - 0.12).abs() < 0.01, "{t:?}");
        // But no steeper along a way than it may climb: an avenue over a
        // rise of 12% (it climbs 10%, cut in) holds its junction to 10%
        // along itself.
        let mut g = shaped(1920, |p| 0.12 * (p[0] - 16.0).clamp(0.0, 8.0));
        assert_eq!(g.build_way(&straight([10.0, 20.0], [30.0, 20.0]), Way::Avenue, false).problem, None);
        assert_eq!(g.build_way(&straight([20.0, 12.0], [20.0, 28.0]), Way::Street, false).problem, None);
        let t = g.net.tilt(g.net.nearest_node([20.0, 20.0], 0.05, |_| true).unwrap());
        assert!((t[0] - 0.10).abs() < 0.005 && t[1].abs() < 0.01, "{t:?}");
    }

    #[test]
    fn a_street_zigzags_up_a_hillside_too_steep_to_climb_straight() {
        // A hillside rising 25% to the south: too steep for a street
        // straight up it, but one zigzagging across it climbs it, each leg
        // to its grade, round each hairpin on a junction tilting with it.
        let mut g = shaped(1920, |p| 0.25 * p[1]);
        let p = g.plan_way(&straight([14.0, 10.0], [14.0, 26.0]), Way::Street, false).0;
        assert!(p.problem.as_deref().is_some_and(|w| w.starts_with("Too steep: ")), "{:?}", p.problem);
        let a = 28f32.to_radians();
        let mut at = [10.0, 10.0];
        for k in 0..4 {
            let to = add(at, [if k % 2 == 0 { 8.0 } else { -8.0 } * a.cos(), 8.0 * a.sin()]);
            assert_eq!(g.build_way(&straight(at, to), Way::Street, false).problem, None, "leg {k}");
            at = to;
        }
        let climbed = g.net.node_y(&g.map, g.net.nearest_node(at, 0.05, |_| true).unwrap()) - g.net.node_y(&g.map, g.net.nearest_node([10.0, 10.0], 0.05, |_| true).unwrap());
        assert!(climbed > 3.5, "{climbed}");
        for s in 0..g.net.segs.len() {
            for w in g.net.profile(&g.map, s).windows(2) {
                let up = (w[1].y - w[0].y).abs() / (w[1].s - w[0].s);
                assert!(up <= Way::Street.grade() + 1e-3, "climbs {up} at {:?}", w[0].p);
            }
        }
    }

    #[test]
    fn a_deep_cutting_has_walls_and_the_land_beyond_keeps_its_height() {
        // Through a ridge too steep to climb over: cut in deep at its top,
        // with a wall each side holding the land beyond as it was (none
        // where it's cut only a little, banked back to the land instead).
        let mut g = shaped(1920, |p| 1.2 * (-((p[0] - 30.0) / 2.5).powi(2)).exp());
        let land = g.map.ground.height.clone();
        assert_eq!(g.build_way(&straight([10.0, 20.0], [50.0, 20.0]), Way::Street, false).problem, None);
        let pr = g.net.profile(&g.map, 0);
        let h = Way::Street.half() + VERGE;
        let walls = walls(&g.map, &g.net, 0, &pr, h);
        let k = pr.iter().position(|q| q.p[0] >= 30.0).unwrap();
        assert!(land.sample(pr[k].p) - pr[k].y > WALL, "cut {}", land.sample(pr[k].p) - pr[k].y);
        assert_eq!(walls[k], [true, true]);
        for side in [-1.0, 1.0] {
            let q = [30.0, 20.0 + side * (h + 0.3)];
            assert!((g.map.height(q) - land.sample(q)).abs() < 1e-4, "{side}: {} was {}", g.map.height(q), land.sample(q));
        }
        // Off the ridge, on the flat: no walls, and the land beside it
        // level with it.
        let k = pr.iter().position(|q| q.p[0] >= 14.0).unwrap();
        assert_eq!(walls[k], [false, false]);
        assert!((g.map.height([14.0, 20.0 + h + 0.3]) - pr[k].y).abs() < 1e-3);
    }

    #[test]
    fn no_junction_on_land_too_steep_for_one() {
        // A hillside falling 50% to the north: a street along it, and one
        // leaving it (it couldn't climb so steep either, but the junction's
        // what's said).
        let mut g = shaped(1920, |p| 0.5 * p[1]);
        assert_eq!(g.build_way(&straight([10.0, 20.0], [30.0, 20.0]), Way::Street, false).problem, None);
        let p = g.plan_way(&straight([20.0, 20.0], [20.0, 28.0]), Way::Street, false).0;
        assert_eq!(p.problem.as_deref(), Some("The land is too steep for a junction here (50%; 45% at most)"));
        assert_eq!(p.steep, vec![[20.0, 20.0]]);
        // On a hillside of 40%, there's a junction.
        let mut g = shaped(1920, |p| 0.4 * p[1]);
        assert_eq!(g.build_way(&straight([10.0, 20.0], [30.0, 20.0]), Way::Street, false).problem, None);
        let p = g.plan_way(&straight([20.0, 20.0], [20.0, 28.0]), Way::Street, false).0;
        assert!(p.problem.as_deref().is_some_and(|w| w.starts_with("Too steep: ") && w.ends_with("a street can climb 15%")), "{:?}", p.problem);
    }

    #[test]
    fn a_way_cuts_and_banks_only_so_far_and_pays_for_the_earth() {
        let ridge = |h: f32| move |p: P| h * (-((p[0] - 30.0) / 1.5).powi(2)).exp();
        let line = straight([10.0, 20.0], [50.0, 20.0]);
        let flat = Game::flat(1, [64.0, 64.0]).plan_way(&line, Way::Street, false).0;
        // Over a low ridge: cut through it, and paid for.
        let low = shaped(1885, ridge(1.5)).plan_way(&line, Way::Street, false).0;
        assert_eq!(low.problem, None);
        assert!(low.earth > 0.5 && low.cost > flat.cost + 50.0, "{low:?} {flat:?}");
        // Over a high one it would cut too deep.
        let high = shaped(1885, ridge(3.0)).plan_way(&line, Way::Street, false).0;
        let why = high.problem.unwrap();
        assert!(why.starts_with("The ground rises too far here: it would need a cutting "), "{why}");
    }

    #[test]
    fn steep_valleys_bridge_and_bridge_types_depend_on_span_height_and_era() {
        // A steep canyon dropping 3.5 units across 16 units width: rims at y=4.0, floor at y=0.5.
        let canyon = |depth: f32, half_w: f32| move |p: P| 3.5 - depth * (-((p[0] - 30.0) / half_w).powi(2)).exp();
        let line = straight([8.0, 20.0], [52.0, 20.0]);
        let mut g = shaped(1960, canyon(3.5, 6.0));
        // Auto bridges cleanly across the canyon.
        let (auto_p, _, _) = g.plan_way_opts(&line, Way::Street, WayOpts::default());
        assert_eq!(auto_p.problem, None);
        assert!(auto_p.bridge > 10.0, "valley bridged: {auto_p:?}");
        assert!(auto_p.bridge_height > 3.0, "clearance recorded: {auto_p:?}");
        assert_ne!(auto_p.bridge_kind, BridgeKind::Auto);
        // Timber trestle (max 10u / 2.6h) and Stone arch (max 12u / 3.0h) are refused for a 16u / 3.5h canyon.
        let (timber_p, _, _) = g.plan_way_opts(&line, Way::Street, WayOpts { bridge: BridgeKind::TimberTrestle, ..Default::default() });
        assert!(timber_p.problem.is_some(), "timber trestle too weak for deep wide canyon");
        let (stone_p, _, _) = g.plan_way_opts(&line, Way::Street, WayOpts { bridge: BridgeKind::StoneArch, ..Default::default() });
        assert!(stone_p.problem.is_some(), "stone arch too weak for deep wide canyon");
        // Steel arch and Cable-stayed are both valid and cost more than concrete viaduct.
        let (arch_p, _, _) = g.plan_way_opts(&line, Way::Street, WayOpts { bridge: BridgeKind::SteelArch, ..Default::default() });
        let (stay_p, _, _) = g.plan_way_opts(&line, Way::Street, WayOpts { bridge: BridgeKind::CableStayed, ..Default::default() });
        let (viad_p, _, _) = g.plan_way_opts(&line, Way::Street, WayOpts { bridge: BridgeKind::ConcreteViaduct, ..Default::default() });
        assert_eq!((arch_p.problem.as_deref(), stay_p.problem.as_deref(), viad_p.problem.as_deref()), (None, None, None));
        assert!(stay_p.cost > arch_p.cost && arch_p.cost > viad_p.cost, "{} > {} > {}", stay_p.cost, arch_p.cost, viad_p.cost);
        // Suspension bridges refuse railways.
        let (rail_susp, _, _) = g.plan_way_opts(&line, Way::Rail, WayOpts { bridge: BridgeKind::Suspension, ..Default::default() });
        assert!(rail_susp.problem.as_deref().is_some_and(|w| w.contains("roads only")), "{:?}", rail_susp.problem);
        // Early 1885 refuses SteelArch (arrives 1905) and deep 3.5h canyons.
        let g85 = shaped(1885, canyon(3.5, 6.0));
        let (p85, _, _) = g85.plan_way_opts(&line, Way::Street, WayOpts::default());
        assert!(p85.problem.is_some(), "1885 can't span a 3.5h deep canyon: {p85:?}");
        // Build with SteelArch and verify save roundtrip preserves bridge kind.
        let built = g.build_way_opts(&line, Way::Street, WayOpts { bridge: BridgeKind::SteelArch, ..Default::default() });
        assert_eq!(built.problem, None);
        assert_eq!(g.net.segs[0].bridge, BridgeKind::SteelArch);
        let back = Game::decode(&g.encode()).unwrap();
        assert_eq!(back.net.segs[0].bridge, BridgeKind::SteelArch);
    }

    #[test]
    fn ridges_tunnel_once_tunnels_arrive_leaving_hilltop_intact() {
        let ridge = |p: P| 3.2 * (-((p[0] - 30.0) / 3.0).powi(2)).exp();
        let line = straight([10.0, 20.0], [50.0, 20.0]);
        // 1890 rail: before 1895 rail tunnels -> refused.
        let r90 = shaped(1890, ridge).plan_way(&line, Way::Rail, false).0;
        assert!(r90.problem.as_deref().is_some_and(|w| w.contains("1895")), "{:?}", r90.problem);
        // 1895 rail: automatically tunnels through!
        let mut g_rail = shaped(1895, ridge);
        let top_before = g_rail.map.height([30.0, 20.0]);
        let r95 = g_rail.build_way(&line, Way::Rail, false);
        assert_eq!(r95.problem, None);
        assert!(r95.tunnel > 3.0, "tunnelled: {r95:?}");
        assert!(g_rail.net.segs[0].tunnel);
        // The ridge top over the tunnel is untouched by settle!
        assert!((g_rail.map.height([30.0, 20.0]) - top_before).abs() < 1e-4, "hilltop stayed intact");
        // 1920 street: automatically tunnels through!
        let mut g_road = shaped(1920, ridge);
        let s20 = g_road.build_way(&line, Way::Street, false);
        assert_eq!(s20.problem, None);
        assert!(s20.tunnel > 3.0, "road tunnelled: {s20:?}");
        let pr = g_road.net.profile(&g_road.map, 0);
        assert!(pr.iter().any(|q| q.bed == Bed::Tunnel));
        assert!(pr[0].bed == Bed::Ground && pr[pr.len() - 1].bed == Bed::Ground);
        // Save roundtrip preserves tunnel flag.
        let back = Game::decode(&g_road.encode()).unwrap();
        assert!(back.net.segs[0].tunnel);
    }

    /// A game whose middle is a hillside rising steadily to the north
    /// (+y), with no water.
    fn hillside() -> Game {
        hillside_at(0.15)
    }

    /// A hillside rising `rise` a unit to the north about z = 30.
    fn hillside_at(rise: f32) -> Game {
        let mut g = Game::open(9);
        let f = &mut g.map.ground.height;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let y = j as f32 * f.step;
                f.set(i, j, (1.0 + rise * (y - 30.0)).clamp(0.3, 4.0));
            }
        }
        g.money = 1e9;
        g
    }

    /// Level the ground of a test's town (graded ways keep to grades).
    fn level(g: &mut Game, at: P) {
        let y = g.map.height(at);
        g.map.ground.height.v.iter_mut().for_each(|h| *h = y);
    }

    /// A steep hillside, rising `rise` a unit to the north, with no water.
    fn steep(rise: f32) -> Game {
        let mut g = hillside();
        let f = &mut g.map.ground.height;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let y = j as f32 * f.step;
                f.set(i, j, (1.0 + rise * (y - 30.0)).clamp(0.3, 6.0));
            }
        }
        g
    }

    #[test]
    fn a_lot_beside_a_street_across_a_hill_is_drawn_level_with_it() {
        // Kyle: "homes did not sit on the ground when the ground was
        // leveled by building a road on a hill, they looked buried". The
        // street banked the ground beside it, a house's lot half on the
        // bank, and the house stood on a plane through it, its front set
        // into the bank.
        let mut g = steep(0.3);
        assert_eq!(g.build_way(&straight([12.0, 30.0], [28.0, 30.0]), Way::Street, false).problem, None);
        let mut checked = 0;
        for p in g.plots.iter().filter(|p| p.centre[0] > 15.0 && p.centre[0] < 25.0 && (p.centre[1] - 30.0).abs() < 2.0) {
            let y = g.map.ground.drawn().sample(lerp(p.front[0], p.front[1], 0.5));
            let c = crate::plots::centroid(&p.foot);
            for q in p.foot.iter().map(|&q| lerp(q, c, 0.02)).chain([c]) {
                let h = g.map.ground.drawn().sample(q);
                assert!((h - y).abs() < 0.02, "the lot at {:?} is drawn at {h} at {q:?}, its street at {y}", p.centre);
                checked += 1;
            }
        }
        assert!(checked >= 20, "{checked}");
    }

    #[test]
    fn between_two_streets_close_together_up_a_hill_the_ground_climbs_evenly() {
        // Kyle: "there was this weird chasm between two rows when I built
        // two roads close together". Each way banked the ground to its
        // own height and the nearer one's bank had it, so halfway between
        // them the ground stepped from one's height to the other's (2.6
        // to 1 up a hill climbing 0.6 to 1 on average from edge to edge).
        let mut g = steep(0.3);
        assert_eq!(g.build_way(&straight([12.0, 30.0], [28.0, 30.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([12.0, 31.8], [28.0, 31.8]), Way::Street, false).problem, None);
        let e = Way::Street.half() + VERGE;
        let (z0, z1) = (30.0 + e, 31.8 - e);
        for x in [16.0, 18.3, 20.0, 21.7, 24.0] {
            let d = g.map.ground.drawn();
            let even = (d.sample([x, z1]) - d.sample([x, z0])) / (z1 - z0);
            let mut z = z0;
            while z < z1 - 0.01 {
                let rise = (d.sample([x, z + 0.05]) - d.sample([x, z])) / 0.05;
                assert!(rise > -0.01 && rise < 1.3 * even, "the ground climbs {rise} to 1 at {x},{z}, {even} to 1 from edge to edge");
                z += 0.05;
            }
        }
    }

    #[test]
    fn the_ground_as_drawn_meets_every_way_whatever_was_laid_beside_it() {
        // Kyle: "the roads are sometimes clipped by the terrain or float
        // oddly". Laying a street banks the ground up into (or cuts it
        // from under) the street beside it; the ground as drawn doesn't.
        let mut g = hillside();
        assert_eq!(g.build_way(&straight([12.0, 30.0], [30.0, 30.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([12.0, 31.6], [30.0, 31.6]), Way::Street, false).problem, None);
        let mut checked = 0;
        for s in 0..g.net.segs.len() {
            let sg = g.net.segs[s];
            if sg.way != Way::Street {
                continue;
            }
            let pr = g.net.profile(&g.map, s);
            // Its ends meet their nodes.
            assert!((pr[0].y - g.net.node_y(&g.map, sg.a)).abs() < 1e-4 && (pr[pr.len() - 1].y - g.net.node_y(&g.map, sg.b)).abs() < 1e-4);
            let half = sg.way.half();
            for w in pr.windows(2) {
                let n = left(norm(sub(w[1].p, w[0].p)));
                let (p, y) = (lerp(w[0].p, w[1].p, 0.5), 0.5 * (w[0].y + w[1].y));
                for o in [-half, -0.5 * half, 0.0, 0.5 * half, half] {
                    let q = add(p, mul(n, o));
                    if g.net.nodes.iter().any(|nd| dist(nd.p, q) < 1.2) {
                        continue; // where two ways meet, the nearer one's height
                    }
                    let h = g.map.ground.drawn().sample(q);
                    // Never up through its surface (0.006 over its height),
                    // never far enough under to show a gap at its kerbs.
                    assert!(h < y + 0.005 && h > y - 0.08, "the ground {h} drawn under street {s} at {q:?} is off its height {y}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "{checked}");
    }

    #[test]
    fn a_street_climbing_away_from_a_junction_starts_on_it() {
        // Kyle: "streets still aren't perfect" (fw-65): a street up a hill
        // from a crossroads began part way up, above the junction (drawn
        // flat at its node's height), with grass showing between. The
        // crossroads tilts with the hill now, as steep as a street may
        // climb, and each street meets it on its plane.
        let mut g = hillside();
        assert_eq!(g.build_way(&straight([14.0, 30.0], [26.0, 30.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([20.0, 26.0], [20.0, 34.0]), Way::Street, false).problem, None);
        let (js, _) = g.net.spans();
        let j = js.iter().find(|j| j.mouths.len() == 4).expect("a crossroads");
        let plane = g.net.plane(&g.map, j.node);
        assert!((plane.tilt[1] - 0.15).abs() < 0.01, "{plane:?}");
        for m in &j.mouths {
            let y = plane.y(m.at);
            let pr = g.net.profile(&g.map, m.end.seg);
            let k = pr.partition_point(|q| q.t < m.t).clamp(1, pr.len() - 1);
            let (a, b) = (pr[k - 1], pr[k]);
            let f = if b.t > a.t { (m.t - a.t) / (b.t - a.t) } else { 0.0 };
            let at_mouth = a.y + (b.y - a.y) * f;
            assert!((at_mouth - y).abs() < 1e-3, "street {} meets its junction at {at_mouth}, the junction is at {y}", m.end.seg);
        }
    }

    #[test]
    fn a_wider_way_doesnt_hold_down_the_edges_of_a_street_running_on_from_it() {
        // A street climbing straight on from an avenue: the avenue's bed
        // reached round its end onto the street's edges, holding them at
        // the node's height as the street climbed, a gap under its kerbs.
        // (As steep as an avenue may climb.)
        let mut g = hillside_at(0.09);
        g.year_set(1900);
        assert_eq!(g.build_way(&straight([20.0, 24.0], [20.0, 30.0]), Way::Avenue, false).problem, None);
        assert_eq!(g.build_way(&straight([20.0, 30.0], [20.0, 33.0]), Way::Street, false).problem, None);
        let s = g.net.segs.iter().position(|sg| sg.way == Way::Street).unwrap();
        let half = Way::Street.half();
        for q in g.net.profile(&g.map, s).iter().filter(|q| q.s > 0.1 && q.s < 1.0) {
            for o in [-half, half] {
                let h = g.map.ground.drawn().sample([q.p[0] + o, q.p[1]]);
                assert!(h > q.y - 0.03 && h < q.y + 0.02, "the ground {h} at the street's edge at {:?} against its height {}", q.p, q.y);
            }
        }
    }

    #[test]
    fn a_street_too_steep_for_its_grade_still_comes_down_to_its_junction() {
        let mut g = hillside();
        // Straight up the hill: 0.3 over 2 units, steeper than the grade.
        assert_eq!(g.build_way(&straight([20.0, 29.0], [20.0, 31.0]), Way::Street, false).problem, None);
        let s = g.net.segs.iter().position(|sg| sg.way == Way::Street).unwrap();
        let sg = g.net.segs[s];
        let pr = g.net.profile(&g.map, s);
        assert!((pr[0].y - g.net.node_y(&g.map, sg.a)).abs() < 1e-4);
        assert!((pr[pr.len() - 1].y - g.net.node_y(&g.map, sg.b)).abs() < 1e-4);
    }

    #[test]
    fn a_new_game_has_its_railway_and_road() {
        let g = Game::open(9);
        assert!(g.net.segs.iter().any(|s| s.way == Way::Rail));
        assert!(g.net.segs.iter().any(|s| s.way == Way::Lane));
        // They don't meet (the road runs alongside the line).
        assert!(g.net.nodes.iter().enumerate().all(|(n, _)| g.net.ends(n).len() <= 2));
    }

    #[test]
    fn building_charges_by_length_and_era_and_refuses_what_it_should() {
        let mut g = Game::open(9);
        let y = g.map.road[1][1];
        let x = g.map.road[1][0];
        // A street on from the end of the road.
        let money = g.money;
        let p = g.build_way(&straight([x, y], [x + 10.0, y]), Way::Street, false);
        assert_eq!(p.problem, None);
        assert!((p.cost - 400.0).abs() < 10.0, "{}", p.cost);
        assert!((g.money - (money - p.cost)).abs() < 1e-6);
        // Joined to the road: one node with two ways.
        let n = g.net.nearest_node([x, y], 0.01, |_| true).unwrap();
        assert_eq!(g.net.ends(n).len(), 2);
        // Avenues are for later; tight bends for later still.
        assert!(g.plan_way(&straight([x, y + 4.0], [x + 8.0, y + 4.0]), Way::Avenue, false).0.problem.unwrap().contains("1900"));
        let tight = bent([x + 2.0, y + 6.0], [x + 3.0, y + 7.0], [x + 2.0, y + 8.0]);
        assert!(g.plan_way(&tight, Way::Street, false).0.problem.unwrap().contains("bend"));
        // Not alongside another street.
        let along = straight([x + 1.0, y + 0.5], [x + 9.0, y + 0.5]);
        assert!(g.plan_way(&along, Way::Street, false).0.problem.unwrap().contains("close"));
        // Prices rise with the years.
        let c0 = g.plan_way(&straight([x, y + 5.0], [x + 10.0, y + 5.0]), Way::Street, false).0.cost;
        g.year_set(1925);
        let c1 = g.plan_way(&straight([x, y + 5.0], [x + 10.0, y + 5.0]), Way::Street, false).0.cost;
        assert!(c1 > c0 * 1.4, "{c0} {c1}");
    }

    #[test]
    fn a_raised_road_ramps_from_the_ground_and_bulldozing_takes_it() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        let p0 = g.build_way(&straight([x, y], [x + 4.0, y]), Way::Street, false);
        assert_eq!(p0.problem, None);
        // A deck from the street's end: too short a ramp, then long enough.
        let short = g.plan_way(&straight([x + 4.0, y], [x + 7.0, y]), Way::Street, true).0;
        assert!(short.problem.as_deref().unwrap_or("").contains("steep"), "{short:?}");
        let p = g.build_way(&straight([x + 4.0, y], [x + 14.0, y]), Way::Street, true);
        assert_eq!(p.problem, None, "{p:?}");
        assert_eq!(p.elev, (0.0, DECK_HEIGHT));
        assert!(p.deck > 2.0);
        let before = g.net.segs.len();
        assert_eq!(g.bulldoze_at([x + 13.0, y]), Some(Way::Street));
        assert_eq!(g.net.segs.len(), before - 1);
    }

    #[test]
    fn taking_up_a_railway_across_a_street_leaves_the_street_as_it_was() {
        // Kyle: removing track lifted the streetcar line along the street
        // it crossed. The street's two halves were joined again with one
        // half's track, sewer and paving.
        let mut g = Game::open(9);
        g.money = 1e9;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        level(&mut g, [x, y]);
        assert_eq!(g.build_way(&straight([x, y], [x + 8.0, y]), Way::Street, false).problem, None);
        // (Short of the map's railway: a railway joins another only along it.)
        assert_eq!(g.build_way(&straight([x + 4.0, y - 2.4], [x + 4.0, y + 2.4]), Way::Rail, false).problem, None);
        // Track, a sewer and paving on the east half only.
        let east = g.tram_seg_at([x + 6.0, y]).unwrap();
        assert!(g.toggle_tram([x + 6.0, y]).is_ok());
        g.net.segs[east].sewer = true;
        g.net.segs[east].paved = 2;
        let along = |g: &Game, f: &dyn Fn(&crate::net::Seg) -> bool| -> f32 { (0..g.net.segs.len()).filter(|&s| f(&g.net.segs[s])).map(|s| length(&g.net.bez(s))).sum() };
        let had = (along(&g, &|s| s.tram), along(&g, &|s| s.sewer), along(&g, &|s| s.paved == 2));
        assert!(had.0 > 3.0, "{had:?}");
        assert_eq!(g.bulldoze_at([x + 4.0, y + 2.0]), Some(Way::Rail));
        assert_eq!(g.bulldoze_at([x + 4.0, y - 2.0]), Some(Way::Rail));
        assert!(g.net.segs.iter().all(|s| s.way != Way::Rail || s.county));
        let now = (along(&g, &|s| s.tram), along(&g, &|s| s.sewer), along(&g, &|s| s.paved == 2));
        assert!((now.0 - had.0).abs() < 0.05 && (now.1 - had.1).abs() < 0.05 && (now.2 - had.2).abs() < 0.05, "{had:?} -> {now:?}");
        // The west half has none of it.
        let west = g.tram_seg_at([x + 2.0, y]).unwrap();
        assert!(!g.net.segs[west].tram && !g.net.segs[west].sewer);
    }

    #[test]
    fn bridges_do_not_push_banks_into_water() {
        use crate::water::WATER_LEVEL;
        // Build a flat map with a clean river channel running N-S at x = 32 (width 4).
        let mut map = Map::flat(5, [64.0, 64.0]);
        let f = &mut map.ground.height;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let p = f.pos(i, j);
                let dx = (p[0] - 32.0).abs();
                if dx < 2.2 {
                    f.v[j * f.nx + i] = WATER_LEVEL - 0.6 * (1.0 - dx / 2.2);
                }
            }
        }
        let mut g = Game::on(map);
        g.own_all();
        g.money = 1e6;
        g.year_set(1935);
        // Snapshot every underwater vertex before building an avenue bridge across the channel.
        let wet_before: Vec<usize> = (0..g.map.ground.height.v.len())
            .filter(|&k| g.map.ground.height.v[k] < WATER_LEVEL)
            .collect();
        let p = g.build_way(&straight([20.0, 32.0], [44.0, 32.0]), Way::Avenue, false);
        assert!(p.problem.is_none() && p.bridge > 2.5, "{p:?}");
        // Neither `settle` (`ground.height`) nor `redraw_ground` (`ground.drawn()`) may lift
        // any underwater riverbed vertex above `WATER_LEVEL`!
        let lifted_raw = wet_before.iter().filter(|&&k| g.map.ground.height.v[k] >= WATER_LEVEL).count();
        let drawn = g.map.ground.drawn();
        let lifted_drawn = wet_before.iter().filter(|&&k| drawn.v[k] >= WATER_LEVEL).count();
        assert_eq!(lifted_raw, 0, "settle lifted {lifted_raw} riverbed vertices out of water");
        assert_eq!(lifted_drawn, 0, "redraw_ground lifted {lifted_drawn} riverbed vertices out of water");
    }
}
