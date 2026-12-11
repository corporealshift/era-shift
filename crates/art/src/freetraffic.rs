//! Vehicles on the free world's network (visual only, for now): cars,
//! carts and lorries driving the lanes of the roads, keeping to the right
//! and turning through junctions on curves from lane to lane, and trains
//! running the railway. Each picks its way at random at every junction.
//!
//! Vehicles give way at junctions: one approach at a time goes through
//! (those behind it on the same approach may follow on), whoever has
//! waited longest first, and nothing crosses the railway while a train is
//! on the crossing or close to it. At a dead end they turn round.
//!
//! People on foot keep to the sidewalks (the verge of a country lane),
//! crossing at the junctions, in numbers that follow how many people the
//! sim has walking to work (most of the town before the streetcar and the
//! car), as the tile game's did. They set out from where people live and
//! work, and dress for the era.

use crate::freeworld::draw_y;
use crate::scene::Instance;
use crate::Model;
use crate::models::CAR_BODIES;
use era_world::game::Game;
use era_world::geom::*;
use era_world::net::{End, Turn, Way};

/// A segment's lanes, ready to drive: its curve, the stretch between the
/// junctions at its ends, distance along it, and heights.
struct Track {
    bez: Bez,
    way: Way,
    tram: bool,
    /// (t, distance from the start of the stretch, drawn height) along it.
    table: Vec<(f32, f32, f32)>,
}

impl Track {
    fn len(&self) -> f32 {
        self.table.last().map(|q| q.1).unwrap_or(0.0)
    }

    /// The parameter and height at distance s along the stretch.
    fn at(&self, s: f32) -> (f32, f32) {
        let k = self.table.partition_point(|q| q.1 < s);
        if k == 0 {
            return (self.table[0].0, self.table[0].2);
        }
        if k >= self.table.len() {
            let q = self.table[self.table.len() - 1];
            return (q.0, q.2);
        }
        let (a, b) = (self.table[k - 1], self.table[k]);
        let f = if b.1 > a.1 { (s - a.1) / (b.1 - a.1) } else { 0.0 };
        (a.0 + (b.0 - a.0) * f, a.2 + (b.2 - a.2) * f)
    }

    /// How steeply the way climbs at distance s along it, counted in the
    /// direction of travel: rise over run across a car's length.
    fn climb(&self, fwd: bool, s: f32) -> f32 {
        let l = self.len();
        let s = if fwd { s } else { l - s };
        let (a, b) = ((s - HALF_CAR).clamp(0.0, l), (s + HALF_CAR).clamp(0.0, l));
        if b - a < 1e-3 {
            return 0.0;
        }
        let rise = (self.at(b).1 - self.at(a).1) / (b - a);
        if fwd { rise } else { -rise }
    }

    /// Distance along the stretch at parameter t.
    fn s_at(&self, t: f32) -> f32 {
        let k = self.table.partition_point(|q| q.0 < t).min(self.table.len() - 1);
        self.table[k].1
    }

