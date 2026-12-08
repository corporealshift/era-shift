//! Visual-only traffic: people on foot, wagons, motorcars, trucks, streetcars
//! and trains that wander the network in numbers that follow the sim's
//! traffic. Walkers keep to the sidewalks, in numbers that follow how many
//! people the sim has walking to work (most of the town before the
//! streetcar and the car), along the streets they walk. They don't
//! feed back into the sim; the sim's aggregate model is the truth.

use crate::mesh::*;
use crate::models::Model;
use crate::scene::{Instance, tile_centre};
use era_sim::traffic::neighbors;
use era_sim::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VKind {
    Wagon,
    Car(u8),
    Truck,
    Streetcar,
    Train,
    /// Someone on foot: their look (see `Model::Pedestrian`).
    Walker(u8),
}

#[derive(Clone, Debug)]
pub struct Vehicle {
    pub kind: VKind,
    prev: usize,
    cur: usize,
    next: usize,
    /// Progress across the current tile, 0..1.
    t: f32,
    life: f32,
    /// Recent tiles for trains (cars trail behind the engine).
    trail: Vec<usize>,
    cars: u8,
    /// Which sidewalk a walker keeps to (+1 right, -1 left).
    side: f32,
    /// A walker's own pace (1 average), how far across the pavement they
    /// keep, and where they are in the walk cycle (cycles).
    pace: f32,
    lane: f32,
    phase: f32,
}

pub struct Traffic {
    pub vehicles: Vec<Vehicle>,
    rng: u64,
}

impl Default for Traffic {
    fn default() -> Self {
        Self::new(12345)
    }
}

fn on_road(w: &World, i: usize) -> bool {
    w.tiles[i].kind.is_road() && w.tiles[i].connected
}
fn on_tram(w: &World, i: usize) -> bool {
    on_road(w, i) && w.tiles[i].streetcar
}
fn on_rail(w: &World, i: usize) -> bool {
    w.tiles[i].kind.is_rail()
}

