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
use crate::scene::{self, Instance};
use crate::Model;
use crate::models::CAR_BODIES;
use era_world::game::Game;
use era_world::geom::*;
use era_world::net::{End, Link, Turn, Way};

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
        } else if lane == BIKE_LANE {
            let w = self.way.sidewalk();
            if w > 0.0 { self.way.half() - w - 0.04 } else { self.way.half() - 0.05 }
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
    /// Someone on a bicycle, and their look (see `Model::Cyclist`).
    Cyclist(u8),
}

impl Kind {
    /// On foot or on a bicycle: kept to the walkable ways, through
    /// junctions without waiting, and not counted as traffic.
    fn afoot(self) -> bool {
        matches!(self, Kind::Walker(_) | Kind::Cyclist(_))
    }

    /// How far it reaches behind where it is and ahead (its model's
    /// length; a train's cars behind its engine).
    fn reach(self) -> (f32, f32) {
        let m = match self {
            Kind::Car(c) => Model::Car(c),
            Kind::Truck(e) => Model::Truck(e),
            Kind::Wagon => Model::Wagon(crate::models::HORSE_FRAMES),
            Kind::Train(e) => Model::Locomotive(e),
            Kind::Tram => Model::Streetcar,
            Kind::Walker(_) | Kind::Cyclist(_) => return (0.05, 0.05),
        };
        let (back, front, _) = crate::models::extent(m);
        match self {
            // Its last car's middle (`instances`) and half a car.
            Kind::Train(_) => (TRAIN_CARS + 0.25, front),
            _ => (back, front),
        }
    }
}

/// Clear road kept to the one ahead, bumper to bumper, standing in a
/// queue (Kyle: "maybe it just needs more space between vehicles"); and
/// how much further back a vehicle starts to slow for the one ahead.
const CLEAR: f32 = 0.1;
const FOLLOW: f32 = 0.5;
/// How far behind its engine a train's last car's middle is, and the
/// train end to end from its engine's middle (where it turns back, the
/// head goes to the other end).
const TRAIN_CARS: f32 = 2.2;
const TRAIN_LEN: f32 = TRAIN_CARS + 0.25;
/// Seconds a train stands at the end of the line before it goes back.
const TRAIN_DWELL: f32 = 4.0;
/// How much of where a train's engine has been it keeps (a little more
/// than its cars), and how far apart the points are.
const TRAIL: f32 = 2.8;
const TRAIL_STEP: f32 = 0.05;

/// A train's trail laid back along the stretch it is on from `s` (as it
/// comes on: it has been nowhere else yet).
fn laid_trail(tr: &Track, fwd: bool, s: f32) -> Vec<[f32; 3]> {
    let n = (TRAIL / TRAIL_STEP) as usize;
    (1..=n)
        .rev()
        .map(|i| s - i as f32 * TRAIL_STEP)
        .filter(|&b| b >= 0.0)
        .map(|b| {
            let (q, _, y) = tr.pose(fwd, 0, b);
            [q[0], y, q[1]]
        })
        .collect()
}

/// The point `d` back along a train's trail from its engine at `head`
/// (None past its end).
fn trail_at(trail: &[[f32; 3]], head: [f32; 3], d: f32) -> Option<[f32; 3]> {
    let mut prev = head;
    let mut left = d;
    for &q in trail.iter().rev() {
        let l = ((q[0] - prev[0]).powi(2) + (q[2] - prev[2]).powi(2)).sqrt();
        if l >= left && l > 1e-6 {
            let f = left / l;
            return Some([prev[0] + (q[0] - prev[0]) * f, prev[1] + (q[1] - prev[1]) * f, prev[2] + (q[2] - prev[2]) * f]);
        }
        left -= l;
        prev = q;
    }
    (left <= 1e-4).then_some(prev)
}
/// How long one stays waiting at a junction for room on the way it is
/// taking before it gives up and goes off the road (so a jam that locks
/// up round a block clears in the end).
const GIVE_UP: f32 = 40.0;

/// The lane a streetcar keeps to: its track, down the inner lane (cars
/// queue behind it there).
const TRAM_LANE: usize = 0;
/// The sidewalks a walker keeps to: on the right of their way, or the left.
const WALK_LANE: usize = usize::MAX - 1;
const WALK_LANE_LEFT: usize = usize::MAX - 2;
/// Where a bicycle rides: by the kerb on the right.
const BIKE_LANE: usize = usize::MAX - 3;

/// Half a car's length: how far ahead and behind the way's climb is read
/// to tilt it.
const HALF_CAR: f32 = 0.14;

/// Walking pace, units a second (running looks go faster).
const WALK_SPEED: f32 = 0.13;
/// Cycling pace.
const CYCLE_SPEED: f32 = 0.3;

/// Cars' colours by era (`models::car_era`), with how common each was.
const CAR_COLOURS: [&[([f32; 3], f32)]; 5] = [
    // To 1925: mostly black.
    &[([0.07, 0.07, 0.08], 6.0), ([0.15, 0.25, 0.18], 1.0), ([0.36, 0.11, 0.10], 1.0), ([0.14, 0.17, 0.30], 1.0), ([0.30, 0.22, 0.15], 1.0)],
    // The thirties: black, maroon, green, navy; some tan, grey and cream.
    &[([0.07, 0.07, 0.08], 3.0), ([0.38, 0.12, 0.12], 2.0), ([0.16, 0.27, 0.20], 2.0), ([0.14, 0.18, 0.32], 2.0), ([0.58, 0.50, 0.38], 1.0), ([0.36, 0.37, 0.38], 1.0), ([0.86, 0.82, 0.68], 0.6)],
    // The fifties: turquoise, pink, yellow, mint, sky blue, red, cream.
    &[([0.33, 0.70, 0.68], 2.0), ([0.90, 0.60, 0.64], 1.2), ([0.94, 0.86, 0.52], 1.2), ([0.62, 0.84, 0.68], 1.0), ([0.50, 0.68, 0.86], 1.6), ([0.74, 0.14, 0.13], 1.6), ([0.92, 0.89, 0.80], 1.0), ([0.08, 0.08, 0.09], 0.8), ([0.20, 0.30, 0.52], 0.8)],
    // 1965-94: browns, harvest gold, avocado, burgundy, orange, navy,
    // powder blue, white, beige, red, silver.
    &[([0.44, 0.29, 0.17], 2.0), ([0.80, 0.62, 0.22], 1.6), ([0.46, 0.51, 0.24], 1.2), ([0.46, 0.11, 0.15], 1.6), ([0.86, 0.42, 0.14], 0.8), ([0.14, 0.18, 0.34], 1.0), ([0.56, 0.68, 0.80], 1.0), ([0.90, 0.89, 0.85], 1.6), ([0.78, 0.70, 0.56], 1.0), ([0.70, 0.12, 0.11], 1.0), ([0.66, 0.67, 0.70], 0.8), ([0.16, 0.30, 0.22], 0.6)],
    // From 1995: silver, white, black and grey, some blue and red.
    &[([0.72, 0.73, 0.76], 5.0), ([0.92, 0.92, 0.90], 4.0), ([0.07, 0.07, 0.08], 3.0), ([0.40, 0.41, 0.43], 2.0), ([0.13, 0.19, 0.34], 2.0), ([0.62, 0.09, 0.09], 2.0), ([0.15, 0.28, 0.20], 0.7), ([0.74, 0.68, 0.56], 0.7), ([0.42, 0.58, 0.74], 0.7)],
];

