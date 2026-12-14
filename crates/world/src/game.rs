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
}

/// See `Game::ground_laid`: 1 since ports have quays.
pub const GROUND_LAID: u8 = 1;
/// How far a way's bed reaches past its edges, level with it.
pub const VERGE: f32 = 0.08;
/// Over how far beyond that the ground eases back to its own slope.
pub const BANK: f32 = 0.9;
/// How far under a way the ground is drawn where the way bends up, for
/// each unit its grade rises by there: as far as a straight triangle of
/// the ground can cut the corner across such a bend (a quarter of its
/// longest side, and a little more). Where a way runs straight the
/// ground lies right at its surface.
const SAG: f32 = 0.1;
/// How far from a bend a triangle of the ground can reach across it.
const SPAN: f32 = 0.36;
/// A lot is drawn level this far round its building's footprint, and
/// eases back to the ground round it over `LOT_BLEND` beyond that.
const LOT_MARGIN: f32 = 0.06;
const LOT_BLEND: f32 = 0.35;

/// How far toward a way's height the ground is drawn `e` past the edge
/// of its bed: level with it for the first 0.3 or so (wider than the
/// ground's lattice step, so the drawn ground meets the way's edges),
/// then falling away to its own slope by `BANK`. This is the shape that
/// laying a bed in short lengths, each easing the ground over `BANK`,
/// gives (`settle`), so the ground as drawn keeps the banks' shape.
fn bank_pull(e: f32) -> f32 {
    const PULL: [f32; 19] = [1.0, 1.0, 1.0, 0.9999, 0.9995, 0.9982, 0.9948, 0.9865, 0.9689, 0.9354, 0.8785, 0.7913, 0.6713, 0.5239, 0.3633, 0.2114, 0.0912, 0.02, 0.0];
    let x = (e / BANK).clamp(0.0, 1.0) * 18.0;
    let k = (x as usize).min(17);
    PULL[k] + (PULL[k + 1] - PULL[k]) * (x - k as f32)
}

/// What building a way would do: its length on the ground, over water and
/// on a deck, its price, and why it can't be built (if it can't).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub length: f32,
    pub bridge: f32,
    pub deck: f32,
    pub cost: f64,
    pub problem: Option<String>,
    /// The heights the way's ends would stand at above the ground.
    pub elev: (f32, f32),
}

