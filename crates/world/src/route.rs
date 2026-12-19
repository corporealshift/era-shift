//! Travel over the ways: shortest-time search over the road graph on foot
//! and by car (the tile game's model on curves). A plot or service reaches
//! the roads at a spot on the street it fronts; times along a segment are
//! by length, cars slowed by the volume on it (the BPR curve).

use crate::geom::*;
use crate::net::{Net, Way};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const WALK: usize = 0;
pub const CAR: usize = 1;
/// Riding a streetcar.
pub const RIDE: usize = 2;
pub const MODES: usize = 3;
/// Real speeds (DESIGN-city-scale.md, step 3; Kyle: "real speeds, I
/// think"), a unit being about 16 m. Until then everything went about a
/// tenth as fast: 2 minutes a unit on foot, 0.3 by car, 0.5 by streetcar
/// and 0.6 for a horse.
///
/// Minutes a unit by streetcar (about 15 km/h), and waiting for one to
/// come.
pub const RIDE_MIN: f32 = 0.064;
pub const TRAM_WAIT: f32 = 5.0;
/// Minutes a unit on foot (5 km/h), by car in free flow on a street (30
/// km/h; `car_factor` for the other ways), and for a horse-drawn police
/// wagon or engine (services before the motor age; half a car's speed, as
/// it was).
pub const WALK_MIN: f32 = 0.19;
pub const CAR_MIN: f32 = 0.032;
pub const HORSE_MIN: f32 = 0.064;
/// The longest commute: 40 minutes, now about 3 km on foot and 20 by car.
pub const COMMUTE_BUDGET: f32 = 40.0;
/// Minutes as shown: to a tenth under 10 (at real speeds a small town's
/// commute is a minute or two), whole ones above.
pub fn show_minutes(m: f32) -> String {
    if m < 9.95 { format!("{m:.1}") } else { format!("{m:.0}") }
}

/// How much faster things go than before real speeds (by car): what was
/// reached in m minutes is reached in m / this.
pub const SPEEDUP: f32 = 0.3 / CAR_MIN;

/// How much faster (lower) or slower a car goes on each kind of way.
pub fn car_factor(w: Way) -> f32 {
    match w {
        Way::Lane => 1.4,
        Way::Street => 1.0,
        Way::Avenue => 0.85,
        Way::Boulevard => 0.75,
        Way::Expressway => 0.35,
        Way::Rail => f32::INFINITY,
    }
}

/// Car trips a week a segment carries before it slows. (Eight times what
/// they were before 2026-12-16: the town's plots had come to hold a real
/// town's people while its streets still carried a village's, so by 1925
/// four in five were over what they carry at any size of town. A real
/// street carries somewhat more again; see DESIGN-city-scale.md, step 5.)
pub fn capacity(w: Way) -> f32 {
    match w {
        Way::Lane => 360.0,
        Way::Street => 600.0,
        Way::Avenue => 1680.0,
        Way::Boulevard => 2880.0,
        Way::Expressway => 9600.0,
        Way::Rail => 1.0,
    }
}

/// What a road carries before it slows, less what its street parking
/// takes (`kerb.rs`).
pub fn capacity_of(g: &crate::net::Seg) -> f32 {
    capacity(g.way) * g.kerb.capacity_factor(g.way)
}

pub fn congestion_factor(vol: f32, cap: f32) -> f32 {
    let r = (vol / cap).max(0.0);
    (1.0 + 0.15 * r.powi(4)).min(8.0)
}

/// Where something meets the roads: a fraction `f` along segment `seg`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub seg: usize,
    pub f: f32,
}

pub struct Graph {
    pub nodes: usize,
    /// (segment, other node) from each node.
    pub adj: Vec<Vec<(usize, usize)>>,
    pub ends: Vec<(usize, usize)>,
    /// Minutes over the whole segment, per mode (infinite where it can't go).
    pub cost: Vec<[f32; MODES]>,
    pub len: Vec<f32>,
    /// Nodes on a streetcar line (where one can board).
    pub stop: Vec<bool>,
}

impl Graph {
    /// `car_min`: minutes a unit by car in free flow (`HORSE_MIN` for the
    /// services before the motor age); `jam`: slow cars by volume.
    pub fn new(net: &Net, car_min: f32, jam: bool) -> Graph {
        Self::new_with_transit(net, car_min, jam, 1.0)
    }