/// Lorries' colours by era (`models::truck_era`).
const TRUCK_COLOURS: [&[([f32; 3], f32)]; 4] = [
    &[([0.25, 0.32, 0.22], 3.0), ([0.36, 0.13, 0.11], 1.0), ([0.16, 0.20, 0.32], 1.0), ([0.32, 0.25, 0.17], 1.0)],
    &[([0.58, 0.14, 0.12], 2.0), ([0.22, 0.36, 0.24], 2.0), ([0.18, 0.28, 0.50], 1.0), ([0.86, 0.48, 0.12], 1.0), ([0.30, 0.30, 0.32], 1.0)],
    &[([0.88, 0.88, 0.85], 6.0), ([0.92, 0.76, 0.18], 1.0), ([0.70, 0.71, 0.72], 2.0), ([0.70, 0.14, 0.12], 1.0), ([0.20, 0.32, 0.58], 1.0)],
    &[([0.92, 0.92, 0.92], 6.0), ([0.94, 0.80, 0.20], 1.0), ([0.72, 0.73, 0.75], 2.0), ([0.66, 0.12, 0.10], 1.0), ([0.18, 0.30, 0.56], 1.0)],
];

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
/// The share of people out who ride a bicycle as well as those who walk,
/// by year: the bicycle craze of the 1890s, the working man's ride to the
/// thirties, the car's years, then back from the seventies.
fn cycle_share(y: f32) -> f32 {
    let ramp = |y0: f32, y1: f32, a: f32, b: f32| a + (b - a) * ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
    if y < 1935.0 {
        ramp(1885.0, 1898.0, 0.1, 0.3)
    } else if y < 1970.0 {
        ramp(1935.0, 1955.0, 0.3, 0.07)
    } else {
        ramp(1970.0, 2015.0, 0.08, 0.28)
    }
}

/// How many people come and go at a public place, against a house's 1.
fn draws_people(k: era_world::services::Service) -> f32 {
    use era_world::services::Service;
    match k {
        k if k.is_landmark() => 24.0,
        Service::Park | Service::School | Service::College | Service::Mall | Service::TownCentre | Service::Depot | Service::Hospital => 10.0,
        Service::Police | Service::Fire => 1.0,
        _ => 0.0,
    }
}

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
    /// Going through a junction: its node and the segment it came from,
    /// and the lane.
    via: Option<(usize, usize)>,
    from_lane: usize,
    /// Seconds waiting to go into a junction.
    wait: f32,
    /// How fast it is going, as a share of its top speed: motor vehicles
    /// and carts slow for junctions and for the one ahead, and pull away
    /// again.
    vel: f32,
    /// Slowing, or stopped in traffic: the brake lights are on.
    brake: bool,
    /// The way it will take at the next junction, chosen as it comes up
    /// to it (so it can signal the turn), and its signal through one.
    next: Option<Link>,
    signal: u8,
    /// Its own paint, if any; when its signals blink (0..16).
    paint: Option<[f32; 3]>,
    blink: u8,
    /// Seconds to its next puff of smoke or steam; whether it moved this
    /// frame.
    puff: f32,
    moving: bool,
    /// A train: where its engine has been lately (x, drawn height, z),
    /// oldest first, for its cars to follow (see `TRAIL`).
    trail: Vec<[f32; 3]>,
    /// A train: its engine at the back, pushing (since it turned back at
    /// the end of a line; it pulls again after the next), and the
    /// stretches it has run along lately, newest last.
    pushed: bool,
    came: Vec<usize>,
}

impl Vehicle {
    fn new(kind: Kind, seg: usize, fwd: bool, lane: usize, s: f32, speed: f32) -> Self {
        Vehicle { kind, seg, fwd, lane, s, speed, turning: None, phase: 0.0, life: f32::INFINITY, via: None, from_lane: 0, wait: 0.0, vel: 1.0, brake: false, next: None, signal: 0, paint: None, blink: 0, puff: 0.0, moving: false, trail: Vec::new(), pushed: false, came: Vec::new() }
    }

    /// Cars, lorries and carts: they ease in and out of their speed.
    fn eases(&self) -> bool {
        matches!(self.kind, Kind::Car(_) | Kind::Truck(_) | Kind::Wagon)
    }

    /// How far along its lane it is: going through a junction, on the way
    /// it is turning into, short of its start by the rest of its turn.
    fn along(&self) -> f32 {
        match &self.turning {
            Some((_, len, at, _, _)) => at - len,
            None => self.s,
        }
    }
}

/// A puff of smoke or steam left behind a vehicle: where it is, how old
/// (seconds) and how long it lasts, its size growing from one scale to
/// another, its grey and how thick it starts, and how fast it rises.
#[derive(Clone, Copy, Debug)]
struct Puff {
    at: [f32; 3],
    age: f32,
    life: f32,
    size: (f32, f32),
    grey: f32,
    alpha: f32,
    rise: f32,
}

/// How a vehicle puffs: seconds between puffs, grey (0: a steam engine's
/// mix), thickness, size from and to, life and rise.
type PuffKind = (f32, f32, f32, (f32, f32), f32, f32);

/// What's on one way now, as drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OnWay {
    /// Cars; lorries; horse carts; streetcars; people on foot or awheel.
    pub cars: u32,
    pub lorries: u32,
    pub carts: u32,
    pub trams: u32,
    pub afoot: u32,
    /// Vehicles stopped or crawling, by the end they're heading for (its
    /// start, its end), and the longest any has waited at a junction.
    pub queued: [u32; 2],
    pub longest: f32,
}

/// At most this many puffs about at once.
const MAX_PUFFS: usize = 600;

