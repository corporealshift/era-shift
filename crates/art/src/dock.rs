//! The docks at work (Kyle: "Docks should show crane activity/loading
//! unloading"): on each finger pier a crane swings cargo between the ship
//! across the pier heads and the pier, and barrows, trucks or container
//! haulers carry it to the shed at the pier's foot and come back for more.
//! One pier unloads while the other loads. What works there goes by the
//! year and the ship: steam cranes and hand carts, then electric cranes
//! and trucks, container cranes; grabs for a bulk carrier, pipes for an
//! oil tanker. A port short of hands stands idle.
//!
//! As in the parks (`play`), everything's worked out from the time alone.

use crate::freeworld::ground_y;
use crate::models::dock::*;
use crate::models::play::{REACH, READY, SIT, STAND};
use crate::models::site::{CABLE, TUBE};
use crate::models::{ped_cycle, PED_FRAMES};
use crate::scene::Instance;
use crate::terrain::hash01;
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use std::f32::consts::PI;

/// How a port or a berth lies (`freetown::port_instances`): its middle,
/// the way along the shore and out to the water; how far out (from its
/// middle) its sheds' doors are, its edge, the quay wall and the pier
/// heads; how high its deck is, and the piers'; where the piers are along
/// it; the ship across their heads (class, size, where, bow), when it's
/// working.
#[derive(Clone, Debug)]
pub(crate) struct Berth {
    pub c: P,
    pub along: P,
    pub away: P,
    pub era: u8,
    pub door: f32,
    pub edge: f32,
    pub wall: f32,
    pub head: f32,
    pub deck: f32,
    pub pier: f32,
    pub piers: [f32; 2],
    pub ship: Option<(u8, f32, P, P)>,
    pub working: bool,
}

/// How long a crane takes over each load, seconds.
const CYCLE: f32 = 14.0;

/// What lifts at a pier.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Gear {
    /// A crane that swings (its era), with a hook or a grab.
    Jib(usize, bool),
    Gantry,
    /// Arms and pipes for oil.
    Pipes,
}

/// A pier at work.
struct Line {
    b: Berth,
    gear: Gear,
    /// Where the pier is along the berth.
    x: f32,
    /// Where the crane stands, out from the berth's middle, and where it
    /// sets down (on the pier, inshore of it).
    stand: f32,
    stop: f32,
    /// The hatch it works: along, out, and its height.
    hatch: [f32; 3],
    /// The carts' round: from where they're loaded, in to the shed and out
    /// again; how long it is and how far along it is inside the shed.
    round: Vec<P>,
    len: f32,
    shed: (f32, f32),
    carts: usize,
    cart: u8,
    /// Loading the ship (unloading, if not).
    loads: bool,
    man: u8,
    seed: usize,
}

/// The docks' life, as of a state of the town.
#[derive(Default)]
pub struct Docks {
    made: Option<u64>,
    lines: Vec<Line>,
    /// Where loads were set down since the last call, and whether they're
    /// steel boxes.
    pub heard: Vec<(P, bool)>,
    was: f32,
}

/// The hatches of each class of ship: along it (+ to the bow), across it,
/// and how high.
fn hatches(ship: u8) -> &'static [[f32; 3]] {
    match ship {
        0 => &[[0.21, 0.0, 0.155], [-0.32, 0.0, 0.155]],
        1 => &[[0.19, 0.0, 0.185], [-0.11, 0.0, 0.245]],
        2 => &[[0.32, 0.0, 0.180], [-0.50, 0.0, 0.180]],
        4 => &[[0.42, 0.0, 0.222], [-0.38, 0.0, 0.222]],
        5 => &[[0.48, 0.05, 0.265], [-0.46, 0.05, 0.327]],
        _ => &[[0.0, 0.0, 0.175]],
    }
}