impl Traffic {
    pub fn new(seed: u64) -> Self {
        Traffic {
            vehicles: Vec::new(),
            rng: seed.max(1),
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn pick<F: Fn(usize) -> f32>(&mut self, weight: F) -> Option<usize> {
        let total: f32 = (0..N).map(&weight).sum();
        if total <= 0.0 {
            return None;
        }
        let mut r = self.rand() * total;
        let mut last = None;
        for i in 0..N {
            let wt = weight(i);
            if wt <= 0.0 {
                continue;
            }
            last = Some(i);
            r -= wt;
            if r <= 0.0 {
                return Some(i);
            }
        }
        last
    }

    /// Next tile from `cur` coming from `prev`, preferring busy links (for
    /// walkers, the streets people walk).
    fn choose_next(
        &mut self,
        w: &World,
        prev: usize,
        cur: usize,
        ok: &dyn Fn(usize) -> bool,
        walk: bool,
    ) -> usize {
        let opts: Vec<usize> = neighbors(cur).filter(|&j| ok(j) && j != prev).collect();
        if opts.is_empty() {
            return if ok(prev) { prev } else { cur };
        }
        let weights: Vec<f32> = opts
            .iter()
            .map(|&j| if walk { 0.4 + w.tiles[j].walkers.min(200.0) / 30.0 } else { 0.4 + w.tiles[j].vol.min(60.0) / 10.0 })
            .collect();
        let total: f32 = weights.iter().sum();
        let mut r = self.rand() * total;
        for (k, &j) in opts.iter().enumerate() {
            r -= weights[k];
            if r <= 0.0 {
                return j;
            }
        }
        *opts.last().unwrap()
    }

    /// How many of each kind should be on the map now.
    pub fn targets(w: &World) -> [(VKind, usize); 6] {
        let road_vol: f32 = (0..N)
            .filter(|&i| on_road(w, i))
            .map(|i| w.tiles[i].vol)
            .sum();
        let busy = (road_vol / 5.0 + w.stats.pop as f32 / 120.0).min(260.0);
        let cars = w.car_share() / 0.7;
        let trucks = w.truck_share() * 0.35;
        let n_car = (busy * cars * (1.0 - trucks)) as usize;
        let n_truck = (busy * trucks) as usize;
        let n_wagon = (busy * (1.0 - cars).max(0.0) * 0.6) as usize;
        let tram_tiles = (0..N).filter(|&i| on_tram(w, i)).count();
        let riders: f32 = (0..N).map(|i| w.tiles[i].riders).sum();
        let n_tram = if tram_tiles > 1 {
            (tram_tiles / 10).max(1) + (riders / 400.0) as usize
        } else {
            0
        };
        let freight: f32 = (0..N)
            .filter(|&i| w.tiles[i].kind == Kind::Rail)
            .map(|i| w.tiles[i].vol)
            .sum();
        let rail_tiles = (0..N).filter(|&i| on_rail(w, i)).count();
        let n_train = if rail_tiles > 4 {
            (1 + (freight / 300.0) as usize).min(4)
        } else {
            0
        };
        // People on foot: the walk to work along each street, and the town
        // out on errands (as many as walk, of those going anywhere).
        let st = &w.stats;
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let walk_share = st.walk_trips as f32 / trips;
        let flow: f32 = (0..N).filter(|&i| on_road(w, i)).map(|i| w.tiles[i].walkers).sum();
        let n_walk = ((flow / 40.0) + st.pop as f32 * (0.2 + walk_share) / 60.0).min(220.0) as usize;
        [
            (VKind::Walker(0), n_walk),
            (VKind::Car(0), n_car),
            (VKind::Truck, n_truck),
            (VKind::Wagon, n_wagon),
            (VKind::Streetcar, n_tram.min(12)),
            (VKind::Train, n_train),
        ]
    }

    fn valid(&self, w: &World, v: &Vehicle) -> bool {
        let ok = |i: usize| match v.kind {
            VKind::Streetcar => on_tram(w, i),
            VKind::Train => on_rail(w, i),
            _ => on_road(w, i),
        };
        ok(v.cur) && ok(v.next)
    }

    /// Advance the animation by `dt` seconds.
    pub fn update(&mut self, w: &World, dt: f32) {
        // Drop vehicles whose road vanished or whose time is up.
        let mut vs = std::mem::take(&mut self.vehicles);
        vs.retain(|v| v.life > 0.0 && self.valid(w, v));
        self.vehicles = vs;
        // Match target counts.
        for (kind, target) in Self::targets(w) {
            let same =
                |v: &Vehicle| std::mem::discriminant(&v.kind) == std::mem::discriminant(&kind);
            let have = self.vehicles.iter().filter(|v| same(v)).count();
            if have > target {
                let mut extra = have - target;
                self.vehicles.retain(|v| {
                    if extra > 0 && same(v) && v.t > 0.9 {
                        extra -= 1;
                        false
                    } else {
                        true
                    }
                });
            } else {
                for _ in 0..(target - have).min(6) {
                    self.spawn(w, kind);
                }
            }
        }
        // Who is where, by lane, so vehicles queue instead of overlapping.
        let lane_of = |k: VKind| match k {
            VKind::Train => 2u8,
            VKind::Streetcar => 1,
            VKind::Walker(_) => 3,
            _ => 0,
        };
        let mut lanes: std::collections::HashMap<(u8, usize, usize), Vec<f32>> =
            std::collections::HashMap::new();
        for v in &self.vehicles {
            lanes
                .entry((lane_of(v.kind), v.cur, v.next))
                .or_default()
                .push(v.t);
        }
        // Distance (in tiles) to the vehicle ahead in the same lane.
        let gap_ahead = |v: &Vehicle| -> f32 {
            let l = lane_of(v.kind);
            let mut best = f32::MAX;
            if let Some(ts) = lanes.get(&(l, v.cur, v.next)) {
                for &t in ts {
                    if t > v.t + 1e-4 {
                        best = best.min(t - v.t);
                    }
                }
            }
            for ((ll, c, n), ts) in lanes.iter() {
                if *ll == l && *c == v.next && *n != v.cur {
                    for &t in ts {
                        // Only those heading on, not coming back towards us.
                        best = best.min(1.0 - v.t + t);
                    }
                }
            }
            best
        };
        // Move.
        for k in 0..self.vehicles.len() {
            let v = self.vehicles[k].clone();
            let tile = &w.tiles[v.cur];
            let base = match v.kind {
                VKind::Wagon => 0.45,
                VKind::Car(_) => 1.3,
                VKind::Truck => 0.9,
                VKind::Streetcar => 0.8,
                VKind::Train => 1.6,
                VKind::Walker(_) => 0.13,
            };
            let slow = if matches!(v.kind, VKind::Train | VKind::Walker(_)) {
                1.0
            } else {
                tile.congestion_factor().min(6.0)
            };
            let mut nv = v.clone();
            let mut step = dt * base * v.pace / slow;
            // (People on the sidewalk step round each other.)
            if !matches!(v.kind, VKind::Train | VKind::Walker(_)) {
                let spacing = match v.kind {
                    VKind::Streetcar => 0.75,
                    VKind::Truck => 0.42,
                    _ => 0.34,
                };
                let room = gap_ahead(&v) - spacing;
                step = step.min(room.max(0.0));
            }
            nv.t += step;
            nv.life -= dt;
            if let VKind::Walker(look) = v.kind {
                nv.phase = (nv.phase + step / crate::models::ped_cycle(look)).fract();
            }
            while nv.t >= 1.0 {
                nv.t -= 1.0;
                let ok: Box<dyn Fn(usize) -> bool> = match v.kind {
                    VKind::Streetcar => Box::new(|i| on_tram(w, i)),
                    VKind::Train => Box::new(|i| on_rail(w, i)),
                    _ => Box::new(|i| on_road(w, i)),
                };
                let nn = self.choose_next(w, nv.cur, nv.next, &*ok, matches!(v.kind, VKind::Walker(_)));
                nv.trail.push(nv.cur);
                if nv.trail.len() > 8 {
                    nv.trail.remove(0);
                }
                nv.prev = nv.cur;
                nv.cur = nv.next;
                nv.next = nn;
            }
            self.vehicles[k] = nv;
        }
    }

    fn spawn(&mut self, w: &World, kind: VKind) {
        let ok: Box<dyn Fn(usize) -> bool> = match kind {
            VKind::Streetcar => Box::new(|i| on_tram(w, i)),
            VKind::Train => Box::new(|i| on_rail(w, i)),
            _ => Box::new(|i| on_road(w, i)),
        };
        let start = match kind {
            // Trains enter from the map edge.
            VKind::Train => self.pick(|i| if ok(i) && on_edge(i) { 1.0 } else { 0.0 }),
            // People set out from where they live and walk.
            VKind::Walker(_) => self.pick(|i| if ok(i) { 0.2 + w.tiles[i].walkers.min(200.0) / 20.0 } else { 0.0 }),
            _ => self.pick(|i| {
                if ok(i) {
                    0.3 + w.tiles[i].vol.min(60.0)
                } else {
                    0.0
                }
            }),
        };
        let Some(cur) = start else { return };
        let prev = cur;
        let walk = matches!(kind, VKind::Walker(_));
        let next = self.choose_next(w, prev, cur, &*ok, walk);
        let kind = match kind {
            VKind::Car(_) => VKind::Car((self.rand() * 4.0) as u8 % 4),
            // Clothes follow the years: the motor-age look comes in from
            // 1915 over a decade.
            // Clothes follow the years, some people a few years behind.
            VKind::Walker(_) => {
                let y = w.year_f() - self.rand() * 8.0;
                let era = [1915.0, 1945.0, 1970.0, 2000.0].iter().filter(|&&e| y >= e).count() as u8;
                let mut look = era * 4 + (self.rand() * 4.0) as u8 % 4;
                // Runners are the odd one out.
                if crate::models::ped_runs(look) && self.rand() < 0.65 {
                    look = era * 4 + (self.rand() * 3.0) as u8 % 3;
                }
                VKind::Walker(look)
            }
            k => k,
        };
        let life = match kind {
            VKind::Train => 60.0,
            VKind::Streetcar => 40.0,
            VKind::Walker(_) => 12.0 + self.rand() * 20.0,
            _ => 6.0 + self.rand() * 14.0,
        };
        let side = if self.rand() < 0.5 { 1.0 } else { -1.0 };
        let cars = if kind == VKind::Train {
            3 + (self.rand() * 5.0) as u8
        } else {
            0
        };
        let t = self.rand();
        let pace = match kind {
            VKind::Walker(l) if crate::models::ped_runs(l) => 2.1,
            VKind::Walker(_) => 0.78 + 0.42 * self.rand(),
            _ => 1.0,
        };
        // On the pavement (0.44 or 0.4 to 0.5 from the middle of the road).
        let lane = 0.455 + 0.03 * self.rand();
        let phase = self.rand();
        self.vehicles.push(Vehicle {
            kind,
            prev,
            cur,
            next,
            t,
            life,
            trail: Vec::new(),
            cars,
            side,
            pace,
            lane,
            phase,
        });
    }

    /// Position and heading on a smooth curve through tile `cur`.
    fn pose(prev: usize, cur: usize, next: usize, t: f32, lane: f32) -> (V3, f32) {
        let (p, d) = Self::centre_pose(prev, cur, next, t);
        let right = [-d[2], 0.0, d[0]];
        (add(p, scale(right, lane)), d[0].atan2(d[2]))
    }

    /// The centre of the tile path through `cur`, and the heading.
    fn centre_pose(prev: usize, cur: usize, next: usize, t: f32) -> (V3, V3) {
        let c = tile_centre(cur);
        let a = scale(add(tile_centre(prev), c), 0.5);
        let b = scale(add(tile_centre(next), c), 0.5);
        let a = if prev == cur {
            sub(scale(c, 2.0), b)
        } else {
            a
        };
        let b = if next == cur {
            sub(scale(c, 2.0), a)
        } else {
            b
        };
        let u = 1.0 - t;
        let p = add(add(scale(a, u * u), scale(c, 2.0 * u * t)), scale(b, t * t));
        let d = add(scale(sub(c, a), 2.0 * u), scale(sub(b, c), 2.0 * t));
        (p, normalize([d[0], 0.0, d[2]]))
    }

    pub fn instances(&self) -> Vec<Instance> {
        self.instances_on(None)
    }

    /// Instances, with road traffic laid onto the road graph's curves.
    pub fn instances_on(&self, roads: Option<&crate::roadmesh::RoadIndex>) -> Vec<Instance> {
        let mut out = Vec::new();
        for v in &self.vehicles {
            let lane = match v.kind {
                VKind::Streetcar | VKind::Train => 0.0,
                VKind::Walker(_) => v.lane * v.side,
                _ => 0.14,
            };
            let (p, yaw) = match roads {
                Some(r) if v.kind != VKind::Train => {
                    let (c, d) = Self::centre_pose(v.prev, v.cur, v.next, v.t);
                    r.lay(c, d, lane)
                }
                _ => Self::pose(v.prev, v.cur, v.next, v.t, lane),
            };
            let y = match v.kind {
                VKind::Train => 0.03,
                VKind::Walker(_) => 0.016,
                _ => 0.006,
            };
            let model = match v.kind {
                // The frame follows the distance walked, so feet don't slide.
                VKind::Walker(look) => {
                    let f = (v.phase * crate::models::PED_FRAMES as f32) as u8 % crate::models::PED_FRAMES;
                    Model::Pedestrian(look * crate::models::PED_FRAMES + f)
                }
                VKind::Wagon => Model::Wagon,
                VKind::Car(c) => Model::Car(c),
                VKind::Truck => Model::Truck,
                VKind::Streetcar => Model::Streetcar,
                VKind::Train => Model::Locomotive,
            };
            let mut inst = Instance::new(model, [p[0], y, p[2]], yaw);
            if matches!(v.kind, VKind::Walker(_)) {
                // People differ in height a little.
                let k = 0.93 + (v.lane - 0.455) * 4.6;
                inst.scale = [k, k, k];
            }
            out.push(inst);
            // Train cars follow along the trail, one per half tile behind.
            if v.kind == VKind::Train {
                let mut path: Vec<usize> = v.trail.clone();
                path.push(v.cur);
                path.push(v.next);
                let n = path.len();
                for k in 1..=v.cars as usize {
                    // (The first car leaves room for the tender.)
                    let back = v.t - 0.5 * k as f32 - 0.2;
                    let steps = (-back).ceil().max(0.0) as usize;
                    let tt = back + steps as f32;
                    if n < steps + 3 {
                        break;
                    }
                    let ci = n - 2 - steps;
                    let (prev, cur, next) = (path[ci.saturating_sub(1)], path[ci], path[ci + 1]);
                    let (q, qy) = Self::pose(prev, cur, next, tt, 0.0);
                    out.push(Instance::new(
                        Model::Boxcar((k % 4) as u8),
                        [q[0], 0.03, q[2]],
                        qy,
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> World {
        let mut w = World::new(5);
        demo_town(&mut w);
        for _ in 0..12 * 33 {
            w.tick();
        }
        w
    }

    #[test]
    fn vehicles_stay_on_their_networks() {
        let w = town();
        let mut tr = Traffic::new(9);
        for _ in 0..600 {
            tr.update(&w, 1.0 / 30.0);
            for v in &tr.vehicles {
                let ok = match v.kind {
                    VKind::Streetcar => on_tram(&w, v.cur),
                    VKind::Train => on_rail(&w, v.cur),
                    _ => on_road(&w, v.cur),
                };
                assert!(ok, "{:?} off its network at {}", v.kind, v.cur);
            }
        }
        let kinds: Vec<VKind> = tr.vehicles.iter().map(|v| v.kind).collect();
        assert!(
            kinds.iter().any(|k| matches!(k, VKind::Car(_))),
            "cars by 1918"
        );
        assert!(kinds.contains(&VKind::Streetcar));
        assert!(kinds.contains(&VKind::Train));
        assert!(!tr.instances().is_empty());
    }

    #[test]
    fn traffic_queues_without_overlapping() {
        let mut w = town();
        w.money = 1e7;
        while w.year() < 1925 && w.collapsed.is_none() {
            w.tick();
        }
        let mut tr = Traffic::new(3);
        for _ in 0..1200 {
            tr.update(&w, 1.0 / 30.0);
        }
        let road: Vec<&Vehicle> = tr
            .vehicles
            .iter()
            .filter(|v| matches!(v.kind, VKind::Car(_) | VKind::Truck | VKind::Wagon))
            .collect();
        assert!(tr.vehicles.iter().any(|v| matches!(v.kind, VKind::Walker(_))), "people walking");
        assert!(road.len() > 10, "some traffic: {}", road.len());
        let mut close = 0;
        for (a, va) in road.iter().enumerate() {
            for vb in road.iter().skip(a + 1) {
                if va.cur == vb.cur && va.next == vb.next && (va.t - vb.t).abs() < 0.2 {
                    close += 1;
                }
            }
        }
        // Freshly spawned vehicles may sit close for a moment; queued ones don't.
        assert!(
            close * 10 <= road.len(),
            "{close} overlapping pairs among {}",
            road.len()
        );
    }

    #[test]
    fn no_motorcars_before_1915() {
        let mut w = World::new(5);
        demo_town(&mut w);
        for _ in 0..60 {
            w.tick();
        }
        let t = Traffic::targets(&w);
        assert!(t[0].1 > 0, "people on foot");
        assert_eq!(t[1].1, 0);
        assert_eq!(t[2].1, 0);
        assert!(t[3].1 > 0, "horse wagons instead");
    }
}