/// The traffic on the free world's network.
#[derive(Default)]
pub struct FreeTraffic {
    key: u64,
    tracks: Vec<Track>,
    vehicles: Vec<Vehicle>,
    puffs: Vec<Puff>,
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
                self.vehicles.push(Vehicle::new(Kind::Tram, seg, fwd, TRAM_LANE, s, 0.9));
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
            Kind::Tram | Kind::Walker(_) | Kind::Cyclist(_) => (c, t),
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
                // Only where there's room for it (another try next frame).
                let (back, front) = kind.reach();
                let free = self.vehicles.iter().filter(|o| !o.kind.afoot() && o.seg == seg && o.fwd == fwd && o.lane == lane).all(|o| {
                    let (ob, of) = o.kind.reach();
                    let d = o.along() - s;
                    d > front + ob + CLEAR + FOLLOW || -d > back + of + CLEAR + FOLLOW
                });
                if free {
                    let mut v = Vehicle::new(kind, seg, fwd, lane, s, speed);
                    if train {
                        v.trail = laid_trail(&self.tracks[seg], fwd, s);
                    }
                    v.paint = self.paint_for(kind);
                    v.blink = (self.rand() * 16.0) as u8 % 16;
                    v.puff = self.rand();
                    self.vehicles.push(v);
                }
            }
        } else if cars > want_cars + 2 {
            if let Some(k) = self.vehicles.iter().position(|v| !matches!(v.kind, Kind::Train(_) | Kind::Tram) && !v.kind.afoot()) {
                self.vehicles.swap_remove(k);
            }
        } else if let Some(k) = self.vehicles.iter().position(|v| v.turning.is_none() && stale(v.kind, year)) {
            // One whose day is past goes off the road (one a frame, a new
            // one coming on in its place).
            self.vehicles.swap_remove(k);
        }
        self.advance(g, dt);
        self.exhaust(dt);
    }

    /// Move everything on by dt seconds, keeping gaps and giving way.
    fn advance(&mut self, g: &Game, dt: f32) {
        let (room, blocked) = self.room(g);
        let gated = self.give_way(g, &blocked);
        let mut gone: Vec<usize> = Vec::new();
        for k in 0..self.vehicles.len() {
            let v = &mut self.vehicles[k];
            v.moving = false;
            if gated[k] || room[k] <= 0.0 {
                if gated[k] {
                    v.wait += dt;
                    if blocked[k] && v.wait > GIVE_UP {
                        gone.push(k);
                    }
                }
                // Stopped: the brakes held on.
                v.vel = 0.0;
                v.brake = true;
                continue;
            }
            // One let through the junction keeps counting its wait until
            // it is in, so it stays first in line while it pulls away.
            if v.turning.is_none() && v.s >= self.tracks[v.seg].len() - 0.08 {
                v.wait += dt;
            }
            if v.eases() {
                // Slow for the one ahead, for the junction coming (more
                // for a turn), and through a turn; then pull away.
                let mut want = (room[k] / FOLLOW).clamp(0.0, 1.0);
                let turning = |t: Turn| matches!(t, Turn::Left | Turn::Right);
                match &v.turning {
                    Some(_) => want = want.min(if v.signal != 0 { 0.75 } else { 1.0 }),
                    None => {
                        let left = self.tracks[v.seg].len() - v.s;
                        if left < 0.4 {
                            let slow = if v.next.is_some_and(|l| turning(l.turn)) { 0.6 } else { 0.9 };
                            want = want.min(slow + (1.0 - slow) * left / 0.4);
                        }
                    }
                }
                let was = v.vel;
                v.vel = if want < v.vel { (v.vel - 3.0 * dt).max(want) } else { (v.vel + 1.8 * dt).min(want) };
                v.brake = v.vel < was - 1e-5 || v.vel < 0.02;
            }
            self.step(g, k, dt, room[k]);
            if matches!(self.vehicles[k].kind, Kind::Train(_)) {
                self.mark_trail(k);
            }
        }
        for k in gone.into_iter().rev() {
            self.vehicles.swap_remove(k);
        }
    }

    /// Each vehicle's room: how far it can go before it is too close to
    /// the one ahead (that one's length behind it, its own ahead, and
    /// `CLEAR` between), along its lane and on through the junction it is
    /// coming up to (past those going through it from the same mouth, and
    /// up to those on the way it is taking, those still turning into it
    /// included); and whether one at a junction's mouth has to wait for
    /// room on the way it is taking to be clear of the junction (so none
    /// stops in the middle of one, in the way of the rest).
    fn room(&self, g: &Game) -> (Vec<f32>, Vec<bool>) {
        use std::collections::HashMap;
        let n = self.vehicles.len();
        let mut lanes: HashMap<(usize, bool, usize), Vec<(f32, usize)>> = HashMap::new();
        let mut leaving: HashMap<(usize, usize, usize), Vec<(f32, usize)>> = HashMap::new();
        for (k, v) in self.vehicles.iter().enumerate() {
            if v.kind.afoot() {
                continue;
            }
            lanes.entry((v.seg, v.fwd, v.lane)).or_default().push((v.along(), k));
            if let (Some((node, from)), Some((_, _, at, _, _))) = (v.via, &v.turning) {
                leaving.entry((node, from, v.from_lane)).or_default().push((*at, k));
            }
        }
        let mut room = vec![f32::INFINITY; n];
        let mut blocked = vec![false; n];
        for k in 0..n {
            let v = &self.vehicles[k];
            if v.kind.afoot() {
                continue;
            }
            let (back, front) = v.kind.reach();
            let gap = |j: usize| self.vehicles[j].kind.reach().0 + front + CLEAR;
            let at = v.along();
            let mut r = f32::INFINITY;
            for &(s, j) in lanes.get(&(v.seg, v.fwd, v.lane)).into_iter().flatten() {
                if j != k && (s > at || (s == at && j < k)) {
                    r = r.min(s - at - gap(j));
                }
            }
            if v.turning.is_none() && !matches!(v.kind, Kind::Train(_)) {
                let tr = &self.tracks[v.seg];
                let left = tr.len() - v.s;
                if left < 2.0 {
                    let node = g.net.node_of(End { seg: v.seg, at_a: !v.fwd });
                    for &(s, j) in leaving.get(&(node, v.seg, v.lane)).into_iter().flatten() {
                        r = r.min(left + s - gap(j));
                    }
                    if let Some(l) = v.next {
                        let (_, across, _, _, lane) = self.turn_curve(v, l);
                        let mut through = f32::INFINITY;
                        for &(s, j) in lanes.get(&(l.to.seg, l.to.at_a, lane)).into_iter().flatten() {
                            through = through.min(left + across + s - gap(j));
                        }
                        r = r.min(through);
                        // At the mouth: wait for room to come right out of
                        // the junction.
                        blocked[k] = left <= 0.08 && through < across + back;
                    }
                }
            }
            room[k] = r;
        }
        (room, blocked)
    }

    /// The curve across the junction at the end of a vehicle's stretch to
    /// the way `l` leads on to, its length, its heights at either end, and
    /// the lane it comes out in.
    fn turn_curve(&self, v: &Vehicle, l: Link) -> (Bez, f32, f32, f32, usize) {
        let tr = &self.tracks[v.seg];
        let (p0, d0, y0) = tr.pose(v.fwd, v.lane, tr.len());
        let nt = &self.tracks[l.to.seg];
        let lane = match l.turn {
            _ if v.kind == Kind::Tram => TRAM_LANE,
            // Walkers keep to their side of the street, cyclists to the
            // kerb.
            _ if v.kind.afoot() => v.lane,
            // Turning right keeps to the outside lane, left the inside.
            Turn::Right => nt.way.lanes() - 1,
            Turn::Left => 0,
            _ => v.lane.min(nt.way.lanes() - 1),
        };
        let (p1, d1, y1) = nt.pose(l.to.at_a, lane, 0.0);
        let gap = dist(p0, p1).max(0.05);
        let curve = [p0, add(p0, mul(d0, gap * 0.45)), sub(p1, mul(d1, gap * 0.45)), p1];
        let len = length(&curve);
        (curve, len, y0, y1, lane)
    }

    /// Which vehicles must wait at a junction's mouth: one approach at a
    /// time through a junction (those behind on the same approach follow
    /// on, unless another approach has waited a while), the longest
    /// waiting first; and none over a level crossing with a train on it or
    /// near (the length of its cars behind it).
    fn give_way(&self, g: &Game, blocked: &[bool]) -> Vec<bool> {
        use std::collections::{HashMap, HashSet};
        let n = self.vehicles.len();
        let mut gate = vec![false; n];
        let mut busy: HashMap<usize, usize> = HashMap::new();
        let mut trains: HashSet<usize> = HashSet::new();
        for v in &self.vehicles {
            if let Some((node, from)) = v.via {
                match v.kind {
                    Kind::Walker(_) | Kind::Cyclist(_) => {}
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
                // (Pushing, its engine is at the back.)
                if v.s < if v.pushed { TRAIN_LEN + 0.4 } else { 2.4 } {
                    trains.insert(g.net.node_of(End { seg: v.seg, at_a: v.fwd }));
                }
            }
        }
        // Those at a junction's mouth, the longest waiting first.
        let mut mouth: Vec<(usize, usize)> = (0..n)
            .filter_map(|k| {
                let v = &self.vehicles[k];
                (!v.kind.afoot() && !matches!(v.kind, Kind::Train(_)) && v.turning.is_none() && v.s >= self.tracks[v.seg].len() - 0.08).then(|| (k, g.net.node_of(End { seg: v.seg, at_a: !v.fwd })))
            })
            .collect();
        mouth.sort_by(|a, b| self.vehicles[b.0].wait.total_cmp(&self.vehicles[a.0].wait));
        // (Not those waiting for room on the way they are taking: they
        // can't go, so they don't hold the rest up.)
        let longest = |node: usize, seg: usize| mouth.iter().filter(|&&(k, m)| m == node && self.vehicles[k].seg != seg && !blocked[k]).map(|&(k, _)| self.vehicles[k].wait).fold(0.0f32, f32::max);
        for &(k, node) in &mouth {
            let v = &self.vehicles[k];
            if trains.contains(&node) || blocked[k] {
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
    /// lengths they walk, one on the street for every 40), and shoppers
    /// and visitors (most of those out in the car's years): about one and a
    /// half for each shop and four for each landmark, park or school; up to 260.
    /// A share as many again ride bicycles (`cycle_share`). A new one sets
    /// out from a building or a landmark, on the sidewalk in front of it
    /// (or the kerb, on a bicycle), and goes indoors again after half a
    /// minute or so. Shops, offices and flats send out more than houses,
    /// landmarks and parks more again, so downtown is busiest.
    fn walkers(&mut self, g: &Game, dt: f32) {
        for v in self.vehicles.iter_mut().filter(|v| v.kind.afoot()) {
            v.life -= dt;
        }
        self.vehicles.retain(|v| v.life > 0.0);
        let st = &g.town.stats;
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let walk_share = st.walk_trips as f32 / trips;
        let shops = g.plots.iter().filter(|p| p.building.as_ref().is_some_and(|b| b.kind.zone() == era_world::plots::Zone::Com)).count();
        let places = g.services.iter().filter(|s| draws_people(s.kind) >= 10.0).count();
        let visitors = shops as f32 * 1.5 + places as f32 * 4.0;
        let want = ((st.pop as f32 * (0.2 + walk_share) / 60.0 + st.walk_trips as f32 * 8.0 / 40.0 + visitors) as usize).min(260);
        let want_bikes = ((want as f32 * cycle_share(g.year() as f32)).round() as usize).min(70);
        let walking = |v: &Vehicle| matches!(v.kind, Kind::Walker(_));
        let riding = |v: &Vehicle| matches!(v.kind, Kind::Cyclist(_));
        let (have, bikes) = (self.vehicles.iter().filter(|v| walking(v)).count(), self.vehicles.iter().filter(|v| riding(v)).count());
        if have > want
            && let Some(k) = self.vehicles.iter().position(walking)
        {
            self.vehicles.swap_remove(k);
        }
        if bikes > want_bikes
            && let Some(k) = self.vehicles.iter().position(riding)
        {
            self.vehicles.swap_remove(k);
        }
        let bike = bikes < want_bikes && (have >= want || self.rand() < 0.4);
        if have >= want && !bike {
            return;
        }
        let Some(front) = self.setting_out(g) else { return };
        let Some((seg, t, _, _)) = g.net.nearest_on(front, 1.6, |x| walkable(x.way)) else { return };
        if seg >= self.tracks.len() || self.tracks[seg].len() < 0.3 {
            return;
        }
        // The era's clothes (four looks an era for walkers, two for
        // cyclists), some people a few years behind; runners are the odd
        // one out.
        let y = g.year() as f32 - self.rand() * 8.0;
        let era = [1915.0, 1945.0, 1970.0, 2000.0].iter().filter(|&&e| y >= e).count() as u8;
        let fwd = self.rand() < 0.5;
        let sa = self.tracks[seg].s_at(t);
        let len = self.tracks[seg].len();
        let s = (if fwd { sa } else { len - sa }).clamp(0.0, len);
        let phase = self.rand();
        let life = 12.0 + 20.0 * self.rand();
        if bike {
            let look = era * 2 + (self.rand() * 2.0) as u8 % 2;
            let speed = 0.8 + 0.35 * self.rand();
            let mut v = Vehicle::new(Kind::Cyclist(look), seg, fwd, BIKE_LANE, s, speed);
            (v.phase, v.life) = (phase, life * 1.4);
            self.vehicles.push(v);
            return;
        }
        let mut look = era * 4 + (self.rand() * 4.0) as u8 % 4;
        if crate::models::ped_runs(look) && self.rand() < 0.65 {
            look = era * 4 + (self.rand() * 3.0) as u8 % 3;
        }
        // On the side the building is on.
        let tr = &self.tracks[seg];
        let (q, d, _) = tr.pose(fwd, WALK_LANE, s);
        let on_right = dot(sub(front, q), right(d)) > -0.2;
        let lane = if on_right { WALK_LANE } else { WALK_LANE_LEFT };
        let speed = 0.78 + 0.42 * self.rand();
        let mut v = Vehicle::new(Kind::Walker(look), seg, fwd, lane, s, speed);
        (v.phase, v.life) = (phase, life);
        self.vehicles.push(v);
    }

    /// Where someone sets out from: the front of a building or a public
    /// place, chosen by how many people come and go there.
    fn setting_out(&mut self, g: &Game) -> Option<P> {
        use era_world::plots::BKind;
        let plots = g.plots.iter().filter_map(|p| {
            let b = p.building.as_ref()?;
            let w = match b.kind {
                BKind::Shop | BKind::Store | BKind::Office => 14.0,
                BKind::Tenement | BKind::Apartment | BKind::Tower => 3.0,
                BKind::Rowhouse | BKind::Townhouse => 1.6,
                BKind::Mill | BKind::Factory => 1.3,
                BKind::Farmstead => 0.3,
                _ => 1.0,
            };
            Some((lerp(p.front[0], p.front[1], 0.5), w * (0.6 + 0.4 * b.level as f32)))
        });
        let places = g.services.iter().filter_map(|site| {
            let w = draws_people(site.kind);
            (w > 0.0).then(|| (lerp(site.corners[0], site.corners[1], 0.5), w))
        });
        let all: Vec<(P, f32)> = plots.chain(places).collect();
        let total: f32 = all.iter().map(|a| a.1).sum();
        if total <= 0.0 {
            return None;
        }
        let mut pick = self.rand() * total;
        for &(at, w) in &all {
            if pick < w {
                return Some(at);
            }
            pick -= w;
        }
        all.last().map(|a| a.0)
    }

    /// A car for the roads in `year`: most a few years old, some up to
    /// sixteen, so each decade's shapes come in over the years after it
    /// starts and the last ones go a while after it ends.
    fn car_model(&mut self, year: i32) -> u8 {
        let built = year - (self.rand() * self.rand() * 17.0) as i32;
        let body = (self.rand() * CAR_BODIES as f32) as u8 % CAR_BODIES;
        crate::models::car_era(built) * CAR_BODIES + body
    }

    /// A car's or lorry's own paint: its era's colours, as often as they
    /// were seen (black early, the fifties' pastels, the seventies'
    /// browns and golds, silver and white later), a little lighter or
    /// darker one to the next.
    fn paint_for(&mut self, kind: Kind) -> Option<[f32; 3]> {
        let list: &[([f32; 3], f32)] = match kind {
            Kind::Car(m) => CAR_COLOURS[(m / CAR_BODIES) as usize % CAR_COLOURS.len()],
            Kind::Truck(e) => TRUCK_COLOURS[e as usize % TRUCK_COLOURS.len()],
            _ => return None,
        };
        let total: f32 = list.iter().map(|c| c.1).sum();
        let mut r = self.rand() * total;
        let mut pick = list[0].0;
        for &(c, w) in list {
            pick = c;
            r -= w;
            if r <= 0.0 {
                break;
            }
        }
        let k = 0.92 + 0.14 * self.rand();
        Some([(pick[0] * k).min(1.0), (pick[1] * k).min(1.0), (pick[2] * k).min(1.0)])
    }

    /// Where a vehicle is drawn: point, heading, height, and how steeply
    /// it climbs.
    /// Add where train k's engine is now to its trail (every
    /// `TRAIL_STEP`), and let go of what's further back than `TRAIL`.
    fn mark_trail(&mut self, k: usize) {
        let (p, _, y, _) = self.place(&self.vehicles[k]);
        let at = [p[0], y, p[1]];
        let v = &mut self.vehicles[k];
        if v.trail.last().is_some_and(|q| (q[0] - at[0]).powi(2) + (q[2] - at[2]).powi(2) < TRAIL_STEP * TRAIL_STEP) {
            return;
        }
        v.trail.push(at);
        let mut total = 0.0;
        for i in (1..v.trail.len()).rev() {
            let (a, b) = (v.trail[i - 1], v.trail[i]);
            total += ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            if total > TRAIL {
                v.trail.drain(..i - 1);
                break;
            }
        }
    }

    fn place(&self, v: &Vehicle) -> (P, P, f32, f32) {
        match &v.turning {
            Some((c, len, s, y0, y1)) => {
                let t = (s / len.max(1e-4)).clamp(0.0, 1.0);
                (eval(c, t), norm(tangent(c, t)), y0 + (y1 - y0) * t, (y1 - y0) / len.max(0.05))
            }
            None => {
                let (p, d, y) = self.tracks[v.seg].pose(v.fwd, v.lane, v.s);
                (p, d, y, self.tracks[v.seg].climb(v.fwd, v.s))
            }
        }
    }

    /// Smoke and steam: a steam engine puffs from its stack as it runs
    /// (a wisp now and then standing), a diesel a little as it goes, the
    /// old lorries and motorcars from their tailpipes (most as they pull
    /// away), the later lorries from their stacks pulling away. The puffs
    /// stay where they were let go, rising, spreading and drifting east
    /// on the wind as they thin out.
    fn exhaust(&mut self, dt: f32) {
        for p in self.puffs.iter_mut() {
            p.age += dt;
            p.at[0] += 0.1 * dt;
            p.at[1] += p.rise * dt;
            p.at[2] += 0.03 * dt;
        }
        self.puffs.retain(|p| p.age < p.life);
        for k in 0..self.vehicles.len() {
            let v = &self.vehicles[k];
            let model = match v.kind {
                Kind::Train(e) => Model::Locomotive(e),
                Kind::Truck(e) => Model::Truck(e),
                Kind::Car(m) => Model::Car(m),
                _ => continue,
            };
            let Some(local) = crate::models::exhaust(model) else { continue };
            let pulling = v.moving && v.eases() && !v.brake && v.vel < 0.75;
            // (seconds to the next, grey, thickness, size from and to,
            // life, rise), or none now.
            let what: Option<PuffKind> = match model {
                Model::Locomotive(0) if v.moving => Some((0.09, 0.0, 0.8, (0.7, 2.6), 2.4, 0.3)),
                Model::Locomotive(0) => Some((0.7, 0.92, 0.5, (0.4, 1.4), 2.0, 0.22)),
                Model::Locomotive(_) if v.moving => Some((0.3, 0.3, 0.45, (0.4, 1.4), 1.4, 0.25)),
                Model::Truck(0 | 1) if pulling => Some((0.22, 0.42, 0.6, (0.3, 1.0), 1.1, 0.1)),
                Model::Truck(0 | 1) if v.moving => Some((0.75, 0.6, 0.4, (0.25, 0.8), 1.0, 0.08)),
                Model::Truck(_) if pulling => Some((0.28, 0.25, 0.55, (0.3, 1.1), 1.2, 0.25)),
                Model::Car(_) if pulling => Some((0.35, 0.62, 0.45, (0.2, 0.7), 0.9, 0.08)),
                Model::Car(_) if v.moving => Some((2.2, 0.68, 0.3, (0.2, 0.6), 0.8, 0.06)),
                _ => None,
            };
            let Some((every, grey, alpha, size, life, rise)) = what else { continue };
            self.vehicles[k].puff -= dt;
            if self.vehicles[k].puff > 0.0 {
                continue;
            }
            let jitter = 0.7 + 0.6 * self.rand();
            self.vehicles[k].puff = every * jitter;
            if self.puffs.len() >= MAX_PUFFS {
                continue;
            }
            let v = &self.vehicles[k];
            let (p, d, y, _) = self.engine_place(v);
            // The model's +x is the vehicle's left: (d.z, -d.x) on the map.
            let at = [p[0] + d[0] * local[2] + d[1] * local[0], y + 0.006 + local[1], p[1] + d[1] * local[2] - d[0] * local[0]];
            // A steam engine's puffs: white steam, every third coal smoke.
            let grey = if grey == 0.0 { if self.rand() < 0.33 { 0.38 + 0.12 * self.rand() } else { 0.86 + 0.08 * self.rand() } } else { grey };
            self.puffs.push(Puff { at, age: 0.0, life: life * jitter, size, grey, alpha, rise });
        }
    }

    fn rebuild(&mut self, g: &Game) {
        let net = &g.net;
        let (_, spans) = crate::ways::drawn_spans(net);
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
        self.vehicles.retain(|v| v.seg < n && (self.tracks[v.seg].way == Way::Rail) == matches!(v.kind, Kind::Train(_)) && (v.kind != Kind::Tram || self.tracks[v.seg].tram) && (!v.kind.afoot() || walkable(self.tracks[v.seg].way)));
        for v in self.vehicles.iter_mut() {
            v.turning = None;
            v.via = None;
            v.next = None;
            v.signal = 0;
            if v.kind != Kind::Tram && !v.kind.afoot() {
                v.lane = v.lane.min(self.tracks[v.seg].way.lanes() - 1);
            }
            v.s = v.s.min(self.tracks[v.seg].len());
            // (A train keeps where it has been: the line it came along is
            // still there.)
            if matches!(v.kind, Kind::Train(_)) && v.trail.is_empty() {
                v.trail = laid_trail(&self.tracks[v.seg], v.fwd, v.s);
            }
            // (The stretches are numbered afresh.)
            v.came.clear();
        }
    }

    /// The ways on from where a vehicle's stretch ends that it may take:
    /// a streetcar keeps to its line, people to the walkable ways.
    fn ways_on(&self, g: &Game, v: &Vehicle) -> Vec<Link> {
        let mut links = g.net.links_from(End { seg: v.seg, at_a: !v.fwd });
        if v.kind == Kind::Tram {
            links.retain(|l| self.tracks[l.to.seg].tram);
        }
        if v.kind.afoot() {
            links.retain(|l| walkable(self.tracks[l.to.seg].way) && self.tracks[l.to.seg].len() > 0.05);
        }
        links
    }

    fn step(&mut self, g: &Game, k: usize, dt: f32, room: f32) {
        let r = self.rand();
        // Coming up to a junction: choose the way on now, so the turn can
        // be signalled.
        let v = &self.vehicles[k];
        if (v.eases() || v.kind == Kind::Tram) && v.next.is_none() && v.turning.is_none() && self.tracks[v.seg].len() - v.s < 0.7 {
            let links = self.ways_on(g, v);
            if !links.is_empty() {
                let pick = links[(self.rand() * links.len() as f32) as usize % links.len()];
                self.vehicles[k].next = Some(pick);
            }
        }
        let v = &self.vehicles[k];
        let tr = &self.tracks[v.seg];
        let top = match v.kind {
            Kind::Walker(look) => WALK_SPEED * if crate::models::ped_runs(look) { 1.8 } else { 1.0 },
            Kind::Cyclist(look) => CYCLE_SPEED * if matches!(look, 6 | 9) { 1.3 } else { 1.0 },
            Kind::Wagon => tr.way.speed() * 0.45 * 0.7,
            Kind::Tram => tr.way.speed() * 0.6 * 0.7,
            _ => tr.way.speed() * 0.7,
        };
        // (Never past its room: up to the one ahead and no further.)
        let go = (top * v.speed * dt * if v.eases() { v.vel } else { 1.0 }).min(room.max(0.0));
        // The ways on, if it reaches the end of its stretch this time.
        let links = if v.turning.is_none() && v.s + go >= tr.len() { self.ways_on(g, v) } else { Vec::new() };
        let v = &mut self.vehicles[k];
        let tr = &self.tracks[v.seg];
        v.moving = go > 0.0;
        match v.kind {
            Kind::Walker(look) => v.phase += go / crate::models::ped_cycle(look),
            Kind::Cyclist(_) => v.phase += go / crate::models::CYCLE_STEP,
            Kind::Wagon => v.phase += go / crate::models::HORSE_STEP,
            _ => {}
        }
        if let Some(turn) = v.turning.as_mut() {
            turn.2 += go;
            if turn.2 >= turn.1 {
                v.turning = None;
                v.via = None;
                v.s = 0.0;
                v.signal = 0;
            }
            return;
        }
        v.s += go;
        if v.s < tr.len() {
            return;
        }
        // At the end of the stretch: on through the junction.
        let from = End { seg: v.seg, at_a: !v.fwd };
        let next = v.next.take();
        if links.is_empty() {
            match v.kind {
                // A train waits at the end of the line.
                Kind::Train(_) => {
                    v.s = tr.len();
                    v.moving = false;
                }
                // People turn round on the same sidewalk (the same side of
                // the street the other way).
                Kind::Walker(_) => {
                    v.fwd = !v.fwd;
                    v.lane = if v.lane == WALK_LANE { WALK_LANE_LEFT } else { WALK_LANE };
                    v.s = 0.0;
                }
                // The rest turn round (a streetcar at the end of its line),
                // once there's room on the other side.
                _ => {
                    let (back, front) = v.kind.reach();
                    let (seg, fwd, lane) = (v.seg, !v.fwd, v.lane);
                    let free = self.vehicles.iter().enumerate().all(|(j, o)| j == k || o.kind.afoot() || o.seg != seg || o.fwd != fwd || o.lane != lane || o.along() > front + o.kind.reach().0 + CLEAR || o.along() < -back);
                    let v = &mut self.vehicles[k];
                    if free {
                        v.fwd = !v.fwd;
                        v.s = 0.0;
                    } else {
                        v.s = self.tracks[v.seg].len();
                        v.moving = false;
                    }
                }
            }
            return;
        }
        // The way it chose coming up, if it's still there.
        let pick = next.filter(|l| links.contains(l)).unwrap_or(links[(r * links.len() as f32) as usize % links.len()]);
        if pick.turn == Turn::Back && matches!(self.vehicles[k].kind, Kind::Train(_)) {
            // A train at the end of the line stands a while, then goes
            // back the way it came as it stands, its engine now pushing
            // (or pulling again).
            // (Its wait counts up at the end of its stretch, in `advance`.)
            let v = &mut self.vehicles[k];
            v.s = self.tracks[v.seg].len();
            if v.wait < TRAIN_DWELL {
                v.moving = false;
                return;
            }
            v.wait = 0.0;
            if self.reverse_train(k) {
                return;
            }
        }
        let (curve, len, y0, y1, lane) = self.turn_curve(&self.vehicles[k], pick);
        let to = pick.to;
        let nfwd = to.at_a;
        let v = &mut self.vehicles[k];
        v.via = Some((g.net.node_of(from), v.seg));
        v.from_lane = v.lane;
        v.wait = 0.0;
        v.signal = match pick.turn {
            Turn::Left => scene::LEFT,
            Turn::Right => scene::RIGHT,
            _ => 0,
        };
        v.seg = to.seg;
        v.fwd = nfwd;
        v.lane = lane;
        v.s = 0.0;
        v.turning = Some((curve, len, 0.0, y0, y1));
        if matches!(v.kind, Kind::Train(_)) {
            v.came.push(to.seg);
            if v.came.len() > 8 {
                v.came.remove(0);
            }
        }
        // A train turning back where its back isn't known (it
        // has only just come on): its cars come on behind it again as it
        // goes (they'd fold back over it along where it has been).
        if pick.turn == Turn::Back {
            v.trail.clear();
        }
    }

    /// Train k at the end of the line goes back the way it came as it
    /// stands: the head of the train goes to its other end, where the
    /// last car was, and leads from there; its engine, which led, now
    /// pushes at the back (or, pushing, it leads again). Nothing on the
    /// screen moves as it does. Its trail is the train as it stood, and a
    /// little past where its engine was. False where the back of the
    /// train isn't known (its trail is too short).
    fn reverse_train(&mut self, k: usize) -> bool {
        let v = &self.vehicles[k];
        let (p, _, y, _) = self.place(v);
        let h0 = [p[0], y, p[1]];
        let (Some(h1), Some(near), Some(prev)) = (trail_at(&v.trail, h0, TRAIN_LEN), trail_at(&v.trail, h0, TRAIN_LEN - 0.1), trail_at(&v.trail, h0, 0.1)) else {
            return false;
        };
        // Where the back of the train is on the line, and the way on from
        // there (away from where the head was).
        let on = norm([h1[0] - near[0], h1[2] - near[2]]);
        let mut best: Option<(f32, usize, f32)> = None;
        for &seg in v.came.iter().chain(std::iter::once(&v.seg)) {
            let Some(tr) = self.tracks.get(seg).filter(|t| t.way == Way::Rail) else { continue };
            let l = tr.len();
            let n = (l / 0.02).ceil().max(1.0) as usize;
            for i in 0..=n {
                let r = l * i as f32 / n as f32;
                let (q, _, _) = tr.pose(true, 0, r);
                let d = (q[0] - h1[0]).powi(2) + (q[1] - h1[2]).powi(2);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, seg, r));
                }
            }
        }
        let Some((_, seg, r)) = best.filter(|b| b.0 < 0.15 * 0.15) else { return false };
        let tr = &self.tracks[seg];
        let (_, along, _) = tr.pose(true, 0, r);
        let fwd = dot(along, on) > 0.0;
        let s = if fwd { r } else { tr.len() - r };
        let past = norm([h0[0] - prev[0], h0[2] - prev[2]]);
        let mut trail = vec![[h0[0] + past[0] * 0.3, h0[1], h0[2] + past[1] * 0.3], h0];
        trail.extend((1..(TRAIN_LEN / TRAIL_STEP) as usize).filter_map(|i| trail_at(&v.trail, h0, i as f32 * TRAIL_STEP)));
        let v = &mut self.vehicles[k];
        (v.seg, v.fwd, v.s, v.lane) = (seg, fwd, s, 0);
        (v.turning, v.via, v.next, v.signal) = (None, None, None, 0);
        v.trail = trail;
        v.pushed = !v.pushed;
        true
    }

    /// Where a vehicle's engine is: a train's pushing at the back faces
    /// back, the length of the train behind its head.
    fn engine_place(&self, v: &Vehicle) -> (P, P, f32, f32) {
        let (p, d, y, climb) = self.place(v);
        if v.pushed {
            let head = [p[0], y, p[1]];
            if let (Some(q), Some(a), Some(b)) = (trail_at(&v.trail, head, TRAIN_LEN), trail_at(&v.trail, head, TRAIN_LEN - 0.12), trail_at(&v.trail, head, TRAIN_LEN + 0.12)) {
                let run = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt().max(1e-4);
                return ([q[0], q[2]], norm([b[0] - a[0], b[2] - a[2]]), q[1], (b[1] - a[1]) / run);
            }
        }
        (p, d, y, climb)
    }

    /// What's on segment `seg` now, as drawn (the Info tool's road card).
    pub fn on_way(&self, seg: usize) -> OnWay {
        let mut o = OnWay::default();
        for v in self.vehicles.iter().filter(|v| v.seg == seg && v.turning.is_none()) {
            match v.kind {
                Kind::Car(_) => o.cars += 1,
                Kind::Truck(_) => o.lorries += 1,
                Kind::Wagon => o.carts += 1,
                Kind::Tram => o.trams += 1,
                Kind::Walker(_) | Kind::Cyclist(_) => o.afoot += 1,
                Kind::Train(_) => continue,
            }
            if (v.eases() || v.kind == Kind::Tram) && (v.vel < 0.3 || v.wait > 0.0) {
                o.queued[v.fwd as usize] += 1;
                o.longest = o.longest.max(v.wait);
            }
        }
        o
    }

    /// Where the first train's engine is, if one is running (to follow it
    /// with the camera).
    pub fn train_at(&self) -> Option<[f32; 3]> {
        let v = self.vehicles.iter().find(|v| matches!(v.kind, Kind::Train(_)))?;
        let (p, _, y, _) = self.engine_place(v);
        Some([p[0], y, p[1]])
    }

    /// Where every vehicle is, to draw.
    pub fn instances(&self) -> Vec<Instance> {
        let mut out = Vec::new();
        for v in &self.vehicles {
            let (p, d, y, climb) = self.place(v);
            let model = match v.kind {
                Kind::Walker(look) => {
                    let f = (v.phase.fract() * crate::models::PED_FRAMES as f32) as u8 % crate::models::PED_FRAMES;
                    Model::Pedestrian(look * crate::models::PED_FRAMES + f)
                }
                Kind::Cyclist(look) => {
                    let f = (v.phase.fract() * crate::models::CYCLE_FRAMES as f32) as u8 % crate::models::CYCLE_FRAMES;
                    Model::Cyclist(look * crate::models::CYCLE_FRAMES + f)
                }
                Kind::Car(c) => Model::Car(c),
                Kind::Truck(e) => Model::Truck(e),
                // The horse's legs keep pace with the cart; it stands
                // square when stopped.
                Kind::Wagon => Model::Wagon(crate::models::horse_frame(v.phase, v.moving)),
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
            if v.eases() {
                // Its paint, brake lights, and the signal for the turn it is
                // making or coming up to.
                inst.paint = v.paint;
                let signal = if v.turning.is_some() {
                    v.signal
                } else {
                    match v.next.map(|l| l.turn) {
                        Some(Turn::Left) => scene::LEFT,
                        Some(Turn::Right) => scene::RIGHT,
                        _ => 0,
                    }
                };
                let brake = if v.brake { scene::BRAKE } else { 0 };
                inst.lamps = brake | signal | ((v.blink % 16) * scene::BLINK_STEP);
            }
            // (A train pushed: its head is its last car's front, and its
            // engine is drawn at the back with the cars.)
            if !v.pushed {
                out.push(inst);
            }
            if matches!(v.kind, Kind::Train(_)) {
                // Cars behind, back along the way the engine came: over
                // the nodes it has passed (where a road crosses the line,
                // the railway is in pieces) as along the piece it's on.
                // Pushed, the same train the other way round: each car
                // where it stood when it turned back, the engine last,
                // facing back.
                let head = [p[0], y, p[1]];
                let mut slots: Vec<(f32, Model, bool)> = (1..=4).map(|c| (0.5 * c as f32 + 0.2, Model::Boxcar((c % 4) as u8), false)).collect();
                if v.pushed {
                    for sl in slots.iter_mut() {
                        sl.0 = TRAIN_LEN - sl.0;
                    }
                    slots.push((TRAIN_LEN, model, true));
                }
                for (back, m, facing_back) in slots {
                    let Some(q) = trail_at(&v.trail, head, back) else { break };
                    let ahead = trail_at(&v.trail, head, back - 0.12).unwrap_or(q);
                    let behind = trail_at(&v.trail, head, back + 0.12).unwrap_or(q);
                    let (dx, dz) = (ahead[0] - behind[0], ahead[2] - behind[2]);
                    let run = (dx * dx + dz * dz).sqrt();
                    if run < 1e-4 {
                        break;
                    }
                    let (dx, dz, rise) = if facing_back { (-dx, -dz, behind[1] - ahead[1]) } else { (dx, dz, ahead[1] - behind[1]) };
                    let mut car = Instance::new(m, [q[0], q[1] + lift, q[2]], dx.atan2(dz));
                    car.pitch = (rise / run).atan();
                    out.push(car);
                }
            }
        }
        for p in &self.puffs {
            let t = p.age / p.life;
            let mut i = Instance::new(Model::Smoke, p.at, 0.0);
            let sz = p.size.0 + (p.size.1 - p.size.0) * t.sqrt();
            i.scale = [sz; 3];
            i.tint = [p.grey, p.grey, p.grey, p.alpha * (1.0 - t).powf(1.3) * (p.age * 10.0).min(1.0)];
            out.push(i);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn bicycles_rise_fall_and_come_back() {
        let (y1898, y1912, y1958, y2010) = (cycle_share(1898.0), cycle_share(1912.0), cycle_share(1958.0), cycle_share(2010.0));
        assert!(y1912 >= y1898 && y1898 > 0.25, "{y1898} {y1912}");
        assert!(y1958 < 0.1 && y2010 > 0.2, "{y1958} {y2010}");
    }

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
    fn a_train_turns_back_at_the_end_of_the_line_with_its_cars() {
        // Kyle picked "train turnarounds": cars blinked out when a train
        // turned back at the end of a line (they came on again behind the
        // engine as it went). Now it stands, then goes back as it stands,
        // its engine pushing, and pulls again from the other end; nothing
        // on the screen jumps or goes.
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (era_world::OX + 20.0, era_world::OY + 20.0);
        g.build_way(&straight([x, z], [x + 12.0, z]), Way::Rail, false);
        g.build_way(&straight([x + 8.0, z - 4.0], [x + 8.0, z + 4.0]), Way::Lane, false);
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        let first = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.nodes[g.net.segs[s].a].p[0] < x + 1.0).unwrap();
        let mut v = Vehicle::new(Kind::Train(0), first, true, 0, 3.0, 1.0);
        v.trail = laid_trail(&t.tracks[first], true, 3.0);
        t.vehicles.push(v);
        let dt = 1.0 / 60.0;
        let step = Way::Rail.speed() * 0.7 * 1.0 * dt + 0.01;
        let mut last: Option<Vec<Instance>> = None;
        let mut turns = 0;
        let mut was = false;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..4200 {
            t.advance(&g, dt);
            let v = &t.vehicles[0];
            if v.pushed != was {
                turns += 1;
                was = v.pushed;
            }
            let mut train: Vec<Instance> = t.instances().into_iter().filter(|i| matches!(i.model, Model::Boxcar(_) | Model::Locomotive(_))).collect();
            train.sort_by_key(|i| match i.model {
                Model::Boxcar(c) => c as usize,
                _ => 9,
            });
            assert_eq!(train.len(), 5, "frame {i}: {} cars and engine (pushed {}, seg {} at {:.2})", train.len(), v.pushed, v.seg, v.s);
            assert!(train.iter().all(|c| (c.pos[2] - z).abs() < 0.01), "frame {i}: off the line");
            let engine = train[4].pos[0];
            (lo, hi) = (lo.min(engine), hi.max(engine));
            // Its cars before the engine, half a unit apart, as it pulls
            // or pushes.
            let cars: Vec<f32> = [1, 2, 3, 0].iter().map(|&m| train.iter().find(|c| c.model == Model::Boxcar(m)).unwrap().pos[0]).collect();
            for w in cars.windows(2) {
                assert!(((w[0] - w[1]).abs() - 0.5).abs() < 0.02, "frame {i}: cars {:.3} apart", (w[0] - w[1]).abs());
            }
            assert!(((engine - cars[0]).abs() - 0.7).abs() < 0.02, "frame {i}: engine {:.3} from the first car", (engine - cars[0]).abs());
            if let Some(prev) = &last {
                for (a, b) in prev.iter().zip(&train) {
                    let d = ((a.pos[0] - b.pos[0]).powi(2) + (a.pos[2] - b.pos[2]).powi(2)).sqrt();
                    assert!(d <= step, "frame {i}: {:?} jumped {d:.3} (pushed {})", b.model, v.pushed);
                }
            }
            last = Some(train);
        }
        assert!(turns >= 2, "turned back {turns} times");
        assert!(lo < x + 3.5 && hi > x + 11.0, "ran {lo:.1}..{hi:.1}");
    }

    #[test]
    fn a_train_keeps_its_cars_over_a_level_crossing() {
        // Kyle: "train cars disappear when they go over road junctions":
        // a road across the line splits it in two, and the cars were only
        // drawn along the piece the engine was on.
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (era_world::OX + 20.0, era_world::OY + 20.0);
        g.build_way(&straight([x, z], [x + 20.0, z]), Way::Rail, false);
        g.build_way(&straight([x + 8.0, z - 4.0], [x + 8.0, z + 4.0]), Way::Lane, false);
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        let first = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.nodes[g.net.segs[s].a].p[0] < x + 1.0).unwrap();
        let mut v = Vehicle::new(Kind::Train(0), first, true, 0, 3.0, 1.0);
        v.trail = laid_trail(&t.tracks[first], true, 3.0);
        t.vehicles.push(v);
        let mut over = false;
        for _ in 0..1200 {
            t.advance(&g, 1.0 / 60.0);
            let out = t.instances();
            let cars: Vec<&Instance> = out.iter().filter(|i| matches!(i.model, Model::Boxcar(_))).collect();
            assert_eq!(cars.len(), 4, "engine on seg {} at {:.2}, turning {}", t.vehicles[0].seg, t.vehicles[0].s, t.vehicles[0].turning.is_some());
            for w in cars.windows(2) {
                let gap = ((w[0].pos[0] - w[1].pos[0]).powi(2) + (w[0].pos[2] - w[1].pos[2]).powi(2)).sqrt();
                assert!((gap - 0.5).abs() < 0.02, "cars {gap:.3} apart");
            }
            // All on the line.
            assert!(cars.iter().all(|c| (c.pos[2] - z).abs() < 0.01));
            // Until the last car is over the road.
            if t.vehicles[0].seg != first && t.vehicles[0].s > 3.0 {
                over = true;
                break;
            }
        }
        assert!(over, "the engine crossed the road");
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
            t.vehicles.push(Vehicle::new(Kind::Car(0), seg, k % 2 == 0, 0, s, 1.0));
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
        // (Thirty cars on four short streets: queues reach back to the
        // junction, and one at a mouth waits for room past it rather than
        // stopping in the middle, 14 s at the longest.)
        assert!(longest > 0.0 && longest < 16.0, "waited {longest} s");
        // They keep going through it (and turn round at the dead ends).
        assert!(turns > 0);
        assert!(t.vehicles.iter().all(|v| v.s < t.tracks[v.seg].len() || v.turning.is_some() || v.wait > 0.0));
    }

    /// Whether two vehicles' bodies overlap where they are (each a box as
    /// long and wide as its model, a little narrowed for mirrors).
    fn bump(t: &FreeTraffic, a: &Vehicle, b: &Vehicle) -> bool {
        let corners = |v: &Vehicle| {
            let (p, d, _, _) = t.place(v);
            let (back, front) = v.kind.reach();
            let w = 0.9 * match v.kind {
                Kind::Truck(e) => crate::models::extent(Model::Truck(e)).2,
                Kind::Tram => crate::models::extent(Model::Streetcar).2,
                _ => 0.07,
            };
            let l = left(d);
            let at = |u: f32, x: f32| add(p, add(mul(d, u), mul(l, x)));
            [at(front, w), at(front, -w), at(-back, -w), at(-back, w)]
        };
        let (ca, cb) = (corners(a), corners(b));
        for poly in [&ca, &cb] {
            for k in 0..4 {
                let e = sub(poly[(k + 1) % 4], poly[k]);
                let n = [e[1], -e[0]];
                let span = |c: &[P; 4]| c.iter().map(|q| dot(*q, n)).fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
                let ((a0, a1), (b0, b1)) = (span(&ca), span(&cb));
                if a1 <= b0 || b1 <= a0 {
                    return false;
                }
            }
        }
        true
    }

    #[test]
    fn cars_queue_without_running_into_each_other() {
        // Kyle: "it looks like collision isn't great or being ignored
        // entirely on traffic too". Only the one just ahead on the same
        // stretch of the same lane was kept clear of, by a gap shorter than
        // a lorry: one going through a junction ran over the rest, one
        // coming out of it landed on the queue past it, lorries in a queue
        // overlapped, and new ones were put down on top of others.
        let g = crossroads();
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        for k in 0..24 {
            let seg = k % t.tracks.len();
            let s = t.rand() * t.tracks[seg].len();
            let kind = if k % 3 == 0 { Kind::Truck(3) } else { Kind::Car((k % 20) as u8) };
            t.vehicles.push(Vehicle::new(kind, seg, k % 2 == 0, 0, s, 0.75 + 0.02 * (k % 25) as f32));
        }
        let mut bumps = 0;
        let mut seen = 0;
        for i in 0..4800 {
            t.advance(&g, 1.0 / 60.0);
            // (Once those put down on top of each other have drawn apart.)
            if i < 1800 {
                continue;
            }
            let vs = &t.vehicles;
            for a in 0..vs.len() {
                for b in a + 1..vs.len() {
                    seen += 1;
                    if bump(&t, &vs[a], &vs[b]) {
                        bumps += 1;
                    }
                }
            }
        }
        assert!(seen > 0);
        assert_eq!(bumps, 0, "{bumps} times two vehicles overlapped");
        // The Info card's count of what's on each street and queuing: every
        // car and lorry not in a junction, once; some of them queuing.
        let on: Vec<OnWay> = (0..t.tracks.len()).map(|s| t.on_way(s)).collect();
        let along = t.vehicles.iter().filter(|v| v.turning.is_none()).count() as u32;
        assert_eq!(on.iter().map(|o| o.cars + o.lorries).sum::<u32>(), along);
        assert!(on.iter().all(|o| o.queued[0] + o.queued[1] <= o.cars + o.lorries));
        assert!(on.iter().any(|o| o.queued[0] + o.queued[1] > 0), "no queue on four short streets");
    }
}