impl Docks {
    /// Every pier's crane, cargo and carts at a time, in seconds. `ver`:
    /// a number that changes whenever the town does; `raising`: whether
    /// what's at a point is still being built.
    pub fn draw(&mut self, g: &Game, ver: u64, time: f32, raising: impl Fn(P) -> bool, seen: impl Fn(P) -> bool, out: &mut Vec<Instance>) {
        if self.made != Some(ver) {
            self.made = Some(ver);
            self.lines = g.services.iter().filter_map(|s| crate::freetown::berth(g, s)).flat_map(|b| lines(g, &b)).collect();
        }
        // (Nothing's heard of a stretch of time skipped.)
        let since = if (0.0..0.4).contains(&(time - self.was)) { time - self.was } else { 0.0 };
        self.was = time;
        self.heard.clear();
        for l in self.lines.iter().filter(|l| seen(l.place(0.0, l.stand)) && !raising(l.b.c)) {
            // (In the hatch, or on the pier.)
            let down = if l.loads { 1.0 - HELD.0 } else { HELD.1 };
            let ago = ((time / CYCLE + hash01(l.seed, 82)).rem_euclid(1.0) - down) * CYCLE;
            if l.b.working && l.gear != Gear::Pipes && (0.0..since).contains(&ago) {
                self.heard.push((l.place(0.0, l.stand), l.gear == Gear::Gantry));
            }
            Wharf { l, out }.draw(time);
        }
    }

    /// Where cranes are at work, for their sound.
    pub fn at_work(&self) -> impl Iterator<Item = P> + '_ {
        self.lines.iter().filter(|l| l.b.working).map(|l| l.place(0.0, l.stand))
    }
}

fn lines(g: &Game, b: &Berth) -> Vec<Line> {
    // The ship: what's there, or the usual kind of the time.
    let (class, size, at, bow) = b.ship.unwrap_or((if b.era == 2 { 5 } else { 0 }, 1.42, add(b.c, mul(b.away, b.head + 0.38)), b.along));
    // (Not one lying alongside the pier, in a narrow river.)
    let across = dot(bow, b.along).abs() > 0.7;
    let year = g.year();
    let gear = match class {
        3 => Gear::Pipes,
        5 => Gear::Gantry,
        4 => Gear::Jib(b.era.max(1) as usize, true),
        _ => Gear::Jib(b.era as usize, false),
    };
    let cart = match gear {
        Gear::Gantry => HAULER,
        Gear::Jib(_, true) => TIPPER,
        Gear::Jib(..) if year < 1920 => BARROW,
        Gear::Jib(..) if year < 1955 => TRUCK,
        _ => FORKLIFT,
    };
    let man = match year {
        ..1915 => 2,
        1915..1945 => 6,
        1945..1970 => 10,
        1970..2000 => 14,
        _ => 18,
    };
    let rel = |q: P| {
        let d = sub(q, b.c);
        [dot(d, b.along), dot(d, b.away)]
    };
    let mut out = Vec::new();
    for (i, &x) in b.piers.iter().enumerate() {
        let stand = b.head - 0.17;
        // The hatch nearest this pier's head, in the berth's own terms.
        let hatch = hatches(class)
            .iter()
            .map(|h| {
                let q = rel(add(at, add(mul(bow, h[0] * size), mul(left(bow), h[1] * size))));
                [q[0], q[1], crate::terrain::WATER_Y + 0.06 + h[2] * size]
            })
            .min_by(|p, q| (p[0] - x).abs().total_cmp(&(q[0] - x).abs()))
            .unwrap();
        let hatch = if gear == Gear::Gantry { [x, hatch[1], hatch[2]] } else { hatch };
        let reach = if gear == Gear::Gantry { 0.42 } else { (hatch[0] - x).hypot(hatch[1] - stand) };
        let stop = stand - reach;
        // The carts' round: straight in to the shed's door, about, and out
        // again on the other side, round the end and up to the crane.
        let (e, turn) = match cart {
            BARROW => (0.085, 0.10),
            TRUCK | FORKLIFT => (0.115, 0.14),
            _ => (0.145, 0.20),
        };
        let d = 0.055;
        let (door, inside) = (b.door, b.door - 0.34);
        let round = vec![[x, stop], [x, stop - 0.12], [x - e, stop - 0.32], [x - e, b.edge - 0.25], [x - d, door + 0.12], [x - d, inside], [x + d, inside], [x + d, door + 0.12], [x + e, b.edge - 0.25], [x + e, stop + turn - 0.05], [x + 0.6 * e, stop + turn], [x, stop + turn - 0.05]];
        let legs: Vec<f32> = (0..round.len()).map(|k| dist(round[k], round[(k + 1) % round.len()])).collect();
        let len: f32 = legs.iter().sum();
        let upto = |k: usize| legs[..k].iter().sum::<f32>();
        let shed = (upto(5) - 0.15, upto(7) - (0.12 + door - inside) + 0.15);
        let pace = match cart {
            BARROW => 0.062,
            TRUCK => 0.13,
            FORKLIFT => 0.15,
            _ => 0.20,
        };
        let seed = (b.c[0].to_bits() as usize).wrapping_mul(0x9E37_79B9) ^ (b.c[1].to_bits() as usize) ^ (i * 7919);
        out.push(Line {
            b: Berth { working: b.working && across && b.ship.is_some(), ..b.clone() },
            gear,
            x,
            stand,
            stop,
            hatch,
            round,
            len,
            shed,
            carts: ((len / (pace * CYCLE) + STAY.1 - STAY.0).ceil() as usize).max(1),
            cart,
            loads: i == 1,
            man,
            seed,
        });
    }
    // (On level ground the quay's as high as its middle.)
    debug_assert!(b.deck.is_finite() && ground_y(&g.map, b.c[0], b.c[1]).is_finite());
    out
}