    /// Build the routing graph with a transit department funding scale (`0.5..=1.0`).
    pub fn new_with_transit(net: &Net, car_min: f32, jam: bool, transit_budget: f32) -> Graph {
        let transit_scale = 1.0 / (0.65 + 0.35 * transit_budget.clamp(0.5, 1.0));
        let n = net.nodes.len();
        let mut adj = vec![Vec::new(); n];
        let mut cost = Vec::with_capacity(net.segs.len());
        let mut len = Vec::with_capacity(net.segs.len());
        let mut ends = Vec::with_capacity(net.segs.len());
        let mut stop = vec![false; n];
        for (s, g) in net.segs.iter().enumerate() {
            let l = length(&net.bez(s));
            len.push(l);
            ends.push((g.a, g.b));
            if !g.way.is_road() {
                cost.push([f32::INFINITY; MODES]);
                continue;
            }
            let walk = if g.way == Way::Expressway { f32::INFINITY } else { l * WALK_MIN };
            // In the motor age dirt and setts slow cars and carry fewer.
            let surf = g.surface() as usize;
            let (cap_f, rough) = if car_min <= CAR_MIN { (crate::modern::SURFACE_CAPACITY[surf], crate::modern::SURFACE_CAR_COST[surf]) } else { (1.0, 1.0) };
            let worn = 1.0 - crate::wear::WORN_CAPACITY * g.wear;
            let jamf = if jam { congestion_factor(g.vol, capacity_of(g) * cap_f * worn) } else { 1.0 };
            let car = l * car_min * car_factor(g.way) * jamf * rough * (1.0 + crate::wear::WORN_CAR_COST * g.wear);
            // Streetcars share the lane and jam with traffic; buses use paved roads with stops at each end.
            let ride = if g.tram {
                l * RIDE_MIN * jamf.min(3.5) * transit_scale
            } else if g.bus {
                l * (RIDE_MIN * 1.2) * jamf.min(6.0) * transit_scale
            } else {
                f32::INFINITY
            };
            if g.tram || g.bus {
                stop[g.a] = true;
                stop[g.b] = true;
            }
            cost.push([walk, car, ride]);
            adj[g.a].push((s, g.b));
            adj[g.b].push((s, g.a));
        }
        Graph { nodes: n, adj, ends, cost, len, stop }
    }
}

/// Dijkstra over (node, mode).
pub struct Search {
    pub dist: Vec<f32>,
    /// The state each was reached from and the segment along (u32::MAX:
    /// a seed; segment u32::MAX: boarding or alighting at a stop).
    pub prev: Vec<(u32, u32)>,
}

/// A search's seeds: (node, mode, minutes already).
pub type Seeds = Vec<(usize, usize, f32)>;

/// `Search::run` from each set of seeds (none where there are none),
/// across the cores: the same searches, in the same order.
pub fn search_all(g: &Graph, seeds: &[Option<Seeds>], limit: f32) -> Vec<Option<Search>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(seeds.len());
    if threads <= 1 || seeds.iter().filter(|s| s.is_some()).count() < 8 {
        return seeds.iter().map(|s| s.as_ref().map(|s| Search::run(g, s, limit))).collect();
    }
    let per = seeds.len().div_ceil(threads);
    std::thread::scope(|sc| {
        let jobs: Vec<_> = seeds.chunks(per).map(|part| sc.spawn(move || part.iter().map(|s| s.as_ref().map(|s| Search::run(g, s, limit))).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().expect("a search panicked")).collect()
    })
}

impl Search {
    /// Seeds: (node, mode, minutes already). Nothing beyond `limit`.
    pub fn run(g: &Graph, seeds: &[(usize, usize, f32)], limit: f32) -> Search {
        let mut dist = vec![f32::INFINITY; g.nodes * MODES];
        let mut prev = vec![(u32::MAX, u32::MAX); g.nodes * MODES];
        let mut heap = BinaryHeap::new();
        for &(n, m, t) in seeds {
            let k = n * MODES + m;
            if t < dist[k] && t <= limit {
                dist[k] = t;
                heap.push(Reverse(((t * 1000.0) as u32, k as u32)));
            }
        }
        while let Some(Reverse((key, k))) = heap.pop() {
            let k = k as usize;
            let (n, m) = (k / MODES, k % MODES);
            let d = dist[k];
            // Reached sooner since this was queued: it went on from there
            // then (going on again from the same time would change nothing).
            if key > (d * 1000.0) as u32 {
                continue;
            }
            let mut go = |ko: usize, nd: f32, s: u32, dist: &mut Vec<f32>, prev: &mut Vec<(u32, u32)>| {
                if nd < dist[ko] && nd <= limit {
                    dist[ko] = nd;
                    prev[ko] = (k as u32, s);
                    heap.push(Reverse(((nd * 1000.0) as u32, ko as u32)));
                }
            };
            for &(s, o) in &g.adj[n] {
                go(o * MODES + m, d + g.cost[s][m], s as u32, &mut dist, &mut prev);
            }
            // Board a streetcar at a stop (after the wait), or get off.
            if g.stop[n] {
                match m {
                    WALK => go(n * MODES + RIDE, d + TRAM_WAIT, u32::MAX, &mut dist, &mut prev),
                    RIDE => go(n * MODES + WALK, d, u32::MAX, &mut dist, &mut prev),
                    _ => {}
                }
            }
        }
        Search { dist, prev }
    }