impl Game {
    /// A new game in the valley for `seed`, with the railway across it and
    /// the road in from the west edge already there.
    /// A new game in the region for `seed` (`Map::region`).
    pub fn new(seed: u64) -> Game {
        Game::on(Map::region(seed))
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

    /// A new game on the map given: the town owns the middle, and the
    /// railway and the road in are laid.
    pub fn on(map: Map) -> Game {
        let mut g = Game { map, net: Net::default(), money: START_MONEY, week: 0, plots: Vec::new(), services: Vec::new(), town: Default::default(), log: Vec::new(), utilities: Default::default(), farm_book: Default::default(), land: Default::default(), credit: Default::default(), offers: Default::default(), history: Default::default(), town_id: 0, ground_laid: GROUND_LAID, power: Default::default(), air: Default::default(), sheds: Vec::new(), roads_in: Default::default(), drag: Default::default(), fronts_kept: Default::default() };
        g.own_middle();
        let rail = g.map.rail.clone();
        let road = g.map.road.clone();
        for (line, way) in [(rail, Way::Rail), (road, Way::Lane)] {
            for w in line.windows(2) {
                let segs = g.net.add_way(straight(w[0], w[1]), way, (0.0, 0.0), START_YEAR);
                g.settle(&segs);
            }
        }
        for s in g.net.segs.iter_mut() {
            s.county = true;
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
        self.plan_way_by(b, way, raised, deep, false)
    }

    /// `plan_way_deep`, by the county (`county`): on its own land, and at
    /// its own cost, so neither the town's land nor its money is asked
    /// after (see `county::Game::plan_road_in`).
    pub(crate) fn plan_way_by(&self, b: &Bez, way: Way, raised: bool, deep: bool, county: bool) -> (Plan, Net, Vec<usize>) {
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
        // Along an existing way (rather than across it) is refused.
        let along = (1..20).any(|i| {
            let t = i as f32 / 20.0;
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
        if deep && way.is_road() {
            for &s in &segs {
                net.segs[s].deep = true;
            }
        }
        if segs.is_empty() {
            return (fail(plan, "Nothing new to build there".into()), net, segs);
        }
        for &s in &segs {
            let pr = net.profile(&self.map, s);
            for w in pr.windows(2) {
                let ds = w[1].s - w[0].s;
                match w[0].bed {
                    Bed::Bridge => plan.bridge += ds,
                    Bed::Deck => plan.deck += ds,
                    Bed::Ground => {}
                }
                plan.length += ds;
            }
            if net.raised(s) {
                let (ya, yb) = (pr[0].y, pr[pr.len() - 1].y);
                let l = pr[pr.len() - 1].s;
                if (yb - ya).abs() > MAX_GRADE * 1.05 * l {
                    let need = (yb - ya).abs() / MAX_GRADE;
                    return (fail(plan, format!("Too steep: a ramp this high needs {need:.0} units or more")), net, segs);
                }
            }
            if let Some(why) = too_close(&net, s) {
                return (fail(plan, why), net, segs);
            }
            // Not through a service (raised ways pass over).
            if !net.raised(s) {
                let h = way.half();
                let hit = pr.iter().any(|x| {
                    let d = norm(tangent(&net.bez(s), x.t));
                    [0.0, h, -h].iter().any(|&o| self.service_at(add(x.p, mul(left(d), o))).is_some())
                });
                if hit {
                    return (fail(plan, "A service stands in the way (bulldoze it first)".into()), net, segs);
                }
                let shed = pr.iter().any(|x| {
                    let d = norm(tangent(&net.bez(s), x.t));
                    [0.0, h, -h].iter().any(|&o| self.shed_at(add(x.p, mul(left(d), o))).is_some())
                });
                if shed {
                    return (fail(plan, "An engine shed stands in the way (bulldoze it first)".into()), net, segs);
                }
            }
        }
        let ground = (plan.length - plan.bridge - plan.deck) as f64;
        plan.cost = (ground * way.cost() + plan.bridge as f64 * (way.cost() + BRIDGE_EXTRA) + plan.deck as f64 * (way.cost() + DECK_EXTRA)) * price_index(year);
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
        let (plan, net, segs) = crate::prof!("build: plan", self.plan_way_deep(b, way, raised, deep));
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
            let h = way.half() + 0.08;
            for w in pr.windows(2) {
                if w[0].bed != Bed::Ground || w[1].bed != Bed::Ground {
                    continue;
                }
                let d = norm(sub(w[1].p, w[0].p));
                let n = left(d);
                let quad = [add(w[0].p, mul(n, h)), add(w[1].p, mul(n, h)), add(w[1].p, mul(n, -h)), add(w[0].p, mul(n, -h))];
                self.map.ground.level(&quad, 0.5 * (w[0].y + w[1].y), 0.9);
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

    /// Make the ground as drawn (`Ground::look`): under every way, out to
    /// `VERGE` past its edges, exactly at the way's height along it as
    /// it's drawn (the nearest way's, where two meet), easing back to the
    /// ground beside it over `BANK` (see `bank_pull`). So no way floats
    /// over the ground or has it poking up through it, whatever the order
    /// they were laid in (laying a way used to bank the ground up into,
    /// or cut it from under, the ways beside it, and the rules still see
    /// that), and every way comes down to its junctions.
    pub fn redraw_ground(&mut self) {
        let f = &self.map.ground.height;
        let (step, nx, ny) = (f.step, f.nx, f.ny);
        // Each lattice point near a way (`Beside`), in tiles made where
        // one is.
        let mut work: Tiles<Beside> = Tiles::new(nx, ny, Beside::FAR);
        let mut any = false;
        for s in 0..self.net.segs.len() {
            let pr = self.net.profile(&self.map, s);
            let h = self.net.segs[s].way.half() + VERGE;
            // A bed stops square where other ways meet it (the junction
            // takes over there), and round at a dead end.
            let sg = self.net.segs[s];
            let open = |n: usize| self.net.ends(n).len() >= 2;
            let n = pr.len();
            // Each cut end: a point on it and the way out past it.
            let cuts: Vec<(P, P)> = [(open(sg.a), 0, 1), (open(sg.b), n - 1, n - 2)]
                .into_iter()
                .filter(|&(cut, _, _)| cut && n >= 2)
                .map(|(_, e, i)| (pr[e].p, norm(sub(pr[e].p, pr[i].p))))
                .collect();
            // How sharply it bends up from falling to rising (or from
            // level to climbing) at each of its samples.
            let grade = |k: usize| (pr[k + 1].y - pr[k].y) / (pr[k + 1].s - pr[k].s).max(1e-4);
            let bend: Vec<f32> = (0..n).map(|k| if k == 0 || k + 1 >= n { 0.0 } else { (grade(k) - grade(k - 1)).max(0.0) }).collect();
            for (wk, w) in pr.windows(2).enumerate() {
                if w[0].bed != Bed::Ground || w[1].bed != Bed::Ground {
                    continue;
                }
                let (a, b, ya, yb) = (w[0].p, w[1].p, w[0].y, w[1].y);
                let r = h + BANK;
                let i0 = ((a[0].min(b[0]) - r) / step).floor().max(0.0) as usize;
                let j0 = ((a[1].min(b[1]) - r) / step).floor().max(0.0) as usize;
                let i1 = (((a[0].max(b[0]) + r) / step).ceil() as usize).min(nx - 1);
                let j1 = (((a[1].max(b[1]) + r) / step).ceil() as usize).min(ny - 1);
                let ab = sub(b, a);
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let p = [i as f32 * step, j as f32 * step];
                        if cuts.iter().any(|&(c, out)| dot(sub(p, c), out) > 0.0) {
                            continue;
                        }
                        let raw = dot(sub(p, a), ab) / dot(ab, ab).max(1e-12);
                        let t = raw.clamp(0.0, 1.0);
                        let e = dist(p, lerp(a, b, t)) - h;
                        if e >= BANK {
                            continue;
                        }
                        let pt = work.at_mut(i, j);
                        let y = ya + (yb - ya) * t;
                        if e < 0.0 {
                            // (Only beside the window: past its ends its
                            // height is the next window's to say.)
                            if raw == t {
                                pt.under = pt.under.min(y);
                            }
                            // The bends near enough that a triangle of the
                            // ground reaching from here could span them.
                            let at = w[0].s + (w[1].s - w[0].s) * t;
                            let near = (wk.saturating_sub(1)..(wk + 3).min(n)).filter(|&q| (pr[q].s - at).abs() <= SPAN).map(|q| bend[q]).fold(0.0, f32::max);
                            pt.sag = pt.sag.max(near);
                        }
                        pt.beside(e, y, s);
                        if e < pt.best.0 {
                            pt.best = (e, y);
                            any = true;
                        }
                    }
                }
            }
        }
        // The junctions, drawn flat at their node's height (the streets
        // leaving them are held level with them out to their edges).
        for n in 0..self.net.nodes.len() {
            let j = self.net.junction(n, false);
            if j.mouths.len() < 2 || wet(&self.map.ground, j.p) {
                continue;
            }
            let poly: Vec<P> = (0..j.mouths.len()).flat_map(|k| j.corner(k, 0.0, 7)).collect();
            let y = self.net.node_y(&self.map, n);
            let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
            let r = VERGE + BANK;
            let i0 = ((lo[0] - r) / step).floor().max(0.0) as usize;
            let j0 = ((lo[1] - r) / step).floor().max(0.0) as usize;
            let i1 = (((hi[0] + r) / step).ceil() as usize).min(nx - 1);
            let j1 = (((hi[1] + r) / step).ceil() as usize).min(ny - 1);
            for jj in j0..=j1 {
                for ii in i0..=i1 {
                    let p = [ii as f32 * step, jj as f32 * step];
                    let e = crate::ground::poly_distance(&poly, p) - VERGE;
                    if e >= BANK {
                        continue;
                    }
                    let pt = work.at_mut(ii, jj);
                    if e < 0.0 {
                        pt.under = pt.under.min(y);
                    }
                    pt.beside(e, y, self.net.segs.len() + n);
                    if e < pt.best.0 {
                        pt.best = (e, y);
                        any = true;
                    }
                }
            }
        }
        if !any {
            self.map.ground.look = Default::default();
            return;
        }
        let mut look = self.map.ground.height.clone();
        work.each(|i, j, pt| {
            let k = j * nx + i;
            let (e, y) = pt.best;
            if e < BANK {
                let ((e1, y1, _), (e2, y2, _)) = (pt.first, pt.second);
                if e >= 0.0 && e2 < BANK {
                    // Between two: straight from one edge to the other, and
                    // held to that the more for having both near.
                    let y = (y1 * e2 + y2 * e1) / (e1 + e2).max(1e-4);
                    let pull = 1.0 - (1.0 - bank_pull(e1)) * (1.0 - bank_pull(e2));
                    look.v[k] += (y - look.v[k]) * pull;
                    return;
                }
                // A little under a way where it bends up, so the ground's
                // straight triangles can't cut the corner through it (but
                // not beyond its edges, so its kerbs stay on the ground).
                let y = pt.under.min(y) - if e <= -VERGE { SAG * pt.sag } else { 0.0 };
                look.v[k] += (y - look.v[k]) * bank_pull(e);
            }
        });
        self.level_lots(&mut look, &work);
        self.grade_look(&mut look);
        self.map.ground.look = crate::ground::Look(Some(look));
    }

    /// Each lot drawn level at its street's height (the height at the
    /// middle of its front), round its building's footprint, easing back
    /// to the ground beyond (`LOT_MARGIN`, `LOT_BLEND`). On a hillside
    /// each row stands on its own terrace, the bank between two rows
    /// behind the houses. Without it a row's houses stood on the bank
    /// itself, set into it to their eaves where two streets ran close
    /// together. Where two lots' pads both reach a point, the one it is
    /// further inside has it, so the bank between them is as steep as the
    /// lattice draws. Not under the ways (`best`), nor in the water (nor
    /// at all for a lot reaching into it).
    fn level_lots(&self, look: &mut Field, ways: &Tiles<Beside>) {
        let (step, nx, ny) = (look.step, look.nx, look.ny);
        let mut pad: Tiles<(f32, f32)> = Tiles::new(nx, ny, (0.0, 0.0));
        for p in &self.plots {
            if p.foot.iter().chain([&p.centre]).any(|&q| wet(&self.map.ground, q)) {
                continue;
            }
            let y = look.sample(lerp(p.front[0], p.front[1], 0.5));
            let c = crate::plots::centroid(&p.foot);
            let poly: Vec<P> = p.foot.iter().map(|&q| add(q, mul(norm(sub(q, c)), LOT_MARGIN))).collect();
            let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
            let i0 = ((lo[0] - LOT_BLEND) / step).floor().max(0.0) as usize;
            let j0 = ((lo[1] - LOT_BLEND) / step).floor().max(0.0) as usize;
            let i1 = (((hi[0] + LOT_BLEND) / step).ceil() as usize).min(nx - 1);
            let j1 = (((hi[1] + LOT_BLEND) / step).ceil() as usize).min(ny - 1);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let q = [i as f32 * step, j as f32 * step];
                    if ways.at(i, j).best.0 < 0.0 || wet(&self.map.ground, q) {
                        continue;
                    }
                    let d = crate::ground::poly_distance(&poly, q);
                    let t = if d <= 0.0 { 1.0 } else { (1.0 - d / LOT_BLEND).max(0.0) };
                    let t = t * t * (3.0 - 2.0 * t);
                    if t > pad.at(i, j).0 {
                        *pad.at_mut(i, j) = (t, y);
                    }
                }
            }
        }
        pad.each(|i, j, &(t, y)| {
            let k = j * nx + i;
            if t > 0.0 {
                look.v[k] += (y - look.v[k]) * t;
            }
        });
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
pub fn too_close(net: &Net, s: usize) -> Option<String> {
    let g = net.segs[s];
    let raised = net.raised(s);
    let b = net.bez(s);
    let l = length(&b);
    // Only a way whose box comes within its limit of this one's box can
    // come that close (a curve lies inside its box); each is sampled once.
    // The same ways are tried in the same order as going through them all.
    let (lo, hi) = crate::net::bbox(&b);
    // (segment, its box, its samples)
    type Near = (usize, (P, P), Vec<(f32, P)>);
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
            (o, crate::net::bbox(&ob), samples(&ob))
        })
        .collect();
    for (t, p) in samples(&b) {
        let along = t * l;
        for (o, (ol, oh), osm) in &cand {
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
            if along < lim + 0.6 || l - along < lim + 0.6 {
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

/// A lattice point near the ways, as `redraw_ground` works it out.
#[derive(Clone, Copy)]
struct Beside {
    /// How far past the nearest bed's edge it lies (`BANK` or more: too
    /// far to matter), and that way's height there.
    best: (f32, f32),
    /// How sharply the way over it bends up (under a way only).
    sag: f32,
    /// Under ways where they overlap (where they meet, cross or end at
    /// each other), the lowest of them, so none comes up through another.
    under: f32,
    /// Beside the ways, the nearest of another way (or junction) too,
    /// where it is near enough to bank the ground as well: between two
    /// ways close together the ground runs straight from one's edge to
    /// the other's, where taking only the nearest one's left a pit or a
    /// cliff where their banks met (two streets close together on a hill
    /// left a pit between the rows). Each with what it is (a way's
    /// segment, or past them a junction).
    first: (f32, f32, usize),
    second: (f32, f32, usize),
}

impl Beside {
    const FAR: Beside = Beside { best: (BANK, 0.0), sag: 0.0, under: f32::INFINITY, first: (BANK, 0.0, usize::MAX), second: (BANK, 0.0, usize::MAX) };

    /// `who`'s edge lies `e` off, its height there y.
    fn beside(&mut self, e: f32, y: f32, who: usize) {
        if e < 0.0 || e >= BANK {
            return;
        }
        let (first, second) = (&mut self.first, &mut self.second);
        if who == first.2 {
            *first = (first.0.min(e), if e < first.0 { y } else { first.1 }, who);
        } else if e < first.0 {
            *second = *first;
            *first = (e, y, who);
        } else if who == second.2 {
            if e < second.0 {
                *second = (e, y, who);
            }
        } else if e < second.0 {
            *second = (e, y, who);
        }
    }
}

/// Lattice points across in a tile of `Tiles`.
const TILE: usize = 32;

/// Values over the ground's lattice in square tiles, each made when
/// something is first put in it (the rest read as `blank`): over a
/// region's 2049² points `redraw_ground` made and went over a quarter of
/// a gigabyte of them a redraw, nearly all far from any way.
struct Tiles<T> {
    nx: usize,
    ny: usize,
    tx: usize,
    /// Each tile's index in `tiles`, or u32::MAX if not made.
    slot: Vec<u32>,
    tiles: Vec<Vec<T>>,
    blank: T,
}

impl<T: Copy> Tiles<T> {
    fn new(nx: usize, ny: usize, blank: T) -> Self {
        let tx = nx.div_ceil(TILE);
        Tiles { nx, ny, tx, slot: vec![u32::MAX; tx * ny.div_ceil(TILE)], tiles: Vec::new(), blank }
    }

    fn at(&self, i: usize, j: usize) -> T {
        match self.slot[(j / TILE) * self.tx + i / TILE] {
            u32::MAX => self.blank,
            s => self.tiles[s as usize][(j % TILE) * TILE + i % TILE],
        }
    }

    fn at_mut(&mut self, i: usize, j: usize) -> &mut T {
        let t = (j / TILE) * self.tx + i / TILE;
        if self.slot[t] == u32::MAX {
            self.slot[t] = self.tiles.len() as u32;
            self.tiles.push(vec![self.blank; TILE * TILE]);
        }
        &mut self.tiles[self.slot[t] as usize][(j % TILE) * TILE + i % TILE]
    }

    /// Each point of the tiles made (on the lattice), with its i and j.
    fn each(&self, mut f: impl FnMut(usize, usize, &T)) {
        for (t, &s) in self.slot.iter().enumerate() {
            if s == u32::MAX {
                continue;
            }
            let (i0, j0) = (t % self.tx * TILE, t / self.tx * TILE);
            let tile = &self.tiles[s as usize];
            for j in j0..(j0 + TILE).min(self.ny) {
                for i in i0..(i0 + TILE).min(self.nx) {
                    f(i, j, &tile[(j - j0) * TILE + (i - i0)]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game whose middle is a hillside rising steadily to the north
    /// (+y), with no water.
    fn hillside() -> Game {
        let mut g = Game::open(9);
        let f = &mut g.map.ground.height;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let y = j as f32 * f.step;
                f.set(i, j, (1.0 + 0.15 * (y - 30.0)).clamp(0.3, 4.0));
            }
        }
        g.money = 1e9;
        g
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
    fn a_street_climbing_away_from_a_junction_starts_level_with_it() {
        // Kyle: "streets still aren't perfect" (fw-65): a street up a hill
        // from a crossroads began part way up, above the junction (drawn
        // flat at its node's height), with grass showing between.
        let mut g = hillside();
        assert_eq!(g.build_way(&straight([14.0, 30.0], [26.0, 30.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([20.0, 26.0], [20.0, 34.0]), Way::Street, false).problem, None);
        let (js, _) = g.net.spans();
        let j = js.iter().find(|j| j.mouths.len() == 4).expect("a crossroads");
        let y = g.net.node_y(&g.map, j.node);
        for m in &j.mouths {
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
        let mut g = hillside();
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
        assert_eq!(g.build_way(&straight([x, y], [x + 8.0, y]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([x + 4.0, y - 3.0], [x + 4.0, y + 3.0]), Way::Rail, false).problem, None);
        // Track, a sewer and paving on the east half only.
        let east = g.tram_seg_at([x + 6.0, y]).unwrap();
        assert!(g.toggle_tram([x + 6.0, y]).is_ok());
        g.net.segs[east].sewer = true;
        g.net.segs[east].paved = 2;
        let along = |g: &Game, f: &dyn Fn(&crate::net::Seg) -> bool| -> f32 { (0..g.net.segs.len()).filter(|&s| f(&g.net.segs[s])).map(|s| length(&g.net.bez(s))).sum() };
        let had = (along(&g, &|s| s.tram), along(&g, &|s| s.sewer), along(&g, &|s| s.paved == 2));
        assert!(had.0 > 3.0, "{had:?}");
        assert_eq!(g.bulldoze_at([x + 4.0, y + 2.5]), Some(Way::Rail));
        assert_eq!(g.bulldoze_at([x + 4.0, y - 2.5]), Some(Way::Rail));
        assert!(g.net.segs.iter().all(|s| s.way != Way::Rail || s.county));
        let now = (along(&g, &|s| s.tram), along(&g, &|s| s.sewer), along(&g, &|s| s.paved == 2));
        assert!((now.0 - had.0).abs() < 0.05 && (now.1 - had.1).abs() < 0.05 && (now.2 - had.2).abs() < 0.05, "{had:?} -> {now:?}");
        // The west half has none of it.
        let west = g.tram_seg_at([x + 2.0, y]).unwrap();
        assert!(!g.net.segs[west].tram && !g.net.segs[west].sewer);
    }
}
