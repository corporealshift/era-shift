//! Land: the town owns rectangles of the map. It starts with the square
//! it began in (`Map::start_square`) and buys rectangles touching its own
//! land, each holding at most a start square's area of new land, its sides
//! no longer than 4 to 1. Each purchase costs more than the last; each era
//! lets the town make a few more, and the last era has no cap. The town
//! builds and zones only on its own land, and keeps up what lies on it.

use crate::game::Game;
use crate::geom::*;

/// A purchase's sides are no longer than this to one.
pub const LAND_ASPECT: f32 = 4.0;

/// What a whole purchase (a start square's area of new land) costs at
/// first, in 1885's money; each after costs this much more than the last.
/// A smaller one costs its share. (First numbers: Kyle to set.)
pub const LAND_BASE_COST: f64 = 20_000.0;
pub const LAND_COST_GROWTH: f64 = 1.25;

/// Purchases the town may have made by the end of the era starting at
/// each year (None: no cap). (First numbers: Kyle to set.)
pub const PURCHASE_CAPS: [(i32, Option<u32>); 6] = [(0, Some(1)), (1915, Some(3)), (1945, Some(6)), (1970, Some(9)), (1985, Some(12)), (2000, None)];

/// A rectangle of land: its corners (min, max).
pub type Rect = [P; 2];

/// The land the town owns and what it has bought (saved with the game).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Land {
    /// The town's land: the start square, then each purchase.
    pub rects: Vec<Rect>,
    /// Everything is the town's (tests, scripted shots, and the state
    /// laying its highway).
    pub all: bool,
    /// Purchases made.
    pub bought: u32,
}

impl Land {
    /// Owning everything.
    pub fn everything() -> Land {
        Land { all: true, ..Default::default() }
    }

    /// Is p on this land (its edges too)?
    pub fn holds(&self, p: P) -> bool {
        self.all || self.rects.iter().any(|r| p[0] >= r[0][0] && p[0] <= r[1][0] && p[1] >= r[0][1] && p[1] <= r[1][1])
    }
}

/// The overlap of two rectangles (None if they don't).
fn meet(a: &Rect, b: &Rect) -> Option<Rect> {
    let lo = [a[0][0].max(b[0][0]), a[0][1].max(b[0][1])];
    let hi = [a[1][0].min(b[1][0]), a[1][1].min(b[1][1])];
    (hi[0] > lo[0] && hi[1] > lo[1]).then_some([lo, hi])
}

/// The cells the rectangles' edges cut `clip` into: the cuts across and
/// down, and whether each cell (row by row) lies in any rectangle.
fn cells(rects: &[Rect], clip: &Rect) -> (Vec<f32>, Vec<f32>, Vec<bool>) {
    let inside: Vec<Rect> = rects.iter().filter_map(|r| meet(r, clip)).collect();
    let mut xs = vec![clip[0][0], clip[1][0]];
    let mut zs = vec![clip[0][1], clip[1][1]];
    for r in &inside {
        xs.extend([r[0][0], r[1][0]]);
        zs.extend([r[0][1], r[1][1]]);
    }
    for v in [&mut xs, &mut zs] {
        v.sort_by(f32::total_cmp);
        v.dedup();
    }
    let (nx, nz) = (xs.len() - 1, zs.len() - 1);
    let mut on = vec![false; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let c = [(xs[i] + xs[i + 1]) / 2.0, (zs[j] + zs[j + 1]) / 2.0];
            on[j * nx + i] = inside.iter().any(|r| c[0] > r[0][0] && c[0] < r[1][0] && c[1] > r[0][1] && c[1] < r[1][1]);
        }
    }
    (xs, zs, on)
}

/// The area of the rectangles' union within `clip`.
fn union_area(rects: &[Rect], clip: &Rect) -> f32 {
    let (xs, zs, on) = cells(rects, clip);
    let nx = xs.len() - 1;
    let mut a = 0.0;
    for (k, &o) in on.iter().enumerate() {
        if o {
            let (i, j) = (k % nx, k / nx);
            a += (xs[i + 1] - xs[i]) * (zs[j + 1] - zs[j]);
        }
    }
    a
}