    pub fn at(&self, node: usize, mode: usize) -> f32 {
        self.dist[node * MODES + mode]
    }

    /// Minutes to a spot by a mode, and which end it was come in by
    /// (true: the segment's start).
    pub fn to_spot(&self, g: &Graph, sp: Spot, mode: usize) -> (f32, bool) {
        let (a, b) = g.ends[sp.seg];
        let c = g.cost[sp.seg][mode];
        let ta = self.at(a, mode) + sp.f * c;
        let tb = self.at(b, mode) + (1.0 - sp.f) * c;
        if ta <= tb { (ta, true) } else { (tb, false) }
    }

    /// The segments a trip to `node` by `mode` went along and how
    /// (segment, mode), last first; returns the node and mode it set out
    /// with.
    pub fn trace(&self, g: &Graph, node: usize, mode: usize, mut f: impl FnMut(usize, usize)) -> (usize, usize) {
        let mut k = node * MODES + mode;
        let mut guard = 0;
        loop {
            let (from, s) = self.prev[k];
            if from == u32::MAX || guard > g.nodes * MODES {
                return (k / MODES, k % MODES);
            }
            if s != u32::MAX {
                f(s as usize, k % MODES);
            }
            k = from as usize;
            guard += 1;
        }
    }

    /// Minutes to a spot without a car (on foot, or riding and walking),
    /// whether it rode the last stretch, and the end come in by.
    pub fn transit_to_spot(&self, g: &Graph, sp: Spot) -> (f32, usize, bool) {
        let (tw, aw) = self.to_spot(g, sp, WALK);
        let (tr, ar) = self.to_spot(g, sp, RIDE);
        if tr < tw { (tr, RIDE, ar) } else { (tw, WALK, aw) }
    }
}

/// Seeds for setting out from a spot: both ends of its segment.
pub fn seeds_from(g: &Graph, sp: Spot, modes: &[usize], out: &mut Vec<(usize, usize, f32)>) {
    let (a, b) = g.ends[sp.seg];
    for &m in modes {
        let c = g.cost[sp.seg][m];
        let wait = if m == RIDE { TRAM_WAIT } else { 0.0 };
        if c.is_finite() {
            out.push((a, m, sp.f * c + wait));
            out.push((b, m, (1.0 - sp.f) * c + wait));
        }
    }
}

/// The spot on the road a point fronts (the nearest ordinary road within
/// `r`, not an expressway or a raised road).
pub fn spot_near(net: &Net, p: P, r: f32) -> Option<Spot> {
    let (s, t, _, _) = net.nearest_on(p, r, |g| g.way.is_road() && g.way != Way::Expressway)?;
    spot_at(net, s, t)
}

/// The spot at parameter t on segment s, if a plot can front it there.
pub fn spot_at(net: &Net, s: usize, t: f32) -> Option<Spot> {
    if !net.fronted(s) {
        return None;
    }
    // The fraction of the length rather than of the parameter.
    let b = net.bez(s);
    let l = length(&b).max(1e-6);
    let (lo, _) = split(&b, t.clamp(0.0, 1.0));
    Some(Spot { seg: s, f: (length(&lo) / l).clamp(0.0, 1.0) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    #[test]
    fn walking_is_slower_than_driving_and_expressways_are_cars_only() {
        let mut g = Game::open(9);
        g.money = 1e7;
        g.net = Default::default();
        g.year_set(1950);
        // On level ground (an expressway climbs 7% at most).
        let y = g.map.height([20.0, 20.0]);
        g.map.ground.height.v.iter_mut().for_each(|h| *h = y);
        assert_eq!(g.build_way(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([30.0, 20.0], [40.0, 20.0]), Way::Expressway, false).problem, None);
        let gr = Graph::new(&g.net, CAR_MIN, true);
        let sp = spot_near(&g.net, [21.0, 20.8], 1.5).unwrap();
        let mut seeds = Vec::new();
        seeds_from(&gr, sp, &[WALK, CAR], &mut seeds);
        let s = Search::run(&gr, &seeds, 1e6);
        let n30 = g.net.nearest_node([30.0, 20.0], 0.5, |_| true).unwrap();
        let n40 = g.net.nearest_node([40.0, 20.0], 0.5, |_| true).unwrap();
        assert!((s.at(n30, WALK) - 9.0 * WALK_MIN).abs() < 0.3 * WALK_MIN / 2.0, "{}", s.at(n30, WALK));
        assert!(s.at(n30, CAR) < s.at(n30, WALK) / 5.0);
        assert!(s.at(n40, WALK).is_infinite());
        assert!(s.at(n40, CAR).is_finite());
        let mut segs = Vec::new();
        s.trace(&gr, n40, CAR, |x, _| segs.push(x));
        // (Setting out from the street's far end, it's the expressway alone.)
        assert_eq!(segs.len(), 1);
    }
}
