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

use crate::emergency::PASSING;
use crate::freeworld::draw_y;
use crate::scene::{self, Instance};
use crate::Model;
use crate::models::CAR_BODIES;
use era_world::game::Game;
use era_world::geom::*;
use era_world::loops::SHED_LEN;
use era_world::net::{End, Link, Turn, Way};
use std::collections::HashMap;

/// A segment's lanes, ready to drive: its curve, the stretch between the
/// junctions at its ends, distance along it, and heights.
pub(crate) struct Track {
    bez: Bez,
    pub(crate) way: Way,
    tram: bool,
    bus: bool,
    /// How far street parking reaches out from the kerb on the right of
    /// travel, going b to a and a to b (by `fwd`): 0, none.
    park: [f32; 2],
    /// (t, distance from the start of the stretch, drawn height) along it.
    table: Vec<(f32, f32, f32)>,
    /// The box round its curve (min, max), for keeping traffic near the
    /// camera.
    pub(crate) bbox: (P, P),
    /// A railway: its ends of the line (`track::line_ends`), where its two
    /// tracks come together.
    ends: [(f32, f32); 2],
}

impl Track {
    /// Lanes going the way `fwd` says: an avenue's kerb lane is taken by
    /// cars parked along it.
    pub(crate) fn lanes(&self, fwd: bool) -> usize {
        let n = self.way.lanes();
        if n >= 2 && self.park[fwd as usize] > 0.0 { n - 1 } else { n }
    }

    pub(crate) fn len(&self) -> f32 {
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

    /// A railway: how far either track is from its middle at distance s
    /// from its start.
    fn half_gap(&self, s: f32) -> f32 {
        era_world::track::half_gap_on(&self.ends, self.len(), s)
    }

    /// The middle of the way at distance r from its start: point and
    /// heading (start to end).
    pub(crate) fn centre(&self, r: f32) -> (P, P) {
        let (t, _) = self.at(r.clamp(0.0, self.len()));
        (eval(&self.bez, t), norm(tangent(&self.bez, t)))
    }

    /// How steeply the way climbs at distance s along it, counted in the
    /// direction of travel: rise over run across a car's length.
    pub(crate) fn climb(&self, fwd: bool, s: f32) -> f32 {
        let l = self.len();
        let s = if fwd { s } else { l - s };
        let (a, b) = ((s - HALF_CAR).clamp(0.0, l), (s + HALF_CAR).clamp(0.0, l));
        if b - a < 1e-3 {
            return 0.0;
        }
        let rise = (self.at(b).1 - self.at(a).1) / (b - a);
        if fwd { rise } else { -rise }
    }

    /// The drawn height at parameter t (held level past the stretch's
    /// ends, in the junctions).
    fn y_at_t(&self, t: f32) -> f32 {
        let k = self.table.partition_point(|q| q.0 < t);
        if k == 0 {
            return self.table[0].2;
        }
        if k >= self.table.len() {
            return self.table[self.table.len() - 1].2;
        }
        let (a, b) = (self.table[k - 1], self.table[k]);
        let f = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 0.0 };
        a.2 + (b.2 - a.2) * f
    }

    /// Distance along the stretch at parameter t.
    fn s_at(&self, t: f32) -> f32 {
        let k = self.table.partition_point(|q| q.0 < t).min(self.table.len() - 1);
        self.table[k].1
    }

    /// As `pose`, but on in a straight line past either end of the
    /// stretch (a train coming in over the map's edge, or going off it).
    fn pose_past(&self, fwd: bool, lane: usize, s: f32) -> (P, P, f32) {
        let (p, d, y) = self.pose(fwd, lane, s);
        let over = if s < 0.0 { s } else { (s - self.len()).max(0.0) };
        (add(p, mul(d, over)), d, y)
    }