/// When in the crane's cycle a cart stands under it.
const STAY: (f32, f32) = (0.40, 0.72);
/// When the load's taken up from the ship, and let go on the cart.
const HELD: (f32, f32) = (0.13, 0.65);

fn through(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// How far the hook is swung from the ship (0) to the pier (1), and how
/// far it's let down, at a point of the cycle (unloading).
fn swing(w: f32) -> (f32, f32) {
    let over = ease(through(w, 0.30, 0.50)) - ease(through(w, 0.76, 1.0));
    let down = match w {
        w if w < 0.30 => ease(through(w, 0.0, 0.10)) - ease(through(w, 0.16, 0.30)),
        _ => ease(through(w, 0.50, 0.62)) - ease(through(w, 0.68, 0.76)),
    };
    (over, down)
}

/// How much of a trip is behind it after so much of its time: slow away
/// and slow to stop (over `a` of it at each end).
fn trip(t: f32, a: f32) -> f32 {
    let v = 1.0 / (1.0 - a);
    match t {
        t if t < a => 0.5 * v * t * t / a,
        t if t > 1.0 - a => 1.0 - 0.5 * v * (1.0 - t) * (1.0 - t) / a,
        t => v * (t - 0.5 * a),
    }
}

impl Line {
    /// `x` along from the pier's middle and `z` out from the berth's.
    fn place(&self, x: f32, z: f32) -> P {
        add(self.b.c, add(mul(self.b.along, self.x + x), mul(self.b.away, z)))
    }
    /// How high the floor is, `z` out.
    fn floor(&self, z: f32) -> f32 {
        let b = &self.b;
        // (The setts of `GROUNDS_QUAY`, where the water's further off.)
        let quay = if b.wall > b.edge + 0.05 { b.pier - 0.022 } else { b.deck };
        let t = through(z, b.edge - 0.03, b.edge + 0.03);
        let on = b.deck + (quay - b.deck) * t;
        on + (b.pier - on) * through(z, b.wall - 0.03, b.wall + 0.03)
    }
    /// `s` along the carts' round: where (along the berth, out), and
    /// heading which way, its corners rounded.
    fn on_round(&self, s: f32) -> (P, P) {
        let n = self.round.len();
        let at = |s: f32| {
            let mut s = s.rem_euclid(self.len);
            for k in 0..n {
                let (a, b) = (self.round[k], self.round[(k + 1) % n]);
                let l = dist(a, b);
                if s <= l || k + 1 == n {
                    return lerp(a, b, (s / l).min(1.0));
                }
                s -= l;
            }
            self.round[0]
        };
        const R: f32 = 0.05;
        let (a, m, b) = (at(s - R), at(s), at(s + R));
        (mul(add(add(a, b), mul(m, 2.0)), 0.25), norm(sub(b, a)))
    }
    /// What the crane lifts in its cycle numbered `k`.
    fn cargo(&self, k: i64) -> u8 {
        let r = hash01(self.seed.wrapping_add(k as usize), 80);
        match self.gear {
            Gear::Gantry => BOX,
            Gear::Jib(_, true) => HEAP,
            Gear::Jib(0, _) => [CRATES, SACKS, BARRELS][(r * 2.999) as usize],
            _ => [PALLET, PALLET, CRATES][(r * 2.999) as usize],
        }
    }
    /// A container's colour.
    fn colour(&self, k: i64) -> [f32; 4] {
        const C: [[f32; 4]; 6] = [[0.74, 0.22, 0.18, 1.0], [0.16, 0.50, 0.54, 1.0], [0.20, 0.36, 0.64, 1.0], [0.84, 0.62, 0.18, 1.0], [0.24, 0.52, 0.30, 1.0], [0.82, 0.80, 0.76, 1.0]];
        C[(hash01(self.seed.wrapping_add(k as usize), 81) * 5.999) as usize]
    }
}

struct Wharf<'a> {
    l: &'a Line,
    out: &'a mut Vec<Instance>,
}