    /// Where lane `lane` of the direction `fwd` is at distance s along
    /// the stretch (counted in the direction of travel): point, heading,
    /// height.
    fn pose(&self, fwd: bool, lane: usize, s: f32) -> (P, P, f32) {
        let l = self.len();
        let s = if fwd { s } else { l - s };
        let (t, y) = self.at(s.clamp(0.0, l));
        let mut d = norm(tangent(&self.bez, t));
        if !fwd {
            d = mul(d, -1.0);
        }
        let o = if self.way == Way::Rail {
            0.0
        } else if lane == WALK_LANE {
            // The sidewalk on the right, or the verge of a lane.
            let w = self.way.sidewalk();
            if w > 0.0 { self.way.half() - w * 0.5 } else { self.way.half() - 0.06 }
        } else if lane == WALK_LANE_LEFT {
            let w = self.way.sidewalk();
            -(if w > 0.0 { self.way.half() - w * 0.5 } else { self.way.half() - 0.06 })
        } else if lane == TRAM_LANE {
            // On the streetcar track: the middle, or by the median (on
            // the left of the way as drawn).
            let m = self.way.median() * 0.5;
            let o = if m > 0.0 { m + 0.12 } else { 0.0 };
            if fwd { -o } else { o }
        } else {
            self.way.lane_offset(lane)
        };
        (add(eval(&self.bez, t), mul(right(d), o)), d, y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A car and its model (`Model::Car`): its era and body.
    Car(u8),
    /// A lorry of its era, a train behind an engine of its era.
    Truck(u8),
    Wagon,
    Train(u8),
    Tram,
    /// Someone on foot, and their look (see `Model::Pedestrian`).
    Walker(u8),
}

/// The lane a streetcar keeps to: its track.
const TRAM_LANE: usize = usize::MAX;
/// The sidewalks a walker keeps to: on the right of their way, or the left.
const WALK_LANE: usize = usize::MAX - 1;
const WALK_LANE_LEFT: usize = usize::MAX - 2;

/// Half a car's length: how far ahead and behind the way's climb is read
/// to tilt it.
const HALF_CAR: f32 = 0.14;

/// Walking pace, units a second (running looks go faster).
const WALK_SPEED: f32 = 0.13;

/// A vehicle whose time is past in `year`: a car or lorry older than any
/// still about (built more than sixteen or twenty years ago), a steam
/// engine once the diesels have taken over.
fn stale(kind: Kind, year: i32) -> bool {
    use crate::models::{car_era, loco_era, truck_era};
    match kind {
        Kind::Car(m) => m / CAR_BODIES < car_era(year - 16),
        Kind::Truck(e) => e < truck_era(year - 20),
        Kind::Train(e) => e < loco_era(year - 8),
        _ => false,
    }
}

/// Where people walk: roads with sidewalks, and country lanes (not
/// expressways or the railway).
fn walkable(w: Way) -> bool {
    w.is_road() && w != Way::Expressway
}

#[derive(Clone, Debug)]
struct Vehicle {
    kind: Kind,
    seg: usize,
    fwd: bool,
    lane: usize,
    s: f32,
    speed: f32,
    /// Going through a junction: the curve across it and how far along.
    turning: Option<(Bez, f32, f32, f32, f32)>,
    /// A walker's stride: walk cycles so far (the frame follows it, so
    /// feet don't slide).
    phase: f32,
    /// Seconds left before a walker goes indoors (another sets out
    /// somewhere else); vehicles keep going.
    life: f32,
    /// Going through a junction: its node and the segment it came from.
    via: Option<(usize, usize)>,
    /// Seconds waiting to go into a junction.
    wait: f32,
}

/// The traffic on the free world's network.
#[derive(Default)]
pub struct FreeTraffic {
    key: u64,
    tracks: Vec<Track>,
    vehicles: Vec<Vehicle>,
    seed: u64,
}

impl FreeTraffic {
    pub fn new(seed: u64) -> Self {
        FreeTraffic { seed: seed | 1, ..Default::default() }
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Rebuild the lanes when the network changes, and keep a few vehicles
    /// on it (more on longer networks); then move them on by dt seconds.
    pub fn update(&mut self, g: &Game, dt: f32) {
        let key = crate::ways::key(g);
        if key != self.key || self.tracks.len() != g.net.segs.len() {
            self.key = key;
            self.rebuild(g);
        }
        // Enough vehicles for the roads there are.
        let road_len: f32 = self.tracks.iter().filter(|t| t.way.is_road()).map(|t| t.len()).sum();
        let rail_len: f32 = self.tracks.iter().filter(|t| t.way == Way::Rail).map(|t| t.len()).sum();
        // A few carts and cars about town anywhere, and more where the
        // sim's commuters and trucks drive (their volume on each segment).
        let busy: f32 = g.net.segs.iter().enumerate().filter(|(s, sg)| sg.way.is_road() && *s < self.tracks.len()).map(|(s, sg)| sg.vol * self.tracks[s].len()).sum();
        let want_cars = ((road_len / 12.0 + busy / 30.0) as usize).min(600);
        let want_trains = if rail_len > 20.0 { 1 + (rail_len / 150.0) as usize } else { 0 };
        // Streetcars: one for every 10 units of line, more as they fill.
        let tram_segs: Vec<usize> = (0..self.tracks.len()).filter(|&s| self.tracks[s].tram && self.tracks[s].len() > 0.3).collect();
        let tram_len: f32 = tram_segs.iter().map(|&s| self.tracks[s].len()).sum();
        let riders: f32 = tram_segs.iter().map(|&s| g.net.segs[s].riders).fold(0.0, f32::max);
        let want_trams = if tram_len > 0.0 { ((tram_len / 10.0) * (1.0 + riders / 60.0).min(2.0)).ceil() as usize } else { 0 };
        let trams = self.vehicles.iter().filter(|v| v.kind == Kind::Tram).count();
        if trams < want_trams {
            let seg = tram_segs[(self.rand() * tram_segs.len() as f32) as usize % tram_segs.len()];
            let s = self.rand() * self.tracks[seg].len();
            let fwd = self.rand() < 0.5;
            // Not on top of another.
            if !self.vehicles.iter().any(|v| v.kind == Kind::Tram && v.seg == seg && (v.s - s).abs() < 1.5) {
                self.vehicles.push(Vehicle { kind: Kind::Tram, seg, fwd, lane: TRAM_LANE, s, speed: 0.9, turning: None, phase: 0.0, life: f32::INFINITY, via: None, wait: 0.0 });
            }
        } else if trams > want_trams
            && let Some(k) = self.vehicles.iter().position(|v| v.kind == Kind::Tram)
        {
            self.vehicles.swap_remove(k);
        }
        let year = g.year();
        self.walkers(g, dt);
        let (cars, trains) = self.vehicles.iter().fold((0, 0), |(c, t), v| match v.kind {
            Kind::Train(_) => (c, t + 1),
            Kind::Tram | Kind::Walker(_) => (c, t),
            _ => (c + 1, t),
        });
        if cars < want_cars || trains < want_trains {
            let train = trains < want_trains;
            let pick: Vec<usize> = (0..self.tracks.len()).filter(|&s| (self.tracks[s].way == Way::Rail) == train && self.tracks[s].len() > 0.3).collect();
            if !pick.is_empty() {
                // Busier segments get more (by volume along their length).
                let weights: Vec<f32> = pick.iter().map(|&s| self.tracks[s].len() * (0.4 + g.net.segs.get(s).map(|x| x.vol).unwrap_or(0.0))).collect();
                let total: f32 = weights.iter().sum();
                let mut r = self.rand() * total;
                let mut seg = pick[0];
                for (&s, &w) in pick.iter().zip(&weights) {
                    r -= w;
                    seg = s;
                    if r <= 0.0 {
                        break;
                    }
                }
                let fwd = self.rand() < 0.5;
                let lanes = self.tracks[seg].way.lanes();
                let lane = (self.rand() * lanes as f32) as usize % lanes;
                let r = self.rand();
                let kind = if train {
                    // Diesels take over through the fifties.
                    Kind::Train(crate::models::loco_era(year - (self.rand() * 8.0) as i32))
                } else if year < 1905 {
                    if r < 0.85 { Kind::Wagon } else { Kind::Car(self.car_model(year)) }
                } else if r < 0.15 {
                    Kind::Truck(crate::models::truck_era(year - (self.rand() * self.rand() * 20.0) as i32))
                } else if year < 1915 && r < 0.5 {
                    Kind::Wagon
                } else {
                    Kind::Car(self.car_model(year))
                };
                let s = self.rand() * self.tracks[seg].len();
                let speed = 0.75 + 0.5 * self.rand();
                self.vehicles.push(Vehicle { kind, seg, fwd, lane, s, speed, turning: None, phase: 0.0, life: f32::INFINITY, via: None, wait: 0.0 });
            }
        } else if cars > want_cars + 2 {
            if let Some(k) = self.vehicles.iter().position(|v| !matches!(v.kind, Kind::Train(_) | Kind::Tram | Kind::Walker(_))) {
                self.vehicles.swap_remove(k);
            }
        } else if let Some(k) = self.vehicles.iter().position(|v| v.turning.is_none() && stale(v.kind, year)) {
            // One whose day is past goes off the road (one a frame, a new
            // one coming on in its place).
            self.vehicles.swap_remove(k);
        }
        self.advance(g, dt);
    }

    /// Move everything on by dt seconds, keeping gaps and giving way.
    fn advance(&mut self, g: &Game, dt: f32) {
        // Keep a gap: a vehicle with another just ahead in its lane waits.
        let held: Vec<bool> = (0..self.vehicles.len())
            .map(|k| {
                let v = &self.vehicles[k];
                !matches!(v.kind, Kind::Walker(_))
                    && v.turning.is_none()
                    && self.vehicles.iter().enumerate().any(|(j, o)| {
                        let gap = match (v.kind, o.kind) {
                            (Kind::Train(_), _) | (_, Kind::Train(_)) => 2.6,
                            (Kind::Tram, Kind::Tram) => 1.5,
                            _ => 0.42,
                        };
                        j != k && o.turning.is_none() && o.seg == v.seg && o.fwd == v.fwd && o.lane == v.lane && o.s > v.s && o.s - v.s < gap
                    })
            })
            .collect();
        let gated = self.give_way(g);
        for k in 0..self.vehicles.len() {
            if gated[k] {
                self.vehicles[k].wait += dt;
            } else if !held[k] {
                self.step(g, k, dt);
            }
        }
    }

    /// Which vehicles must wait at a junction's mouth: one approach at a
    /// time through a junction (those behind on the same approach follow
    /// on, unless another approach has waited a while), the longest
    /// waiting first; and none over a level crossing with a train on it or
    /// near (the length of its cars behind it).
    fn give_way(&self, g: &Game) -> Vec<bool> {
        use std::collections::{HashMap, HashSet};
        let n = self.vehicles.len();
        let mut gate = vec![false; n];
        let mut busy: HashMap<usize, usize> = HashMap::new();
        let mut trains: HashSet<usize> = HashSet::new();
        for v in &self.vehicles {
            if let Some((node, from)) = v.via {
                match v.kind {
                    Kind::Walker(_) => {}
                    Kind::Train(_) => {
                        trains.insert(node);
                    }
                    _ => {
                        busy.insert(node, from);
                    }
                }
            }
            if matches!(v.kind, Kind::Train(_)) && v.seg < self.tracks.len() {
                let len = self.tracks[v.seg].len();
                if len - v.s < 1.0 {
                    trains.insert(g.net.node_of(End { seg: v.seg, at_a: !v.fwd }));
                }
                if v.s < 2.4 {
                    trains.insert(g.net.node_of(End { seg: v.seg, at_a: v.fwd }));
                }
            }
        }
        // Those at a junction's mouth, the longest waiting first.
        let mut mouth: Vec<(usize, usize)> = (0..n)
            .filter_map(|k| {
                let v = &self.vehicles[k];
                (!matches!(v.kind, Kind::Walker(_) | Kind::Train(_)) && v.turning.is_none() && v.s >= self.tracks[v.seg].len() - 0.08).then(|| (k, g.net.node_of(End { seg: v.seg, at_a: !v.fwd })))
            })
            .collect();
        mouth.sort_by(|a, b| self.vehicles[b.0].wait.total_cmp(&self.vehicles[a.0].wait));
        let longest = |node: usize, seg: usize| mouth.iter().filter(|&&(k, m)| m == node && self.vehicles[k].seg != seg).map(|&(k, _)| self.vehicles[k].wait).fold(0.0f32, f32::max);
        for &(k, node) in &mouth {
            let v = &self.vehicles[k];
            if trains.contains(&node) {
                gate[k] = true;
                continue;
            }
            match busy.get(&node) {
                Some(&from) if from != v.seg => gate[k] = true,
                Some(_) => gate[k] = longest(node, v.seg) > 1.5,
                None => {
                    busy.insert(node, v.seg);
                }
            }
        }
        gate
    }

    /// Keep as many people on foot as the town has out walking, as the
    /// tile game had: one for every 60 people (more where most walk), and
    /// the walk to work (each walker to work counted along the eight or so
    /// lengths they walk, one on the street for every 40), up to 220. A new
    /// one sets out from a building, on the sidewalk in front of it, and
    /// goes indoors again after half a minute or so.
    fn walkers(&mut self, g: &Game, dt: f32) {
        for v in self.vehicles.iter_mut().filter(|v| matches!(v.kind, Kind::Walker(_))) {
            v.life -= dt;
        }
        self.vehicles.retain(|v| v.life > 0.0);
        let st = &g.town.stats;
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let walk_share = st.walk_trips as f32 / trips;
        let want = ((st.pop as f32 * (0.2 + walk_share) / 60.0 + st.walk_trips as f32 * 8.0 / 40.0) as usize).min(220);
        let have = self.vehicles.iter().filter(|v| matches!(v.kind, Kind::Walker(_))).count();
        if have > want {
            if let Some(k) = self.vehicles.iter().position(|v| matches!(v.kind, Kind::Walker(_))) {
                self.vehicles.swap_remove(k);
            }
            return;
        }
        if have == want {
            return;
        }
        let built: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].building.is_some()).collect();
        if built.is_empty() {
            return;
        }
        let k = built[(self.rand() * built.len() as f32) as usize % built.len()];
        let p = &g.plots[k];
        let front = lerp(p.front[0], p.front[1], 0.5);
        let Some((seg, t, _, _)) = g.net.nearest_on(front, 1.6, |x| walkable(x.way)) else { return };
        if seg >= self.tracks.len() || self.tracks[seg].len() < 0.3 {
            return;
        }
        // The era's clothes (four looks an era), some people a few years
        // behind; runners are the odd one out.
        let y = g.year() as f32 - self.rand() * 8.0;
        let era = [1915.0, 1945.0, 1970.0, 2000.0].iter().filter(|&&e| y >= e).count() as u8;
        let mut look = era * 4 + (self.rand() * 4.0) as u8 % 4;
        if crate::models::ped_runs(look) && self.rand() < 0.65 {
            look = era * 4 + (self.rand() * 3.0) as u8 % 3;
        }
        let fwd = self.rand() < 0.5;
        let sa = self.tracks[seg].s_at(t);
        let len = self.tracks[seg].len();
        let s = if fwd { sa } else { len - sa };
        // On the side the building is on.
        let tr = &self.tracks[seg];
        let (q, d, _) = tr.pose(fwd, WALK_LANE, s.clamp(0.0, len));
        let on_right = dot(sub(front, q), right(d)) > -0.2;
        let lane = if on_right { WALK_LANE } else { WALK_LANE_LEFT };
        let speed = 0.78 + 0.42 * self.rand();
        let phase = self.rand();
        let life = 12.0 + 20.0 * self.rand();
        self.vehicles.push(Vehicle { kind: Kind::Walker(look), seg, fwd, lane, s: s.clamp(0.0, len), speed, turning: None, phase, life, via: None, wait: 0.0 });
    }

    /// A car for the roads in `year`: most a few years old, some up to
    /// sixteen, so each decade's shapes come in over the years after it
    /// starts and the last ones go a while after it ends.
    fn car_model(&mut self, year: i32) -> u8 {
        let built = year - (self.rand() * self.rand() * 17.0) as i32;
        let body = (self.rand() * CAR_BODIES as f32) as u8 % CAR_BODIES;
        crate::models::car_era(built) * CAR_BODIES + body
    }

    fn rebuild(&mut self, g: &Game) {
        let net = &g.net;
        let (_, spans) = net.spans();
        self.tracks = (0..net.segs.len())
            .map(|s| {
                let bez = net.bez(s);
                let pr = net.profile(&g.map, s);
                let (t0, t1) = spans[s];
                let n = ((length(&piece(&bez, t0, t1)) / 0.1).ceil() as usize).max(1);
                let mut table = Vec::with_capacity(n + 1);
                let mut acc = 0.0;
                let mut prev = eval(&bez, t0);
                for k in 0..=n {
                    let t = t0 + (t1 - t0) * k as f32 / n as f32;
                    let p = eval(&bez, t);
                    acc += dist(prev, p);
                    prev = p;
                    let kk = pr.partition_point(|q| q.t < t).min(pr.len() - 1);
                    table.push((t, acc, draw_y(pr[kk].y)));
                }
                Track { bez, way: net.segs[s].way, tram: net.segs[s].tram, table }
            })
            .collect();
        // Vehicles on segments that are gone, or have changed, start again.
        let n = self.tracks.len();
        self.vehicles.retain(|v| v.seg < n && (self.tracks[v.seg].way == Way::Rail) == matches!(v.kind, Kind::Train(_)) && (v.kind != Kind::Tram || self.tracks[v.seg].tram) && (!matches!(v.kind, Kind::Walker(_)) || walkable(self.tracks[v.seg].way)));
        for v in self.vehicles.iter_mut() {
            v.turning = None;
            v.via = None;
            if v.kind != Kind::Tram && !matches!(v.kind, Kind::Walker(_)) {
                v.lane = v.lane.min(self.tracks[v.seg].way.lanes() - 1);
            }
            v.s = v.s.min(self.tracks[v.seg].len());
        }
    }

    fn step(&mut self, g: &Game, k: usize, dt: f32) {
        let r = self.rand();
        let v = &mut self.vehicles[k];
        let tr = &self.tracks[v.seg];
        let top = match v.kind {
            Kind::Walker(look) => WALK_SPEED * if crate::models::ped_runs(look) { 1.8 } else { 1.0 },
            Kind::Wagon => tr.way.speed() * 0.45 * 0.7,
            Kind::Tram => tr.way.speed() * 0.6 * 0.7,
            _ => tr.way.speed() * 0.7,
        };
        let go = top * v.speed * dt;
        if let Kind::Walker(look) = v.kind {
            v.phase += go / crate::models::ped_cycle(look);
        }
        if let Some(turn) = v.turning.as_mut() {
            turn.2 += go;
            if turn.2 >= turn.1 {
                v.turning = None;
                v.via = None;
                v.s = 0.0;
            }
            return;
        }
        v.s += go;
        if v.s < tr.len() {
            return;
        }
        // At the end of the stretch: on through the junction.
        let from = End { seg: v.seg, at_a: !v.fwd };
        let mut links = g.net.links_from(from);
        if v.kind == Kind::Tram {
            // Along the line, or back the way it came at the end of it.
            links.retain(|l| self.tracks[l.to.seg].tram);
            if links.is_empty() {
                v.fwd = !v.fwd;
                v.s = 0.0;
                return;
            }
        }
        if matches!(v.kind, Kind::Walker(_)) {
            // On along the walkable ways; at a dead end, turn round on the
            // same sidewalk (the same side of the street the other way).
            links.retain(|l| walkable(self.tracks[l.to.seg].way) && self.tracks[l.to.seg].len() > 0.05);
            if links.is_empty() {
                v.fwd = !v.fwd;
                v.lane = if v.lane == WALK_LANE { WALK_LANE_LEFT } else { WALK_LANE };
                v.s = 0.0;
                return;
            }
        }
        if links.is_empty() {
            // A dead end: turn round (a train waits at the end of the line).
            if matches!(v.kind, Kind::Train(_)) {
                v.s = tr.len();
            } else {
                v.fwd = !v.fwd;
                v.s = 0.0;
            }
            return;
        }
        let pick = links[(r * links.len() as f32) as usize % links.len()];
        let (p0, d0, y0) = tr.pose(v.fwd, v.lane, tr.len());
        let to = pick.to;
        let nfwd = to.at_a;
        let nt = &self.tracks[to.seg];
        let lane = match pick.turn {
            _ if v.kind == Kind::Tram => TRAM_LANE,
            // Walkers keep to their side of the street.
            _ if matches!(v.kind, Kind::Walker(_)) => v.lane,
            // Turning right keeps to the outside lane, left the inside.
            Turn::Right => nt.way.lanes() - 1,
            Turn::Left => 0,
            _ => v.lane.min(nt.way.lanes() - 1),
        };
        let (p1, d1, y1) = nt.pose(nfwd, lane, 0.0);
        let gap = dist(p0, p1).max(0.05);
        let curve = [p0, add(p0, mul(d0, gap * 0.45)), sub(p1, mul(d1, gap * 0.45)), p1];
        let len = length(&curve);
        v.via = Some((g.net.node_of(from), v.seg));
        v.wait = 0.0;
        v.seg = to.seg;
        v.fwd = nfwd;
        v.lane = lane;
        v.s = 0.0;
        v.turning = Some((curve, len, 0.0, y0, y1));
    }

    /// Where every vehicle is, to draw.
    pub fn instances(&self) -> Vec<Instance> {
        let mut out = Vec::new();
        for v in &self.vehicles {
            let (p, d, y, climb) = match &v.turning {
                Some((c, len, s, y0, y1)) => {
                    let t = (s / len.max(1e-4)).clamp(0.0, 1.0);
                    (eval(c, t), norm(tangent(c, t)), y0 + (y1 - y0) * t, (y1 - y0) / len.max(0.05))
                }
                None => {
                    let (p, d, y) = self.tracks[v.seg].pose(v.fwd, v.lane, v.s);
                    (p, d, y, self.tracks[v.seg].climb(v.fwd, v.s))
                }
            };
            let model = match v.kind {
                Kind::Walker(look) => {
                    let f = (v.phase.fract() * crate::models::PED_FRAMES as f32) as u8 % crate::models::PED_FRAMES;
                    Model::Pedestrian(look * crate::models::PED_FRAMES + f)
                }
                Kind::Car(c) => Model::Car(c),
                Kind::Truck(e) => Model::Truck(e),
                Kind::Wagon => Model::Wagon,
                Kind::Train(e) => Model::Locomotive(e),
                Kind::Tram => Model::Streetcar,
            };
            let lift = match v.kind {
                Kind::Train(_) => 0.035,
                Kind::Walker(_) => 0.016,
                _ => 0.006,
            };
            let mut inst = Instance::new(model, [p[0], y + lift, p[1]], d[0].atan2(d[1]));
            // Vehicles tilt with the way; people stay upright.
            if !matches!(v.kind, Kind::Walker(_)) {
                inst.pitch = climb.atan();
            }
            out.push(inst);
            if matches!(v.kind, Kind::Train(_)) {
                // Cars behind, back along the line.
                for c in 1..=4 {
                    let back = v.s - 0.5 * c as f32 - 0.2;
                    if back < 0.0 || v.turning.is_some() {
                        break;
                    }
                    let (q, dq, yq) = self.tracks[v.seg].pose(v.fwd, 0, back);
                    let mut car = Instance::new(Model::Boxcar((c % 4) as u8), [q[0], yq + lift, q[1]], dq[0].atan2(dq[1]));
                    car.pitch = self.tracks[v.seg].climb(v.fwd, back).atan();
                    out.push(car);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// Two streets crossing, and a dead end off one.
    fn crossroads() -> Game {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (era_world::OX + 20.0, era_world::OY + 20.0);
        g.build_way(&straight([x, z + 5.0], [x + 10.0, z + 5.0]), Way::Street, false);
        g.build_way(&straight([x + 5.0, z], [x + 5.0, z + 10.0]), Way::Street, false);
        g
    }

    #[test]
    fn cars_fit_the_year_and_old_ones_retire() {
        use crate::models::car_era;
        let mut t = FreeTraffic::new(5);
        for year in [1912, 1931, 1958, 1985, 2010] {
            let eras: Vec<u8> = (0..400).map(|_| t.car_model(year) / CAR_BODIES).collect();
            let now = car_era(year);
            // None newer than the year, none older than sixteen years, and
            // most of this era's.
            assert!(eras.iter().all(|&e| e <= now && e >= car_era(year - 16)), "{year}: {eras:?}");
            assert!(eras.iter().filter(|&&e| e == now).count() > 200, "{year}");
            assert!(eras.iter().all(|&e| !stale(Kind::Car(e * CAR_BODIES), year)));
        }
        // A thirties car is gone by the sixties; steam goes in the fifties.
        assert!(stale(Kind::Car(CAR_BODIES), 1963) && !stale(Kind::Car(CAR_BODIES), 1950));
        assert!(stale(Kind::Train(0), 1960) && !stale(Kind::Train(0), 1950));
    }

    #[test]
    fn cars_take_turns_through_a_junction_and_keep_going() {
        let g = crossroads();
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        assert!(t.tracks.len() >= 4, "{}", t.tracks.len());
        for k in 0..30 {
            let seg = k % t.tracks.len();
            let s = t.rand() * t.tracks[seg].len();
            t.vehicles.push(Vehicle { kind: Kind::Car(0), seg, fwd: k % 2 == 0, lane: 0, s, speed: 1.0, turning: None, phase: 0.0, life: f32::INFINITY, via: None, wait: 0.0 });
        }
        let mut longest = 0.0f32;
        let mut turns = 0;
        for _ in 0..3600 {
            t.advance(&g, 1.0 / 60.0);
            let mut inside: HashMap<usize, HashSet<usize>> = HashMap::new();
            for v in &t.vehicles {
                if let Some((n, from)) = v.via {
                    inside.entry(n).or_default().insert(from);
                }
                longest = longest.max(v.wait);
            }
            assert!(inside.values().all(|a| a.len() <= 1), "two approaches in one junction: {inside:?}");
            turns += t.vehicles.iter().filter(|v| v.turning.as_ref().is_some_and(|c| c.2 == 0.0)).count();
        }
        println!("longest wait {longest:.1} s, {turns} turns");
        assert!(longest > 0.0 && longest < 12.0, "waited {longest} s");
        // They keep going through it (and turn round at the dead ends).
        assert!(turns > 0);
        assert!(t.vehicles.iter().all(|v| v.s < t.tracks[v.seg].len() || v.turning.is_some() || v.wait > 0.0));
    }
}
