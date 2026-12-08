//! Aggregate traffic: shortest-time search over the road graph with three
//! travel modes (walk, streetcar, car). Link times rise with volume (BPR curve).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::{H, N, W};

pub const WALK: usize = 0;
pub const RIDE: usize = 1;
pub const CAR: usize = 2;
pub const MODES: usize = 3;

/// Minutes to cross one tile on foot.
pub const WALK_MIN: f32 = 2.0;
/// Minutes to cross one tile by streetcar in free flow.
pub const RIDE_MIN: f32 = 0.5;
/// Minutes to cross one tile by car in free flow.
pub const CAR_MIN: f32 = 0.3;
/// Average wait to board a streetcar.
pub const TRAM_WAIT: f32 = 5.0;

/// Car-trip capacity of a road tile per month (aggregate commuter flow).
pub const CAP_NARROW: f32 = 25.0;
pub const CAP_WIDE: f32 = 120.0;
/// An expressway lane-mile carries ten times a wide street.
pub const CAP_FREEWAY: f32 = 1200.0;
/// Free-flow time on an expressway against a street (no lights, no turns).
pub const FREEWAY_SPEED: f32 = 0.35;
/// `Net::freeway` values: an ordinary road, a limited-access expressway
/// tile, and an interchange (where cars get on and off).
pub const FW_NONE: u8 = 0;
pub const FW_LIMITED: u8 = 1;
pub const FW_RAMP: u8 = 2;

/// Can a car pass between tiles with these freeway values? Only at
/// interchanges between the expressway and the streets.
pub fn freeway_ok(a: u8, b: u8) -> bool {
    !((a == FW_LIMITED && b == FW_NONE) || (a == FW_NONE && b == FW_LIMITED))
}

/// BPR volume-delay function: travel-time multiplier for a link.
pub fn congestion_factor(vol: f32, cap: f32) -> f32 {
    let r = (vol / cap).max(0.0);
    (1.0 + 0.15 * r.powi(4)).min(8.0)
}

/// Per-tile network description used by the search.
pub struct Net {
    pub road: Vec<bool>,
    pub tram: Vec<bool>,
    /// Expressway tiles (`FW_*`).
    pub freeway: Vec<u8>,
    /// Minutes to enter this tile by car (congestion + crossings included).
    pub car_cost: Vec<f32>,
    /// Minutes to enter this tile by streetcar (shares the lane with cars).
    pub ride_cost: Vec<f32>,
}

impl Net {
    pub fn new() -> Self {
        Net {
            road: vec![false; N],
            tram: vec![false; N],
            freeway: vec![FW_NONE; N],
            car_cost: vec![CAR_MIN; N],
            ride_cost: vec![RIDE_MIN; N],
        }
    }
}

impl Default for Net {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Search {
    dist: Vec<f32>,
    prev: Vec<u32>,
    stamp: Vec<u32>,
    done: Vec<u32>,
    cur: u32,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl Default for Search {
    fn default() -> Self {
        Self::new()
    }
}

pub fn neighbors(i: usize) -> impl Iterator<Item = usize> {
    let x = (i % W) as i32;
    let y = (i / W) as i32;
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter_map(move |(dx, dy)| {
            let nx = x + dx;
            let ny = y + dy;
            if nx >= 0 && ny >= 0 && (nx as usize) < W && (ny as usize) < H {
                Some(ny as usize * W + nx as usize)
            } else {
                None
            }
        })
}

impl Search {
    pub fn new() -> Self {
        Search {
            dist: vec![f32::INFINITY; N * MODES],
            prev: vec![u32::MAX; N * MODES],
            stamp: vec![0; N * MODES],
            done: vec![0; N * MODES],
            cur: 0,
            heap: BinaryHeap::new(),
        }
    }

    pub fn dist(&self, state: usize) -> f32 {
        if self.stamp[state] == self.cur {
            self.dist[state]
        } else {
            f32::INFINITY
        }
    }

    /// Best time to reach a tile without a car (walk or streetcar).
    pub fn transit_dist(&self, tile: usize) -> f32 {
        self.dist(tile * MODES + WALK).min(self.dist(tile * MODES + RIDE))
    }

    fn relax(&mut self, s: usize, d: f32, from: u32) {
        if self.done[s] == self.cur {
            return;
        }
        if self.stamp[s] != self.cur || d < self.dist[s] {
            self.stamp[s] = self.cur;
            self.dist[s] = d;
            self.prev[s] = from;
            self.heap.push(Reverse(((d * 100.0) as u32, s as u32)));
        }
    }

    /// Dijkstra over (tile, mode) states. `seeds` are (tile, mode, start time).
    /// `visit` is called once per settled state with (tile, mode, time); return
    /// false to stop early. States beyond `limit` minutes are not explored.
    pub fn run<F: FnMut(usize, usize, f32) -> bool>(
        &mut self,
        net: &Net,
        seeds: &[(usize, usize, f32)],
        limit: f32,
        mut visit: F,
    ) {
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 {
            self.stamp.iter_mut().for_each(|s| *s = u32::MAX);
            self.done.iter_mut().for_each(|s| *s = u32::MAX);
            self.cur = 1;
        }
        self.heap.clear();
        for &(t, m, c) in seeds {
            if net.road[t] && (m != RIDE || net.tram[t]) {
                self.relax(t * MODES + m, c, u32::MAX);
            }
        }
        while let Some(Reverse((_, s))) = self.heap.pop() {
            let s = s as usize;
            if self.done[s] == self.cur {
                continue; // stale entry
            }
            self.done[s] = self.cur;
            let d = self.dist[s];
            if d > limit {
                break;
            }
            let tile = s / MODES;
            let mode = s % MODES;
            if !visit(tile, mode, d) {
                break;
            }
            let su = s as u32;
            match mode {
                WALK => {
                    for j in neighbors(tile) {
                        // No walking on an expressway (but across at an interchange).
                        if net.road[j] && net.freeway[j] != FW_LIMITED {
                            self.relax(j * MODES + WALK, d + WALK_MIN, su);
                        }
                    }
                    if net.tram[tile] {
                        self.relax(tile * MODES + RIDE, d + TRAM_WAIT, su);
                    }
                }
                RIDE => {
                    for j in neighbors(tile) {
                        if net.tram[j] {
                            self.relax(j * MODES + RIDE, d + net.ride_cost[j], su);
                        }
                    }
                    self.relax(tile * MODES + WALK, d, su);
                }
                _ => {
                    for j in neighbors(tile) {
                        if net.road[j] && freeway_ok(net.freeway[tile], net.freeway[j]) {
                            self.relax(j * MODES + CAR, d + net.car_cost[j], su);
                        }
                    }
                }
            }
        }
        self.heap.clear();
    }

    /// Walk the predecessor chain from `state` back to a seed, calling `f` with
    /// (tile, mode) for every state on the path (including the end state).
    pub fn trace<F: FnMut(usize, usize)>(&self, state: usize, mut f: F) {
        let mut s = state as u32;
        let mut guard = 0;
        while s != u32::MAX && guard < N * MODES {
            let su = s as usize;
            if self.stamp[su] != self.cur {
                break;
            }
            f(su / MODES, su % MODES);
            s = self.prev[su];
            guard += 1;
        }
    }
}