/// A purchase being dragged out: the rectangle it would buy, the new land
/// in it, what it would cost, and why it can't be bought, if it can't.
#[derive(Clone, Debug, PartialEq)]
pub struct LandPlan {
    pub rect: Rect,
    pub new_area: f32,
    pub cost: f64,
    pub problem: Option<String>,
}

impl Game {
    /// Own the square the town starts in.
    pub fn own_start(&mut self) {
        let (lo, hi) = self.map.start_square();
        self.land = Land { rects: vec![[lo, hi]], all: false, bought: 0 };
    }

    /// A new game owning the whole map (scripted shots and tests).
    pub fn open(seed: u64) -> Game {
        let mut g = Game::classic(seed);
        g.own_all();
        g
    }

    /// Own everything (scripted shots and tests).
    pub fn own_all(&mut self) {
        self.land.all = true;
    }

    /// Does the town own the land at p? (Off the map, yes: nobody else
    /// does.)
    pub fn owns(&self, p: P) -> bool {
        !self.map.on_map(p) || self.land.holds(p)
    }

    /// Does the town own all of a curve (sampled)?
    pub fn owns_line(&self, b: &Bez) -> bool {
        (0..=16).all(|k| self.owns(eval(b, k as f32 / 16.0)))
    }

    /// Does the town keep up what stands at p? Only on its own land (the
    /// tile game also kept up the whole starting valley).
    pub fn town_pays(&self, p: P) -> bool {
        self.owns(p)
    }

    /// The most new land one purchase holds: the start square's area.
    pub fn land_allowance(&self) -> f32 {
        let (lo, hi) = self.map.start_square();
        (hi[0] - lo[0]) * (hi[1] - lo[1])
    }

    /// What the next whole purchase costs: a quarter dearer than the last,
    /// and dearer with the years as everything is.
    pub fn land_cost(&self) -> f64 {
        (LAND_BASE_COST * LAND_COST_GROWTH.powi(self.land.bought as i32) * crate::net::price_index(self.year())).round()
    }

    /// How many more purchases this era allows (None: no cap).
    pub fn land_left(&self) -> Option<u32> {
        let cap = PURCHASE_CAPS.iter().rev().find(|(y, _)| self.year() >= *y).and_then(|c| c.1);
        cap.map(|c| c.saturating_sub(self.land.bought))
    }

    /// The new land in `r` (on the map, not the town's yet).
    pub fn new_land(&self, r: &Rect) -> f32 {
        let s = self.map.size();
        let Some(r) = meet(r, &[[0.0, 0.0], s]) else { return 0.0 };
        if self.land.all {
            return 0.0;
        }
        (r[1][0] - r[0][0]) * (r[1][1] - r[0][1]) - union_area(&self.land.rects, &r)
    }