impl Wharf<'_> {
    /// Something at `x` from the pier's middle, `z` out, at height `y`,
    /// facing `d` (along the shore, out).
    fn put(&mut self, model: Model, [x, y, z]: [f32; 3], d: P) -> &mut Instance {
        let p = self.l.place(x, z);
        let f = add(mul(self.l.b.along, d[0]), mul(self.l.b.away, d[1]));
        self.out.push(Instance::new(model, [p[0], y, p[1]], f[0].atan2(f[1])));
        self.out.last_mut().unwrap()
    }
    /// A stick from one point to another.
    fn stick(&mut self, kind: u8, a: [f32; 3], b: [f32; 3], thick: f32) {
        let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let run = dx.hypot(dz);
        if dy.abs() > 3.0 * run {
            // (Hanging: a stick stands on its foot.)
            let (lo, h) = (a[1].min(b[1]), dy.abs());
            self.put(Model::Site(kind), [0.5 * (a[0] + b[0]), lo, 0.5 * (a[2] + b[2])], [0.0, 1.0]).scale = [thick, h, thick];
            return;
        }
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]) - 0.5 * thick, 0.5 * (a[2] + b[2])];
        let i = self.put(Model::Site(kind), mid, [dx, dz]);
        i.scale = [thick, thick, run.hypot(dy)];
        i.pitch = dy.atan2(run);
    }

    fn draw(&mut self, time: f32) {
        let l = self.l;
        let n = time / CYCLE + hash01(l.seed, 82);
        let (k, u) = (n.floor() as i64, n - n.floor());
        // (Loading is unloading backwards; idle, it stands over the pier.)
        let w = if !l.b.working { 0.755 } else if l.loads { 1.0 - u } else { u };
        let held = l.b.working && w > HELD.0 && w < HELD.1;
        match l.gear {
            Gear::Jib(era, grab) => self.jib(era, grab, w, held.then(|| l.cargo(k)), time),
            Gear::Gantry => self.gantry(w, held.then_some(k)),
            Gear::Pipes => self.pipes(time),
        }
        if !l.b.working {
            return;
        }
        if l.gear != Gear::Pipes {
            for j in 0..l.carts {
                self.cart(n, j);
            }
            // The open hatch, and a hand on deck beside it.
            let [hx, hz, hy] = l.hatch;
            if matches!(l.b.ship, Some((0 | 2 | 4, ..))) {
                self.put(Model::Dock(HOLD), [hx - l.x, hy - 0.002, hz], [1.0, 0.0]).scale = [1.15, 1.0, 1.15];
            }
            if !matches!(l.gear, Gear::Gantry) {
                let near = through(w, 0.02, 0.06) > 0.5 && w < 0.22;
                let side = if hx > l.x { 1.0 } else { -1.0 };
                self.put(Model::Player(l.man, if near { REACH } else { STAND }), [hx - l.x + 0.15 * side, hy - 0.055, hz - 0.12], [-0.6 * side, 0.6]);
                // Another on the pier, to steady the load down.
                let near = (0.52..0.74).contains(&w);
                self.put(Model::Player(l.man, if near { READY } else { STAND }), [-0.75 * l.b.piers[1].min(0.13), l.floor(l.stop), l.stop + 0.085], [0.7, -0.6]);
            }
        }
    }

    /// A crane that swings, at a point of its cycle, and what it holds.
    fn jib(&mut self, era: usize, grab: bool, w: f32, load: Option<u8>, time: f32) {
        let l = self.l;
        let (over, down) = swing(w);
        let base = l.floor(l.stand);
        let top = base + PORTAL_H[era];
        self.put(Model::Dock(PORTAL + era as u8), [0.0, base, l.stand], [0.0, 1.0]);
        // From the hatch round to the pier, by the side the hatch is on.
        let (hx, hz) = (l.hatch[0] - l.x, l.hatch[1] - l.stand);
        let reach = hx.hypot(hz);
        let from = hx.atan2(hz);
        let to = PI * if from.abs() > 0.03 { from.signum() } else { -l.x.signum() };
        let a = from + (to - from) * over;
        let d = [a.sin(), a.cos()];
        self.put(Model::Dock(HOUSE + era as u8), [0.0, top, l.stand], d);
        let tip = base + [0.62, 0.82, 0.86][era];
        let heel = top + HEEL.0;
        let at = |r: f32, y: f32| [d[0] * r, y, l.stand + d[1] * r];
        self.put(Model::Dock(JIB + era as u8), at(HEEL.1, heel), d).scale = [1.0, tip - heel, reach - HEEL.1];
        let peak = if era == 0 { at(0.0, top + 0.17) } else { at(-0.05, top + 0.24) };
        self.stick(CABLE, peak, at(reach, tip), 0.003);
        // The hook: up near the jib's head, down in the hold or on a cart.
        let low = if over < 0.5 { l.hatch[2] + 0.055 } else { l.floor(l.stop) + bed(l.cart) + if grab { 0.155 } else { load.map_or(0.11, load_height) } };
        let high = tip - 0.07;
        let y = high + (low - high) * down;
        self.stick(CABLE, at(reach, tip), at(reach, y), 0.0028);
        if grab {
            self.put(Model::Dock(if load.is_some() { GRAB } else { GRAB_OPEN }), at(reach, y), d);
        } else {
            self.put(Model::Dock(HOOK), at(reach, y + 0.012), d);
            if let Some(c) = load {
                self.put(Model::Dock(c), at(reach, y), d);
            }
        }
        if era == 0 && l.b.working {
            // Steam up.
            for q in 0..4 {
                let ph = (time * 0.35 + q as f32 * 0.25).fract();
                let mut p = at(-0.088, top + 0.18 + 0.20 * ph);
                p[0] += 0.10 * ph;
                let i = self.put(Model::Smoke, p, [0.0, 1.0]);
                i.scale = [0.16 + 0.34 * ph; 3];
                i.tint = [0.62, 0.61, 0.60, 0.5 * (1.0 - ph) * (ph * 10.0).min(1.0)];
            }
        }
    }

    /// The container crane, and the container it holds (its cycle's
    /// number).
    fn gantry(&mut self, w: f32, held: Option<i64>) {
        let l = self.l;
        let (over, down) = swing(w);
        let base = l.floor(l.stand);
        self.put(Model::Dock(GANTRY), [0.0, base, l.stand], [0.0, 1.0]);
        let boom = base + BOOM.0;
        let z = l.hatch[1] + (l.stop - l.hatch[1]) * over;
        self.put(Model::Dock(TROLLEY), [0.0, boom, z], [0.0, 1.0]);
        // The containers lie along the ship, and along the pier.
        let turn = 0.5 * PI * over;
        let d = [turn.cos(), -turn.sin()];
        let low = if over < 0.5 { l.hatch[2] + 0.030 } else { l.floor(l.stop) + bed(HAULER) + load_height(BOX) };
        let high = boom - 0.085;
        let y = high + (low - high) * down;
        for s in [-1.0f32, 1.0] {
            let q = [d[0] * 0.03 * s, 0.0, z + d[1] * 0.03 * s];
            self.stick(CABLE, [q[0], boom - 0.02, q[2]], [q[0], y - 0.01, q[2]], 0.0026);
        }
        self.put(Model::Dock(SPREADER), [0.0, y, z], d);
        if let Some(k) = held {
            self.put(Model::Dock(BOX), [0.0, y, z], d).tint = l.colour(k);
        }
    }

    /// Oil ashore through pipes: the arm over to the ship's manifold, and
    /// the line along the pier.
    fn pipes(&mut self, time: f32) {
        let l = self.l;
        let base = l.floor(l.stand);
        let side = -l.x.signum();
        let z = l.b.head - 0.10;
        let foot = [0.12 * side, base, z];
        self.put(Model::Dock(RISER), foot, [0.0, 1.0]);
        // (It gives as the ship moves.)
        let bob = 0.006 * (time * 0.7 + l.x).sin();
        let end = [l.hatch[0] - l.x - 0.06 * side, l.hatch[2] + 0.02 + bob, l.hatch[1] - 0.10];
        let top = [foot[0], base + 0.335, z];
        let elbow = [0.55 * (top[0] + end[0]), base + 0.56 + 1.5 * bob, 0.5 * (top[2] + end[2])];
        if l.b.working {
            self.stick(TUBE, top, elbow, 0.020);
            self.stick(TUBE, elbow, end, 0.018);
        } else {
            self.stick(TUBE, top, [top[0], base + 0.62, z], 0.020);
        }
        for x in [0.10, 0.135] {
            self.stick(TUBE, [x * side, base + 0.03, z], [x * side, base + 0.03, l.b.wall + 0.02], 0.018);
        }
        if l.b.working {
            for (j, (x, z)) in [(-0.02, l.b.head - 0.16), (-0.08, l.b.head - 0.6)].into_iter().enumerate() {
                let turn = 0.5 * (time * 0.21 + j as f32 * 2.0).sin();
                self.put(Model::Player(l.man, if j == 0 { READY } else { STAND }), [x * side, base, z], [side, turn]);
            }
        }
    }

    /// Cart `j` on its round, `n` cycles of the crane in.
    fn cart(&mut self, n: f32, j: usize) {
        let l = self.l;
        let all = l.carts as f32;
        // Since its own turn at the crane began, in cycles; it stands there
        // for a part of the first.
        let p = (n + j as f32).rem_euclid(all);
        let mine = n.floor() as i64 - p.floor() as i64;
        let (s0, s1) = if l.loads { (1.0 - STAY.1, 1.0 - STAY.0) } else { STAY };
        let trips = all - (s1 - s0);
        let gone = (p - s1).rem_euclid(all);
        let away = gone < trips;
        let s = if away { l.len * trip(gone / trips, (0.10 / trips).min(0.3)) } else { 0.0 };
        // Its load: put on or taken off by the crane, and in the shed.
        let cargo = if away {
            let last = if p >= s1 { mine } else { mine - l.carts as i64 };
            match l.loads {
                false => (s < l.shed.0).then_some(last),
                true => (s > l.shed.1).then_some(last + l.carts as i64),
            }
        } else if l.loads {
            (p < 1.0 - HELD.1).then_some(mine)
        } else {
            (p >= HELD.1).then_some(mine)
        };
        if away && s > l.shed.0 && s < l.shed.1 {
            return;
        }
        let (q, d) = l.on_round(s);
        let at = [q[0] - l.x, l.floor(q[1]), q[1]];
        self.put(Model::Dock(l.cart), at, d);
        // (Forward of its middle, by the model.)
        let ahead = |r: f32, side: f32, y: f32| [at[0] + d[0] * r + d[1] * side, at[1] + y, at[2] + d[1] * r - d[0] * side];
        if let Some(k) = cargo {
            let c = l.cargo(k);
            let (r, y) = match l.cart {
                BARROW => (0.004, bed(BARROW)),
                TRUCK => (0.004, bed(TRUCK)),
                FORKLIFT => (0.045, bed(FORKLIFT)),
                _ => (0.0, bed(l.cart)),
            };
            if c == HEAP {
                self.put(Model::Dock(HEAP), ahead(0.0, 0.0, 0.0), d);
            } else {
                let i = self.put(Model::Dock(c), ahead(r, 0.0, y + load_height(c)), d);
                if c == BOX {
                    i.tint = l.colour(k);
                }
            }
        }
        match l.cart {
            BARROW => {
                let model = if away {
                    let f = ((s / ped_cycle(l.man)).rem_euclid(1.0) * PED_FRAMES as f32) as u8 % PED_FRAMES;
                    Model::Pedestrian(l.man * PED_FRAMES + f)
                } else {
                    Model::Player(l.man, STAND)
                };
                self.put(model, ahead(-0.092, 0.0, 0.0), d);
            }
            TRUCK => {
                self.put(Model::Player(l.man, STAND), ahead(-0.088, 0.0, 0.036), d);
            }
            FORKLIFT => {
                self.put(Model::Player(l.man, SIT), ahead(-0.065, 0.0, 0.024), d);
            }
            _ => {}
        }
    }
}

