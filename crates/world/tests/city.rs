//! A city built by rule, 1885 to 2020, to see how big towns get (step 5 of
//! DESIGN-city-scale.md). Where `balance` plays a careful small town on
//! its books, this player builds a city: blocks on a grid with avenues,
//! laid as homes, shops and mills ask for room, mills along the railway
//! with depots, some blocks kept for services (in the biggest size the
//! town can use), power, water and sewers as they run short, the worst
//! jams widened, roads in from the county.
//!
//! Its purse is open (Kyle: "let's not optimize for money based on the
//! auto players"): it's never short, and what it spends is only counted.
//!
//! CITY_GREAT=1 plays it very well: every home covered, streetcars and
//! buses on the avenues, parks, landmarks, colleges and an airport, and
//! everything up to date. Otherwise it's plainly run: services for most,
//! none of the rest. Kyle's sizes for 2020: about 50,000 plain and 500,000
//! great.
//!
//! `cargo test --release -p era-world --test city -- --ignored --nocapture`
//! BALANCE_SEED and BALANCE_NOISE as in `balance`; CITY_END the last year;
//! CITY_WHY=1 adds what people's homes lack; CITY_SAVE writes the town.

use era_world::calendar::WEEKS;
use era_world::game::Game;
use era_world::geom::*;
use era_world::net::Way;
use era_world::plots::{BKind, Zone};
use era_world::services::Service;
use std::collections::{BTreeMap, BTreeSet};

/// A block, between the middles of its streets.
const BX: f32 = 8.0;
const BY: f32 = 5.0;
/// Mills stand within this of the railway, homes further off than that.
const MILLS: f32 = 7.0;
const HOMES: f32 = 10.0;

type Cell = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Use {
    Homes,
    Shops,
    Mills,
    /// Kept for services.
    Civic,
    Park,
}

struct City {
    g: Game,
    great: bool,
    origin: P,
    /// The middle of town.
    heart: P,
    cells: BTreeMap<Cell, Use>,
    bad: BTreeSet<Cell>,
    sides: BTreeMap<(i32, i32, bool), bool>,
    spent: f64,
    last_spent: f64,
    built: BTreeMap<String, u32>,
    no_room: BTreeMap<String, u32>,
    roads_in: Vec<(P, u32)>,
    land: u32,
    bridged: i32,
    /// Blocks with no room for a service, by its name.
    nofit: BTreeSet<(String, Cell)>,
    /// The bridges, by the corners they join.
    spans: Vec<(Cell, Cell)>,
    /// When one more of each service was last put up.
    last: BTreeMap<String, u32>,
    /// Why streets couldn't be laid.
    refused: BTreeMap<String, u32>,
}

const PURSE: f64 = 1e9;

/// Seconds spent on each part of the player's turn.
static SPENT: std::sync::Mutex<BTreeMap<String, f32>> = std::sync::Mutex::new(BTreeMap::new());
static PART: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);

/// The player turns to `what` (none: its turn is over).
fn part(what: Option<&str>) {
    let mut p = PART.lock().unwrap();
    if let Some((was, t)) = p.take() {
        *SPENT.lock().unwrap().entry(was).or_default() += t.elapsed().as_secs_f32();
    }
    *p = what.map(|w| (w.to_string(), std::time::Instant::now()));
}

/// CITY_TRACE=1: what the player is doing.
fn say(g: &Game, what: &str) {
    if !what.contains('[') {
        part(Some(what));
    }
    if std::env::var("CITY_TRACE").is_ok() {
        static T: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
        println!("  .. {:.1} {} w{} {what}", T.elapsed().as_secs_f32(), g.year(), g.week % WEEKS);
    }
}

/// Whether the street from corner (a, b) is one of the main ones: every
/// third across town and every fourth the other way.
fn artery(a: i32, b: i32, along: bool) -> bool {
    if along { b.rem_euclid(3) == 0 } else { a.rem_euclid(4) == 0 }
}