    /// The purchase dragged from `a` to `b`: the rectangle between them on
    /// the map, its short side lengthened (away from `a`) to make it no
    /// longer than 4 to 1, and if it holds more new land than a purchase
    /// may, drawn back towards `a` until it holds that much.
    pub fn plan_land(&self, a: P, b: P) -> LandPlan {
        let s = self.map.size();
        let clamp = |p: P| [p[0].clamp(0.0, s[0]), p[1].clamp(0.0, s[1])];
        let (a, mut b) = (clamp(a), clamp(b));
        let d = sub(b, a);
        let (w, h) = (d[0].abs(), d[1].abs());
        let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
        if w > LAND_ASPECT * h {
            b[1] = a[1] + sign(d[1]) * w / LAND_ASPECT;
        } else if h > LAND_ASPECT * w {
            b[0] = a[0] + sign(d[0]) * h / LAND_ASPECT;
        }
        let b = clamp(b);
        let rect_to = |t: f32| {
            let q = lerp(a, b, t);
            [[a[0].min(q[0]), a[1].min(q[1])], [a[0].max(q[0]), a[1].max(q[1])]]
        };
        let most = self.land_allowance();
        let mut rect = rect_to(1.0);
        if self.new_land(&rect) > most {
            let (mut lo, mut hi) = (0.0f32, 1.0f32);
            for _ in 0..40 {
                let t = (lo + hi) / 2.0;
                if self.new_land(&rect_to(t)) > most {
                    hi = t;
                } else {
                    lo = t;
                }
            }
            rect = rect_to(lo);
        }
        let new_area = self.new_land(&rect).min(most);
        let cost = (self.land_cost() * (new_area / most.max(1.0)) as f64).round();
        let problem = self.land_refused(&rect, new_area, cost);
        LandPlan { rect, new_area, cost, problem }
    }

    /// Why a purchase of `rect` (`new_area` of it new, costing `cost`)
    /// can't be made, if it can't.
    fn land_refused(&self, rect: &Rect, new_area: f32, cost: f64) -> Option<String> {
        let (w, h) = (rect[1][0] - rect[0][0], rect[1][1] - rect[0][1]);
        if w < 1.0 || h < 1.0 {
            return Some("Drag out the land to buy".into());
        }
        if new_area < 1.0 {
            return Some("The town already owns this land".into());
        }
        let touches = self.land.rects.iter().any(|r| {
            let ox = r[1][0].min(rect[1][0]) - r[0][0].max(rect[0][0]);
            let oz = r[1][1].min(rect[1][1]) - r[0][1].max(rect[0][1]);
            ox >= -1e-3 && oz >= -1e-3 && (ox > 0.5 || oz > 0.5)
        });
        if !touches {
            return Some("The town can only buy land touching its own".into());
        }
        if self.land_left() == Some(0) {
            let next = PURCHASE_CAPS.iter().find(|(y, _)| *y > self.year()).map(|c| c.0).unwrap_or(2000);
            return Some(format!("The county allows no more annexations until {next}"));
        }
        if cost > self.money {
            return Some(format!("Not enough money (${cost:.0} needed)"));
        }
        None
    }

    /// Buy the land dragged from `a` to `b` (`plan_land`): its cost, or
    /// why not.
    pub fn buy_land(&mut self, a: P, b: P) -> Result<f64, String> {
        let plan = self.plan_land(a, b);
        if let Some(why) = plan.problem {
            return Err(why);
        }
        self.money -= plan.cost;
        self.land.rects.push(plan.rect);
        self.land.bought += 1;
        Ok(plan.cost)
    }