/// How high what's on a cart stands.
fn bed(cart: u8) -> f32 {
    match cart {
        BARROW => 0.034,
        TRUCK => 0.040,
        FORKLIFT => 0.035,
        HAULER => 0.040,
        _ => 0.046,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use era_world::services::Service;

    /// A port on a broad bay, fully staffed, in a year.
    fn port(year: i32) -> Game {
        let mut g = Game::flat(42, [96.0, 96.0]);
        g.money = 1e6;
        g.year_set(year);
        let h = &mut g.map.ground.height;
        for j in 0..h.ny {
            for i in 0..h.nx {
                if j as f32 * h.step >= 52.0 {
                    h.set(i, j, -1.4);
                }
            }
        }
        assert_eq!(g.build_way(&straight([20.0, 49.0], [76.0, 49.0]), era_world::net::Way::Street, false).problem, None);
        g.build_service(Service::Port, [48.0, 50.6]).expect("a port on the waterfront");
        for s in &mut g.services {
            s.staff = s.staff_needed();
        }
        g
    }

    fn at(g: &Game, docks: &mut Docks, t: f32) -> Vec<Instance> {
        let mut out = Vec::new();
        docks.draw(g, g.year() as u64, t, |_| false, |_| true, &mut out);
        out
    }

    #[test]
    fn cranes_work_the_ships_at_a_staffed_port_and_stand_idle_at_an_empty_one() {
        // Kyle: "Docks should show crane activity/loading unloading."
        for year in [1890, 1915, 1930, 1955, 1975, 2010] {
            let mut g = port(year);
            let mut docks = Docks::default();
            // Something is lifted, and carts come and go, at both piers.
            let loads = |v: &[Instance]| v.iter().filter(|i| matches!(i.model, Model::Dock(CRATES..=GRAB | BOX | HEAP))).count();
            let (mut most, mut least) = (0, usize::MAX);
            for q in 0..60 {
                let v = at(&g, &mut docks, 100.0 + q as f32 * 0.5);
                (most, least) = (most.max(loads(&v)), least.min(loads(&v)));
            }
            let tanker = docks.lines.iter().all(|l| l.gear == Gear::Pipes);
            assert!(docks.lines.len() == 2 && (tanker || (least > 0 && most > 2)), "{year}: {least}..{most} loads");
            assert_eq!(docks.at_work().count(), 2);
            // Nobody at work: the cranes stand still, with nobody about.
            for s in &mut g.services {
                s.staff = 0;
            }
            let mut docks = Docks::default();
            let (a, b) = (at(&g, &mut docks, 100.0), at(&g, &mut docks, 103.0));
            assert!(a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.pos == b.pos && a.yaw == b.yaw), "{year}: idle cranes move");
            assert!(!a.iter().any(|i| matches!(i.model, Model::Player(..) | Model::Pedestrian(_))));
        }
    }

    #[test]
    fn cargo_never_jumps_and_a_cart_is_there_for_every_load() {
        for year in [1890, 1930, 1955, 1975] {
            let g = port(year);
            let mut docks = Docks::default();
            at(&g, &mut docks, 0.0);
            for l in docks.lines.iter().filter(|l| l.gear != Gear::Pipes) {
                let draw = |t: f32| {
                    let mut out = Vec::new();
                    Wharf { l, out: &mut out }.draw(t);
                    out
                };
                let n0 = hash01(l.seed, 82);
                for k in 1..4 {
                    // As the crane lets go (or takes up) at the pier.
                    let w = if l.loads { 1.0 - HELD.1 } else { HELD.1 };
                    let t = (k as f32 + w - n0) * CYCLE;
                    let near = |v: &[Instance]| {
                        let stop = l.place(0.0, l.stop);
                        v.iter().filter(|i| matches!(i.model, Model::Dock(CRATES..=PALLET | BOX | HEAP)) && dist([i.pos[0], i.pos[2]], stop) < 0.08).map(|i| i.pos).collect::<Vec<_>>()
                    };
                    let (a, b) = (near(&draw(t - 0.02)), near(&draw(t + 0.02)));
                    if l.gear == Gear::Jib(l.b.era.max(1) as usize, true) {
                        continue; // (Ore's in the grab, or in the truck.)
                    }
                    assert!(a.len() == 1 && b.len() == 1, "{year}: {} loads at the stop, then {}", a.len(), b.len());
                    let moved = (0..3).map(|q| (a[0][q] - b[0][q]).powi(2)).sum::<f32>().sqrt();
                    assert!(moved < 0.06, "{year}: the load jumps {moved}");
                }
                // The carts go smoothly.
                let (mut was, mut t) = (draw(20.0), 20.0);
                for _ in 0..1800 {
                    t += 1.0 / 60.0;
                    let now = draw(t);
                    // (But for one just out of the shed's door.)
                    for a in now.iter().filter(|a| a.model == Model::Dock(l.cart)) {
                        let near = was.iter().filter(|b| b.model == a.model).map(|b| (a.pos[0] - b.pos[0]).hypot(a.pos[2] - b.pos[2])).fold(f32::MAX, f32::min);
                        let out = dot(sub([a.pos[0], a.pos[2]], l.b.c), l.b.away) < l.b.door;
                        assert!(near < 0.02 || out, "{year}: a cart jumps {near}");
                    }
                    was = now;
                }
            }
        }
    }
}
