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
pub const MODES: usize = 2;
/// Minutes a unit on foot, by car in free flow, and for a horse-drawn
/// police wagon or engine (services before the motor age).
pub const WALK_MIN: f32 = 2.0;
pub const CAR_MIN: f32 = 0.3;
pub const HORSE_MIN: f32 = 0.6;
pub const COMMUTE_BUDGET: f32 = 40.0;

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

/// Car trips a month a segment carries before it slows.
pub fn capacity(w: Way) -> f32 {
    match w {
        Way::Lane => 15.0,
        Way::Street => 25.0,
        Way::Avenue => 70.0,
        Way::Boulevard => 120.0,
        Way::Expressway => 1200.0,
        Way::Rail => 1.0,
    }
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
}

impl Graph {
    /// `car_min`: minutes a unit by car in free flow (`HORSE_MIN` for the
    /// services before the motor age); `jam`: slow cars by volume.
    pub fn new(net: &Net, car_min: f32, jam: bool) -> Graph {
        let n = net.nodes.len();
        let mut adj = vec![Vec::new(); n];
        let mut cost = Vec::with_capacity(net.segs.len());
        let mut len = Vec::with_capacity(net.segs.len());
        let mut ends = Vec::with_capacity(net.segs.len());
        for (s, g) in net.segs.iter().enumerate() {
            let l = length(&net.bez(s));
            len.push(l);
            ends.push((g.a, g.b));
            if !g.way.is_road() {
                cost.push([f32::INFINITY; MODES]);
                continue;
            }
            let walk = if g.way == Way::Expressway { f32::INFINITY } else { l * WALK_MIN };
            let jamf = if jam { congestion_factor(g.vol, capacity(g.way)) } else { 1.0 };
            let car = l * car_min * car_factor(g.way) * jamf;
            cost.push([walk, car]);
            adj[g.a].push((s, g.b));
            adj[g.b].push((s, g.a));
        }
        Graph { nodes: n, adj, ends, cost, len }
    }
}

/// Dijkstra over (node, mode).
pub struct Search {
    pub dist: Vec<f32>,
    /// The segment each state was reached along (u32::MAX: a seed).
    pub prev: Vec<u32>,
}

impl Search {
    /// Seeds: (node, mode, minutes already). Nothing beyond `limit`.
    pub fn run(g: &Graph, seeds: &[(usize, usize, f32)], limit: f32) -> Search {
        let mut dist = vec![f32::INFINITY; g.nodes * MODES];
        let mut prev = vec![u32::MAX; g.nodes * MODES];
        let mut heap = BinaryHeap::new();
        for &(n, m, t) in seeds {
            let k = n * MODES + m;
            if t < dist[k] && t <= limit {
                dist[k] = t;
                heap.push(Reverse(((t * 1000.0) as u32, k as u32)));
            }
        }
        while let Some(Reverse((_, k))) = heap.pop() {
            let k = k as usize;
            let (n, m) = (k / MODES, k % MODES);
            let d = dist[k];
            for &(s, o) in &g.adj[n] {
                let nd = d + g.cost[s][m];
                let ko = o * MODES + m;
                if nd < dist[ko] && nd <= limit {
                    dist[ko] = nd;
                    prev[ko] = s as u32;
                    heap.push(Reverse(((nd * 1000.0) as u32, ko as u32)));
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

    /// The segments a trip to `node` by `mode` went along, last first;
    /// returns the node it set out from.
    pub fn trace(&self, g: &Graph, mut node: usize, mode: usize, mut f: impl FnMut(usize)) -> usize {
        let mut guard = 0;
        loop {
            let s = self.prev[node * MODES + mode];
            if s == u32::MAX || guard > g.nodes {
                return node;
            }
            f(s as usize);
            let (a, b) = g.ends[s as usize];
            node = if a == node { b } else { a };
            guard += 1;
        }
    }
}

/// Seeds for setting out from a spot: both ends of its segment.
pub fn seeds_from(g: &Graph, sp: Spot, modes: &[usize], out: &mut Vec<(usize, usize, f32)>) {
    let (a, b) = g.ends[sp.seg];
    for &m in modes {
        let c = g.cost[sp.seg][m];
        if c.is_finite() {
            out.push((a, m, sp.f * c));
            out.push((b, m, (1.0 - sp.f) * c));
        }
    }
}

/// The spot on the road a point fronts (the nearest ordinary road within
/// `r`, not an expressway or a raised road).
pub fn spot_near(net: &Net, p: P, r: f32) -> Option<Spot> {
    let (s, t, _, _) = net.nearest_on(p, r, |g| g.way.is_road() && g.way != Way::Expressway)?;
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
        let mut g = Game::new(9);
        g.money = 1e7;
        g.net = Default::default();
        g.year_set(1950);
        g.build_way(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false);
        g.build_way(&straight([30.0, 20.0], [40.0, 20.0]), Way::Expressway, false);
        let gr = Graph::new(&g.net, CAR_MIN, true);
        let sp = spot_near(&g.net, [21.0, 20.8], 1.5).unwrap();
        let mut seeds = Vec::new();
        seeds_from(&gr, sp, &[WALK, CAR], &mut seeds);
        let s = Search::run(&gr, &seeds, 1e6);
        let n30 = g.net.nearest_node([30.0, 20.0], 0.5, |_| true).unwrap();
        let n40 = g.net.nearest_node([40.0, 20.0], 0.5, |_| true).unwrap();
        assert!((s.at(n30, WALK) - 9.0 * WALK_MIN).abs() < 0.3, "{}", s.at(n30, WALK));
        assert!(s.at(n30, CAR) < s.at(n30, WALK) / 5.0);
        assert!(s.at(n40, WALK).is_infinite());
        assert!(s.at(n40, CAR).is_finite());
        let mut segs = Vec::new();
        s.trace(&gr, n40, CAR, |x| segs.push(x));
        // (Setting out from the street's far end, it's the expressway alone.)
        assert_eq!(segs.len(), 1);
    }
}