    /// The town line: the edges between the town's land and the rest (and
    /// the map's edge where its land meets it), each run along one side as
    /// one piece.
    pub fn town_line(&self) -> Vec<[P; 2]> {
        if self.land.all {
            return Vec::new();
        }
        let (xs, zs, on) = cells(&self.land.rects, &[[0.0, 0.0], self.map.size()]);
        let (nx, nz) = (xs.len() - 1, zs.len() - 1);
        let at = |i: i64, j: i64| i >= 0 && j >= 0 && (i as usize) < nx && (j as usize) < nz && on[j as usize * nx + i as usize];
        let mut out: Vec<[P; 2]> = Vec::new();
        // Across: the edge below row j (between rows j - 1 and j), run by run.
        for j in 0..=nz as i64 {
            let mut run: Option<f32> = None;
            for i in 0..=nx as i64 {
                let edge = i < nx as i64 && at(i, j) != at(i, j - 1);
                match (edge, run) {
                    (true, None) => run = Some(xs[i as usize]),
                    (false, Some(x0)) => {
                        out.push([[x0, zs[j as usize]], [xs[i as usize], zs[j as usize]]]);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        // Down: the edge left of column i.
        for i in 0..=nx as i64 {
            let mut run: Option<f32> = None;
            for j in 0..=nz as i64 {
                let edge = j < nz as i64 && at(i, j) != at(i - 1, j);
                match (edge, run) {
                    (true, None) => run = Some(zs[j as usize]),
                    (false, Some(z0)) => {
                        out.push([[xs[i as usize], z0], [xs[i as usize], zs[j as usize]]]);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        out
    }
}

impl Game {
    /// Tests on the classic map, whose start square is all of it: the
    /// town owning only its middle, 32 across, and the 16 square the road
    /// in ends in (as the town did before it owned its start square).
    #[cfg(test)]
    pub(crate) fn own_classic_middle(&mut self) {
        let e = *self.map.road.last().unwrap();
        let c = [(e[0] / 16.0).floor() * 16.0, (e[1] / 16.0).floor() * 16.0];
        self.land.rects = vec![[[48.0, 48.0], [80.0, 80.0]], [c, [c[0] + 16.0, c[1] + 16.0]]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    /// A flat map 512 across, the town's start square [192, 320] on it.
    fn flat_town() -> Game {
        let mut g = Game::flat(9, [512.0, 512.0]);
        g.map.valley = ([224.0, 224.0], [64.0, 64.0]);
        g.own_start();
        g.money = 1e9;
        g
    }

    #[test]
    fn a_town_in_a_region_owns_its_start_square() {
        let g = Game::new(1);
        let (lo, hi) = g.map.start_square();
        assert_eq!((hi[0] - lo[0], hi[1] - lo[1]), (128.0, 128.0));
        for p in [lo, hi, [lo[0] + 1.0, hi[1] - 1.0], lerp(lo, hi, 0.5)] {
            assert!(g.owns(p), "{p:?} in the start square");
        }
        assert!(!g.owns([hi[0] + 2.0, hi[1] - 2.0]) || !g.map.on_map([hi[0] + 2.0, hi[1] - 2.0]));
        assert!(g.owns(g.map.road[1]), "the road's end");
        assert_eq!(g.land_allowance(), 128.0 * 128.0);
        // On the classic map the start square is the whole map.
        let c = Game::classic(1);
        assert_eq!(c.map.start_square(), ([0.0, 0.0], [128.0, 128.0]));
    }

    #[test]
    fn a_purchase_is_a_rectangle_touching_the_towns_land_no_bigger_than_its_start_square() {
        let mut g = flat_town();
        // Out from the east edge: as dragged.
        let p = g.plan_land([320.0, 250.0], [450.0, 300.0]);
        assert_eq!(p.rect, [[320.0, 250.0], [450.0, 300.0]]);
        assert_eq!((p.new_area, p.problem.clone()), (130.0 * 50.0, None));
        assert_eq!(p.cost, (g.land_cost() * (6500.0 / 16384.0)).round());
        // Too long and thin: the short side lengthened, away from the start.
        let p = g.plan_land([320.0, 250.0], [500.0, 248.0]);
        assert_eq!(p.rect, [[320.0, 205.0], [500.0, 250.0]]);
        // Too big: drawn back towards the start until it holds a square's worth.
        let p = g.plan_land([250.0, 250.0], [500.0, 480.0]);
        assert!((p.new_area - 16384.0).abs() < 2.0, "{}", p.new_area);
        assert_eq!(p.rect[0], [250.0, 250.0]);
        assert!(p.problem.is_none());
        // Not touching; already owned; nothing dragged.
        assert!(g.plan_land([400.0, 400.0], [450.0, 450.0]).problem.unwrap().contains("touching"));
        assert!(g.plan_land([200.0, 200.0], [300.0, 300.0]).problem.unwrap().contains("already owns"));
        assert!(g.plan_land([400.0, 400.0], [400.0, 400.0]).problem.unwrap().contains("Drag"));
        // Off the map's edge: only the land on it.
        let p = g.plan_land([320.0, 250.0], [600.0, 320.0]);
        assert_eq!(p.rect[1][0], 512.0);
        // Bought: the town builds on it; each dearer than the last.
        let far = straight([330.0, 260.0], [440.0, 260.0]);
        assert!(g.plan_way(&far, Way::Street, false).0.problem.is_some(), "not on land the town doesn't own");
        let c0 = g.land_cost();
        let paid = g.buy_land([320.0, 250.0], [450.0, 300.0]).unwrap();
        assert_eq!(paid, (c0 * (6500.0 / 16384.0)).round());
        assert!(g.land_cost() > c0);
        assert!(g.plan_way(&far, Way::Street, false).0.problem.is_none());
        // One before 1915.
        assert!(g.buy_land([192.0, 250.0], [100.0, 300.0]).unwrap_err().contains("1915"));
        g.year_set(1916);
        assert!(g.buy_land([192.0, 250.0], [100.0, 300.0]).is_ok());
        // Not enough money.
        g.money = 10.0;
        assert!(g.buy_land([250.0, 320.0], [300.0, 400.0]).unwrap_err().contains("money"));
    }

    #[test]
    fn the_town_line_runs_round_its_land() {
        let mut g = flat_town();
        let len = |g: &Game| g.town_line().iter().map(|e| dist(e[0], e[1])).sum::<f32>();
        assert_eq!(len(&g), 4.0 * 128.0);
        assert_eq!(g.town_line().len(), 4, "each side one piece");
        g.buy_land([320.0, 250.0], [450.0, 300.0]).unwrap();
        // The square's east side less the 50 shared, and the new piece's other three.
        assert_eq!(len(&g), 4.0 * 128.0 - 50.0 + 130.0 * 2.0 + 50.0);
        // On the map's edge too.
        g.year_set(1916);
        g.buy_land([450.0, 250.0], [512.0, 300.0]).unwrap();
        assert!(g.town_line().iter().any(|e| e[0][0] == 512.0 && e[1][0] == 512.0));
        g.own_all();
        assert!(g.town_line().is_empty());
    }

    #[test]
    fn the_town_keeps_up_builds_and_clears_only_its_own_land() {
        use crate::services::{place, Service};
        let mut g = Game::classic(9);
        g.money = 1e6;
        let mid = [g.map.size()[0] / 2.0, g.map.size()[1] / 2.0];
        // The town owning only the middle of its valley, 32 across.
        g.land.rects = vec![[[mid[0] - 16.0, mid[1] - 16.0], [mid[0] + 16.0, mid[1] + 16.0]]];
        let out = [mid[0] - 20.0, mid[1]];
        assert!(g.map.in_valley(out) && !g.owns(out) && !g.town_pays(out));
        // A street across the owned square, ending at its east edge.
        let edge = mid[0] + 16.0;
        let st = straight([mid[0] - 10.0, mid[1] + 2.0], [edge - 0.05, mid[1] + 2.0]);
        assert!(g.build_way(&st, Way::Street, false).problem.is_none());
        g.year_set(1905);
        // Every corner of a landmark's site is on owned land.
        let sites = g.landmark_sites(Service::Asylum);
        assert!(!sites.is_empty());
        for s in &sites {
            assert!(s.corners.iter().all(|&c| g.owns(c)), "{:?}", s.corners);
        }
        // A service half over the town line is refused.
        let p = [edge - 0.3, mid[1] + 3.2];
        let err = place(&g, Service::Police, p).map(|_| ()).unwrap_err();
        assert!(err.contains("own"), "{err}");
        // Nothing is cleared on land the town doesn't own, nor the county's roads.
        let road = g.net.segs.iter().position(|s| s.county && s.way.is_road()).unwrap();
        let at = eval(&g.net.bez(road), 0.5);
        let n = g.net.segs.len();
        assert_eq!(g.bulldoze_at(at), None);
        assert_eq!(g.net.segs.len(), n, "the county keeps its road");
    }
}