    /// Where lane `lane` of the direction `fwd` is at distance s along
    /// the stretch (counted in the direction of travel): point, heading,
    /// height.
    pub(crate) fn pose(&self, fwd: bool, lane: usize, s: f32) -> (P, P, f32) {
        let l = self.len();
        let s = if fwd { s } else { l - s };
        let (t, y) = self.at(s.clamp(0.0, l));
        let mut d = norm(tangent(&self.bez, t));
        if !fwd {
            d = mul(d, -1.0);
        }
        let o = if self.way == Way::Rail {
            // The right-hand track (`track`).
            self.half_gap(s)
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
            // Clear of cars parked along a street's kerb (but on the rails
            // where a streetcar runs: everything keeps to them).
            let o = self.way.lane_offset(lane);
            let park = self.park[fwd as usize];
            if park > 0.0 && self.way.lanes() == 1 && !self.tram { o.min(self.way.half() - self.way.sidewalk() - park - 0.075) } else { o }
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
    Bus(u8),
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

    /// Kept about the camera (`FreeTraffic::set_view`): all but trains,
    /// streetcars and buses, which run their lines.
    fn local(self) -> bool {
        !matches!(self, Kind::Train(_) | Kind::Tram | Kind::Bus(_))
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
            Kind::Bus(e) => Model::Bus(e),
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
/// How far a train goes crossing over from one track to the other.
const CROSS: f32 = 3.0;

/// How far right of its own track a train crossing over to it is
/// (`Vehicle::shift`), `ahead` further on.
fn eased([o, gone]: [f32; 2], ahead: f32) -> f32 {
    if o == 0.0 {
        return 0.0;
    }
    let u = ((gone + ahead) / CROSS).clamp(0.0, 1.0);
    o * (1.0 - u * u * (3.0 - 2.0 * u))
}

/// Where something at `p` heading `d` goes to pass those standing at the
/// curb (an ambulance, a police car): out round them, their middles `room`
/// apart.
fn round(standing: &[(P, P)], p: P, d: P, room: f32) -> P {
    let mut out = p;
    for &(q, e) in standing {
        let by = sub(p, q);
        let (along, side) = (dot(by, e).abs(), dot(by, left(e)));
        if along < 0.95 && dot(d, e) > 0.8 && (-0.06..room).contains(&side) {
            let u = ((0.95 - along) / 0.6).min(1.0);
            out = add(out, mul(left(e), (room - side) * u * u * (3.0 - 2.0 * u)));
        }
    }
    out
}

/// Where something at `p` heading `d` pulls over to, out of the way of
/// those coming up behind it with a bell or a siren going.
fn over(calls: &[(P, P, crate::Call)], p: P, d: P) -> P {
    let mut out = p;
    for &(q, e, _) in calls {
        let by = sub(p, q);
        let (ahead, side) = (dot(by, e), dot(by, right(e)));
        if (-0.9..1.7).contains(&ahead) && dot(d, e) > 0.8 && (-0.06..PASSING).contains(&side) {
            let u = if ahead > 0.0 { (1.7 - ahead) / 0.8 } else { (ahead + 0.9) / 0.5 }.min(1.0);
            out = add(out, mul(right(e), (PASSING - side) * u * u * (3.0 - 2.0 * u)));
        }
    }
    out
}

/// How far ahead a train looks for others in its way (`train_room`), and
/// the steps it looks in; trains foul each other where their tracks'
/// centres come closer than `FOUL` (a double line's tracks are
/// `track::GAP` apart, so trains pass on them).
const LOOK: f32 = 18.0;
const LOOK_STEP: f32 = 0.12;
const FOUL: f32 = 0.34;
/// Kept clear behind a train that turns back at the end of the line, or
/// runs round its train there: room for it to cross over to its own
/// track as it pulls out past.
const TURN_ROOM: f32 = CROSS + 1.0;
/// A train slows to stop within this of where it must.
const TRAIN_BRAKE: f32 = 1.5;
/// Seconds a train waits on others before it enters its unsticking grace window.
const TRAIN_STUCK: f32 = 15.0;
/// Seconds an unstuck train ignores blocking so it drives completely clear of a deadlock.
const TRAIN_CLEAR_TIME: f32 = 5.0;
/// How much of where a train's engine has been it keeps (a little more
/// than its cars), and how far apart the points are.
const TRAIL: f32 = 3.4;
const TRAIL_STEP: f32 = 0.05;
/// A run-round loop's other track is clear of a train's cars where it's
/// this far from theirs (centre to centre); and an engine runs round at
/// this share of its speed.
const LOOP_CLEAR: f32 = 0.32;
const SHUNT: f32 = 0.45;

/// A train in an engine shed (`era_world::loops`), in seconds from when
/// it stops at the end of the line: its doors swing shut behind it, it is
/// turned (its engine on the far end, chimney first), the doors swing
/// open, and it pulls out.
const SHED_SHUT: (f32, f32) = (0.6, 1.8);
const SHED_TURN: f32 = 3.4;
const SHED_OPEN: (f32, f32) = (5.0, 6.2);
const SHED_LEAVE: f32 = 6.6;

/// An engine shed as drawn, and its look.
#[derive(Clone, Debug)]
struct RunShed {
    body: Instance,
    era: u8,
}

/// A train in engine shed `at` (`FreeTraffic::shed_step`).
#[derive(Clone, Copy, Debug)]
struct InShed {
    at: usize,
    t: f32,
    turned: bool,
}

/// How far open an engine shed's doors are (0 shut, 1 open) for a train
/// `t` seconds in.
fn shed_doors(t: f32) -> f32 {
    let ramp = |(a, b): (f32, f32)| smoothstep((t - a) / (b - a));
    if t < SHED_OPEN.0 { 1.0 - ramp(SHED_SHUT) } else { ramp(SHED_OPEN) }
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A polyline as (distance along it, point as drawn).
type Line = Vec<(f32, [f32; 3])>;

/// Measure out points into a `Line`.
fn measure(pts: &[[f32; 3]]) -> Line {
    let mut out: Line = Vec::with_capacity(pts.len());
    let mut d = 0.0;
    for (i, &q) in pts.iter().enumerate() {
        if i > 0 {
            let p = pts[i - 1];
            let l = ((q[0] - p[0]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
            if l < 1e-5 {
                continue;
            }
            d += l;
        }
        out.push((d, q));
    }
    out
}

/// The point at distance d along a line (held at its ends).
fn line_at(line: &[(f32, [f32; 3])], d: f32) -> [f32; 3] {
    let k = line.partition_point(|q| q.0 < d);
    if k == 0 {
        return line[0].1;
    }
    if k >= line.len() {
        return line[line.len() - 1].1;
    }
    let (a, b) = (line[k - 1], line[k]);
    let f = if b.0 > a.0 { (d - a.0) / (b.0 - a.0) } else { 0.0 };
    [a.1[0] + (b.1[0] - a.1[0]) * f, a.1[1] + (b.1[1] - a.1[1]) * f, a.1[2] + (b.1[2] - a.1[2]) * f]
}

/// The points along a line from d0 to d1 (either way), ends included.
fn line_part(line: &[(f32, [f32; 3])], d0: f32, d1: f32) -> Vec<[f32; 3]> {
    let mut out = vec![line_at(line, d0)];
    if d0 < d1 {
        out.extend(line.iter().filter(|q| q.0 > d0 && q.0 < d1).map(|q| q.1));
    } else {
        out.extend(line.iter().rev().filter(|q| q.0 < d0 && q.0 > d1).map(|q| q.1));
    }
    out.push(line_at(line, d1));
    out
}

/// The distance along a measured line of the i'th of the points it was
/// measured from (the same point, repeats dropped).
fn line_at_index(line: &[(f32, [f32; 3])], pts: &[[f32; 3]], i: usize) -> f32 {
    let q = pts[i];
    line.iter().min_by(|a, b| {
        let da = (a.1[0] - q[0]).powi(2) + (a.1[2] - q[2]).powi(2);
        let db = (b.1[0] - q[0]).powi(2) + (b.1[2] - q[2]).powi(2);
        da.total_cmp(&db)
    }).map(|x| x.0).unwrap_or(0.0)
}

/// The nearest point of a line to p: its distance along, and from p.
fn line_near(line: &[(f32, [f32; 3])], p: P) -> (f32, f32) {
    let mut best = (0.0, f32::MAX);
    for w in line.windows(2) {
        let (a, b) = ([w[0].1[0], w[0].1[2]], [w[1].1[0], w[1].1[2]]);
        let ab = sub(b, a);
        let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
        let d = dist(p, add(a, mul(ab, t)));
        if d < best.1 {
            best = (w[0].0 + (w[1].0 - w[0].0) * t, d);
        }
    }
    best
}

/// A run-round loop at the end of a line (`era_world::loops`), for a
/// train coming in toward the end along one of its two tracks: the other
/// is its engine's way round.
#[derive(Clone, Debug)]
struct RunLoop {
    /// From the end of the line in along the train's track, on past the
    /// far switch a little.
    side: Line,
    /// From the near switch along the other track to the far one.
    free: Line,
    /// The switches, from the end of the line.
    near: f32,
    far: f32,
    /// Where the engine stands as the train comes in (its middle, from
    /// the end of the line): its cars just clear of the other track.
    stop: f32,
    /// The train's track, switch to switch.
    segs: Vec<usize>,
}

/// An engine running round its train on a loop (`FreeTraffic::run_round`).
#[derive(Clone, Debug)]
struct RunRound {
    /// Its way round, and where along it each move ends: forward off its
    /// train past the near switch; back round the loop and past the far
    /// switch; forward again to the train's other end.
    path: Line,
    ends: [f32; 3],
    at: f32,
    leg: usize,
    /// Seconds to stand before the next move (or before it pulls away).
    pause: f32,
    /// Where the engine stood: the cars stand behind it as they were.
    head: [f32; 3],
    /// The train's head once coupled at the other end (stretch, way,
    /// along) and its trail then; the stretches it stands on.
    then: (usize, bool, f32),
    trail: Vec<[f32; 3]>,
    segs: Vec<usize>,
}

impl RunRound {
    /// Where the engine is: point, the way it faces (toward the end of
    /// the line all the way round: it never turns), height and climb.
    fn engine(&self) -> (P, P, f32, f32) {
        let leg = self.ends.iter().position(|&e| self.at <= e + 1e-4).unwrap_or(2);
        let (lo, hi) = (if leg == 0 { 0.0 } else { self.ends[leg - 1] }, self.ends[leg]);
        let (a, b) = (line_at(&self.path, (self.at - 0.06).max(lo)), line_at(&self.path, (self.at + 0.06).min(hi)));
        let q = line_at(&self.path, self.at);
        let run = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt().max(1e-4);
        // Out and back in it runs forward; round the loop, backward.
        let k = if leg == 1 { -1.0 } else { 1.0 };
        ([q[0], q[2]], [k * (b[0] - a[0]) / run, k * (b[2] - a[2]) / run], q[1], k * (b[1] - a[1]) / run)
    }
}

/// A train's trail laid back along the stretch it is on from `s` (as it
/// comes on: it has been nowhere else yet).
fn laid_trail(tr: &Track, fwd: bool, s: f32) -> Vec<[f32; 3]> {
    let n = (TRAIL / TRAIL_STEP) as usize;
    // (One coming in over the map's edge, short of the stretch: straight
    // back from it, off the map.)
    (1..=n)
        .rev()
        .map(|i| s - i as f32 * TRAIL_STEP)
        .filter(|&b| b >= 0.0 || s < 0.0)
        .map(|b| {
            let (q, _, y) = tr.pose_past(fwd, 0, b);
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
pub(crate) const WALK_LANE: usize = usize::MAX - 1;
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

/// Cars' colours by era (`models::car_era`), with how common each was:
/// every car body (`Model::Car(0..20)`) is repainted at random from its era's
/// full range so identical models appear in varied colours across traffic and parking.
const CAR_COLOURS: [&[([f32; 3], f32)]; 5] = [
    // To 1925: black, dark forest green, oxblood maroon, midnight navy, chestnut brown, slate blue, cream.
    &[
        ([0.08, 0.08, 0.09], 2.8),
        ([0.14, 0.28, 0.18], 1.6),
        ([0.42, 0.11, 0.10], 1.6),
        ([0.13, 0.18, 0.34], 1.5),
        ([0.34, 0.23, 0.14], 1.2),
        ([0.24, 0.32, 0.38], 1.0),
        ([0.84, 0.79, 0.66], 0.8),
    ],
    // The thirties: black, burgundy, emerald, navy, tan, steel grey, cream, dusty blue, olive.
    &[
        ([0.08, 0.08, 0.09], 1.8),
        ([0.42, 0.12, 0.13], 2.0),
        ([0.15, 0.30, 0.20], 1.8),
        ([0.13, 0.20, 0.36], 1.8),
        ([0.62, 0.52, 0.38], 1.4),
        ([0.38, 0.40, 0.42], 1.3),
        ([0.86, 0.82, 0.68], 1.1),
        ([0.28, 0.42, 0.56], 1.2),
        ([0.32, 0.36, 0.20], 1.0),
    ],
    // The fifties: turquoise, coral pink, butter yellow, mint, sky blue, cherry red, cream, black, royal blue, tangerine.
    &[
        ([0.30, 0.72, 0.68], 1.8),
        ([0.90, 0.56, 0.62], 1.4),
        ([0.94, 0.84, 0.44], 1.4),
        ([0.56, 0.84, 0.66], 1.3),
        ([0.44, 0.66, 0.88], 1.6),
        ([0.78, 0.14, 0.13], 1.7),
        ([0.92, 0.89, 0.80], 1.1),
        ([0.09, 0.09, 0.10], 0.9),
        ([0.18, 0.32, 0.58], 1.2),
        ([0.90, 0.46, 0.24], 1.0),
    ],
    // 1965-94: saddle brown, harvest gold, avocado, burgundy, burnt orange, navy,
    // powder blue, cream white, beige, bright red, silver, forest green, mustard.
    &[
        ([0.44, 0.29, 0.17], 1.5),
        ([0.82, 0.64, 0.20], 1.5),
        ([0.44, 0.52, 0.22], 1.3),
        ([0.48, 0.11, 0.16], 1.5),
        ([0.86, 0.40, 0.12], 1.2),
        ([0.14, 0.20, 0.38], 1.3),
        ([0.52, 0.68, 0.84], 1.3),
        ([0.90, 0.89, 0.84], 1.4),
        ([0.78, 0.70, 0.54], 1.1),
        ([0.74, 0.13, 0.12], 1.4),
        ([0.66, 0.68, 0.72], 1.1),
        ([0.15, 0.34, 0.22], 1.1),
        ([0.72, 0.54, 0.18], 1.0),
    ],
    // From 1995: lively mix of silver, pearl white, jet black, gunmetal, cobalt blue,
    // crimson red, emerald green, metallic teal, champagne, burnt orange, sunlit yellow, slate blue.
    &[
        ([0.74, 0.75, 0.78], 2.0),
        ([0.92, 0.92, 0.90], 2.0),
        ([0.08, 0.08, 0.10], 1.6),
        ([0.38, 0.40, 0.44], 1.4),
        ([0.14, 0.26, 0.54], 1.8),
        ([0.72, 0.11, 0.12], 1.8),
        ([0.14, 0.38, 0.24], 1.3),
        ([0.16, 0.48, 0.52], 1.3),
        ([0.78, 0.70, 0.56], 1.1),
        ([0.84, 0.38, 0.14], 1.0),
        ([0.90, 0.74, 0.20], 0.9),
        ([0.38, 0.54, 0.72], 1.3),
        ([0.46, 0.14, 0.22], 1.2),
    ],
];

/// Lorries' colours by era (`models::truck_era`).
const TRUCK_COLOURS: [&[([f32; 3], f32)]; 4] = [
    &[([0.25, 0.32, 0.22], 3.0), ([0.36, 0.13, 0.11], 1.0), ([0.16, 0.20, 0.32], 1.0), ([0.32, 0.25, 0.17], 1.0)],
    &[([0.58, 0.14, 0.12], 2.0), ([0.22, 0.36, 0.24], 2.0), ([0.18, 0.28, 0.50], 1.0), ([0.86, 0.48, 0.12], 1.0), ([0.30, 0.30, 0.32], 1.0)],
    &[([0.88, 0.88, 0.85], 6.0), ([0.92, 0.76, 0.18], 1.0), ([0.70, 0.71, 0.72], 2.0), ([0.70, 0.14, 0.12], 1.0), ([0.20, 0.32, 0.58], 1.0)],
    &[([0.92, 0.92, 0.92], 6.0), ([0.94, 0.80, 0.20], 1.0), ([0.72, 0.73, 0.75], 2.0), ([0.66, 0.12, 0.10], 1.0), ([0.18, 0.30, 0.56], 1.0)],
];

/// A car's or lorry's paint (see `FreeTraffic::paint_for`), chosen by r
/// and lightened or darkened by `shade` (both 0..1).
fn paint_pick(kind: Kind, r: f32, shade: f32) -> Option<[f32; 3]> {
    let list: &[([f32; 3], f32)] = match kind {
        Kind::Car(m) => CAR_COLOURS[(m / CAR_BODIES) as usize % CAR_COLOURS.len()],
        Kind::Truck(e) => TRUCK_COLOURS[e as usize % TRUCK_COLOURS.len()],
        _ => return None,
    };
    let total: f32 = list.iter().map(|c| c.1).sum();
    let mut r = r * total;
    let mut pick = list[0].0;
    for &(c, w) in list {
        pick = c;
        r -= w;
        if r <= 0.0 {
            break;
        }
    }
    let k = 0.92 + 0.14 * shade;
    Some([(pick[0] * k).min(1.0), (pick[1] * k).min(1.0), (pick[2] * k).min(1.0)])
}

/// Random era-appropriate paint for a `Model::Car(model)` instance (`r` and `shade` in `0..1`).
pub fn car_paint(model: u8, r: f32, shade: f32) -> Option<[f32; 3]> {
    paint_pick(Kind::Car(model), r, shade)
}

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
        Service::FreightDepot => 2.0,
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
    /// How far it has rolled, for its wheels to turn by: a train's engine,
    /// a streetcar or a cart, the way it faces (and where it was last);
    /// and a train's cars, the way they're going.
    rolled: f32,
    rolled_from: Option<P>,
    cars_rolled: f32,
    cars_from: Option<P>,
    /// A train: where its engine has been lately (x, drawn height, z),
    /// oldest first, for its cars to follow (see `TRAIL`).
    trail: Vec<[f32; 3]>,
    /// A train: its engine at the back, pushing (since it turned back at
    /// the end of a line; it pulls again after the next), and the
    /// stretches it has run along lately, newest last.
    pushed: bool,
    came: Vec<usize>,
    /// A train: its engine facing back along it (tender first: it has
    /// run round its train, or pushes it), its cars the other way round
    /// from how they came on, and its engine running round now.
    tender_first: bool,
    flipped: bool,
    runround: Option<Box<RunRound>>,
    /// A train: in an engine shed now.
    in_shed: Option<InShed>,
    /// A train: its four cars (`Model::Boxcar(id)`), ordered from the engine back.
    consist: [u8; 4],
    /// A train: seconds left stopped at a station's platform.
    station_pause: f32,
    /// A train crossing over to its own track (having turned back short
    /// of the end of a line, or run round its train): how far to the right
    /// of it it was, and how far it has gone since (it's over in `CROSS`).
    shift: [f32; 2],
    /// A train: how long it has been held up by another (`train_room`).
    stuck: f32,
    /// A train: where it's making for (`Trips`), and gone off the map's
    /// edge (it leaves the traffic).
    trip: Trip,
    out: bool,
}

/// Where a train is making for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Trip {
    /// The station (the service's index) it calls at.
    To(usize),
    /// Off the map, by the nearest edge the line runs to.
    #[default]
    Out,
}

impl Vehicle {
    fn new(kind: Kind, seg: usize, fwd: bool, lane: usize, s: f32, speed: f32) -> Self {
        Vehicle { kind, seg, fwd, lane, s, speed, turning: None, phase: 0.0, life: f32::INFINITY, via: None, from_lane: 0, wait: 0.0, vel: 1.0, brake: false, next: None, signal: 0, paint: None, blink: 0, puff: 0.0, moving: false, rolled: 0.01, rolled_from: None, cars_rolled: 0.01, cars_from: None, trail: Vec::new(), pushed: false, came: Vec::new(), tender_first: false, flipped: false, runround: None, in_shed: None, consist: [1, 2, 3, 0], station_pause: 0.0, shift: [0.0, 0.0], stuck: 0.0, trip: Trip::Out, out: false }
    }

    /// A train crossing over to its own track: how far to the right of it
    /// it is now.
    fn cross(&self) -> f32 {
        eased(self.shift, 0.0)
    }

    /// Cars, lorries, buses and carts: they ease in and out of their speed.
    fn eases(&self) -> bool {
        matches!(self.kind, Kind::Car(_) | Kind::Truck(_) | Kind::Wagon | Kind::Bus(_))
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
    /// Each node's junction's tilt (`Net::tilt`), for those going through.
    tilts: Vec<P>,
    vehicles: Vec<Vehicle>,
    puffs: Vec<Puff>,
    seed: u64,
    /// The run-round loops, and which one a train on a stretch (going
    /// the way given) is coming in to.
    loops: Vec<RunLoop>,
    loop_of: HashMap<(usize, bool), usize>,
    /// The engine sheds (as the game's list), which one a train on a
    /// stretch (going the way given) is coming in to, and what they were
    /// found from.
    sheds: Vec<RunShed>,
    shed_of: HashMap<(usize, bool), usize>,
    shed_key: u64,
    /// Cars parked along the kerbs (`era_world::kerb`), and what they
    /// were placed from.
    parked: Vec<Instance>,
    parked_key: u64,
    /// Where the camera looks and how far about it traffic is kept (None:
    /// all over the map). See `set_view`.
    view: Option<(P, f32)>,
    /// Where people set out on foot from (near the view), and what that
    /// was worked out from.
    setting: Vec<(P, f32)>,
    setting_key: (u32, usize, i32, i32, i32),
    /// The share of all the places people set out from that is near the
    /// view (1 with no view).
    setting_share: f32,
    /// Where trains go, and whether the first of them have come on (all
    /// over the line; the rest come in from the map's edge).
    trips: Trips,
    trains_on: bool,
    /// Grade level crossings: signposts, flashing signals and animated gate arms.
    crossings: Vec<RunCrossing>,
    /// Crossing protection era (0: crossbuck <1925, 1: flashers 1925–1954, 2: gates 1955+).
    crossing_era: u8,
    /// Underground tunnel stretches `(a, b, half_width)` where vehicles and
    /// train cars are hidden inside the hill.
    tunnel_zones: Vec<(P, P, f32)>,
    /// Active fire response trucks and patrolling police cruisers.
    emergency: crate::emergency::Emergency,
}

/// One approaching corner of a road-rail level crossing.
struct CrossingCorner {
    post_pos: [f32; 3],
    post_yaw: f32,
    gate_pos: [f32; 3],
    gate_yaw: f32,
    arm_len: f32,
}

/// Live animation state of one level crossing.
struct RunCrossing {
    p: P,
    corners: Vec<CrossingCorner>,
    /// 0.0 = open (upright), 1.0 = closed (horizontal across oncoming lane).
    gate: f32,
    active: bool,
    phase: u8,
}

/// Where trains go (Kyle picked trips over trains wandering): in from the
/// map's edge, to a station on the live railway and out again, or
/// straight through. For each place they make for, how far it is from
/// each stretch going each way (stretch s going a to b is `2 s + 1`, b
/// to a `2 s`): at a switch a train takes the way on that gets it there
/// soonest, turning back at the end of a line if it must.
#[derive(Default)]
struct Trips {
    /// The stations on the live railway (passenger stations and freight
    /// depots/yards): service index, segment, along distance from `a`, and
    /// whether it is a passenger station (`true`) or freight (`false`).
    stations: Vec<(usize, usize, f32, bool)>,
    /// How far each station is, and the map's edge.
    to_station: Vec<Vec<f32>>,
    to_edge: Vec<f32>,
    /// The ways in from the map's edge: a stretch, going in along it.
    portals: Vec<(usize, bool)>,
    /// The ways on from each state (`links_from`), for looking ahead.
    ways: Vec<Vec<Link>>,
    /// What they were found from (the stations).
    key: u64,
}

/// Whether a train consist is a passenger train (coaches 9 or 10) rather than freight wagons.
fn is_passenger_consist(consist: [u8; 4]) -> bool {
    matches!(consist[0], 9 | 10)
}

/// Turning back at the end of a line, as far as running on this much.
const TURN_BACK: f32 = 30.0;

fn state(seg: usize, fwd: bool) -> usize {
    2 * seg + fwd as usize
}

/// Where a train goes on to from a way on at a junction: back along the
/// same stretch, or along the next.
fn state_after(from: (usize, bool), l: &Link) -> (usize, bool) {
    if l.turn == Turn::Back { (from.0, !from.1) } else { (l.to.seg, l.to.at_a) }
}

impl Trips {
    fn new(g: &Game, tracks: &[Track]) -> Trips {
        let net = &g.net;
        let n = 2 * net.segs.len();
        let size = g.map.size();
        let edge = |node: usize| era_world::rail::on_edge(size, net.nodes[node].p) && net.ends(node).iter().filter(|e| net.segs[e.seg].way == Way::Rail).count() == 1;
        let mut portals = Vec::new();
        let mut exits = Vec::new();
        for s in 0..net.segs.len().min(tracks.len()) {
            let g0 = net.segs[s];
            if g0.way != Way::Rail {
                continue;
            }
            if edge(g0.a) {
                portals.push((s, true));
                exits.push(state(s, false));
            }
            if edge(g0.b) {
                portals.push((s, false));
                exits.push(state(s, true));
            }
        }
        // Each way on from each state, and what it costs to take it (none
        // back from the map's edge: a train there goes on off the map).
        let mut back: Vec<Vec<(usize, f32)>> = vec![Vec::new(); n];
        let mut ways: Vec<Vec<Link>> = vec![Vec::new(); n];
        for s in 0..net.segs.len() {
            if net.segs[s].way != Way::Rail || s >= tracks.len() {
                continue;
            }
            for fwd in [false, true] {
                ways[state(s, fwd)] = net.links_from(End { seg: s, at_a: !fwd });
                if exits.contains(&state(s, fwd)) {
                    continue;
                }
                for &l in &ways[state(s, fwd)] {
                    let to = state_after((s, fwd), &l);
                    let cost = if l.turn == Turn::Back { TURN_BACK } else { tracks[to.0].len() };
                    back[state(to.0, to.1)].push((state(s, fwd), cost));
                }
            }
        }
        // How far from the goals, each state (back from them along the ways on).
        let far = |goals: &[usize]| -> Vec<f32> {
            let mut d = vec![f32::INFINITY; n];
            let mut heap = std::collections::BinaryHeap::new();
            for &q in goals {
                d[q] = 0.0;
                heap.push(std::cmp::Reverse((0u32, q)));
            }
            // (Distances are never negative, so their bits sort as they do.)
            while let Some(std::cmp::Reverse((bits, v))) = heap.pop() {
                let dv = f32::from_bits(bits);
                if dv > d[v] {
                    continue;
                }
                for &(u, c) in &back[v] {
                    let du = dv + c;
                    if du < d[u] {
                        d[u] = du;
                        heap.push(std::cmp::Reverse((du.to_bits(), u)));
                    }
                }
            }
            d
        };
        let stations: Vec<(usize, usize, f32, bool)> = era_world::rail::Rail::new(g)
            .depots(g)
            .into_iter()
            .filter(|&(_, _, seg)| seg < tracks.len())
            .map(|(k, _, seg)| {
                let t = net.nearest_on(g.services[k].centre(), era_world::rail::DEPOT_TRACK, |x| x.way == Way::Rail).filter(|q| q.0 == seg).map_or(0.5, |q| q.1);
                (k, seg, tracks[seg].s_at(t), g.services[k].kind.is_passenger_station())
            })
            .collect();
        let to_station = stations.iter().map(|&(_, seg, _, _)| far(&[state(seg, false), state(seg, true)])).collect();
        Trips { to_edge: far(&exits), stations, to_station, portals, ways, key: Trips::key(g) }
    }

    /// What the stations were found from.
    fn key(g: &Game) -> u64 {
        g.services.iter().enumerate().filter(|(_, s)| s.kind.is_rail_station()).fold(g.services.len() as u64, |h, (k, s)| {
            let c = s.centre();
            h.wrapping_mul(0x100_0000_01b3) ^ (k as u64) ^ ((s.kind as u64) << 40) ^ ((c[0].to_bits() as u64) << 20) ^ (c[1].to_bits() as u64)
        })
    }

    /// How far each state is from where a train on a trip is making for
    /// (None: a station no longer on the live railway).
    fn toward(&self, trip: Trip) -> Option<&Vec<f32>> {
        match trip {
            Trip::Out => Some(&self.to_edge),
            Trip::To(k) => self.stations.iter().position(|s| s.0 == k).map(|i| &self.to_station[i]),
        }
    }

    /// Where a train on a trip to a station stops (its engine a little past
    /// the point by the station, so the train stands along it), on the
    /// stretch it's on going the way it is; None on any other.
    fn stop(&self, trip: Trip, seg: usize, fwd: bool, len: f32) -> Option<f32> {
        let Trip::To(k) = trip else { return None };
        let &(_, _, at, _) = self.stations.iter().find(|q| q.0 == k && q.1 == seg)?;
        Some(((if fwd { at } else { len - at }) + STOP_PAST).clamp(0.0, (len - 0.05).max(0.0)))
    }
}

/// How far past the point by its station a train's engine stops.
const STOP_PAST: f32 = 0.5;

/// How much further than the view's reach a car or walker may go before
/// it leaves the road (so they don't wink out at the edge of the view).
const VIEW_SLACK: f32 = 1.3;

/// How far a point lies from a box (0 inside it).
fn box_dist((lo, hi): (P, P), p: P) -> f32 {
    let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
    let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
    dx.hypot(dy)
}

impl FreeTraffic {
    pub fn new(seed: u64) -> Self {
        FreeTraffic {
            seed: seed | 1,
            emergency: crate::emergency::Emergency::new(seed ^ 0x517c_c1b7_2722_0a95),
            ..Default::default()
        }
    }

    /// Keep the cars, carts, lorries and people on foot about the camera:
    /// they come on only on ways within `radius` of `centre`, in the
    /// numbers today's rules give for the ways and people there, and go off
    /// once well beyond it. Trains, streetcars and buses run the whole
    /// network as before. None (the default): the whole map, as one view.
    pub fn set_view(&mut self, view: Option<(P, f32)>) {
        self.view = view;
    }

    /// Whether point `p` lies underground inside a tunnel bore.
    fn in_tunnel(&self, p: P) -> bool {
        if self.tunnel_zones.is_empty() {
            return false;
        }
        self.tunnel_zones.iter().any(|&(a, b, hw)| dist(p, era_world::net::closest_on(a, b, p).0) <= hw)
    }

    /// Is stretch s within the view's reach (times `slack`)?
    fn near(&self, s: usize, slack: f32) -> bool {
        self.view.is_none_or(|(c, r)| box_dist(self.tracks[s].bbox, c) <= r * slack)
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
        let shed_key = g.sheds.iter().fold(g.sheds.len() as u64, |h, s| h.wrapping_mul(0x100_0000_01b3) ^ ((s.end[0].to_bits() as u64) << 32 | s.end[1].to_bits() as u64));
        if key != self.key || self.tracks.len() != g.net.segs.len() || shed_key != self.shed_key {
            self.key = key;
            self.shed_key = shed_key;
            self.rebuild(g);
            self.trips = Trips::new(g, &self.tracks);
        } else if Trips::key(g) != self.trips.key {
            self.trips = Trips::new(g, &self.tracks);
        }
        // The parked cars: again each week, or when the parking changes.
        let parked_key = g.net.segs.iter().filter(|x| x.kerb.on()).fold(self.key ^ (g.week as u64) << 40, |h, x| h.wrapping_mul(0x100_0000_01b3) ^ (x.kerb.fill * 256.0) as u64);
        if parked_key != self.parked_key {
            self.parked_key = parked_key;
            self.parked = self.park_cars(g);
        }
        // Enough vehicles for the roads there are.
        // (Cars and people only on the ways about the view, when there is
        // one; trains, streetcars and buses all over.)
        let near: Vec<bool> = (0..self.tracks.len()).map(|s| self.near(s, 1.0)).collect();
        let road_len: f32 = self.tracks.iter().zip(&near).filter(|(t, n)| **n && t.way.is_road()).map(|(t, _)| t.len()).sum();
        let rail_len: f32 = self.tracks.iter().filter(|t| t.way == Way::Rail).map(|t| t.len()).sum();
        // A few carts and cars about town anywhere, and more where the
        // sim's commuters and trucks drive (their volume on each segment).
        let busy: f32 = g.net.segs.iter().enumerate().filter(|(s, sg)| sg.way.is_road() && *s < self.tracks.len() && near[*s]).map(|(s, sg)| sg.vol * self.tracks[s].len()).sum();
        let want_cars = ((road_len / 12.0 + busy / 30.0) as usize).min(600);
        // Scale train traffic with track length, active stations, rail freight/passenger
        // volume and town population so larger cities see lively rail activity.
        let stations = g.services.iter().filter(|s| s.kind.is_rail_station()).count();
        let rail_vol: f32 = g.net.segs.iter().filter(|s| s.way == Way::Rail).map(|s| s.vol).sum();
        let pop_trains = (g.population() as f32 / 900.0) as usize;
        let freight_trains = (rail_vol / 80.0) as usize;
        let want_trains = if rail_len > 20.0 {
            (1 + (rail_len / 90.0) as usize + stations.min(4) / 2 + pop_trains.min(3) + freight_trains.min(3))
                .min((rail_len / 14.0).max(1.0) as usize)
                .min(8)
        } else {
            0
        };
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
        // Buses: along paved bus routes from 1925, scaled with route length and ridership.
        let bus_segs: Vec<usize> = (0..self.tracks.len()).filter(|&s| self.tracks[s].bus && self.tracks[s].len() > 0.3).collect();
        let bus_len: f32 = bus_segs.iter().map(|&s| self.tracks[s].len()).sum();
        let bus_riders: f32 = bus_segs.iter().map(|&s| g.net.segs[s].riders).fold(0.0, f32::max);
        let want_buses = if bus_len > 0.0 { ((bus_len / 12.0) * (1.0 + bus_riders / 70.0).min(2.0)).ceil() as usize } else { 0 };
        let buses = self.vehicles.iter().filter(|v| matches!(v.kind, Kind::Bus(_))).count();
        if buses < want_buses {
            let seg = bus_segs[(self.rand() * bus_segs.len() as f32) as usize % bus_segs.len()];
            let s = self.rand() * self.tracks[seg].len();
            let fwd = self.rand() < 0.5;
            let lane = self.tracks[seg].lanes(fwd) - 1;
            let kind = Kind::Bus(crate::models::bus_era(year));
            let (back, front) = kind.reach();
            let free = self.vehicles.iter().filter(|o| !o.kind.afoot() && o.seg == seg && o.fwd == fwd && o.lane == lane).all(|o| {
                let (ob, of) = o.kind.reach();
                let d = o.along() - s;
                d > front + ob + CLEAR + FOLLOW || -d > back + of + CLEAR + FOLLOW
            });
            if free {
                let mut v = Vehicle::new(kind, seg, fwd, lane, s, 0.85);
                v.blink = (self.rand() * 16.0) as u8 % 16;
                self.vehicles.push(v);
            }
        } else if buses > want_buses
            && let Some(k) = self.vehicles.iter().position(|v| matches!(v.kind, Kind::Bus(_)))
        {
            self.vehicles.swap_remove(k);
        }
        // Those well past the view leave the road.
        if self.view.is_some() {
            let far: Vec<bool> = (0..self.tracks.len()).map(|s| !self.near(s, VIEW_SLACK)).collect();
            self.vehicles.retain(|v| !(v.kind.local() && v.turning.is_none() && far[v.seg]));
        }
        self.walkers(g, dt);
        let (cars, trains) = self.vehicles.iter().fold((0, 0), |(c, t), v| match v.kind {
            Kind::Train(_) => (c, t + 1),
            Kind::Tram | Kind::Bus(_) | Kind::Walker(_) | Kind::Cyclist(_) => (c, t),
            _ => (c + 1, t),
        });
        if cars < want_cars || trains < want_trains {
            // Several a frame where the view has moved on to roads with
            // few about yet; one at a time otherwise.
            let tries = if self.view.is_none() || trains < want_trains { 1 } else { ((want_cars - cars) / 25).clamp(1, 6) };
            for _ in 0..tries {
                let train = trains < want_trains;
                if train {
                    self.add_train(g, year);
                    continue;
                }
                let pick: Vec<usize> = (0..self.tracks.len()).filter(|&s| (self.tracks[s].way == Way::Rail) == train && self.tracks[s].len() > 0.3 && (train || near[s])).collect();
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
                    let lanes = self.tracks[seg].lanes(fwd);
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
                            v.consist = self.pick_consist(g, year);
                        }
                        v.paint = self.paint_for(kind);
                        v.blink = (self.rand() * 16.0) as u8 % 16;
                        v.puff = self.rand();
                        self.vehicles.push(v);
                    }
                }
            }
        }
        if trains >= want_trains && want_trains > 0 {
            self.trains_on = true;
        }
        if cars < want_cars || trains < want_trains {
            // (Coming on, above.)
        } else if cars > want_cars + 2 {
            if let Some(k) = self.vehicles.iter().position(|v| !matches!(v.kind, Kind::Train(_) | Kind::Tram | Kind::Bus(_)) && !v.kind.afoot()) {
                self.vehicles.swap_remove(k);
            }
        } else if let Some(k) = self.vehicles.iter().position(|v| v.turning.is_none() && stale(v.kind, year)) {
            // One whose day is past goes off the road (one a frame, a new
            // one coming on in its place).
            self.vehicles.swap_remove(k);
        }
        self.advance(g, dt);
        self.roll_wheels();
        self.update_crossings(g, dt);
        self.exhaust(dt);
        self.emergency.update(g, &self.tracks, dt);
    }

    /// Add how far each thing with wheels to turn has gone since last time
    /// to how far it has rolled: from where it's drawn, so an engine
    /// backing up, or running round its train, turns them the right way.
    fn roll_wheels(&mut self) {
        // (Further than this in one go, it was put somewhere: a train that
        // turned back has its head at its other end.)
        const JUMP: f32 = 0.6;
        for k in 0..self.vehicles.len() {
            let v = &self.vehicles[k];
            let train = matches!(v.kind, Kind::Train(_));
            if !train && !matches!(v.kind, Kind::Tram | Kind::Wagon) {
                continue;
            }
            let (p, d, _, _) = if train { self.engine_place(v) } else { self.place(v) };
            let head = (train && v.runround.is_none()).then(|| self.place(v).0);
            let v = &mut self.vehicles[k];
            if let Some(q) = v.rolled_from.replace(p) {
                let go = sub(p, q);
                if dot(go, go) < JUMP * JUMP {
                    v.rolled += dot(go, d);
                }
            }
            if let (Some(h), Some(q)) = (head, std::mem::replace(&mut v.cars_from, head)) {
                let go = dist(h, q);
                if go < JUMP {
                    v.cars_rolled += go;
                }
            }
        }
    }

    /// Move everything on by dt seconds, keeping gaps and giving way.
    fn advance(&mut self, g: &Game, dt: f32) {
        let (mut room, blocked) = self.room(g);
        self.train_room(&mut room);
        let gated = self.give_way(g, &blocked);
        let mut gone: Vec<usize> = Vec::new();
        for k in 0..self.vehicles.len() {
            let v = &mut self.vehicles[k];
            v.moving = false;
            if v.runround.is_some() {
                self.run_round_step(k, dt);
                continue;
            }
            if v.in_shed.is_some() {
                self.shed_step(k, dt);
                continue;
            }
            if matches!(v.kind, Kind::Train(_)) {
                // Stagger each train's unstick threshold so in a mutual deadlock one
                // train pulls completely clear while the other holds, breaking symmetry!
                let thresh = TRAIN_STUCK + (k % 6) as f32 * 1.5;
                if v.stuck >= thresh {
                    v.stuck += dt;
                    if v.stuck >= thresh + TRAIN_CLEAR_TIME {
                        v.stuck = 0.0;
                    }
                } else if room[k] <= 0.0 && v.station_pause <= 0.0 {
                    v.stuck += dt;
                } else {
                    v.stuck = 0.0;
                }
            }
            if gated[k] || room[k] <= 0.0 {
                if gated[k] {
                    v.wait += dt;
                    if blocked[k] && v.wait > GIVE_UP {
                        gone.push(k);
                    }
                } else if matches!(v.kind, Kind::Train(_)) && v.turning.is_none() && v.s >= self.tracks[v.seg].len() - 0.08 {
                    // A train waiting at the end of a line still counts its dwell so it can reverse.
                    v.wait += dt;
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
        let tracks = &self.tracks;
        self.vehicles.retain(|v| !(v.out && v.s > tracks[v.seg].len() + TRAIN_LEN + 1.0));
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
            // A train in its unsticking grace window ignores same-lane blocks so stacked/deadlocked trains separate cleanly.
            let train_unsticking = matches!(v.kind, Kind::Train(_)) && v.stuck >= TRAIN_STUCK + (k % 6) as f32 * 1.5;
            if !train_unsticking {
                for &(s, j) in lanes.get(&(v.seg, v.fwd, v.lane)).into_iter().flatten() {
                    if j != k && (s > at || (s == at && j < k)) {
                        r = r.min(s - at - gap(j));
                    }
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
            Turn::Right => nt.lanes(l.to.at_a) - 1,
            Turn::Left => 0,
            _ => v.lane.min(nt.lanes(l.to.at_a) - 1),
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
        // A level crossing inside a junction (one reaching on through it,
        // `Net::within`): none into the junction while a train is on the
        // crossing or near.
        let inside: Vec<usize> = trains.iter().filter_map(|&x| g.net.within(x).map(|w| w.0)).collect();
        trains.extend(inside);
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
        // As many as the town's people and places give, in the share of
        // those places near the view.
        let share = self.settings(g);
        let want = (((st.pop as f32 * (0.2 + walk_share) / 60.0 + st.walk_trips as f32 * 8.0 / 40.0 + visitors) * share) as usize).min(260);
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

    /// Pick a 4-car train consist suited to the year and the town's stations:
    /// passenger express coaches (Pullman clerestory before 1950, streamlined
    /// stainless after) or era-matched freight consists with boxcars, reefers,
    /// coal hoppers, tankers, lumber flatcars, steel coil gondolas, covered
    /// grain hoppers, double-stack containers, auto racks, and cabooses.
    /// A train comes on: the first all over the line, so the railway is
    /// busy from the start; then each in from the map's edge (one has
    /// just gone off it). Each makes for a station on the live railway it
    /// can get to, or (three in ten, or with none) straight through.
    fn add_train(&mut self, g: &Game, year: i32) {
        let (seg, fwd, s) = if !self.trains_on || self.trips.portals.is_empty() {
            let pick: Vec<usize> = (0..self.tracks.len()).filter(|&s| self.tracks[s].way == Way::Rail && self.tracks[s].len() > 0.3).collect();
            if pick.is_empty() {
                return;
            }
            // Busier stretches get more (by volume along their length).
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
            (seg, fwd, self.rand() * self.tracks[seg].len())
        } else {
            // (Its last car just off the map.)
            let n = self.trips.portals.len();
            let i = (self.rand() * n as f32) as usize % n;
            let (seg, fwd) = self.trips.portals[i];
            (seg, fwd, -(TRAIN_LEN + 0.3))
        };
        // Only where there's room for it (another try next frame).
        let (back, front) = Kind::Train(0).reach();
        let free = self.vehicles.iter().filter(|o| matches!(o.kind, Kind::Train(_)) && o.seg == seg && o.fwd == fwd).all(|o| {
            let d = o.along() - s;
            d > front + back + CLEAR + FOLLOW || -d > back + front + CLEAR + FOLLOW
        });
        if !free {
            return;
        }
        // Diesels take over through the fifties.
        let kind = Kind::Train(crate::models::loco_era(year - (self.rand() * 8.0) as i32));
        let speed = 0.75 + 0.5 * self.rand();
        let mut v = Vehicle::new(kind, seg, fwd, 0, s, speed);
        v.trail = laid_trail(&self.tracks[seg], fwd, s);
        v.consist = self.pick_consist(g, year);
        v.paint = self.paint_for(kind);
        v.blink = (self.rand() * 16.0) as u8 % 16;
        v.puff = self.rand();
        let at = state(seg, fwd);
        let pass = is_passenger_consist(v.consist);
        let reach: Vec<usize> = (0..self.trips.stations.len())
            .filter(|&i| self.trips.stations[i].3 == pass && self.trips.to_station[i][at].is_finite())
            .collect();
        let (r, i) = (self.rand(), (self.rand() * reach.len() as f32) as usize);
        v.trip = if !reach.is_empty() && r < 0.72 { Trip::To(self.trips.stations[reach[i % reach.len()]].0) } else { Trip::Out };
        self.vehicles.push(v);
    }

    /// Where train k makes for once it has called at its station: off the
    /// map, where it can get there; else another matching station (or back to
    /// this one, on a line that runs nowhere else).
    fn next_trip(&mut self, k: usize) -> Trip {
        let v = &self.vehicles[k];
        let at = state(v.seg, v.fwd);
        if self.trips.to_edge.get(at).is_some_and(|d| d.is_finite()) {
            return Trip::Out;
        }
        let here = v.trip;
        let pass = is_passenger_consist(v.consist);
        let reach: Vec<usize> = (0..self.trips.stations.len())
            .filter(|&i| self.trips.stations[i].3 == pass && self.trips.to_station[i][at].is_finite() && Trip::To(self.trips.stations[i].0) != here)
            .collect();
        if reach.is_empty() {
            return here;
        }
        let i = (self.rand() * reach.len() as f32) as usize % reach.len();
        Trip::To(self.trips.stations[reach[i]].0)
    }

    /// The way on a train takes at a junction: the one that gets it soonest
    /// to where it's making for. Where it can't get to its station from
    /// here (the station's gone, or it has passed it running out to the
    /// map's edge), it goes off the map instead; None where it can't get
    /// there either (a line that runs nowhere: any way on).
    fn route(&mut self, k: usize, links: &[Link]) -> Option<Link> {
        let v = &self.vehicles[k];
        let (l, out) = self.way_on((v.seg, v.fwd), v.trip, links);
        if out {
            self.vehicles[k].trip = Trip::Out;
        }
        l
    }

    /// `route` for a train on stretch `at` (going the way given) on a
    /// trip, without taking it: the way on, and whether it goes off the
    /// map instead.
    fn way_on(&self, at: (usize, bool), trip: Trip, links: &[Link]) -> (Option<Link>, bool) {
        // (At the map's edge it goes on off the map, whatever its trip.)
        if self.trips.to_edge.get(state(at.0, at.1)) == Some(&0.0) {
            return (None, true);
        }
        let best = |d: &Vec<f32>| {
            let cost = |l: &Link| {
                let to = state_after(at, l);
                let c = if l.turn == Turn::Back { TURN_BACK } else { self.tracks.get(to.0).map_or(0.0, |t| t.len()) };
                c + d.get(state(to.0, to.1)).copied().unwrap_or(f32::INFINITY)
            };
            links.iter().min_by(|a, b| cost(a).total_cmp(&cost(b))).filter(|l| cost(l).is_finite()).copied()
        };
        if let Some(l) = self.trips.toward(trip).and_then(best) {
            return (Some(l), false);
        }
        (best(&self.trips.to_edge), true)
    }

    /// Where train k will be as it goes on, from its front: points
    /// `LOOK_STEP` apart, up to `LOOK` ahead or to where it stops (the end
    /// of the line, the map's edge, or a way on it can't foresee). Empty
    /// while it runs round its train, stands in an engine shed or is going
    /// off the map.
    fn way_ahead(&self, k: usize) -> Vec<P> {
        let v = &self.vehicles[k];
        let mut out = Vec::new();
        if v.runround.is_some() || v.in_shed.is_some() || v.out {
            return out;
        }
        let front = if v.pushed { 0.3 } else { v.kind.reach().1 };
        let (mut seg, mut fwd) = (v.seg, v.fwd);
        let mut s = if v.turning.is_some() { 0.0 } else { v.s } + front;
        let mut gone = 0.0;
        let mut first = true;
        let mut hops = 0usize;
        loop {
            hops += 1;
            if hops > 64 {
                break;
            }
            let tr = &self.tracks[seg];
            let len = tr.len();
            while s <= len && gone <= LOOK {
                let (p, d, _) = tr.pose_past(fwd, 0, s);
                out.push(add(p, mul(right(d), eased(v.shift, front + gone))));
                s += LOOK_STEP;
                gone += LOOK_STEP;
            }
            if gone > LOOK {
                break;
            }
            let links = self.trips.ways.get(state(seg, fwd)).map_or(&[][..], |w| &w[..]);
            let l = match v.next.filter(|l| first && links.contains(l)) {
                Some(l) => Some(l),
                None => self.way_on((seg, fwd), v.trip, links).0,
            };
            match l {
                Some(l) if l.turn != Turn::Back && l.to.seg < self.tracks.len() => {
                    (seg, fwd) = (l.to.seg, l.to.at_a);
                    s -= len;
                }
                _ => break,
            }
            first = false;
        }
        out
    }

    /// Where train k is: from the front of its engine (or its first car,
    /// pushed) back along its cars, points about `LOOK_STEP` apart. Running
    /// round its train: its cars as they stand, and the engine's whole way
    /// round.
    fn body(&self, k: usize) -> Vec<P> {
        let v = &self.vehicles[k];
        let mut out: Vec<P> = Vec::new();
        let head = if let Some(rr) = &v.runround {
            for q in rr.path.iter() {
                let q = [q.1[0], q.1[2]];
                if out.last().is_none_or(|&o| dist(o, q) >= LOOK_STEP) {
                    out.push(q);
                }
            }
            rr.head
        } else {
            let (p, d, y, _) = self.place(v);
            let front = if v.pushed { 0.3 } else { v.kind.reach().1 };
            out.push(add(p, mul(d, front)));
            [p[0], y, p[1]]
        };
        out.push([head[0], head[2]]);
        let mut x = LOOK_STEP;
        while x <= TRAIN_LEN {
            let Some(q) = trail_at(&v.trail, head, x) else { break };
            out.push([q[0], q[2]]);
            x += LOOK_STEP;
        }
        out
    }

    /// Whether train k turns back at the end of the line it's on, or runs
    /// round its train there, or is in an engine shed: one behind keeps
    /// `TURN_ROOM` back from it.
    fn turns_back(&self, k: usize) -> bool {
        let v = &self.vehicles[k];
        let at = (v.seg, v.fwd);
        // (Not one going off the map's edge.)
        if v.out || self.trips.to_edge.get(state(at.0, at.1)) == Some(&0.0) {
            return false;
        }
        v.runround.is_some()
            || v.in_shed.is_some()
            || self.loop_of.contains_key(&at)
            || self.shed_of.contains_key(&at)
            || v.next.is_some_and(|l| l.turn == Turn::Back)
            || (v.turning.is_none() && self.trips.ways.get(state(at.0, at.1)).is_some_and(|w| !w.is_empty() && w.iter().all(|l| l.turn == Turn::Back)))
    }

    /// How far each train may go before it is in another's way, through
    /// switches and crossings and on past the end of its stretch (Kyle's
    /// fourth railway step: trains keep clear of each other). It stops
    /// short of where its way ahead comes within `FOUL` of another train
    /// (further back from one turning back ahead of it), and where two
    /// trains' ways meet ahead, the one nearer goes first (of those that
    /// can get there). One held up a long while (`TRAIN_STUCK`) goes on
    /// regardless, so they never wait on each other for good.
    fn train_room(&self, room: &mut [f32]) {
        let trains: Vec<usize> = (0..self.vehicles.len()).filter(|&k| matches!(self.vehicles[k].kind, Kind::Train(_))).collect();
        let n = trains.len();
        if n < 2 {
            return;
        }
        let ahead: Vec<Vec<P>> = trains.iter().map(|&k| self.way_ahead(k)).collect();
        let body: Vec<Vec<P>> = trains.iter().map(|&k| self.body(k)).collect();
        let keep: Vec<f32> = trains.iter().map(|&k| if self.turns_back(k) { TURN_ROOM } else { 0.0 }).collect();
        let held: Vec<bool> = trains.iter().map(|&k| self.vehicles[k].stuck < TRAIN_STUCK + (k % 6) as f32 * 1.5).collect();
        // For each train (a), for each other (b): the first of its points
        // within `FOUL` of the other's, and the first of the other's there
        // (looking only where runs of `RUN` points come near each other).
        const RUN: usize = 8;
        let runs = |pts: &[P]| -> Vec<(P, P)> {
            pts.chunks(RUN).map(|c| c.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]))).collect()
        };
        let ahead_runs: Vec<Vec<(P, P)>> = ahead.iter().map(|w| runs(w)).collect();
        let firsts = |of: &[Vec<P>]| -> Vec<Vec<Option<(usize, usize)>>> {
            let of_runs: Vec<Vec<(P, P)>> = of.iter().map(|w| runs(w)).collect();
            let mut first = vec![vec![None; n]; n];
            for a in 0..n {
                if !held[a] {
                    continue;
                }
                for b in 0..n {
                    if a == b {
                        continue;
                    }
                    'runs: for (ca, ra) in ahead_runs[a].iter().enumerate() {
                        let mut best: Option<(usize, usize)> = None;
                        for (cb, rb) in of_runs[b].iter().enumerate() {
                            if ra.0[0] - FOUL > rb.1[0] || rb.0[0] - FOUL > ra.1[0] || ra.0[1] - FOUL > rb.1[1] || rb.0[1] - FOUL > ra.1[1] {
                                continue;
                            }
                            for (i, &q) in ahead[a].iter().enumerate().skip(ca * RUN).take(RUN) {
                                for (j, &o) in of[b].iter().enumerate().skip(cb * RUN).take(RUN) {
                                    if (o[0] - q[0]).powi(2) + (o[1] - q[1]).powi(2) < FOUL * FOUL && best.is_none_or(|x| (i, j) < x) {
                                        best = Some((i, j));
                                    }
                                }
                            }
                        }
                        if best.is_some() {
                            first[a][b] = best;
                            break 'runs;
                        }
                    }
                }
            }
            first
        };
        // Others where its way runs.
        let mut reach = vec![f32::INFINITY; n];
        let hits = firsts(&body);
        for a in 0..n {
            for b in 0..n {
                if let Some((i, _)) = hits[a][b] {
                    reach[a] = reach[a].min(i as f32 * LOOK_STEP - CLEAR - keep[b]);
                }
            }
        }
        // Where ways meet: the nearer goes first.
        let mut wait = reach.clone();
        let meets = firsts(&ahead);
        for a in 0..n {
            for b in 0..n {
                let Some((i, j)) = meets[a][b] else { continue };
                let (da, db) = (i as f32 * LOOK_STEP, j as f32 * LOOK_STEP);
                let yields = reach[a] >= da && reach[b] >= db && (da > db || (da == db && a > b));
                if yields {
                    wait[a] = wait[a].min(da - CLEAR);
                }
            }
        }
        for (a, &k) in trains.iter().enumerate() {
            room[k] = room[k].min(wait[a]);
        }
    }

    fn pick_consist(&mut self, g: &Game, year: i32) -> [u8; 4] {
        use era_world::services::Service;
        let has_grand = g.services.iter().any(|s| s.kind == Service::GrandStation || (s.kind == Service::Depot && s.size >= 2));
        let has_pass = g.services.iter().any(|s| s.kind.is_passenger_station());
        let has_freight = g.services.iter().any(|s| s.kind.is_freight_station());
        let pass_chance = match (has_pass, has_freight) {
            (true, true) => if has_grand { 0.52 } else { 0.45 },
            (true, false) => 0.72,
            (false, true) => 0.14,
            (false, false) => 0.25,
        };
        if self.rand() < pass_chance {
            let coach = if year < 1950 { 9 } else { 10 };
            return [coach, coach, coach, coach];
        }
        let mut pick_from = |pool: &[u8]| pool[(self.rand() * pool.len() as f32) as usize % pool.len()];
        if year < 1950 {
            let pool = [0, 1, 2, 3, 4, 5];
            [pick_from(&pool), pick_from(&pool), pick_from(&pool), 11]
        } else if year < 1985 {
            let pool: &[u8] = if year >= 1975 {
                &[0, 1, 2, 3, 4, 5, 6, 7, 8]
            } else if year >= 1965 {
                &[0, 1, 2, 3, 4, 5, 6, 8]
            } else {
                &[0, 1, 2, 3, 4, 5, 6]
            };
            [pick_from(pool), pick_from(pool), pick_from(pool), 11]
        } else {
            let pool = [7, 7, 8, 6, 3, 5, 1, 2];
            [pick_from(&pool), pick_from(&pool), pick_from(&pool), pick_from(&pool)]
        }
    }

    /// Where someone sets out from: the front of a building or a public
    /// place, chosen by how many people come and go there.
    fn setting_out(&mut self, g: &Game) -> Option<P> {
        self.settings(g);
        let total: f32 = self.setting.iter().map(|a| a.1).sum();
        if total <= 0.0 {
            return None;
        }
        let mut pick = self.rand() * total;
        for &(at, w) in &self.setting {
            if pick < w {
                return Some(at);
            }
            pick -= w;
        }
        self.setting.last().map(|a| a.0)
    }

    /// Where people set out from near the view, each with how many: shops
    /// and offices most, then flats, then houses, more as they rise; and
    /// the places that draw people. Worked out again each week, and when
    /// the view moves on or the town changes. Gives the share of them
    /// that is near the view.
    fn settings(&mut self, g: &Game) -> f32 {
        use era_world::plots::BKind;
        let q = |x: f32| (x / 8.0).round() as i32;
        let (cx, cy, r) = self.view.map_or((0, 0, -1), |(c, r)| (q(c[0]), q(c[1]), q(r)));
        let key = (g.week, g.plots.len() + 100_000 * g.services.len(), cx, cy, r);
        if key == self.setting_key && !self.setting.is_empty() {
            return self.setting_share;
        }
        self.setting_key = key;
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
            Some((lerp(p.front[0], p.front[1], 0.5), w * (0.6 + 0.4 * (b.cap as f32 / b.kind.capacity() as f32).min(8.0))))
        });
        let places = g.services.iter().filter_map(|site| {
            let w = draws_people(site.kind);
            (w > 0.0).then(|| (lerp(site.corners[0], site.corners[1], 0.5), w))
        });
        let view = self.view;
        let (mut all, mut near) = (0.0, 0.0);
        self.setting = plots
            .chain(places)
            .filter(|&(at, w)| {
                all += w;
                let ok = view.is_none_or(|(c, r)| dist(at, c) <= r);
                if ok {
                    near += w;
                }
                ok
            })
            .collect();
        self.setting_share = if all > 0.0 { near / all } else { 1.0 };
        self.setting_share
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
        let (r, shade) = (self.rand(), self.rand());
        paint_pick(kind, r, shade)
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
        let (p, d, y, climb) = match &v.turning {
            Some((c, len, s, y0, y1)) => {
                let t = (s / len.max(1e-4)).clamp(0.0, 1.0);
                let p = eval(c, t);
                // On the junction's plane: as it tilts off the line from
                // one street's mouth to the other's.
                let tilt = v.via.and_then(|(n, _)| self.tilts.get(n).copied()).unwrap_or([0.0, 0.0]);
                let y = y0 + (y1 - y0) * t + dot(tilt, sub(p, lerp(c[0], c[3], t)));
                (p, norm(tangent(c, t)), y, (y1 - y0) / len.max(0.05))
            }
            None => {
                let (p, d, y) = self.tracks[v.seg].pose_past(v.fwd, v.lane, v.s);
                (p, d, y, self.tracks[v.seg].climb(v.fwd, v.s))
            }
        };
        (add(p, mul(right(d), v.cross())), d, y, climb)
    }

    /// Train k has just been put on its way afresh with its head at
    /// `head`: it crosses over from there to its own track as it goes.
    fn cross_over(&mut self, k: usize, head: P) {
        let v = &self.vehicles[k];
        let (p, d, _) = self.tracks[v.seg].pose(v.fwd, v.lane, v.s);
        let o = dot(sub(head, p), right(d));
        self.vehicles[k].shift = [if o.abs() < 0.02 { 0.0 } else { o.clamp(-era_world::track::GAP, era_world::track::GAP) }, 0.0];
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
                Model::Locomotive(0 | 1) if v.moving => Some((0.09, 0.0, 0.8, (0.7, 2.6), 2.4, 0.3)),
                Model::Locomotive(0 | 1) => Some((0.7, 0.92, 0.5, (0.4, 1.4), 2.0, 0.22)),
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

    /// Cars parked along the kerbs: in as many of the bays as the street's
    /// parking has taken, each car staying a few weeks before another
    /// comes; nosed in at the angle of the bays, or nose to tail.
    fn park_cars(&self, g: &Game) -> Vec<Instance> {
        let net = &g.net;
        let mut out = Vec::new();
        if !net.segs.iter().any(|x| x.kerb.on() && x.kerb.fill > 0.0) {
            return out;
        }
        let nodes = net.kerb_nodes();
        let year = g.year();
        let mix = |mut h: u64| {
            h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            h ^ (h >> 31)
        };
        let unit = |h: u64| (h >> 40) as f32 / (1u64 << 24) as f32;
        for s in 0..net.segs.len().min(self.tracks.len()) {
            let k = net.segs[s].kerb;
            if !k.on() || k.fill <= 0.0 {
                continue;
            }
            let Some((from, n, step)) = crate::ways::kerb_bays_at(net, s, &nodes) else { continue };
            let tr = &self.tracks[s];
            let b = net.bez(s);
            let len = length(&b);
            let way = net.segs[s].way;
            let (st, hin) = (k.style, way.half() - way.sidewalk());
            let slant = if st == era_world::kerb::Style::Diagonal { st.depth() / st.angle().tan() } else { 0.0 };
            for (side, on) in [(1.0f32, k.left), (-1.0f32, k.right)] {
                if !on {
                    continue;
                }
                let ahead = -side;
                for i in 0..n {
                    let h = mix((s as u64) << 24 ^ (i as u64) << 2 ^ (side > 0.0) as u64 ^ 0x9e37_79b9);
                    // Each bay's car stays some six weeks.
                    let stay = (g.week as u64 + h % 6) / 6;
                    let h = mix(h ^ stay.wrapping_mul(0x2545_f491_4f6c_dd1d));
                    if unit(h) >= k.fill {
                        continue;
                    }
                    let x = from + (i as f32 + 0.5) * step - ahead * slant * 0.5;
                    let t = param_at(&b, x.clamp(0.0, len), false);
                    let d = norm(tangent(&b, t));
                    let p = add(eval(&b, t), mul(left(d), side * (hin - st.depth() * 0.5)));
                    let travel = mul(d, ahead);
                    let (sin, cos) = st.angle().sin_cos();
                    let nose = add(mul(travel, cos), mul(right(travel), sin));
                    let h2 = mix(h);
                    let built = year - (unit(h2) * unit(mix(h2)) * 17.0) as i32;
                    let model = crate::models::car_era(built) * CAR_BODIES + (h2 % CAR_BODIES as u64) as u8;
                    let mut inst = Instance::new(Model::Car(model), [p[0], tr.y_at_t(t) + 0.006, p[1]], nose[0].atan2(nose[1]));
                    inst.paint = paint_pick(Kind::Car(model), unit(mix(h2 ^ 7)), unit(mix(h2 ^ 11)));
                    out.push(inst);
                }
            }
        }
        out
    }

    fn rebuild(&mut self, g: &Game) {
        // Snapshot each active train's true world pose BEFORE replacing `self.tracks`
        // so building a road across a track (which splits the rail segment) keeps every
        // train right where it is in world space instead of clamping/stacking them at the crossing!
        let old_trains: Vec<Option<(P, P, bool)>> = self
            .vehicles
            .iter()
            .map(|v| {
                if matches!(v.kind, Kind::Train(_)) && v.seg < self.tracks.len() {
                    let (p, d, _, _) = self.place(v);
                    Some((p, d, v.out))
                } else {
                    None
                }
            })
            .collect();
        let net = &g.net;
        let (_, spans) = crate::ways::drawn_spans(net);
        self.tilts = (0..net.nodes.len()).map(|n| net.tilt(n)).collect();
        let line_ends = era_world::track::line_ends(net, g.map.size());
        self.tunnel_zones.clear();
        self.emergency.reset();
        self.tracks = (0..net.segs.len())
            .map(|s| {
                let bez = net.bez(s);
                let pr = net.profile(&g.map, s);
                let hw = net.segs[s].way.half() + 0.12;
                for w in pr.windows(2) {
                    if w[0].bed == era_world::net::Bed::Tunnel && w[1].bed == era_world::net::Bed::Tunnel {
                        self.tunnel_zones.push((w[0].p, w[1].p, hw));
                    }
                }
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
                let k = net.segs[s].kerb;
                let depth = |on: bool| if k.on() && on { k.style.depth() } else { 0.0 };
                let bbox = era_world::net::bbox(&bez);
                Track { bez, way: net.segs[s].way, tram: net.segs[s].tram, bus: net.segs[s].bus, table, park: [depth(k.left), depth(k.right)], bbox, ends: line_ends[s] }
            })
            .collect();
        // Re-anchor existing trains to the new rail segments by their real world position,
        // and drop non-train vehicles whose segment disappeared or changed kind.
        let n = self.tracks.len();
        let mut keep = Vec::with_capacity(self.vehicles.len());
        for (mut v, old_train) in self.vehicles.drain(..).zip(old_trains) {
            if let Some((p, d, was_out)) = old_train {
                if was_out {
                    continue;
                }
                // Find the closest rail stretch to where this train actually was in world space.
                let mut best: Option<(f32, usize, f32)> = None;
                for (s, tr) in self.tracks.iter().enumerate() {
                    if tr.way != Way::Rail {
                        continue;
                    }
                    if box_dist(tr.bbox, p) > 1.2 {
                        continue;
                    }
                    let l = tr.len();
                    let steps = ((l / 0.25).ceil() as usize).clamp(1, 200);
                    for i in 0..=steps {
                        let r = l * i as f32 / steps as f32;
                        let (q, _) = tr.centre(r);
                        let d2 = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
                        if best.is_none_or(|b| d2 < b.0) {
                            best = Some((d2, s, r));
                        }
                    }
                }
                let Some((_, seg, r)) = best.filter(|b| b.0 <= 0.65 * 0.65) else {
                    continue;
                };
                let tr = &self.tracks[seg];
                let (_, along) = tr.centre(r);
                let fwd = dot(along, d) >= 0.0;
                let new_s = if fwd { r } else { tr.len() - r };
                v.seg = seg;
                v.fwd = fwd;
                v.lane = 0;
                v.s = new_s;
                v.turning = None;
                v.via = None;
                v.next = None;
                v.signal = 0;
                v.wait = 0.0;
                v.stuck = 0.0;
                v.came.clear();
                v.runround = None;
                v.in_shed = None;
                let trail_broken = v.trail.last().is_none_or(|t| dist([t[0], t[2]], p) > 0.8);
                if trail_broken {
                    v.trail = laid_trail(tr, fwd, new_s);
                }
                keep.push(v);
                continue;
            }
            if !(v.seg < n
                && (self.tracks[v.seg].way == Way::Rail) == matches!(v.kind, Kind::Train(_))
                && (v.kind != Kind::Tram || self.tracks[v.seg].tram)
                && (!matches!(v.kind, Kind::Bus(_)) || self.tracks[v.seg].bus)
                && (!v.kind.afoot() || walkable(self.tracks[v.seg].way)))
            {
                continue;
            }
            v.turning = None;
            v.via = None;
            v.next = None;
            v.signal = 0;
            if v.kind != Kind::Tram && !v.kind.afoot() {
                v.lane = v.lane.min(self.tracks[v.seg].lanes(v.fwd) - 1);
            }
            v.s = v.s.min(self.tracks[v.seg].len());
            keep.push(v);
        }
        self.vehicles = keep;
        self.find_loops(g);
        self.find_sheds(g);
        self.find_crossings(g);
    }

    /// Locate every road-rail level crossing and precompute its approaching
    /// right-hand signpost & gate pivot transforms.
    fn find_crossings(&mut self, g: &Game) {
        let prev = std::mem::take(&mut self.crossings);
        let net = &g.net;
        for node in 0..net.nodes.len() {
            let Some(x) = crate::ways::Crossing::at(net, node) else {
                continue;
            };
            let mut corners = Vec::new();
            for e in net.ends(node).into_iter().filter(|e| net.segs[e.seg].way.is_road() && !net.raised(e.seg)) {
                let sg = net.segs[e.seg];
                let dir_out = norm(net.dir_from(e));
                // Approaching cars travel along `-dir_out` and keep to their right = `left(dir_out)`.
                let lane_right = left(dir_out);
                let sin_ang = cross(x.along, dir_out).abs().max(0.25);
                let d_post = crate::ways::BED / sin_ang + 0.14;
                let lat_o = if sg.way.sidewalk() > 0.0 {
                    sg.way.half() - sg.way.sidewalk() * 0.35
                } else {
                    sg.way.half() + 0.05
                };
                let q = add(add(x.p, mul(dir_out, d_post)), mul(lane_right, lat_o));
                let y = if e.seg < self.tracks.len() {
                    let bz = net.bez(e.seg);
                    let len = length(&bz).max(1e-3);
                    let u = (d_post / len).clamp(0.0, 1.0);
                    let t = if e.at_a { u } else { 1.0 - u };
                    self.tracks[e.seg].y_at_t(t) + if sg.way.sidewalk() > 0.0 { 0.018 } else { 0.006 }
                } else {
                    draw_y(g.map.ground.drawn().sample(q)) + 0.006
                };
                let post_yaw = dir_out[0].atan2(dir_out[1]);
                // Pivot slightly behind the mast (track-side) so the upright gate clears the crossbuck & lights.
                let gp = add(q, mul(dir_out, -0.022));
                // Gate arm sweeps from the right-hand verge back across the oncoming lane toward center.
                let arm_dir = mul(lane_right, -1.0);
                let gate_yaw = arm_dir[0].atan2(arm_dir[1]);
                let arm_len = (lat_o - 0.015).clamp(0.24, 1.05);
                corners.push(CrossingCorner {
                    post_pos: [q[0], y, q[1]],
                    post_yaw,
                    gate_pos: [gp[0], y + 0.098, gp[1]],
                    gate_yaw,
                    arm_len,
                });
            }
            if corners.is_empty() {
                continue;
            }
            let (gate, active) = prev.iter().find(|c| dist(c.p, x.p) < 0.25).map_or((0.0, false), |c| (c.gate, c.active));
            self.crossings.push(RunCrossing {
                p: x.p,
                corners,
                gate,
                active,
                phase: (node * 5) as u8 % 16,
            });
        }
    }

    /// Update flashing signal & animated gate arm state for every level crossing
    /// based on approaching or occupying trains.
    fn update_crossings(&mut self, g: &Game, dt: f32) {
        let year = g.year();
        self.crossing_era = if year < 1925 {
            0
        } else if year < 1955 {
            1
        } else {
            2
        };
        if self.crossings.is_empty() {
            return;
        }
        // Gather each live train's head pose & full consist body positions.
        let mut train_heads: Vec<(P, P)> = Vec::new();
        let mut train_bodies: Vec<P> = Vec::new();
        for (k, v) in self.vehicles.iter().enumerate() {
            if !matches!(v.kind, Kind::Train(_)) || v.in_shed.is_some() {
                continue;
            }
            let (hp, hd, _, _) = self.place(v);
            train_heads.push((hp, hd));
            train_bodies.extend(self.body(k));
        }
        for c in &mut self.crossings {
            let occupied = train_bodies.iter().any(|&bp| dist(bp, c.p) < 2.2);
            let approaching = train_heads.iter().any(|&(hp, hd)| {
                let d = dist(hp, c.p);
                d < 5.5 && dot(hd, sub(c.p, hp)) > -0.3
            });
            c.active = occupied || approaching;
            if dt <= 1e-6 {
                c.gate = if c.active { 1.0 } else { 0.0 };
            } else if c.active {
                c.gate = (c.gate + dt * 1.8).min(1.0);
            } else {
                c.gate = (c.gate - dt * 1.1).max(0.0);
            }
        }
    }

    /// The engine sheds: each as drawn, and the way in to it where the
    /// end of its line is still there.
    fn find_sheds(&mut self, g: &Game) {
        self.sheds.clear();
        self.shed_of.clear();
        let net = &g.net;
        for (i, sh) in g.sheds.iter().enumerate() {
            let way_in = (0..net.nodes.len()).find(|&n| dist(net.nodes[n].p, sh.end) < 0.05 && net.ends(n).len() == 1 && net.segs[net.ends(n)[0].seg].way == Way::Rail).map(|n| {
                let seg = net.ends(n)[0].seg;
                (seg, net.segs[seg].a != n)
            });
            if let Some(k) = way_in {
                self.shed_of.insert(k, i);
            }
            let d = sh.door();
            let mut body = Instance::new(Model::EngineShed((sh.built >= 1935) as u8), [d[0], 0.0, d[1]], sh.dir[0].atan2(sh.dir[1]));
            crate::freetown::stand(&mut body, g, &sh.outline());
            self.sheds.push(RunShed { body, era: (sh.built >= 1935) as u8 });
        }
    }

    /// Train k in an engine shed moves on by dt seconds (see `SHED_TURN`).
    /// Turned, it leaves as it would turn back at the end of a line, but
    /// with its engine at the front (chimney first): one that came in
    /// pulling has its cars the other way round from the engine now.
    fn shed_step(&mut self, k: usize, dt: f32) {
        let v = &mut self.vehicles[k];
        let Some(mut st) = v.in_shed else { return };
        st.t += dt;
        v.moving = false;
        if !st.turned && st.t >= SHED_TURN {
            st.turned = true;
            let pulled = !v.pushed;
            if self.reverse_train(k) {
                let v = &mut self.vehicles[k];
                if pulled {
                    v.flipped = !v.flipped;
                }
            } else {
                // (One that has only just come on, its back not known:
                // it heads out from where its engine stands, its cars
                // coming on behind it as it goes, out of sight.)
                let v = &mut self.vehicles[k];
                v.fwd = !v.fwd;
                v.s = self.tracks[v.seg].len() - v.s;
                v.trail.clear();
            }
            let v = &mut self.vehicles[k];
            (v.pushed, v.tender_first) = (false, false);
        }
        let v = &mut self.vehicles[k];
        v.in_shed = (st.t < SHED_LEAVE).then_some(st);
        v.wait = 0.0;
    }

    /// The run-round loops at the ends of lines: a line's last stretch
    /// meets two tracks at a switch, and they meet again at another, the
    /// line going on from there (see `RunLoop`).
    fn find_loops(&mut self, g: &Game) {
        self.loops.clear();
        self.loop_of.clear();
        let net = &g.net;
        let rail = |s: usize| net.segs[s].way == Way::Rail && !net.raised(s);
        // Points along stretch s from node `from`, as drawn, up to `most`:
        // on the track a train coming in toward the end of the line runs
        // on (on its right; on the left going out, as these all go).
        let along = |s: usize, from: usize, most: f32| -> Vec<[f32; 3]> {
            let bz = net.bez(s);
            let n = ((length(&bz) / 0.05).ceil() as usize).max(2);
            let fwd = net.segs[s].a == from;
            let tr = &self.tracks[s];
            let mut out: Vec<[f32; 3]> = Vec::new();
            let mut d = 0.0;
            for i in 0..=n {
                let t = if fwd { i as f32 / n as f32 } else { 1.0 - i as f32 / n as f32 };
                let out_d = mul(norm(tangent(&bz, t)), if fwd { 1.0 } else { -1.0 });
                let q = add(eval(&bz, t), mul(left(out_d), tr.half_gap(tr.s_at(t))));
                if let Some(l) = out.last() {
                    d += dist([l[0], l[2]], q);
                }
                if d > most {
                    break;
                }
                out.push([q[0], self.tracks[s].y_at_t(t), q[1]]);
            }
            out
        };
        for e in 0..net.nodes.len() {
            let ends = net.ends(e);
            let q = net.nodes[e].p;
            // (Where the line runs off the map, it goes on.)
            if ends.len() != 1 || !rail(ends[0].seg) || era_world::rail::on_edge(g.map.size(), q) {
                continue;
            }
            let stub = ends[0].seg;
            let b = net.other_node(stub, e);
            let at_b: Vec<usize> = net.ends(b).iter().map(|x| x.seg).filter(|&x| x != stub).collect();
            if at_b.len() != 2 || !at_b.iter().all(|&x| rail(x)) {
                continue;
            }
            // Each track on from the switch to where it next meets another:
            // its stretches, each with the node it's entered from.
            let walk = |s0: usize| -> (Vec<(usize, usize)>, usize) {
                let (mut out, mut n, mut s) = (Vec::new(), b, s0);
                loop {
                    out.push((s, n));
                    n = net.other_node(s, n);
                    let x = net.ends(n);
                    if x.len() != 2 || out.len() > 24 {
                        break;
                    }
                    s = x.iter().map(|y| y.seg).find(|&y| y != s).unwrap_or(s);
                    if !rail(s) {
                        break;
                    }
                }
                (out, n)
            };
            let ((p1, a1), (p2, a2)) = (walk(at_b[0]), walk(at_b[1]));
            if a1 != a2 || a1 == b || a1 == e {
                continue;
            }
            let a = a1;
            let (l1, l2) = (p1.last().unwrap().0, p2.last().unwrap().0);
            let at_a: Vec<usize> = net.ends(a).iter().map(|x| x.seg).collect();
            let Some(&beyond) = at_a.iter().find(|&&x| x != l1 && x != l2) else { continue };
            if at_a.len() != 3 || !rail(beyond) || length(&net.bez(beyond)) < 0.7 {
                continue;
            }
            for (side, free) in [(&p1, &p2), (&p2, &p1)] {
                let mut pts = along(stub, e, f32::MAX);
                let near_pts = pts.len();
                for &(sg, from) in side.iter() {
                    pts.extend(along(sg, from, f32::MAX).into_iter().skip(1));
                }
                let far_pts = pts.len();
                pts.extend(along(beyond, a, 0.7).into_iter().skip(1));
                let line = measure(&pts);
                let (near, far) = (line_at_index(&line, &pts, near_pts - 1), line_at_index(&line, &pts, far_pts - 1));
                let mut fp = Vec::new();
                for (i, &(sg, from)) in free.iter().enumerate() {
                    fp.extend(along(sg, from, f32::MAX).into_iter().skip((i > 0) as usize));
                }
                let free_line = measure(&fp);
                // Where the other track is clear of the train's, from each switch.
                let clear = |d: f32| {
                    let q = line_at(&line, d);
                    line_near(&free_line, [q[0], q[2]]).1 >= LOOP_CLEAR
                };
                let step = 0.05;
                let mut fb = near;
                while fb < far && !clear(fb) {
                    fb += step;
                }
                let mut fa = far;
                while fa > near && !clear(fa) {
                    fa -= step;
                }
                let stop = fb - 0.5;
                if near < 0.3 || stop + TRAIN_LEN > fa || stop + TRAIN_CARS + 0.7 > far + 0.3 {
                    continue;
                }
                let k = self.loops.len();
                for &(sg, from) in side.iter() {
                    // Toward the end of the line is toward the near switch.
                    self.loop_of.insert((sg, net.segs[sg].a != from), k);
                }
                self.loops.push(RunLoop { side: line, free: free_line, near, far, stop, segs: side.iter().map(|x| x.0).collect() });
            }
        }
    }

    /// The ways on from where a vehicle's stretch ends that it may take:
    /// a streetcar keeps to its line, people to the walkable ways.
    fn ways_on(&self, g: &Game, v: &Vehicle) -> Vec<Link> {
        let mut links = g.net.links_from(End { seg: v.seg, at_a: !v.fwd });
        if v.kind == Kind::Tram {
            links.retain(|l| self.tracks[l.to.seg].tram);
        } else if matches!(v.kind, Kind::Bus(_)) {
            links.retain(|l| self.tracks[l.to.seg].bus);
        }
        if v.kind.afoot() {
            links.retain(|l| walkable(self.tracks[l.to.seg].way) && self.tracks[l.to.seg].len() > 0.05);
        }
        links
    }

    fn step(&mut self, g: &Game, k: usize, dt: f32, room: f32) {
        let r = self.rand();
        // A train coming in to a run-round loop stops with its cars clear
        // of the loop, and its engine runs round (see `run_round`).
        let mut cap = f32::MAX;
        {
            let v = &self.vehicles[k];
            if matches!(v.kind, Kind::Train(_))
                && !v.pushed
                && v.turning.is_none()
                && let Some(&li) = self.loop_of.get(&(v.seg, v.fwd))
            {
                let (p, _, _, _) = self.place(v);
                let lp = &self.loops[li];
                let left = line_near(&lp.side, p).0 - lp.stop;
                // (One that came on past where it would stand goes on to the
                // end of the line and back, as at any other.)
                if left > 0.01 {
                    cap = left;
                } else if left > -0.1 && self.run_round(k, li) {
                    return;
                }
            }
        }
        // Coming up to a junction: choose the way on now, so the turn can
        // be signalled.
        // (A train takes the way to where it's making for.)
        let v = &self.vehicles[k];
        if (v.eases() || v.kind == Kind::Tram) && v.next.is_none() && v.turning.is_none() && self.tracks[v.seg].len() - v.s < 0.7 {
            let train = matches!(v.kind, Kind::Train(_));
            let links = self.ways_on(g, v);
            if !links.is_empty() {
                let routed = if train { self.route(k, &links) } else { None };
                let pick = routed.unwrap_or_else(|| links[(self.rand() * links.len() as f32) as usize % links.len()]);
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
            Kind::Bus(_) => tr.way.speed() * 0.68 * 0.7,
            _ => tr.way.speed() * 0.7,
        };
        // A train calling at the station it's making for: slow on
        // approach, stand a while at the platform to load passengers and
        // freight, then pull out for where it goes next.
        let mut depot_approach = false;
        if matches!(self.vehicles[k].kind, Kind::Train(_)) && self.vehicles[k].turning.is_none() {
            if self.vehicles[k].station_pause > 0.0 {
                self.vehicles[k].station_pause = (self.vehicles[k].station_pause - dt).max(0.0);
                self.vehicles[k].moving = false;
                return;
            }
            let v = &self.vehicles[k];
            if let Some(at) = self.trips.stop(v.trip, v.seg, v.fwd, self.tracks[v.seg].len()) {
                let left = at - v.s;
                if left.abs() < 0.02 {
                    self.vehicles[k].station_pause = 3.2;
                    self.vehicles[k].trip = self.next_trip(k);
                    self.vehicles[k].moving = false;
                    return;
                }
                if left > 0.0 {
                    cap = cap.min(left);
                    depot_approach = left < 3.0;
                }
            }
        }
        // A train slows to run into an engine shed, and out of it.
        let v = &self.vehicles[k];
        let tr = &self.tracks[v.seg];
        let shed_in = matches!(v.kind, Kind::Train(_)) && self.shed_of.contains_key(&(v.seg, v.fwd)) && tr.len() - v.s < SHED_LEN + 1.0;
        let shed_out = matches!(v.kind, Kind::Train(_)) && self.shed_of.contains_key(&(v.seg, !v.fwd)) && v.s < SHED_LEN + 0.5;
        let top = if shed_in || shed_out {
            top * SHUNT
        } else if depot_approach {
            top * 0.55
        } else {
            top
        };
        // (Never past its room: up to the one ahead and no further.)
        // (A train slows to stop where it must.)
        let brake = if matches!(v.kind, Kind::Train(_)) { (room.min(cap) / TRAIN_BRAKE).clamp(0.3, 1.0) } else { 1.0 };
        let go = (top * v.speed * dt * brake * if v.eases() { v.vel } else { 1.0 }).min(room.max(0.0)).min(cap);
        // The ways on, if it reaches the end of its stretch this time.
        let links = if v.turning.is_none() && v.s + go >= tr.len() { self.ways_on(g, v) } else { Vec::new() };
        let routed = if matches!(v.kind, Kind::Train(_)) && !links.is_empty() { self.route(k, &links) } else { None };
        let v = &mut self.vehicles[k];
        let tr = &self.tracks[v.seg];
        v.moving = go > 0.0;
        if v.shift[0] != 0.0 {
            v.shift[1] += go;
            if v.shift[1] >= CROSS {
                v.shift = [0.0, 0.0];
            }
        }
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
        // At the map's edge, going off it: on out of sight (`advance` takes
        // it off the line once its last car is off the map).
        if matches!(v.kind, Kind::Train(_)) && (v.out || (v.trip == Trip::Out && self.trips.to_edge.get(state(v.seg, v.fwd)) == Some(&0.0))) {
            v.out = true;
            return;
        }
        // At the end of the line in an engine shed: in it a while.
        if matches!(v.kind, Kind::Train(_))
            && let Some(&at) = self.shed_of.get(&(v.seg, v.fwd))
        {
            v.s = tr.len();
            v.moving = false;
            v.in_shed = Some(InShed { at, t: 0.0, turned: false });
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
        let pick = next.filter(|l| links.contains(l)).or(routed).unwrap_or(links[(r * links.len() as f32) as usize % links.len()]);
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
                // (On the line's middle: the train is on either track.)
                let (q, _) = tr.centre(r);
                let d = (q[0] - h1[0]).powi(2) + (q[1] - h1[2]).powi(2);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, seg, r));
                }
            }
        }
        let near = 0.15 + 0.5 * era_world::track::GAP;
        let Some((_, seg, r)) = best.filter(|b| b.0 < near * near) else { return false };
        let tr = &self.tracks[seg];
        let (_, along) = tr.centre(r);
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
        v.tender_first = !v.tender_first;
        self.cross_over(k, [h1[0], h1[2]]);
        true
    }

    /// Train k has come in to run-round loop li and stands with its cars
    /// clear of the loop's other track. Its engine leaves them, runs on
    /// past the near switch, back round the loop and past the far switch,
    /// and on again to couple at the far end of its train, as far from
    /// the last car as it was from the first; it pulls away from there
    /// tender first, every car where it stood. False where the cars
    /// stand isn't known (its trail is too short).
    fn run_round(&mut self, k: usize, li: usize) -> bool {
        let v = &self.vehicles[k];
        let lp = &self.loops[li];
        let (p, _, y, _) = self.place(v);
        let h0 = [p[0], y, p[1]];
        let back = TRAIN_CARS + 0.7;
        let (Some(c), Some(prev)) = (trail_at(&v.trail, h0, back), trail_at(&v.trail, h0, 0.1)) else { return false };
        let d0 = line_near(&lp.side, p).0;
        let dc = line_near(&lp.side, [c[0], c[2]]).0;
        let leg0 = line_part(&lp.side, d0, lp.near - 0.3);
        let mut leg1 = line_part(&lp.side, lp.near - 0.3, lp.near);
        leg1.extend(lp.free.iter().map(|q| q.1));
        leg1.extend(line_part(&lp.side, lp.far, lp.far + 0.35));
        let leg2 = line_part(&lp.side, lp.far + 0.35, dc);
        let len = |l: &[[f32; 3]]| measure(l).last().map(|q| q.0).unwrap_or(0.0);
        let (l0, l1, l2) = (len(&leg0), len(&leg1), len(&leg2));
        let mut all = leg0;
        all.extend(leg1);
        all.extend(leg2);
        let path = measure(&all);
        // Where its head is once coupled, and the way on (from the end).
        let on = sub([line_at(&lp.side, dc + 0.1)[0], line_at(&lp.side, dc + 0.1)[2]], [line_at(&lp.side, dc - 0.1)[0], line_at(&lp.side, dc - 0.1)[2]]);
        let mut best: Option<(f32, usize, f32)> = None;
        for &seg in &lp.segs {
            let tr = &self.tracks[seg];
            let l = tr.len();
            let n = (l / 0.02).ceil().max(1.0) as usize;
            for i in 0..=n {
                let r = l * i as f32 / n as f32;
                let (q, _) = tr.centre(r);
                let d = (q[0] - c[0]).powi(2) + (q[1] - c[2]).powi(2);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, seg, r));
                }
            }
        }
        let near = 0.15 + 0.5 * era_world::track::GAP;
        let Some((_, seg, r)) = best.filter(|b| b.0 < near * near) else { return false };
        let tr = &self.tracks[seg];
        let fwd = dot(tr.centre(r).1, on) > 0.0;
        let then = (seg, fwd, if fwd { r } else { tr.len() - r });
        // Its trail then: the train as it stands, and a little past its
        // last car's far end, toward the end of the line.
        let past = norm([h0[0] - prev[0], h0[2] - prev[2]]);
        let mut trail = vec![[h0[0] + past[0] * 0.3, h0[1], h0[2] + past[1] * 0.3], h0];
        trail.extend((1..(back / TRAIL_STEP).ceil() as usize).filter_map(|i| trail_at(&v.trail, h0, i as f32 * TRAIL_STEP)));
        trail.push(c);
        let rr = RunRound { path, ends: [l0, l0 + l1, l0 + l1 + l2], at: 0.0, leg: 0, pause: TRAIN_DWELL * 0.5, head: h0, then, trail, segs: lp.segs.clone() };
        let v = &mut self.vehicles[k];
        v.runround = Some(Box::new(rr));
        (v.turning, v.via, v.next, v.signal, v.wait) = (None, None, None, 0, 0.0);
        true
    }

    /// An engine running round its train moves on by dt seconds: it
    /// stands a moment before each move, and once it's coupled at the far
    /// end the train goes on from there.
    fn run_round_step(&mut self, k: usize, dt: f32) {
        let speed = Way::Rail.speed() * 0.7 * SHUNT * self.vehicles[k].speed;
        let v = &mut self.vehicles[k];
        let Some(r) = v.runround.as_mut() else { return };
        if r.pause > 0.0 {
            r.pause -= dt;
            return;
        }
        if r.leg < 3 {
            r.at = (r.at + speed * dt).min(r.ends[r.leg]);
            v.moving = true;
            if r.at >= r.ends[r.leg] - 1e-5 {
                r.leg += 1;
                r.pause = if r.leg == 3 { 1.2 } else { 0.7 };
            }
            return;
        }
        let r = v.runround.take().unwrap();
        (v.seg, v.fwd, v.s, v.lane) = (r.then.0, r.then.1, r.then.2, 0);
        let head = r.trail.last().map(|q| [q[0], q[2]]);
        v.trail = r.trail;
        v.came = r.segs;
        v.tender_first = !v.tender_first;
        v.flipped = !v.flipped;
        // (It couples on at the far end of its train, on the track the
        // train came in on: it crosses over to its own as it pulls away.)
        if let Some(h) = head {
            self.cross_over(k, h);
        }
    }

    /// Where a train's engine is, and the way it faces: leading; pushing
    /// at the back, the length of the train behind its head; or running
    /// round. Tender first, it faces back along the train.
    fn engine_place(&self, v: &Vehicle) -> (P, P, f32, f32) {
        if let Some(r) = &v.runround {
            return r.engine();
        }
        let (p, d, y, climb) = self.place(v);
        let k = if v.tender_first { -1.0 } else { 1.0 };
        if v.pushed {
            let head = [p[0], y, p[1]];
            if let (Some(q), Some(a), Some(b)) = (trail_at(&v.trail, head, TRAIN_LEN), trail_at(&v.trail, head, TRAIN_LEN - 0.12), trail_at(&v.trail, head, TRAIN_LEN + 0.12)) {
                let run = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt().max(1e-4);
                return ([q[0], q[2]], [k * (a[0] - b[0]) / run, k * (a[2] - b[2]) / run], q[1], k * (a[1] - b[1]) / run);
            }
        }
        (p, [k * d[0], k * d[1]], y, k * climb)
    }

    /// What's on segment `seg` now, as drawn (the Info tool's road card).
    pub fn on_way(&self, seg: usize) -> OnWay {
        let mut o = OnWay::default();
        for v in self.vehicles.iter().filter(|v| v.seg == seg && v.turning.is_none()) {
            match v.kind {
                Kind::Car(_) => o.cars += 1,
                Kind::Truck(_) => o.lorries += 1,
                Kind::Wagon => o.carts += 1,
                Kind::Tram | Kind::Bus(_) => o.trams += 1,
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

    /// Where every vehicle is, to draw; and the engine sheds, their doors
    /// shut while a train in one is turned.
    pub fn instances(&self) -> Vec<Instance> {
        let mut out = self.parked.clone();
        for (i, sh) in self.sheds.iter().enumerate() {
            out.push(sh.body);
            let open = self.vehicles.iter().filter_map(|v| v.in_shed.filter(|st| st.at == i)).map(|st| shed_doors(st.t)).fold(1.0f32, f32::min);
            let b = &sh.body;
            for side in [-1.0f32, 1.0] {
                // Hinged at the doorway's sides, swinging out.
                let hinge = crate::mesh::rot_y([side * crate::models::SHED_DOOR_HALF, 0.0, 0.012], b.yaw);
                let at = [b.pos[0] + hinge[0], b.pos[1], b.pos[2] + hinge[2]];
                let swing = if side < 0.0 { -std::f32::consts::FRAC_PI_2 * open } else { std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * open };
                let mut d = Instance::new(Model::ShedDoor(sh.era), at, b.yaw + swing);
                d.ground = b.ground;
                d.ground[2] += b.ground[0] * (at[0] - b.pos[0]) + b.ground[1] * (at[2] - b.pos[2]);
                out.push(d);
            }
        }
        // Level crossing signposts, flashing signals, and animated gate arms.
        for c in &self.crossings {
            let flashing = self.crossing_era >= 1 && (c.active || c.gate > 0.04);
            let lamps = if flashing { scene::LEFT | scene::RIGHT | ((c.phase % 16) * scene::BLINK_STEP) } else { 0 };
            for corner in &c.corners {
                let mut post = Instance::new(Model::CrossingPost(self.crossing_era), corner.post_pos, corner.post_yaw);
                post.lamps = lamps;
                out.push(post);
                if self.crossing_era >= 2 {
                    let mut gate = Instance::new(Model::CrossingGate, corner.gate_pos, corner.gate_yaw);
                    gate.scale[2] = corner.arm_len / 0.50;
                    gate.pitch = (1.0 - c.gate) * 1.42;
                    gate.lamps = lamps;
                    out.push(gate);
                }
            }
        }
        let standing = self.emergency.standing(&self.tracks);
        let calls = self.emergency.sounding(&self.tracks);
        for v in &self.vehicles {
            let (p, d, y, climb) = self.place(v);
            let p = match v.kind {
                Kind::Car(_) | Kind::Cyclist(_) => over(&calls, round(&standing, p, d, PASSING), d),
                Kind::Truck(_) | Kind::Wagon | Kind::Bus(_) => over(&calls, round(&standing, p, d, PASSING + 0.015), d),
                _ => p,
            };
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
                Kind::Bus(e) => Model::Bus(e),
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
            // (A cart has no lamps, and wheels to be seen turning.)
            if matches!(v.kind, Kind::Tram | Kind::Wagon) {
                (inst.paint, inst.lamps, inst.rolled) = (None, 0, v.rolled);
            }
            if !matches!(v.kind, Kind::Train(_)) {
                if !self.in_tunnel(p) {
                    out.push(inst);
                }
                continue;
            }
            // A train: its engine where it is (leading, pushing at the back
            // or running round), and its cars behind its head, back along
            // the way it came: over the nodes it has passed (where a road
            // crosses the line, the railway is in pieces) as along the piece
            // it's on. Pushed, the same train the other way round, each car
            // where it stood when it turned back. The cars keep their order
            // from the engine's end: once it has run round, the last car is
            // next to it.
            let (ep, ed, ey, ec) = self.engine_place(v);
            let mut eng = Instance::new(model, [ep[0], ey + lift, ep[1]], ed[0].atan2(ed[1]));
            eng.pitch = ec.atan();
            eng.rolled = v.rolled;
            if !self.in_tunnel(ep) {
                out.push(eng);
            }
            let head = match &v.runround {
                Some(r) => r.head,
                None => [p[0], y, p[1]],
            };
            for c in 1..=4u8 {
                let near = 0.5 * c as f32 + 0.2;
                let back = if v.pushed { TRAIN_LEN - near } else { near };
                let idx = if v.flipped { (4 - c) as usize } else { (c - 1) as usize };
                let m = Model::Boxcar(v.consist[idx]);
                let Some(q) = trail_at(&v.trail, head, back) else { break };
                let ahead = trail_at(&v.trail, head, back - 0.12).unwrap_or(q);
                let behind = trail_at(&v.trail, head, back + 0.12).unwrap_or(q);
                let (dx, dz) = (ahead[0] - behind[0], ahead[2] - behind[2]);
                let run = (dx * dx + dz * dz).sqrt();
                if run < 1e-4 {
                    break;
                }
                let mut car = Instance::new(m, [q[0], q[1] + lift, q[2]], dx.atan2(dz));
                car.pitch = ((ahead[1] - behind[1]) / run).atan();
                car.rolled = v.cars_rolled;
                if !self.in_tunnel([q[0], q[2]]) {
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
        out.extend(self.emergency.instances(&self.tracks, |p| self.in_tunnel(p)));
        out
    }

    /// Where the first ambulance is that's out (to follow with the camera).
    pub fn ambulance_at(&self) -> Option<P> {
        self.emergency.ambulance_at(&self.tracks)
    }

    /// The fire engines, police cars and ambulances out on a call, their
    /// bells or sirens going.
    pub fn calls(&self) -> Vec<(P, crate::Call)> {
        self.emergency.sounding(&self.tracks).into_iter().map(|(p, _, c)| (p, c)).collect()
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

    #[test]
    fn cars_keep_about_the_camera_and_follow_it() {
        // The plan: "FreeTraffic spawns and simulates its visible vehicles
        // within an active radius around the camera", so a big map's
        // traffic isn't spread thin over all of it. A street 230 units
        // long, in pieces; cars come on near the view, go off well past
        // it, and come on again where it moves to.
        let mut g = Game::flat(9, [256.0, 256.0]);
        g.money = 1e7;
        g.year_set(1950);
        for k in 0..23 {
            let x = 10.0 + k as f32 * 10.0;
            assert!(g.build_way(&straight([x, 128.0], [x + 10.0, 128.0]), Way::Street, false).problem.is_none());
        }
        let mut t = FreeTraffic::new(5);
        let cars = |t: &FreeTraffic| t.vehicles.iter().filter(|v| v.kind.local() && !v.kind.afoot()).count();
        let placed = |t: &FreeTraffic| t.vehicles.iter().filter(|v| v.kind.local() && v.turning.is_none()).all(|v| t.near(v.seg, VIEW_SLACK));
        t.set_view(Some(([40.0, 128.0], 30.0)));
        for _ in 0..600 {
            t.update(&g, 1.0 / 60.0);
            assert!(placed(&t));
        }
        let here = cars(&t);
        assert!(here >= 3, "{here}");
        t.set_view(Some(([200.0, 128.0], 30.0)));
        for _ in 0..120 {
            t.update(&g, 1.0 / 60.0);
            assert!(placed(&t));
        }
        assert!(cars(&t) >= 3, "{}", cars(&t));
        // With no view, the whole street: more of them, all along it.
        t.set_view(None);
        for _ in 0..1200 {
            t.update(&g, 1.0 / 60.0);
        }
        assert!(cars(&t) > 2 * here, "{} vs {here}", cars(&t));
    }

    /// Two streets crossing, and a dead end off one.
    fn crossroads() -> Game {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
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
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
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
            // (On the line: on a track, or the one they come together in.)
            let on = 0.5 * era_world::track::GAP + 0.01;
            assert!(train.iter().all(|c| (c.pos[2] - z).abs() < on), "frame {i}: off the line {:?}", train.iter().map(|c| c.pos[2] - z).collect::<Vec<_>>());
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
    fn a_trains_wheels_turn_as_far_as_it_goes_and_back_when_it_backs() {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        g.build_way(&straight([x, z], [x + 12.0, z]), Way::Rail, false);
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        let mut v = Vehicle::new(Kind::Train(0), 0, true, 0, 3.0, 1.0);
        v.trail = laid_trail(&t.tracks[0], true, 3.0);
        t.vehicles.push(v);
        let mut last: Option<[Instance; 2]> = None;
        let (mut ahead, mut back, mut cars) = (0.0, 0.0, 0.0);
        for i in 0..3600 {
            t.advance(&g, 1.0 / 60.0);
            t.roll_wheels();
            let out = t.instances();
            let now = [
                *out.iter().find(|i| matches!(i.model, Model::Locomotive(_))).unwrap(),
                *out.iter().find(|i| i.model == Model::Boxcar(1)).unwrap(),
            ];
            if let Some(was) = last.replace(now) {
                let go = |k: usize| (now[k].pos[0] - was[k].pos[0]) * now[k].yaw.sin() + (now[k].pos[2] - was[k].pos[2]) * now[k].yaw.cos();
                let (e, c) = (go(0), go(1));
                assert!((now[0].rolled - was[0].rolled - e).abs() < 0.003, "frame {i}: the engine went {e}, its wheels {}", now[0].rolled - was[0].rolled);
                assert!((now[1].rolled - was[1].rolled - c).abs() < 0.01, "frame {i}: a car went {c}, its wheels {}", now[1].rolled - was[1].rolled);
                ahead += e.max(0.0);
                back -= e.min(0.0);
                cars += c;
            }
        }
        assert!(ahead > 5.0 && back > 5.0 && cars > 10.0, "it went both ways: {ahead} ahead, {back} back, its cars {cars}");
        // And its models have wheels and rods to turn.
        use crate::mesh::Motion;
        for m in [Model::Locomotive(0), Model::Locomotive(1), Model::Locomotive(2), Model::Locomotive(3), Model::Boxcar(0), Model::Boxcar(7), Model::Streetcar, Model::Wagon(0)] {
            let mesh = m.build();
            assert!(mesh.motion.len() <= mesh.positions.len());
            assert!(mesh.motion.iter().any(|w| matches!(w, Motion::Wheel { .. })), "{m:?} has no wheels to turn");
            let rods = mesh.motion.iter().any(|w| matches!(w, Motion::Rod { .. }));
            assert_eq!(rods, matches!(m, Model::Locomotive(0 | 1)), "{m:?}");
        }
    }

    #[test]
    fn an_engine_runs_round_its_train_on_a_loop_at_the_end_of_the_line() {
        // Kyle: a loop at the end of a line "so engines can run around
        // their trains" ("4 yes sure why not"). The train stops with its
        // cars clear of the loop; the engine goes round on the loop
        // without touching them, couples on at the far end and pulls the
        // train away tender first, every car where it stood.
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = era_world::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = era_world::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.money = 1e6;
        let (x, z) = (g.map.valley().0[0] + 6.0, g.map.valley().0[1] + 8.0);
        assert!(g.build_way(&straight([x, z], [x + 24.0, z]), Way::Rail, false).problem.is_none());
        g.build_loop([x + 23.0, z + 1.0]).unwrap();
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        // (A train can come in on either track and stand clear: the
        // other is its engine's way round.)
        assert_eq!(t.loops.len(), 2);
        let first = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.nodes[g.net.segs[s].a].p[0] < x + 1.0).unwrap();
        let mut v = Vehicle::new(Kind::Train(0), first, true, 0, 3.0, 1.0);
        v.trail = laid_trail(&t.tracks[first], true, 3.0);
        t.vehicles.push(v);
        let dt = 1.0 / 60.0;
        let step = Way::Rail.speed() * 0.7 * dt + 0.01;
        let parts = |t: &FreeTraffic| -> (Instance, Vec<Instance>) {
            let out = t.instances();
            let eng = *out.iter().find(|i| matches!(i.model, Model::Locomotive(_))).unwrap();
            let cars = out.into_iter().filter(|i| matches!(i.model, Model::Boxcar(_))).collect();
            (eng, cars)
        };
        let d2 = |a: &Instance, b: &Instance| ((a.pos[0] - b.pos[0]).powi(2) + (a.pos[2] - b.pos[2]).powi(2)).sqrt();
        let (mut last, mut stood): (Option<Instance>, Option<Vec<Instance>>) = (None, None);
        let (mut off_line, mut done, mut coupled_x) = (0.0f32, None, 0.0f32);
        for i in 0..4000 {
            t.advance(&g, dt);
            let (eng, cars) = parts(&t);
            assert_eq!(cars.len(), 4, "frame {i}");
            if let Some(l) = &last {
                assert!(d2(l, &eng) <= step, "frame {i}: the engine jumped {:.3}", d2(l, &eng));
            }
            last = Some(eng);
            let v = &t.vehicles[0];
            if v.runround.is_some() {
                let s0 = stood.get_or_insert_with(|| cars.clone());
                for (a, b) in s0.iter().zip(&cars) {
                    assert!(d2(a, b) < 1e-4 && a.model == b.model, "frame {i}: a car moved while the engine ran round");
                }
                let nearest = cars.iter().map(|c| d2(c, &eng)).fold(f32::MAX, f32::min);
                assert!(nearest >= 0.3, "frame {i}: the engine ran into its cars ({nearest:.3})");
                off_line = off_line.max((eng.pos[2] - z).abs());
            } else if stood.is_some() && done.is_none() {
                done = Some(i);
                coupled_x = eng.pos[0];
                // Coupled at the far end, tender first: the cars as they
                // stood, the old last car next to the engine.
                for b in &cars {
                    let a = stood.as_ref().unwrap().iter().find(|a| a.model == b.model).unwrap();
                    assert!(d2(a, b) < 0.01, "frame {i}: car {:?} jumped {:.3} as the engine coupled on", b.model, d2(a, b));
                }
                assert!(cars.iter().all(|c| c.pos[0] > eng.pos[0]), "the engine is at the west end now");
                let next = cars.iter().min_by(|a, b| d2(a, &eng).total_cmp(&d2(b, &eng))).unwrap();
                assert_eq!(next.model, Model::Boxcar(0), "the old last car is next to it");
                assert!((d2(next, &eng) - 0.7).abs() < 0.03);
                assert!(v.tender_first && !v.pushed);
            }
            if let Some(d) = done
                && i == d + 300
            {
                assert!(eng.pos[0] < coupled_x - 1.0, "pulling away west ({:.2} from where it coupled on)", eng.pos[0] - coupled_x);
                // (On the line: crossing over to its own track as it goes.)
                assert!(cars.iter().all(|c| c.pos[0] > eng.pos[0] && (c.pos[2] - z).abs() < 0.5 * era_world::track::GAP + 0.03), "its cars behind it on the line {:?} {:?}", eng.pos, cars.iter().map(|c| c.pos).collect::<Vec<_>>());
                break;
            }
        }
        assert!(off_line > 0.5, "the engine went round on the loop ({off_line:.2} off the line)");
        assert!(done.is_some(), "the engine coupled on at the far end");
    }

    #[test]
    fn a_train_is_turned_in_an_engine_shed_and_comes_out_engine_first() {
        // Kyle: "oh I meant garages for trains". A train runs into the shed
        // at the end of its line and the doors shut behind it; it is turned
        // while they're shut (nothing jumps where it can be seen); they open
        // and it comes out with its engine in front, chimney first.
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = era_world::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = era_world::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.money = 1e6;
        let (x, z) = (g.map.valley().0[0] + 6.0, g.map.valley().0[1] + 8.0);
        assert!(g.build_way(&straight([x, z], [x + 16.0, z]), Way::Rail, false).problem.is_none());
        g.build_shed([x + 15.5, z]).unwrap();
        let shed = g.sheds[0];
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        assert_eq!((t.sheds.len(), t.shed_of.len()), (1, 1));
        let first = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail).unwrap();
        let fwd = g.net.nodes[g.net.segs[first].a].p[0] < x + 1.0;
        let s0 = if fwd { 3.0 } else { t.tracks[first].len() - 3.0 };
        let mut v = Vehicle::new(Kind::Train(0), first, fwd, 0, s0, 1.0);
        v.trail = laid_trail(&t.tracks[first], fwd, s0);
        t.vehicles.push(v);
        let dt = 1.0 / 60.0;
        let step = Way::Rail.speed() * 0.7 * dt + 0.01;
        let d2 = |a: &Instance, b: &Instance| ((a.pos[0] - b.pos[0]).powi(2) + (a.pos[2] - b.pos[2]).powi(2)).sqrt();
        let mut last: Option<Vec<Instance>> = None;
        let (mut went_in, mut shut, mut out_at) = (false, false, None);
        for i in 0..3000 {
            t.advance(&g, dt);
            let all = t.instances();
            let mut train: Vec<Instance> = all.iter().copied().filter(|i| matches!(i.model, Model::Boxcar(_) | Model::Locomotive(_))).collect();
            train.sort_by_key(|i| match i.model {
                Model::Boxcar(c) => c as usize,
                _ => 9,
            });
            assert_eq!(train.len(), 5, "frame {i}");
            let doors: Vec<Instance> = all.iter().copied().filter(|i| matches!(i.model, Model::ShedDoor(_))).collect();
            assert_eq!(doors.len(), 2);
            let body = all.iter().find(|i| matches!(i.model, Model::EngineShed(_))).unwrap();
            let closed = doors.iter().all(|d| (d.yaw - body.yaw).rem_euclid(std::f32::consts::PI) < 1e-3 || (d.yaw - body.yaw).rem_euclid(std::f32::consts::PI) > std::f32::consts::PI - 1e-3);
            let v = &t.vehicles[0];
            if let Some(st) = v.in_shed {
                went_in = true;
                shut |= closed;
                for c in &train {
                    assert!(shed.contains([c.pos[0], c.pos[2]]), "frame {i}: {:?} outside the shed at {:.2} (t {:.2})", c.model, c.pos[0], st.t);
                }
            }
            if let Some(prev) = &last {
                for (a, b) in prev.iter().zip(&train) {
                    let d = d2(a, b);
                    assert!(d <= step || closed, "frame {i}: {:?} jumped {d:.3} with the doors open", b.model);
                }
            }
            last = Some(train.clone());
            if went_in && v.in_shed.is_none() && out_at.is_none() {
                out_at = Some(i);
                assert!(!v.pushed && !v.tender_first, "out with its engine leading, chimney first");
            }
            if let Some(o) = out_at
                && i == o + 400
            {
                let eng = train[4];
                assert!(eng.pos[0] < shed.door()[0] - 0.5, "out of the shed ({:.2})", eng.pos[0] - shed.door()[0]);
                assert!(train[..4].iter().all(|c| c.pos[0] > eng.pos[0]), "its cars behind it");
                assert!(eng.yaw.sin() < -0.99, "facing the way it goes (west): yaw {:.2}", eng.yaw);
                assert!(!closed, "the doors open again");
                eprintln!("in the shed from about frame {}, out at {o}", o - (SHED_LEAVE / dt) as usize);
                return;
            }
        }
        panic!("into the shed ({went_in}), its doors shut ({shut}), out at {out_at:?}");
    }

    #[test]
    fn cars_wait_at_a_junction_for_a_train_on_a_crossing_inside_it() {
        // A narrow junction reaches on over a level crossing beside it
        // (`Net::runs_on`): a car at any of its mouths waits while a train
        // is on the crossing or near it, not only one on the street the
        // railway crosses.
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        let (ox, oz) = (g.map.valley().0[0], g.map.valley().0[1]);
        let p = |x: f32, z: f32| [x + ox, z + oz];
        // On level ground (a railway climbs 4% at most).
        let y = g.map.height(p(20.0, 20.0));
        g.map.ground.height.v.iter_mut().for_each(|h| *h = y);
        let a = 29f32.to_radians();
        let dir = [a.cos(), a.sin()];
        let c = [20.0 + 1.55 * dir[0], 20.0 + 1.55 * dir[1]];
        assert!(g.build_way(&straight(p(10.0, 20.0), p(20.0, 20.0)), Way::Street, false).problem.is_none());
        assert!(g.build_way(&straight(p(20.0, 20.0), p(30.0, 20.0)), Way::Street, false).problem.is_none());
        assert!(g.build_way(&straight(p(20.0, 20.0), p(20.0 + 8.0 * dir[0], 20.0 + 8.0 * dir[1])), Way::Street, false).problem.is_none());
        assert!(g.build_way(&straight(p(c[0] - 6.0 * dir[1], c[1] + 6.0 * dir[0]), p(c[0] + 6.0 * dir[1], c[1] - 6.0 * dir[0])), Way::Rail, false).problem.is_none());
        let j = g.net.nearest_node(p(20.0, 20.0), 0.01, |_| true).unwrap();
        let xing = (0..g.net.nodes.len()).find(|&k| g.net.ends(k).len() == 4 && g.net.within(k).map(|w| w.0) == Some(j)).expect("a crossing within the junction");
        let mut t = FreeTraffic::new(3);
        t.rebuild(&g);
        // A car at the junction's west mouth.
        let west = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Street && g.net.segs[s].b == j && g.net.nodes[g.net.segs[s].a].p[0] < ox + 15.0).unwrap();
        t.vehicles.push(Vehicle::new(Kind::Car(0), west, true, 0, t.tracks[west].len(), 0.0));
        assert!(!t.give_way(&g, &[false])[0], "no train: it goes");
        // A train coming up to the crossing.
        let rail = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.segs[s].b == xing).unwrap();
        let mut v = Vehicle::new(Kind::Train(0), rail, true, 0, t.tracks[rail].len() - 0.5, 1.0);
        v.trail = laid_trail(&t.tracks[rail], true, t.tracks[rail].len() - 0.5);
        t.vehicles.push(v);
        assert!(t.give_way(&g, &[false, false])[0], "it waits for the train");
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
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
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
            // All on the line: on the right-hand track (south of the
            // middle, going east), or where it comes together with the
            // other at the end of the line.
            assert!(cars.iter().all(|c| (-0.01..0.5 * era_world::track::GAP + 0.01).contains(&(c.pos[2] - z))), "{:?}", cars.iter().map(|c| c.pos[2] - z).collect::<Vec<_>>());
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
        assert!(stale(Kind::Train(0), 1935) && !stale(Kind::Train(0), 1925));
        assert!(stale(Kind::Train(1), 1960) && !stale(Kind::Train(1), 1950));
        assert!(stale(Kind::Train(2), 1995) && !stale(Kind::Train(2), 1985));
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
                Kind::Bus(e) => crate::models::extent(Model::Bus(e)).2,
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

    #[test]
    fn busy_rail_town_runs_more_trains_and_varied_consists() {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.year_set(1960);
        // Push rail volume up as a busy industrial/passenger city would have.
        for sg in g.net.segs.iter_mut().filter(|s| s.way == Way::Rail) {
            sg.vol = 120.0;
        }
        let mut t = FreeTraffic::new(7);
        for _ in 0..40 {
            t.update(&g, 0.05);
        }
        let trains: Vec<&Vehicle> = t.vehicles.iter().filter(|v| matches!(v.kind, Kind::Train(_))).collect();
        assert!(trains.len() >= 3, "busy rail line should spawn multiple trains, got {}", trains.len());
        let unique_cars: HashSet<u8> = trains.iter().flat_map(|v| v.consist).collect();
        assert!(unique_cars.len() >= 4, "trains should carry varied railcars, got {unique_cars:?}");
    }

    #[test]
    fn cars_spawn_in_varied_random_colours_per_model() {
        for model in 0..crate::models::CARS {
            let mut swatches: HashSet<[u8; 3]> = HashSet::new();
            for k in 0..40 {
                let p = car_paint(model, (k as f32 + 0.5) / 40.0, 0.5).expect("car must get random paint");
                swatches.insert([(p[0] * 20.0) as u8, (p[1] * 20.0) as u8, (p[2] * 20.0) as u8]);
            }
            assert!(
                swatches.len() >= 6,
                "car model {model} should appear in a varied range of colours, only got {}",
                swatches.len()
            );
        }
    }

    #[test]
    fn trains_stop_briefly_at_depots_and_move_on() {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.own_all();
        g.year_set(1920);
        let rail_y = g.map.rail[0][1];
        let depot_pos = [g.map.valley().0[0] + 26.0, rail_y - 0.8];
        g.build_service(era_world::services::Service::Depot, depot_pos).unwrap();
        let mut t = FreeTraffic::new(3);
        t.update(&g, 0.05);
        // Place a train just upstream of the depot heading toward it.
        let (seg, _t_seg, q, _) = g.net.nearest_on(depot_pos, 4.0, |s| s.way == Way::Rail).unwrap();
        let tr = &t.tracks[seg];
        let s_depot = (0..=400)
            .map(|i| i as f32 / 400.0 * tr.len())
            .min_by(|&a, &b| dist(tr.pose(true, 0, a).0, q).total_cmp(&dist(tr.pose(true, 0, b).0, q)))
            .unwrap();
        t.vehicles.retain(|v| !matches!(v.kind, Kind::Train(_)));
        let start_s = (s_depot - 1.6).max(0.1);
        let mut v = Vehicle::new(Kind::Train(0), seg, true, 0, start_s, 1.0);
        v.trail = laid_trail(tr, true, start_s);
        // (Making for it: one going straight through doesn't call.)
        let depot = g.services.iter().position(|s| s.kind == era_world::services::Service::Depot).unwrap();
        v.trip = Trip::To(depot);
        t.vehicles.push(v);

        let mut stopped = false;
        let mut resumed_past = false;
        for _ in 0..260 {
            t.update(&g, 0.05);
            if let Some(trv) = t.vehicles.iter().find(|v| matches!(v.kind, Kind::Train(_))) {
                if trv.station_pause > 0.0 {
                    stopped = true;
                }
                if stopped && trv.station_pause <= 0.0 && trv.s > s_depot + 0.8 {
                    resumed_past = true;
                    break;
                }
            }
        }
        assert!(stopped, "train should stop at the depot platform");
        assert!(resumed_past, "train should resume moving past the depot after pausing");
    }

    /// A railway right across a flat map, from one edge to the other, and
    /// a depot by it.
    fn line_across() -> (Game, usize) {
        let mut g = Game::flat(3, [120.0, 120.0]);
        g.year_set(1920);
        g.money = 1e9;
        g.own_all();
        assert_eq!(g.build_way(&straight([0.5, 60.0], [119.5, 60.0]), Way::Rail, false).problem, None);
        g.build_service(era_world::services::Service::Depot, [60.0, 59.2]).unwrap();
        let depot = g.services.iter().position(|s| s.kind == era_world::services::Service::Depot).unwrap();
        (g, depot)
    }

    #[test]
    fn trains_come_in_over_the_edge_call_at_their_station_and_go_off_again() {
        // Kyle picked trips: trains come in from the map's edge, take the
        // switches toward a station, stop there and leave the map again
        // (or go straight through), where they used to wander the line
        // and turn back at its ends.
        let (g, depot) = line_across();
        let mut t = FreeTraffic::new(5);
        t.update(&g, 0.05);
        assert_eq!(t.trips.portals.len(), 2, "a way in at either edge");
        assert_eq!(t.trips.stations.iter().map(|s| s.0).collect::<Vec<_>>(), vec![depot]);
        let (mut called, mut came_in, mut was_in) = (0, 0, false);
        for i in 0..6000 {
            t.update(&g, 0.05);
            for v in t.vehicles.iter().filter(|v| matches!(v.kind, Kind::Train(_))) {
                // Never turned back: there's a way off the map ahead.
                assert!(!v.pushed && v.runround.is_none(), "frame {i}: turned back");
                // On its own track: the right-hand one.
                let (p, d, _, _) = t.place(v);
                if v.s > 0.0 && v.s < t.tracks[v.seg].len() {
                    let o = dot(sub(p, [p[0], 60.0]), right(d));
                    assert!((o - 0.5 * era_world::track::GAP).abs() < 0.02, "frame {i}: {o:.3} right of the line");
                }
            }
            let stood = t.vehicles.iter().filter(|v| v.station_pause > 0.0).count();
            if stood > 0 {
                let v = t.vehicles.iter().find(|v| v.station_pause > 0.0).unwrap();
                let (p, _, _, _) = t.place(v);
                assert!((p[0] - 60.0).abs() < 1.2, "frame {i}: stopped at {p:?}, not by the depot");
                assert_eq!(v.trip, Trip::Out, "off the map next");
                called += (v.station_pause > 3.1) as usize;
            }
            let now_in = t.trains_on && t.vehicles.iter().any(|v| matches!(v.kind, Kind::Train(_)) && v.s < -1.0);
            came_in += (now_in && !was_in) as usize;
            was_in = now_in;
        }
        assert!(called >= 2, "called at the depot {called} times");
        assert!(came_in >= 3, "came in over the edge {came_in} times (each in place of one gone off it)");
    }

    #[test]
    fn a_train_takes_the_branch_to_its_station_and_one_going_through_keeps_on() {
        // A branch off the line to a depot at its end: one making for the
        // depot takes it at the switch, calls, and comes back off the end
        // of the branch; one going through keeps to the main line.
        let (mut g, _) = line_across();
        let b = era_world::track::lay_curve(&g.net, &[[40.0, 60.0], [70.0, 76.0]]);
        assert_eq!(g.build_way(&b, Way::Rail, false).problem, None);
        let branch = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.bez(s)[3][1].max(g.net.bez(s)[0][1]) > 70.0).unwrap();
        let q = eval(&g.net.bez(branch), 0.8);
        let side = mul(left(norm(tangent(&g.net.bez(branch), 0.8))), 0.8);
        assert!(g.build_service(era_world::services::Service::Depot, add(q, side)).is_ok() || g.build_service(era_world::services::Service::Depot, sub(q, side)).is_ok());
        let depot = g.services.len() - 1;
        let mut t = FreeTraffic::new(5);
        t.update(&g, 0.05);
        t.vehicles.clear();
        t.trains_on = true;
        // Up to the switch from the west.
        let west = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.nodes[g.net.segs[s].a].p[0] < 1.0).unwrap();
        for (trip, takes) in [(Trip::To(depot), branch), (Trip::Out, usize::MAX)] {
            let mut v = Vehicle::new(Kind::Train(0), west, true, 0, 20.0, 1.0);
            v.trail = laid_trail(&t.tracks[west], true, 20.0);
            v.trip = trip;
            t.vehicles = vec![v];
            let mut took = None;
            let mut called = false;
            let mut gone = false;
            for _ in 0..3000 {
                t.advance(&g, 0.05);
                // (Off the map's edge.)
                if t.vehicles.is_empty() {
                    gone = true;
                    break;
                }
                let v = &t.vehicles[0];
                if v.seg != west && took.is_none() {
                    took = Some(v.seg);
                }
                called |= v.station_pause > 0.0;
                if called && v.seg == west {
                    break;
                }
            }
            if takes == branch {
                assert_eq!(took, Some(branch), "making for the depot: took the branch");
                assert!(called, "called at the depot");
                assert!(!gone && t.vehicles[0].seg == west && t.vehicles[0].trip == Trip::Out, "came back off the branch, and makes for the edge west");
            } else {
                assert!(took.is_some_and(|s| s != branch), "going through: kept to the main line");
                assert!(gone && !called, "and went off the map without calling");
            }
        }
    }

    #[test]
    fn trains_keep_clear_of_each_other_through_switches_crossings_and_line_ends() {
        // Kyle's fourth railway step: trains kept clear only of the one
        // ahead on the same stretch, so they ran into each other at
        // switches and crossings, and met head on where the tracks come
        // together at the end of a line. A line across the map each way
        // (a diamond where they cross), and a branch to a depot at the
        // end of a line; trains coming and going for ten minutes never
        // touch, and none waits on another for good.
        let (mut g, _) = line_across();
        assert_eq!(g.build_way(&straight([70.0, 0.5], [70.0, 119.5]), Way::Rail, false).problem, None);
        let b = era_world::track::lay_curve(&g.net, &[[30.0, 60.0], [52.0, 80.0]]);
        assert_eq!(g.build_way(&b, Way::Rail, false).problem, None);
        let branch = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.bez(s)[3][1].max(g.net.bez(s)[0][1]) > 79.0).unwrap();
        let q = eval(&g.net.bez(branch), 0.75);
        let side = mul(left(norm(tangent(&g.net.bez(branch), 0.75))), 0.8);
        assert!(g.build_service(era_world::services::Service::Depot, add(q, side)).is_ok() || g.build_service(era_world::services::Service::Depot, sub(q, side)).is_ok());
        let mut t = FreeTraffic::new(11);
        let (mut came_in, mut was_in, mut most) = (0, false, 0);
        let mut closest = f32::MAX;
        let mut longest = 0.0f32;
        for i in 0..12000 {
            t.update(&g, 0.05);
            let trains: Vec<usize> = (0..t.vehicles.len()).filter(|&k| matches!(t.vehicles[k].kind, Kind::Train(_))).collect();
            most = most.max(trains.len());
            let bodies: Vec<Vec<P>> = trains.iter().map(|&k| t.body(k)).collect();
            for a in 0..trains.len() {
                longest = longest.max(t.vehicles[trains[a]].stuck);
                for b in a + 1..trains.len() {
                    for &p in &bodies[a] {
                        for &q in &bodies[b] {
                            let d = dist(p, q);
                            closest = closest.min(d);
                            assert!(d > 0.3, "frame {i}: trains {a} and {b} {d:.2} apart at {p:?}");
                        }
                    }
                }
            }
            let now_in = t.trains_on && t.vehicles.iter().any(|v| matches!(v.kind, Kind::Train(_)) && v.s < -1.0);
            came_in += (now_in && !was_in) as usize;
            was_in = now_in;
        }
        assert!(most >= 3, "only {most} trains at once");
        assert!(longest < TRAIN_STUCK, "a train waited {longest:.0} s on others");
        assert!(came_in >= 4, "came in over the edge {came_in} times (each in place of one gone off it)");
        eprintln!("closest {closest:.2}, longest wait {longest:.1} s, came in {came_in}");
    }

    #[test]
    fn level_crossings_upgrade_by_era_and_lower_gates_for_trains() {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = era_world::ground::Ground::flat(g.map.size());
        g.money = 1e7;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        assert_eq!(g.build_way(&straight([x, z], [x + 18.0, z]), Way::Rail, false).problem, None);
        assert_eq!(g.build_way(&straight([x + 9.0, z - 5.0], [x + 9.0, z + 5.0]), Way::Street, false).problem, None);
        let mut t = FreeTraffic::new(7);
        // Era 0 (1900): wooden crossbucks only, no gates.
        g.year_set(1900);
        t.update(&g, 0.05);
        let inst0 = t.instances();
        assert_eq!(inst0.iter().filter(|i| i.model == Model::CrossingPost(0)).count(), 2);
        assert_eq!(inst0.iter().filter(|i| i.model == Model::CrossingGate).count(), 0);
        // Era 1 (1935): flashing signal masts, still no gates.
        g.year_set(1935);
        t.update(&g, 0.05);
        let inst1 = t.instances();
        assert_eq!(inst1.iter().filter(|i| i.model == Model::CrossingPost(1)).count(), 2);
        assert_eq!(inst1.iter().filter(|i| i.model == Model::CrossingGate).count(), 0);
        // Era 2 (1980): flashing signals + animated gates, upright when clear.
        g.year_set(1980);
        t.vehicles.clear();
        t.update(&g, 0.05);
        let open_inst = t.instances();
        let open_gates: Vec<_> = open_inst.iter().filter(|i| i.model == Model::CrossingGate).collect();
        assert_eq!(open_gates.len(), 2);
        assert!(open_gates.iter().all(|i| i.pitch > 1.2 && i.lamps == 0), "gates upright and lamps off when clear");
        // Put a train approaching the crossing from the west and step 1.2s so gates lower & lamps flash.
        let west = (0..g.net.segs.len()).find(|&s| g.net.segs[s].way == Way::Rail && g.net.nodes[g.net.segs[s].a].p[0] < x + 1.0).unwrap();
        let mut v = Vehicle::new(Kind::Train(2), west, true, 0, 6.5, 1.0);
        v.trail = laid_trail(&t.tracks[west], true, 6.5);
        t.vehicles = vec![v];
        t.trains_on = true;
        for _ in 0..25 {
            t.update(&g, 0.05);
        }
        let closed_inst = t.instances();
        let closed_gates: Vec<_> = closed_inst.iter().filter(|i| i.model == Model::CrossingGate).collect();
        let closed_posts: Vec<_> = closed_inst.iter().filter(|i| i.model == Model::CrossingPost(2)).collect();
        assert!(closed_gates.iter().all(|i| i.pitch < 0.25 && (i.lamps & (scene::LEFT | scene::RIGHT)) == (scene::LEFT | scene::RIGHT)), "gates lowered and flashing when train approaches");
        assert!(closed_posts.iter().all(|i| (i.lamps & (scene::LEFT | scene::RIGHT)) == (scene::LEFT | scene::RIGHT)), "signal posts alternating crimson flashers");
        // Remove the train and verify gates smoothly raise back upright and lamps switch off.
        t.vehicles.clear();
        for _ in 0..30 {
            t.update(&g, 0.05);
        }
        let raised_inst = t.instances();
        let raised_gates: Vec<_> = raised_inst.iter().filter(|i| i.model == Model::CrossingGate).collect();
        assert!(raised_gates.iter().all(|i| i.pitch > 1.2 && i.lamps == 0), "gates raised and lamps off after train clears");
    }

    #[test]
    fn passenger_and_freight_trains_call_at_matching_stations() {
        let mut g = Game::flat(11, [128.0, 128.0]);
        g.money = 1e6;
        g.own_all();
        let z = 64.0;
        assert!(g.build_way(&straight([0.5, z], [127.5, z]), Way::Rail, false).problem.is_none());
        assert!(g.build_service(era_world::services::Service::Depot, [40.0, z + 1.0]).is_ok());
        let pass_k = g.services.len() - 1;
        assert!(g.build_service(era_world::services::Service::FreightDepot, [88.0, z + 1.0]).is_ok());
        let freight_k = g.services.len() - 1;

        let mut t = FreeTraffic::new(42);
        t.update(&g, 0.05);
        assert_eq!(t.trips.stations.len(), 2);
        // Spawn a batch of trains and verify every station-bound train targets a matching station kind.
        let (mut saw_pass, mut saw_freight) = (0usize, 0usize);
        for _ in 0..40 {
            t.vehicles.clear();
            t.add_train(&g, 1960);
            if let Some(v) = t.vehicles.first() {
                if let Trip::To(k) = v.trip {
                    if is_passenger_consist(v.consist) {
                        assert_eq!(k, pass_k, "passenger consist must call at passenger depot");
                        saw_pass += 1;
                    } else {
                        assert_eq!(k, freight_k, "freight consist must call at freight depot");
                        saw_freight += 1;
                    }
                }
            }
        }
        assert!(saw_pass > 0 && saw_freight > 0, "should spawn both passenger ({saw_pass}) and freight ({saw_freight}) station trips");
    }

    #[test]
    fn building_a_road_over_a_track_keeps_trains_moving() {
        let mut g = Game::flat(13, [128.0, 128.0]);
        g.money = 1e6;
        g.own_all();
        let z = 64.0;
        assert!(g.build_way(&straight([0.5, z], [127.5, z]), Way::Rail, false).problem.is_none());
        let mut t = FreeTraffic::new(7);
        t.update(&g, 0.05);
        // Place two eastbound trains well past x = 40 (where we're about to build a road crossing).
        t.vehicles.clear();
        for s in [65.0f32, 95.0] {
            let mut v = Vehicle::new(Kind::Train(1), 0, true, 0, s, 1.0);
            v.trail = laid_trail(&t.tracks[0], true, s);
            v.trip = Trip::Out;
            t.vehicles.push(v);
        }
        let before: Vec<f32> = t.vehicles.iter().map(|v| t.place(v).0[0]).collect();
        // Build a street straight across the railway at x = 40, splitting the rail segment.
        assert!(g.build_way(&straight([40.0, z - 12.0], [40.0, z + 12.0]), Way::Street, false).problem.is_none());
        t.update(&g, 0.05);
        let after: Vec<f32> = t.vehicles.iter().filter(|v| matches!(v.kind, Kind::Train(_))).map(|v| t.place(v).0[0]).collect();
        assert_eq!(after.len(), 2, "both trains should survive track split");
        for (b, a) in before.iter().zip(&after) {
            assert!((a - b).abs() < 1.0, "train should stay at its world position instead of clamping to crossing ({b:.1} -> {a:.1})");
        }
        // Step forward 5 seconds and confirm both trains keep advancing smoothly.
        for _ in 0..100 {
            t.update(&g, 0.05);
        }
        let moved: Vec<f32> = t.vehicles.iter().filter(|v| matches!(v.kind, Kind::Train(_))).map(|v| t.place(v).0[0]).collect();
        assert!(moved.iter().all(|&x| x > 70.0), "trains should keep rolling after crossing built: {moved:?}");
    }

    #[test]
    fn deadlocked_trains_unstick_and_clear_completely() {
        let mut g = Game::flat(17, [128.0, 128.0]);
        g.money = 1e6;
        g.own_all();
        let z = 64.0;
        assert!(g.build_way(&straight([0.5, z], [127.5, z]), Way::Rail, false).problem.is_none());
        let mut t = FreeTraffic::new(9);
        t.update(&g, 0.05);
        // Deliberately stack two trains on the same spot facing each other / overlapping!
        t.vehicles.clear();
        for (fwd, s) in [(true, 60.0f32), (true, 60.0f32)] {
            let mut v = Vehicle::new(Kind::Train(1), 0, fwd, 0, s, 1.0);
            v.trail = laid_trail(&t.tracks[0], fwd, s);
            v.trip = Trip::Out;
            t.vehicles.push(v);
        }
        // Step past `TRAIN_STUCK + stagger + 8s`: both trains must unstick, separate cleanly, and roll far past x = 70.
        for _ in 0..560 {
            t.update(&g, 0.05);
        }
        let trains: Vec<f32> = t.vehicles.iter().filter(|v| matches!(v.kind, Kind::Train(_))).map(|v| t.place(v).0[0]).collect();
        assert_eq!(trains.len(), 2);
        assert!((trains[0] - trains[1]).abs() > 2.0, "deadlocked trains should separate cleanly, got {trains:?}");
        assert!(trains.iter().all(|&x| x > 70.0), "deadlocked trains should clear out completely, got {trains:?}");
    }
}