impl City {
    fn corner(&self, i: i32, j: i32) -> P {
        [self.origin[0] + i as f32 * BX, self.origin[1] + j as f32 * BY]
    }
    fn mid(&self, c: Cell) -> P {
        [self.origin[0] + (c.0 as f32 + 0.5) * BX, self.origin[1] + (c.1 as f32 + 0.5) * BY]
    }
    fn cell_of(&self, p: P) -> Cell {
        (((p[0] - self.origin[0]) / BX).floor() as i32, ((p[1] - self.origin[1]) / BY).floor() as i32)
    }
    fn rail_off(&self, p: P) -> f32 {
        self.g.map.rail.windows(2).map(|w| {
            let d = sub(w[1], w[0]);
            let t = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-6)).clamp(0.0, 1.0);
            dist(p, add(w[0], mul(d, t)))
        }).fold(f32::INFINITY, f32::min)
    }
    /// The purse filled again, and what was spent counted.
    fn settle(&mut self) {
        self.spent += PURSE - self.g.money;
        self.g.money = PURSE;
    }
    fn empty(&self, k: usize) -> bool {
        let p = &self.g.plots[k];
        p.building.is_none() && !p.green && !p.parking && self.g.owns(p.centre)
    }

    /// Cells next to those laid that could be laid on the town's land.
    fn frontier(&self) -> Vec<Cell> {
        let mut out = BTreeSet::new();
        for &(i, j) in self.cells.keys() {
            for c in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] {
                if !self.cells.contains_key(&c) && !self.bad.contains(&c) {
                    out.insert(c);
                }
            }
        }
        out.into_iter().filter(|&c| self.ours(c)).collect()
    }
    fn ours(&self, (i, j): Cell) -> bool {
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|&(a, b)| self.g.owns(self.corner(i + a, j + b))) && self.g.owns(self.mid((i, j)))
    }

    /// Lay a block's streets and zone it.
    fn lay(&mut self, c: Cell, what: Use) -> bool {
        let (i, j) = c;
        let wet = (0..25).filter(|q| {
            let p = add(self.corner(i, j), [BX * (q % 5) as f32 / 4.0, BY * (q / 5) as f32 / 4.0]);
            self.g.map.wet(p)
        }).count();
        if wet > 4 {
            self.bad.insert(c);
            return false;
        }
        // (The depot first, while the trackside is clear.)
        if what == Use::Mills && self.g.year() < 1925 {
            self.depot_near(self.mid(c), 7.0);
        }
        let mut ok = 0;
        for (a, b, along) in [(i, j, true), (i, j + 1, true), (i, j, false), (i + 1, j, false)] {
            if let Some(&done) = self.sides.get(&(a, b, along)) {
                ok += done as u32;
                continue;
            }
            let (pa, pb) = (self.corner(a, b), if along { self.corner(a + 1, b) } else { self.corner(a, b + 1) });
            let way = if artery(a, b, along) && self.g.year() >= 1900 { Way::Avenue } else { Way::Street };
            let dry = (0..=8).all(|k| !self.g.map.wet(lerp(pa, pb, k as f32 / 8.0)));
            say(&self.g, &format!("{way:?} {pa:?} to {pb:?}"));
            let no = if dry { self.g.build_way(&straight(pa, pb), way, false).problem } else { Some("water".into()) };
            let fine = no.is_none();
            if let Some(w) = no {
                *self.refused.entry(w).or_default() += 1;
            }
            self.sides.insert((a, b, along), fine);
            ok += fine as u32;
        }
        self.settle();
        if ok < 2 {
            self.bad.insert(c);
            return false;
        }
        // Some blocks are kept for services and parks.
        let what = match (i.rem_euclid(4), j.rem_euclid(4)) {
            (1, 1) if !matches!(what, Use::Mills | Use::Civic) => Use::Civic,
            (3, 3) if self.great && what == Use::Homes => Use::Park,
            _ => what,
        };
        self.cells.insert(c, what);
        self.zone(c);
        true
    }

    /// Zone (or plant) what a block has free.
    fn zone(&mut self, c: Cell) {
        let what = self.cells[&c];
        let ks: Vec<usize> = (0..self.g.plots.len()).filter(|&k| self.cell_of(self.g.plots[k].centre) == c && self.g.plots[k].zone.is_none() && self.empty(k)).collect();
        // A corner of a block of shops is left for a garage.
        let keep = self.corner(c.0, c.1);
        for k in ks {
            let p = self.g.plots[k].centre;
            let front = lerp(self.g.plots[k].front[0], self.g.plots[k].front[1], 0.5);
            let avenue = self.g.net.nearest_on(front, 1.6, |s| s.way.is_road()).is_some_and(|x| self.g.net.segs[x.0].way != Way::Street);
            let z = match what {
                Use::Homes => {
                    // Shops on every third street across.
                    let on = ((front[1] - self.origin[1]) / BY).round() as i32;
                    if avenue && on.rem_euclid(6) == 0 { Zone::Com } else { Zone::Res }
                }
                Use::Shops => {
                    if dist(p, keep) < 3.4 {
                        continue;
                    }
                    Zone::Com
                }
                Use::Mills => Zone::Ind,
                Use::Civic => continue,
                Use::Park => {
                    let _ = self.g.make_green(k);
                    continue;
                }
            };
            self.g.zone_plot(k, Some(z));
        }
        self.settle();
    }

    /// Whether p, the middle of a street, is on one of the main ones.
    fn main(&self, p: P) -> bool {
        let (x, y) = ((p[0] - self.origin[0]) / BX, (p[1] - self.origin[1]) / BY);
        let near = |v: f32, n: i32| (v - v.round()).abs() < 0.12 && (v.round() as i32).rem_euclid(n) == 0;
        near(y, 3) || near(x, 4)
    }

    /// A bridge to dry ground across the water, the shortest near the
    /// middle of town, and a block laid at its far end.
    fn bridge(&mut self) -> bool {
        let corners: BTreeSet<Cell> = self.cells.keys().flat_map(|&(i, j)| [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]).collect();
        let mut ways: Vec<(f32, Cell, Cell, Cell)> = Vec::new();
        for &(i, j) in &corners {
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                for k in 1..=12 {
                    let (a, b) = (i + di * k, j + dj * k);
                    let (p, q) = (self.corner(i, j), self.corner(a, b));
                    if corners.contains(&(a, b)) || !self.g.owns(q) || dist(p, q) > 60.0 {
                        break;
                    }
                    if self.g.map.wet(q) || !(1..8).any(|t| self.g.map.wet(lerp(p, q, t as f32 / 8.0))) {
                        continue;
                    }
                    let side = if di != 0 { [(a - (di < 0) as i32, b), (a - (di < 0) as i32, b - 1)] } else { [(a, b - (dj < 0) as i32), (a - 1, b - (dj < 0) as i32)] };
                    for c in side {
                        if !self.cells.contains_key(&c) && !self.bad.contains(&c) && self.ours(c) && !self.g.map.wet(self.mid(c)) {
                            ways.push((dist(p, q) + 0.3 * dist(q, self.heart), (i, j), (a, b), c));
                        }
                    }
                    break;
                }
            }
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, a, b, c) in ways.into_iter().take(40) {
            let line = straight(self.corner(a.0, a.1), self.corner(b.0, b.1));
            let way = if self.g.year() >= 1900 { Way::Avenue } else { Way::Street };
            if let Some(w) = self.g.build_way(&line, way, false).problem {
                *self.refused.entry(format!("bridge: {w}")).or_default() += 1;
                continue;
            }
            self.settle();
            self.spans.push((a, b));
            *self.built.entry("bridge".into()).or_default() += 1;
            let what = if self.rail_off(self.mid(c)) <= MILLS { Use::Mills } else { Use::Homes };
            if self.lay(c, what) {
                return true;
            }
        }
        false
    }

    /// Bridges the floods took put back, and another for every 10,000
    /// people between streets on both sides of the water.
    fn mend(&mut self) {
        for (a, b) in self.spans.clone() {
            let (p, q) = (self.corner(a.0, a.1), self.corner(b.0, b.1));
            if self.g.net.nearest_on(lerp(p, q, 0.5), 0.6, |s| s.way.is_road()).is_none() {
                let way = if self.g.year() >= 1900 { Way::Avenue } else { Way::Street };
                if self.g.build_way(&straight(p, q), way, false).problem.is_none() {
                    *self.built.entry("bridge rebuilt".into()).or_default() += 1;
                }
            }
        }
        if self.spans.is_empty() || self.spans.len() as u32 > self.g.population() / 10_000 {
            return;
        }
        let corners: BTreeSet<Cell> = self.cells.keys().flat_map(|&(i, j)| [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]).collect();
        let mut ways: Vec<(f32, Cell, Cell)> = Vec::new();
        for &(i, j) in &corners {
            for (di, dj) in [(1, 0), (0, 1)] {
                let Some(k) = (1..=12).find(|k| corners.contains(&(i + di * k, j + dj * k))) else { continue };
                let (p, q) = (self.corner(i, j), self.corner(i + di * k, j + dj * k));
                let m = lerp(p, q, 0.5);
                let wet = (1..8).any(|t| self.g.map.wet(lerp(p, q, t as f32 / 8.0)));
                let apart = self.spans.iter().map(|&(a, b)| dist(m, lerp(self.corner(a.0, a.1), self.corner(b.0, b.1), 0.5))).fold(f32::INFINITY, f32::min);
                if wet && apart > 12.0 && dist(p, q) < 60.0 {
                    ways.push((dist(p, q) + 0.3 * dist(m, self.heart), (i, j), (i + di * k, j + dj * k)));
                }
            }
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, a, b) in ways.into_iter().take(10) {
            let way = if self.g.year() >= 1900 { Way::Avenue } else { Way::Street };
            if self.g.build_way(&straight(self.corner(a.0, a.1), self.corner(b.0, b.1)), way, false).problem.is_none() {
                self.spans.push((a, b));
                *self.built.entry("bridge".into()).or_default() += 1;
                break;
            }
        }
        self.settle();
    }

    /// More land, off a side of what the town has, nearest its middle (for
    /// mills, some with the railway through it).
    fn buy(&mut self, mills: bool) -> bool {
        if self.g.land_left() == Some(0) {
            return false;
        }
        let (s0, s1) = self.g.map.start_square();
        let side = s1[0] - s0[0];
        let most = self.g.land_allowance();
        let mut best: Option<(f32, P, P)> = None;
        for r in self.g.land.rects.clone() {
            let (lo, hi) = (r[0], r[1]);
            for along in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                let (x, z, h) = (lo[0] + (hi[0] - lo[0]) * along, lo[1] + (hi[1] - lo[1]) * along, side / 2.0);
                for (a, b) in [([hi[0], z - h], [hi[0] + side, z + h]), ([lo[0], z - h], [lo[0] - side, z + h]), ([x - h, hi[1]], [x + h, hi[1] + side]), ([x - h, lo[1]], [x + h, lo[1] - side])] {
                    let plan = self.g.plan_land(a, b);
                    if plan.new_area < 0.4 * most || plan.problem.is_some() {
                        continue;
                    }
                    let [rl, rh] = plan.rect;
                    let new: Vec<P> = (0..100).map(|q| [rl[0] + (rh[0] - rl[0]) * ((q % 10) as f32 + 0.5) / 10.0, rl[1] + (rh[1] - rl[1]) * ((q / 10) as f32 + 0.5) / 10.0]).filter(|&p| !self.g.owns(p)).collect();
                    let dry = new.iter().filter(|&&p| !self.g.map.wet(p)).count() as f32 / new.len().max(1) as f32;
                    let d = dist(lerp(rl, rh, 0.5), self.heart) * (1.6 - dry) / (plan.new_area / most).sqrt();
                    let track = new.iter().any(|&p| self.rail_off(p) < 5.0);
                    if dry > 0.6 && (track || !mills) && best.is_none_or(|b| d < b.0) {
                        best = Some((d, a, b));
                    }
                }
            }
        }
        let Some((_, a, b)) = best else { return false };
        let ok = self.g.buy_land(a, b).is_ok();
        self.land += ok as u32;
        self.settle();
        ok
    }

    /// Another block for this use, the best place there is.
    fn grow(&mut self, what: Use) -> bool {
        let lorries = self.g.year() >= 1925;
        // Industrial estates, once trucks carry most of it.
        let estates = self.g.year() >= 1940;
        for _ in 0..12 {
            let mut cands: Vec<(f32, Cell)> = self
                .frontier()
                .into_iter()
                .filter_map(|c| {
                    let p = self.mid(c);
                    let (mut d, r) = (dist(p, self.heart), self.rail_off(p));
                    if what == Use::Mills && r > 4.0 * MILLS && estates {
                        // Out on the edge of town, away from people's homes.
                        let homes = (-2..=2).flat_map(|i| (-2..=2).map(move |j| (c.0 + i, c.1 + j))).filter(|q| self.cells.get(q) == Some(&Use::Homes)).count();
                        d += 100.0 + 8.0 * homes as f32;
                        return (dist(p, self.heart) > 24.0).then_some((d, c));
                    }
                    let fit = match what {
                        // (As far as the depots of the day reach.)
                        Use::Mills => r <= if lorries { 4.0 * MILLS } else { [MILLS, 9.0, 13.0][self.size() as usize] } && d > 10.0,
                        _ => r > HOMES || (lorries && r > MILLS && what == Use::Shops),
                    };
                    fit.then_some((d, c))
                })
                .collect();
            cands.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some(&(_, c)) = cands.first() else {
                if what == Use::Mills && self.cells.len() > 30 {
                    return false;
                }
                // The way to them may be through blocks kept for something
                // else: lay the nearest of those as what it's for.
                let mut any: Vec<(f32, Cell)> = self.frontier().into_iter().map(|c| (dist(self.mid(c), self.heart), c)).collect();
                any.sort_by(|a, b| a.0.total_cmp(&b.0));
                let Some(&(_, c)) = any.first() else { return false };
                let r = self.rail_off(self.mid(c));
                let other = if r <= MILLS { Use::Mills } else if r <= HOMES { Use::Shops } else { Use::Homes };
                if self.lay(c, other) && other == what {
                    return true;
                }
                continue;
            };
            if self.lay(c, what) {
                return true;
            }
        }
        false
    }

    fn size(&self) -> u8 {
        match self.g.population() {
            0..4_000 => 0,
            4_000..25_000 => 1,
            _ => 2,
        }
    }

    /// A service in the largest size that fits on free ground nearest p,
    /// on the plots let through.
    fn put(&mut self, s: Service, p: P, size: u8, ok: impl Fn(&City, usize) -> bool, tries: usize) -> bool {
        let mut ks: Vec<(f32, P)> = (0..self.g.plots.len()).filter(|&k| self.empty(k) && ok(self, k)).map(|k| (dist(self.g.plots[k].centre, p), self.g.plots[k].centre)).collect();
        ks.sort_by(|a, b| a.0.total_cmp(&b.0));
        for z in (0..=if s.sized() { size } else { 0 }).rev() {
            for &(_, c) in ks.iter().take(tries) {
                if self.g.build_sized(s, z, c).is_ok() {
                    *self.built.entry(format!("{} {z}", s.name())).or_default() += 1;
                    self.settle();
                    return true;
                }
            }
        }
        *self.no_room.entry(s.name().into()).or_default() += 1;
        false
    }
    fn civic(&self, k: usize) -> bool {
        self.g.plots[k].zone.is_none() && self.cells.get(&self.cell_of(self.g.plots[k].centre)) == Some(&Use::Civic)
    }

    /// A freight depot by the track near p, unless there's one within r of it.
    fn depot_near(&mut self, p: P, r: f32) -> bool {
        if self.g.services.iter().any(|s| s.kind == Service::FreightDepot && dist(s.centre(), p) <= r) {
            return false;
        }
        let mut spots: Vec<(f32, P, P)> = Vec::new();
        for w in self.g.map.rail.clone().windows(2) {
            let n = (dist(w[0], w[1]) / 0.5).ceil() as usize;
            let side = left(norm(sub(w[1], w[0])));
            for k in 0..n {
                let q = lerp(w[0], w[1], k as f32 / n as f32);
                if dist(q, p) < 12.0 {
                    spots.push((dist(q, p), q, side));
                }
            }
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        for size in (0..=self.size()).rev() {
            for &(_, q, side) in spots.iter().take(40) {
                for off in [1.0f32, -1.0, 1.4, -1.4, 2.0, -2.0] {
                    let c = add(q, mul(side, off));
                    say(&self.g, &format!("freight depot {size} at {c:?}"));
                    if self.g.owns(c) && self.g.build_sized(Service::FreightDepot, size, c).is_ok() {
                        *self.built.entry(format!("freight depot {size}")).or_default() += 1;
                        self.settle();
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Where people go without: those without in each block, by `v`.
    fn lacking(&self, v: impl Fn(&era_world::plots::PlotState) -> f32) -> (f32, BTreeMap<Cell, f32>) {
        let (mut sum, mut n) = (0.0, 0.0f32);
        let mut out = BTreeMap::new();
        for p in &self.g.plots {
            let Some(b) = p.building.filter(|b| b.zone() == Zone::Res && b.occ > 0) else { continue };
            let (o, v) = (b.occ as f32, v(&p.st).clamp(0.0, 1.0));
            n += o;
            sum += o * v;
            *out.entry(self.cell_of(p.centre)).or_default() += o * (1.0 - v);
        }
        (if n > 0.0 { sum / n } else { 1.0 }, out)
    }

    /// One more of a service where most people go without, while fewer
    /// than `want` have it.
    fn serve(&mut self, s: Service, want: f32, reach: f32, v: impl Fn(&era_world::plots::PlotState) -> f32) {
        if self.g.service_locked(s).is_some() {
            return;
        }
        // One ordered may not have its staff yet.
        if self.g.services.iter().any(|x| x.kind == s && 2 * x.staff < x.staff_needed()) {
            return;
        }
        // And what it does shows in a month or two: the bigger the town, the
        // sooner the next.
        let rest = 8u32.saturating_sub(self.g.population() / 20_000).max(2);
        if self.last.get(s.name()).is_some_and(|&w| self.g.week < w + rest) {
            return;
        }
        let (had, short) = self.lacking(v);
        if had >= want {
            return;
        }
        self.last.insert(s.name().into(), self.g.week);
        let size = self.size();
        let r = reach * [1.0f32, 1.4, 2.0][size as usize];
        let mut at: Vec<(f32, Cell)> = self
            .cells
            .iter()
            .filter(|(_, u)| **u == Use::Civic)
            .map(|(&c, _)| (short.iter().filter(|(q, _)| dist(self.mid(**q), self.mid(c)) <= r).map(|x| x.1).sum::<f32>(), c))
            .collect();
        at.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, c) in at.into_iter().filter(|(_, c)| !self.nofit.contains(&(s.name().into(), *c))).take(8).collect::<Vec<_>>() {
            if self.put(s, self.mid(c), size, |t, k| t.civic(k) && t.cell_of(t.g.plots[k].centre) == c, 24) {
                return;
            }
            // (Not tried there again until the new year.)
            self.nofit.insert((s.name().into(), c));
        }
        // No ground left for one: keep another block, as near as there is.
        self.grow(Use::Civic);
    }

    fn step(&mut self) {
        let year = self.g.year();
        if self.g.offers.open.is_some() {
            self.g.accept_offer();
        }
        let st = self.g.town.stats.clone();
        // Room for homes, shops and mills as the town wants it.
        let free = |t: &City, z: Zone| (0..t.g.plots.len()).filter(|&k| t.g.plots[k].zone == Some(z) && t.empty(k)).count();
        let wait = self.g.employers_waiting();
        let ahead = 1 + (st.pop / 8_000) as usize;
        let (mut full, mut trackless) = (false, false);
        for (z, what, wants) in [(Zone::Res, Use::Homes, st.demand[0] > 0.15), (Zone::Ind, Use::Mills, st.demand[2] > 0.15 || wait[0] > 60.0), (Zone::Com, Use::Shops, st.demand[1] > 0.15 || wait[1] > 60.0)] {
            say(&self.g, &format!("blocks for {z:?}"));
            for _ in 0..ahead {
                if !wants || free(self, z) >= 12 * ahead {
                    break;
                }
                if !self.grow(what) {
                    if what == Use::Mills { trackless = true } else { full = true };
                    break;
                }
            }
        }
        // (A bridge a year at most, and land once there's no more to reach.)
        say(&self.g, "land or a bridge");
        if full && !(year > self.bridged && self.bridge()) {
            self.buy(false);
        } else if full {
            self.bridged = year;
        } else if trackless && self.g.land_left() != Some(0) {
            self.buy(year < 1925);
        }
        say(&self.g, "services");
        self.mend();
        // Services.
        let want = if self.great { 0.93 } else { 0.8 };
        if st.pop >= 250 {
            self.serve(Service::Police, want, 8.0, |s| s.police / 0.9);
        }
        if st.pop >= 400 {
            self.serve(Service::School, want, 8.0, |s| s.school / 0.9);
            self.serve(Service::Fire, want, 9.0, |s| s.fire / 0.9);
            self.serve(Service::Hospital, want, 12.0, |s| s.health / 0.9);
        }
        if st.pop >= 800 {
            self.serve(Service::Waterworks, want, 14.0, |s| s.water / 0.9);
        }
        let room = |t: &City, k: Service| t.g.services.iter().filter(|s| s.kind == k).map(|s| s.room()).sum::<f32>();
        if self.g.service_locked(Service::SewageWorks).is_none() && st.pop >= 2_000 && room(self, Service::SewageWorks) * era_world::utilities::SEWAGE_CAPACITY < 1.1 * st.pop as f32 {
            let (h, size) = (self.heart, self.size());
            self.put(Service::SewageWorks, h, size, |t, k| t.civic(k), 60);
        }
        if year >= 1897 && self.g.service_locked(Service::Power).is_none() {
            let (lit, _) = self.lacking(|s| s.power / 0.95);
            let idle = self.g.services.iter().any(|x| x.kind == Service::Power && !x.private && 2 * x.staff < x.staff_needed());
            if !idle && (lit < want || self.g.power.load > 0.85 * self.g.power.capacity) {
                // Among the mills, or on ground kept for services.
                let kind = self.g.plant_now();
                let dark = self.lacking(|s| s.power).1;
                let at = dark.iter().max_by(|a, b| a.1.total_cmp(b.1)).map_or(self.heart, |(c, _)| self.mid(*c));
                let mut ks: Vec<(f32, P)> = (0..self.g.plots.len()).filter(|&k| self.empty(k) && (self.civic(k) || self.g.plots[k].zone == Some(Zone::Ind))).map(|k| (dist(self.g.plots[k].centre, at), self.g.plots[k].centre)).collect();
                ks.sort_by(|a, b| a.0.total_cmp(&b.0));
                if ks.iter().take(200).any(|&(_, c)| self.g.build_plant(kind, c).is_ok()) {
                    *self.built.entry("power plant".into()).or_default() += 1;
                } else {
                    *self.no_room.entry("power plant".into()).or_default() += 1;
                }
                self.settle();
            }
        }
        say(&self.g, "depots");
        // Depots where mills' goods don't get away.
        let carried: f32 = self.g.services.iter().filter(|s| s.kind == Service::FreightDepot).map(era_world::rail::station_capacity).sum();
        let goods: f32 = self.g.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Ind).map(|b| b.cap as f32).sum::<f32>() + 0.14 * st.pop as f32;
        if year < 1925 && carried < 1.3 * goods {
            let worst = self.g.plots.iter().filter(|p| p.building.is_some_and(|b| b.zone() == Zone::Ind) && p.st.freight < 0.7).max_by(|a, b| a.building.unwrap().cap.cmp(&b.building.unwrap().cap)).map(|p| p.centre);
            if let Some(p) = worst {
                self.depot_near(p, 3.0);
            }
        }
        say(&self.g, "garages");
        // Garages by the shops and offices.
        if self.g.service_locked(Service::Garage).is_none() {
            let shops: Vec<Cell> = self.cells.iter().filter(|(_, u)| **u == Use::Shops).map(|(c, _)| *c).collect();
            let mut made = 0;
            for c in shops {
                let m = self.mid(c);
                if made < 2 && !self.g.services.iter().any(|s| s.kind == Service::Garage && dist(s.centre(), m) < 5.0) && self.put(Service::Garage, self.corner(c.0, c.1), 0, |t, k| t.g.plots[k].zone.is_none() && t.cell_of(t.g.plots[k].centre) == c, 8) {
                    made += 1;
                }
            }
        }
        say(&self.g, "sewers");
        // Sewers under the streets, once there's piped water.
        if self.g.services.iter().any(|x| x.kind == Service::Waterworks) {
            let ps: Vec<P> = (0..self.g.net.segs.len()).filter(|&s| self.g.net.segs[s].way.is_road() && !self.g.net.segs[s].county && !self.g.net.segs[s].sewer).map(|s| eval(&self.g.net.bez(s), 0.5)).take(20 + self.cells.len() / 10).collect();
            for p in ps {
                let _ = self.g.lay_sewer(p);
            }
        }
        say(&self.g, "jams");
        // The worst jams widened.
        if year >= era_world::era::SHIFT_YEAR {
            let mut jams: Vec<(f32, P)> = (0..self.g.net.segs.len())
                .filter(|&s| self.g.net.segs[s].way.is_road() && !self.g.net.segs[s].county)
                .map(|s| (self.g.net.segs[s].vol / era_world::route::capacity_of(&self.g.net.segs[s]), eval(&self.g.net.bez(s), 0.5)))
                .filter(|j| j.0 > if self.great { 1.0 } else { 1.5 })
                .collect();
            jams.sort_by(|a, b| b.0.total_cmp(&a.0));
            let most = if self.great { 2 + self.cells.len() / 60 } else { 1 + self.cells.len() / 200 };
            let mut n = 0;
            for (_, p) in jams.into_iter().take(4 * most) {
                if n < most && self.g.widen(p).is_ok() {
                    n += 1;
                    *self.built.entry("widened".into()).or_default() += 1;
                }
            }
        }
        say(&self.g, "road in");
        // Another road in when the county lays one.
        if self.g.week.is_multiple_of(12)
            && self.g.road_in_locked().is_none()
            && let Some(p) = self.road_in_spot()
            && let Ok(to) = self.g.plan_road_in(p).map(|x| x.to)
            && self.g.ask_road_in(p).is_ok()
        {
            self.roads_in.push((to, 40));
        }
        let asked: Vec<P> = self.g.roads_in.asked.iter().map(|a| a.to).collect();
        let mut rs = std::mem::take(&mut self.roads_in);
        for r in rs.iter_mut().filter(|r| r.1 > 0 && !asked.contains(&r.0)) {
            r.1 -= 1;
            let mut nodes: Vec<P> = self.g.net.segs.iter().filter(|s| s.way.is_road() && !s.county).flat_map(|s| [self.g.net.nodes[s.a].p, self.g.net.nodes[s.b].p]).filter(|&q| dist(q, r.0) < 14.0 && dist(q, r.0) > 0.5).collect();
            nodes.sort_by(|a, b| dist(*a, r.0).total_cmp(&dist(*b, r.0)));
            if nodes.into_iter().take(10).any(|t| self.g.build_way(&straight(r.0, t), Way::Avenue, false).problem.is_none()) {
                r.1 = 0;
                *self.built.entry("road in".into()).or_default() += 1;
            }
        }
        self.roads_in = rs;
        say(&self.g, "extras");
        self.transit(st.pop, year);
        if self.great {
            self.extras(st.pop);
        }
        self.settle();
    }

    /// Streetcars on the main streets, and buses once people drive: all
    /// over the great city, through the plain one's shopping streets.
    fn transit(&mut self, pop: u32, year: i32) {
        let buses = year >= 1940;
        if pop < 1_500 || year < 1890 {
            return;
        }
        let shops: Vec<P> = self.cells.iter().filter(|(_, u)| **u == Use::Shops).map(|(c, _)| self.mid(*c)).collect();
        let mut ps: Vec<P> = (0..self.g.net.segs.len())
            .filter(|&s| {
                let sg = &self.g.net.segs[s];
                sg.way.is_road() && !sg.county && if buses { !sg.bus } else { !sg.tram }
            })
            .map(|s| eval(&self.g.net.bez(s), 0.5))
            .filter(|&p| self.main(p) && (self.great || (dist(p, self.heart) < 40.0 && shops.iter().any(|&m| dist(m, p) < 6.0))))
            .collect();
        ps.sort_by(|a, b| dist(*a, self.heart).total_cmp(&dist(*b, self.heart)));
        ps.truncate(12 + self.cells.len() / 20);
        for p in ps {
            let _ = if buses { self.g.toggle_bus(p) } else { self.g.toggle_tram(p) };
        }
    }

    /// What only the very well run city has.
    fn extras(&mut self, pop: u32) {
        let h = self.heart;
        let count = |t: &City, s: Service| t.g.services.iter().filter(|x| x.kind == s).count();
        if pop >= 500 && count(self, Service::College) < 2 && self.g.service_locked(Service::College).is_none() && self.g.week.is_multiple_of(12) {
            self.put(Service::College, h, 0, |t, k| t.civic(k), 60);
        }
        if pop >= 4_000 && self.g.week.is_multiple_of(12) {
            let s = Service::Airport;
            if count(self, s) == 0 && self.g.service_locked(s).is_none() {
                // Out at the edge, on ground no one has built on.
                let mut ks: Vec<(f32, P)> = (0..self.g.plots.len()).filter(|&k| self.empty(k)).map(|k| (-dist(self.g.plots[k].centre, h), self.g.plots[k].centre)).collect();
                ks.sort_by(|a, b| a.0.total_cmp(&b.0));
                if ks.into_iter().take(150).any(|(_, c)| self.g.build_service(s, c).is_ok()) {
                    *self.built.entry(s.name().into()).or_default() += 1;
                }
            }
        }
        if pop >= 2_500 && self.g.week.is_multiple_of(WEEKS) {
            for s in era_world::civic::LANDMARKS {
                if s == Service::HistoricDistrict || count(self, s) > 0 || self.g.service_locked(s).is_some() {
                    continue;
                }
                if self.put(s, h, 0, |t, k| t.civic(k), 80) || self.put(s, h, 0, |_, _| true, 300) {
                    break;
                }
            }
        }
    }

    fn road_in_spot(&self) -> Option<P> {
        let size = self.g.map.size();
        let mut edge: Vec<(f32, P)> = Vec::new();
        for x in (0..size[0] as usize).step_by(2) {
            for y in (0..size[1] as usize).step_by(2) {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                if !self.g.owns(p) || [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]].iter().all(|d| self.g.owns(add(p, *d))) {
                    continue;
                }
                if self.g.net.nearest_on(p, era_world::county::ROAD_APART, |s| s.county && s.way.is_road()).is_some() {
                    continue;
                }
                if let Some((_, _, _, d)) = self.g.net.nearest_on(p, 14.0, |s| s.way.is_road() && !s.county) {
                    edge.push((d, p));
                }
            }
        }
        edge.sort_by(|a, b| a.0.total_cmp(&b.0));
        edge.into_iter().take(60).find(|&(_, p)| self.g.plan_road_in(p).is_ok()).map(|x| x.1)
    }

    /// Each January: paving and refits (in the plain city, a few).
    fn january(&mut self) {
        let want = era_world::modern::surface_in(self.g.year());
        let fix: Vec<P> = (0..self.g.net.segs.len()).filter(|&s| self.g.net.segs[s].way.is_road() && !self.g.net.segs[s].county && self.g.net.segs[s].surface() < want).map(|s| eval(&self.g.net.bez(s), 0.5)).collect();
        for p in fix {
            let _ = self.g.pave(p);
        }
        // The main streets made avenues, from 1900.
        if self.g.year() >= 1900 {
            let ps: Vec<P> = (0..self.g.net.segs.len()).filter(|&s| self.g.net.segs[s].way == Way::Street && !self.g.net.segs[s].county).map(|s| eval(&self.g.net.bez(s), 0.5)).filter(|&p| self.main(p)).take(if self.great { 60 } else { 12 }).collect();
            for p in ps {
                let _ = self.g.widen(p);
            }
        }
        let mut left = if self.great { usize::MAX } else { 2 + self.g.services.len() / 5 };
        for k in 0..self.g.services.len() {
            if left > 0 && self.g.modernise_cost(k) > 0.0 && self.g.modernise(k).is_ok() {
                left -= 1;
            }
        }
        // What lots have come free again are zoned as their block is.
        let cells: BTreeSet<Cell> = (0..self.g.plots.len()).filter(|&k| self.g.plots[k].zone.is_none() && self.empty(k)).map(|k| self.cell_of(self.g.plots[k].centre)).filter(|c| self.cells.get(c).is_some_and(|u| !matches!(u, Use::Civic | Use::Shops))).collect();
        for c in cells {
            self.zone(c);
        }
        self.settle();
    }

    fn report(&mut self, t0: std::time::Instant, flow: (u32, u32)) {
        let g = &self.g;
        let st = &g.town.stats;
        let cap = |f: &dyn Fn(&era_world::plots::Building) -> bool| g.plots.iter().filter_map(|p| p.building).filter(|b| f(b)).map(|b| b.cap as u32).sum::<u32>();
        let (mills, offices, com) = (cap(&|b| b.zone() == Zone::Ind), cap(&|b| b.kind == BKind::Office), cap(&|b| b.zone() == Zone::Com));
        let (mut fr, mut ic) = (0.0f32, 0.0f32);
        for p in &g.plots {
            if let Some(b) = p.building.filter(|b| b.zone() == Zone::Ind) {
                fr += p.st.freight * b.cap as f32;
                ic += b.cap as f32;
            }
        }
        let roads: Vec<f32> = g.net.segs.iter().filter(|s| s.way.is_road() && !s.county).map(|s| s.vol / era_world::route::capacity_of(s)).collect();
        let over = 100.0 * roads.iter().filter(|r| **r > 1.0).count() as f32 / roads.len().max(1) as f32;
        let uses = |u: Use| self.cells.values().filter(|x| **x == u).count();
        let gr = &g.town.growth;
        let trips = (st.walk_trips + st.car_trips + st.transit_trips).max(1) as f32;
        println!(
            "CITY {} pop {} homes {} | jobs {} mills {mills} offices {offices} shops {} | jobless {:.0}% open {} waiting {:.0}+{:.0} | happy {:.2} covered {:.2} short {} rate {:.1}% ({:.1}+{:.1}+{:.1}) | in {} out {} | freight {:.2} roads over {over:.0}% commute {:.0} car {:.0}% ride {:.0}% | blocks {}/{}/{}/{}/{} land {} | spent {:.1}M | {:.0}s",
            g.year() - 1, st.pop, st.housing, st.jobs, com - offices,
            100.0 * (st.pop - st.employed.min(st.pop)) as f32 / st.pop.max(1) as f32, st.open_jobs, gr.waiting[0], gr.waiting[1],
            gr.happy, gr.covered, gr.short.map_or("-", |k| era_world::growth::WANTED[k as usize]), 100.0 * gr.rate, 100.0 * gr.parts[0], 100.0 * gr.parts[1], 100.0 * gr.parts[2],
            flow.0, flow.1, fr / ic.max(1.0), st.avg_commute, 100.0 * st.car_trips as f32 / trips, 100.0 * st.transit_trips as f32 / trips,
            uses(Use::Homes), uses(Use::Shops), uses(Use::Mills), uses(Use::Civic), uses(Use::Park), self.land,
            (self.spent - self.last_spent) / 1e6, t0.elapsed().as_secs_f32()
        );
        self.last_spent = self.spent;
        if std::env::var("CITY_WHY").is_ok() {
            self.why();
        }
    }

    /// The town as a map of blocks: homes, shops ($), mills (#), services
    /// (+), parks (T), ground that won't do (x), water (~), the town's land
    /// still open (.).
    fn map(&self) {
        let s = self.g.map.size();
        let (lo, hi) = (self.cell_of([0.0, 0.0]), self.cell_of(s));
        for j in lo.1..=hi.1 {
            let line: String = (lo.0..=hi.0)
                .map(|i| match self.cells.get(&(i, j)) {
                    Some(Use::Homes) => 'o',
                    Some(Use::Shops) => '$',
                    Some(Use::Mills) => '#',
                    Some(Use::Civic) => '+',
                    Some(Use::Park) => 'T',
                    None if !self.ours((i, j)) => ' ',
                    None if self.g.map.wet(self.mid((i, j))) => '~',
                    None if self.bad.contains(&(i, j)) => 'x',
                    None => '.',
                })
                .collect();
            if !line.trim().is_empty() {
                println!("  MAP {}", line.trim_end());
            }
        }
    }

    /// What holds people's homes down, most first.
    fn why(&self) {
        let (mut n, mut by) = (0.0f32, BTreeMap::<&str, f32>::new());
        for p in &self.g.plots {
            let Some(b) = p.building.filter(|b| b.zone() == Zone::Res && b.occ > 0) else { continue };
            n += b.occ as f32;
            for (k, v) in p.st.drags {
                if v > 0.0 {
                    *by.entry(era_world::sim::Drag::from_u8(k).says(Zone::Res, false)).or_default() += v * b.occ as f32;
                }
            }
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("  WHY {} | no room: {:?}", by.iter().take(7).map(|(k, v)| format!("{k} {:.3}", v / n.max(1.0))).collect::<Vec<_>>().join(", "), self.no_room);
        // What an office needs, and how many shop plots have it: an avenue,
        // a line or depot by it, land worth it.
        let g = &self.g;
        let (mut all, mut free, mut wide, mut line, mut dear, mut fit, mut best) = (0, 0, 0, 0, 0, 0, 0.0f32);
        let depots: Vec<P> = g.services.iter().filter(|s| s.kind == Service::FreightDepot).map(|s| s.centre()).collect();
        for (k, p) in g.plots.iter().enumerate().filter(|(_, p)| p.zone == Some(Zone::Com)) {
            let c = p.centre;
            let w = g.net.nearest_on(lerp(p.front[0], p.front[1], 0.5), 1.6, |s| s.way.is_road()).is_some_and(|x| matches!(g.net.segs[x.0].way, Way::Avenue | Way::Boulevard));
            let t = depots.iter().any(|&d| dist(d, c) < 8.0) || g.net.nearest_on(c, 2.5, |s| s.tram || s.bus).is_some();
            let v = p.st.land_value >= 0.7;
            all += 1;
            free += self.empty(k) as i32;
            wide += w as i32;
            line += t as i32;
            dear += v as i32;
            fit += (w && t && v) as i32;
            best = best.max(p.st.land_value);
        }
        println!("  OFFICES wanted {:.0} | shop plots {all}, empty {free}, on an avenue {wide}, by a line {line}, worth 0.7 {dear} (best {best:.2}), all three {fit}", g.office_need());
    }
}

#[test]
#[ignore]
fn city_1885_to_2020() {
    let var = |k: &str| std::env::var(k).ok();
    let seed: u64 = var("BALANCE_SEED").and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut g = Game::new(seed);
    if let Some(k) = var("BALANCE_NOISE").and_then(|s| s.parse::<u64>().ok()) {
        g.map.seed ^= k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    let origin = *g.map.road.last().unwrap();
    let mut t = City {
        g,
        great: var("CITY_GREAT").is_some_and(|v| v == "1"),
        origin,
        heart: origin,
        cells: BTreeMap::new(),
        bad: BTreeSet::new(),
        sides: BTreeMap::new(),
        spent: 0.0,
        last_spent: 0.0,
        built: BTreeMap::new(),
        no_room: BTreeMap::new(),
        roads_in: Vec::new(),
        land: 0,
        bridged: 0,
        nofit: BTreeSet::new(),
        spans: Vec::new(),
        last: BTreeMap::new(),
        refused: BTreeMap::new(),
    };
    t.g.money = PURSE;
    // The middle of town, clear of the railway's smoke.
    let off = t.rail_off(origin);
    t.heart = (0..32).map(|k| (k as f32 * std::f32::consts::TAU / 32.0).sin_cos()).map(|(s, c)| add(origin, mul([c, s], (16.0 - off).max(0.0)))).filter(|&p| !t.g.map.wet(p)).max_by(|a, b| t.rail_off(*a).min(16.0).total_cmp(&t.rail_off(*b).min(16.0))).unwrap_or(origin);
    let first = [(0, 0), (-1, 0), (0, -1), (-1, -1)].into_iter().find(|&c| {
        let what = if t.rail_off(t.mid(c)) <= MILLS { Use::Mills } else { Use::Homes };
        t.lay(c, what)
    });
    println!("CITY seed {seed} great {} | road's end {origin:?}, {off:.0} from the railway; heart {:?}; first block {first:?}", t.great, t.heart);
    let end: i32 = var("CITY_END").and_then(|s| s.parse().ok()).unwrap_or(2020);
    let t0 = std::time::Instant::now();
    let mut flow = (0, 0);
    let (mut play, mut tick) = (0.0f32, 0.0f32);
    let from: Option<i32> = var("CITY_CLOSE").and_then(|s| s.parse().ok());
    let mut news = 0;
    while t.g.year() <= end {
        let t1 = std::time::Instant::now();
        if t.g.week.is_multiple_of(2) {
            t.step();
            part(None);
        }
        play += t1.elapsed().as_secs_f32();
        let y = t.g.year();
        let t1 = std::time::Instant::now();
        let st = t.g.week_tick();
        tick += t1.elapsed().as_secs_f32();
        // CITY_CLOSE=1905: that year on, week by week, with the news.
        if from.is_some_and(|y| t.g.year() >= y) {
            let g = &t.g;
            let cut = (0..g.plots.len()).filter(|&k| g.plots[k].building.is_some() && !g.plots[k].st.linked).count();
            let empty = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.zone() == Zone::Res && b.occ == 0)).count();
            println!("  WEEK {} w{} pop {} homes {} in {} out {} jobs {} employed {} happy {:.2} rate {:.1}% epidemics {} fires {} floods {} cut off {cut} empty {empty} | {}", g.year(), g.week % WEEKS, st.pop, st.housing, st.arrivals, st.departures, st.jobs, st.employed, g.town.growth.happy, 100.0 * g.town.growth.rate, st.epidemics, st.fires, st.floods, g.log[news.min(g.log.len())..].join(" / "));
        }
        news = t.g.log.len();
        if let Some(why) = &t.g.credit.collapsed {
            println!("CITY lost: {why}");
            break;
        }
        flow.0 += st.arrivals;
        flow.1 += st.departures;
        t.settle();
        if t.g.year() != y {
            t.nofit.clear();
            t.january();
            part(None);
            if y % 5 == 0 {
                t.report(t0, flow);
                println!("  TIME play {play:.0} s, ticks {tick:.0} s; {} plots | {}", t.g.plots.len(), {
                    let m = SPENT.lock().unwrap();
                    let mut v: Vec<_> = m.iter().collect();
                    v.sort_by(|a, b| b.1.total_cmp(a.1));
                    v.iter().take(7).map(|(k, t)| format!("{k} {t:.0}")).collect::<Vec<_>>().join(", ")
                });
                if let (Some(path), true) = (var("CITY_SAVE"), y % 50 == 20) {
                    std::fs::write(format!("{path}-{y}.sav"), t.g.encode()).unwrap();
                }
            }
            flow = (0, 0);
        }
    }
    if var("CITY_WHY").is_some() {
        t.map();
        println!("CITY refused: {:?}", t.refused);
    }
    println!("CITY built {:?}\nCITY no room {:?}", t.built, t.no_room);
}
