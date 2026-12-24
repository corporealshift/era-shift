//! The parks in use (Kyle: "Parks should get played in / show activity"):
//! people strolling the paths and sitting on the benches, children on the
//! swings and the slide, ball games, picnics, kites and dogs on the lawn,
//! rowing boats and ducks on a pond and skaters when it freezes, bathers
//! at the pool, a band on the bandstand. Who's there goes by the hour, the
//! season and the weather. All of it is worked out from the time alone, so
//! nothing is kept from frame to frame but what there is to do in each
//! park (`Scene`), made again when the town changes.

use crate::bigparks;
use crate::freeworld::ground_y;
use crate::models::play::*;
use crate::models::site::CABLE;
use crate::models::{ped_cycle, ped_runs, ped_small, ALL_LOOKS, HOME_SIDE, KID_LOOKS, PED_FRAMES, PIECE_BANDSTAND, PIECE_BLEACHERS, PIECE_PLAYGROUND, PIECE_PLAYGROUND_LATER, PROP_BENCH, VISITORS};
use crate::scene::Instance;
use crate::terrain::hash01;
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use era_world::parks::{Layout, LOOP, MAIN};
use era_world::services::{Service, Site};
use std::f32::consts::{PI, TAU};

/// The hour (0..24), the month with a fraction (0: January), how much snow
/// lies, and how hard it rains or snows (0..1).
#[derive(Clone, Copy, Debug)]
pub struct Day {
    pub hour: f32,
    pub month: f32,
    pub snow: f32,
    pub falling: f32,
}

impl Day {
    /// How warm it is out, 0 in January to 1 in July.
    fn warmth(&self) -> f32 {
        0.5 - 0.5 * ((self.month - 0.3) / 12.0 * TAU).cos()
    }
    /// What share of those who'd ever be in a park are there now.
    pub fn crowd(&self) -> f32 {
        const H: [(f32, f32); 8] = [(0.0, 0.0), (6.0, 0.0), (9.0, 0.6), (11.0, 1.0), (17.5, 1.0), (20.0, 0.45), (22.0, 0.0), (24.0, 0.0)];
        let h = self.hour.rem_euclid(24.0);
        let by_hour = H.windows(2).find(|w| h <= w[1].0).map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (h - w[0].0) / (w[1].0 - w[0].0));
        by_hour * (0.35 + 0.65 * self.warmth()) * (1.0 - 0.92 * self.falling.clamp(0.0, 1.0))
    }
    /// Whether ponds are frozen over (the surface shader's ice).
    fn ice(&self) -> bool {
        self.snow > 0.85
    }
}

/// When there's something doing: whenever people are out, when it's fit
/// to sit about on the grass or play ball, when it's hot enough to swim,
/// while snow lies, on the ice or on open water; under the lights as well
/// as by day.
#[derive(Clone, Copy, PartialEq, Debug)]
enum When {
    Out,
    Fine,
    Hot,
    Snow,
    Ice,
    Water,
    Boating,
    Lit,
}

impl When {
    /// How likely each thing is now.
    fn share(self, d: &Day) -> f32 {
        let (crowd, w) = (d.crowd(), d.warmth());
        let dry = (1.0 - 1.5 * d.falling).max(0.0);
        match self {
            When::Out => crowd,
            When::Fine if w > 0.32 && d.snow < 0.1 => crowd * dry,
            When::Hot if w > 0.72 => crowd * dry,
            When::Snow if d.snow > 0.5 => 1.6 * crowd,
            When::Ice if d.ice() => 2.2 * crowd,
            When::Water if !d.ice() => 1.0,
            When::Boating if w > 0.32 => crowd * dry,
            When::Lit if w > 0.32 && d.snow < 0.1 => dry * if (18.0..22.5).contains(&d.hour) { 1.0 } else { crowd },
            _ => 0.0,
        }
    }
}

/// A piece of ground to put things on: from its own (x, z) to the world.
#[derive(Clone, Copy)]
struct Frame {
    o: P,
    ax: P,
    az: P,
    k: f32,
}

impl Frame {
    /// About `o`, turned as an instance is, `k` times the size.
    fn turned(o: P, yaw: f32, k: f32) -> Frame {
        let (s, c) = yaw.sin_cos();
        Frame { o, ax: [c, -s], az: [s, c], k }
    }
    fn of(l: &Layout) -> Frame {
        Frame { o: l.o, ax: l.along, az: l.back, k: 1.0 }
    }
    fn at(&self, q: P) -> P {
        add(self.o, add(mul(self.ax, self.k * q[0]), mul(self.az, self.k * q[1])))
    }
    fn dir(&self, d: P) -> P {
        add(mul(self.ax, d[0]), mul(self.az, d[1]))
    }
    fn yaw(&self, d: P) -> f32 {
        let f = self.dir(d);
        f[0].atan2(f[1])
    }
}

/// Something going on in a park.
enum What {
    /// Someone keeping their place: a pose, how high over the ground.
    Still { q: P, y: f32, d: P, look: u8, pose: u8 },
    /// Along a way and back (or round and round), perhaps with somebody or
    /// a dog; how far to the right of its middle.
    Stroll { way: Vec<P>, round: bool, look: u8, with: Option<u8>, dog: bool, right: f32, pace: f32 },
    /// Two throwing something to and fro.
    Catch { a: P, b: P, looks: [u8; 2], toy: u8 },
    Kite { q: P, look: u8 },
    Picnic { q: P, looks: [u8; 3], n: usize },
    /// Children running about after one another.
    Chase { c: P, r: f32, looks: Vec<u8> },
    /// Swings: their pivots at height h; who's on them.
    Swings { at: [P; 3], h: f32, looks: [u8; 3] },
    Slide { looks: [u8; 2] },
    Roundabout { c: P, r: f32, y: f32, looks: [u8; 3] },
    /// On a pond, round `ring`, its water at `y`: a string of ducks, a
    /// rowing boat, or skaters on the ice.
    Ducks { ring: Vec<P>, y: f32, n: usize },
    Boat { ring: Vec<P>, y: f32, looks: [u8; 2] },
    Skaters { ring: Vec<P>, y: f32, looks: Vec<u8> },
    /// A game of baseball.
    Nine { home: P, f1: P, f3: P, base: f32, fence: f32, sides: [u8; 2] },
    /// A game after a ball about a pitch; `hoops`: basketball.
    Kickabout { half: P, sides: [u8; 2], n: usize, hoops: bool },
    Tennis { x0: f32, x1: f32, looks: [u8; 2] },
    Swim { lo: P, hi: P, y: f32, looks: Vec<u8> },
    Dive { board: P, d: P, y: f32, look: u8 },
    /// To and fro between two quarter pipes.
    Pipe { z: f32, look: u8 },
    /// A band on a stand `y` high, and those listening.
    Band { y: f32, r: f32, looks: [u8; 4], crowd: Vec<u8> },
    Pigeons { c: P, r: f32, n: usize },
    Snowman { q: P, d: P },
}

struct Scene {
    /// It's on while this is less than its time's share (`When::share`).
    rank: f32,
    when: When,
    f: Frame,
    /// How high its floor is over the ground.
    dy: f32,
    seed: usize,
    what: What,
}

/// A park, and what's to be done in it.
struct Ground {
    at: P,
    reach: f32,
    scenes: Vec<Scene>,
}

/// The parks' life, as of a state of the town.
#[derive(Default)]
pub struct Play {
    made: Option<u64>,
    parks: Vec<Ground>,
    /// What there was to hear since the last call, and where.
    pub heard: Vec<(P, Heard)>,
    was: f32,
}

/// A sound from a game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Heard {
    Bat,
    Mitt,
    Racket,
    Kick,
    Bounce,
    Splash,
}

impl Play {
    /// Everyone in the parks near the camera (within `near.1` of
    /// `near.0`) at a time, in seconds. `ver`: a number that changes
    /// whenever the town does.
    pub fn draw(&mut self, g: &Game, ver: u64, time: f32, day: &Day, near: (P, f32), out: &mut Vec<Instance>) {
        if self.made != Some(ver) {
            self.made = Some(ver);
            self.parks = parks(g);
        }
        // (Nothing's heard of a stretch of time skipped.)
        let since = if (0.0..0.4).contains(&(time - self.was)) { time - self.was } else { 0.0 };
        self.was = time;
        self.heard.clear();
        let heard = &mut self.heard;
        for p in self.parks.iter().filter(|p| dist(p.at, near.0) < near.1 + p.reach) {
            for s in &p.scenes {
                let on = s.rank < s.when.share(day);
                if on || matches!(s.what, What::Swings { .. }) {
                    Stage { g, s, time, since, heard, out }.play(on);
                }
            }
        }
    }
}

/// Who's about in a year: people as the streets have them, children, and
/// those (by a number) fit to sit still.
struct Folk(u8);

impl Folk {
    fn of(year: i32) -> Folk {
        Folk(match year {
            ..1915 => 0,
            1915..1945 => 1,
            1945..1970 => 2,
            1970..2000 => 3,
            _ => 4,
        })
    }
    fn adult(&self, k: usize) -> u8 {
        // (Not the runners, nor the boy.)
        let look = 4 * self.0 + (hash01(k, 71) * 4.0) as u8 % 4;
        if ped_runs(look) || ped_small(look) { look - 1 } else { look }
    }
    fn kid(&self, k: usize) -> u8 {
        KID_LOOKS + 2 * self.0 + (hash01(k, 72) * 2.0) as u8 % 2
    }
    fn any(&self, k: usize) -> u8 {
        if hash01(k, 73) < 0.4 { self.kid(k) } else { self.adult(k) }
    }
}

/// What there is to do in every park.
fn parks(g: &Game) -> Vec<Ground> {
    let mut out: Vec<Ground> = Vec::new();
    for s in &g.services {
        let c = s.centre();
        if era_world::parks::is_area(s.kind) {
            let reach = dist(c, s.corners[0]);
            out.push(Ground { at: c, reach, scenes: area_scenes(g, s) });
        } else if s.kind == Service::Park {
            let mut b = Book::new(g, Frame::turned(c, s.yaw(), 1.0), c, 0.0);
            plot_scenes(&mut b, crate::models::park_look(s.tech), 0);
            out.push(Ground { at: c, reach: 0.7, scenes: b.scenes });
        }
    }
    let layouts = crate::freetown::park_layouts(g);
    for (k, p) in g.plots.iter().enumerate() {
        for (look, var, at) in crate::freetown::park_pieces(k, p, &layouts) {
            let mut b = Book::new(g, Frame::turned(at, p.yaw(), 1.0), at, 0.0);
            plot_scenes(&mut b, look, var);
            out.push(Ground { at, reach: 0.7, scenes: b.scenes });
        }
    }
    out
}

/// Scenes being written down.
struct Book {
    f: Frame,
    dy: f32,
    seed: usize,
    folk: Folk,
    scenes: Vec<Scene>,
}

impl Book {
    fn new(g: &Game, f: Frame, at: P, dy: f32) -> Book {
        let seed = (at[0].to_bits() as usize).wrapping_mul(0x9E37_79B9) ^ at[1].to_bits() as usize;
        Book { f, dy, seed, folk: Folk::of(g.year()), scenes: Vec::new() }
    }
    /// A number of its own for the next scene.
    fn next(&self) -> usize {
        self.seed.wrapping_add(self.scenes.len().wrapping_mul(7919))
    }
    /// A scene; `often`: over 1, it's on when little else is.
    fn add(&mut self, when: When, often: f32, what: What) {
        let seed = self.next();
        self.scenes.push(Scene { rank: hash01(seed, 70) / often, when, f: self.f, dy: self.dy, seed, what });
    }
    /// Somebody on a bench at q, facing d.
    fn bench(&mut self, q: P, d: P) {
        let s = self.next();
        let side = [d[1], -d[0]];
        let x = 0.024 * if hash01(s, 1) < 0.5 { -1.0 } else { 1.0 };
        let look = self.folk.adult(s);
        self.add(When::Out, 0.9, What::Still { q: add(q, mul(side, x / self.f.k)), y: 0.0, d, look, pose: SIT });
        let s = self.next();
        let look = self.folk.any(s);
        self.add(When::Out, 0.5, What::Still { q: add(q, mul(side, -x / self.f.k)), y: if ped_small(look) { 0.26 * SEAT } else { 0.0 }, d, look, pose: SIT });
    }
    /// Someone walking a way, some with company or a dog.
    fn stroll(&mut self, way: Vec<P>, round: bool, right: f32) {
        let s = self.next();
        let runs = hash01(s, 2) < if round { 0.6 } else { 0.12 } && self.folk.0 >= 3;
        let (look, with, dog) = if runs {
            (if self.folk.0 == 3 { 15 } else { 19 }, None, false)
        } else {
            let who = hash01(s, 3);
            (self.folk.adult(s), (who < 0.4).then(|| self.folk.adult(s + 5)), who > 0.72)
        };
        self.add(When::Out, 1.0, What::Stroll { way, round, look, with, dog, right, pace: if runs { 1.9 } else { 1.0 } });
    }
    /// Swings, a slide, and a sandbox and roundabout, or a later climbing
    /// frame: as `models::parks` draws them.
    fn playground(&mut self, later: bool) {
        let s = self.next();
        let kid = |b: &Book, j: usize| b.folk.kid(s + j);
        let looks = [kid(self, 1), kid(self, 2), kid(self, 3)];
        self.add(When::Out, 1.8, What::Swings { at: [[-0.06, -0.16], [0.0, -0.16], [0.06, -0.16]], h: 0.13, looks });
        let looks = [kid(self, 4), kid(self, 5)];
        self.add(When::Out, 2.2, What::Slide { looks });
        if later {
            for (j, q, d) in [(6, [-0.2, 0.235], [0.0, -1.0]), (7, [-0.275, 0.14], [1.0, 0.0])] {
                let look = kid(self, j);
                self.add(When::Out, 1.5, What::Still { q, y: 0.0, d, look, pose: REACH });
            }
        } else {
            for (j, q, d) in [(6, [-0.23, 0.13], [0.7, 0.7]), (7, [-0.15, 0.21], [-0.7, -0.7])] {
                let look = kid(self, j);
                self.add(When::Fine, 1.4, What::Still { q, y: 0.027, d, look, pose: GROUND });
            }
            let looks = [kid(self, 8), kid(self, 9), kid(self, 10)];
            self.add(When::Out, 1.8, What::Roundabout { c: [0.08, 0.36], r: 0.040, y: 0.028, looks });
        }
        let look = self.folk.adult(s + 11);
        self.add(When::Out, 1.6, What::Still { q: [-0.17, -0.06], y: 0.0, d: [0.6, -0.8], look, pose: STAND });
    }
    /// A band, and those who've come to hear it.
    fn band(&mut self, k: f32) {
        let s = self.next();
        let looks = [0, 1, 2, 3].map(|j| 4 * self.folk.0 + [0, 2, 2, 0][j]).map(|l| if ped_runs(l) || ped_small(l) { l - 1 } else { l });
        let n = 8 + (6.0 * hash01(s, 4)) as usize;
        let crowd = (0..n).map(|j| self.folk.any(s + 20 + j)).collect();
        self.add(When::Fine, 1.4, What::Band { y: 0.04 * k, r: 0.065 * k, looks, crowd });
    }
}

/// What's doing in a park of a look and layout (`models::parks::park`).
fn plot_scenes(b: &mut Book, look: u8, var: u8) {
    b.dy = 0.014;
    let cross = |b: &mut Book| {
        for (p, q) in [([-0.46, 0.0], [0.46, 0.0]), ([0.0, -0.46], [0.0, 0.46])] {
            // Round whatever stands in the middle.
            let (d, r) = (norm(sub(q, p)), 0.17);
            let n = left(d);
            let way = vec![p, mul(d, -r), add(mul(n, r * 0.8), mul(d, -r * 0.5)), add(mul(n, r * 0.8), mul(d, r * 0.5)), mul(d, r), q];
            b.stroll(way.clone(), false, 0.012);
            b.stroll(way, false, 0.012);
        }
    };
    let side = |b: &mut Book, z: f32| {
        for _ in 0..2 {
            b.stroll(vec![[-0.46, z], [0.46, z]], false, 0.014);
        }
    };
    let play = |b: &mut Book, c: P, r: f32| {
        let s = b.next();
        let looks = (0..3).map(|j| b.folk.kid(s + j)).collect();
        b.add(When::Out, 1.6, What::Chase { c, r, looks });
    };
    match (look, var) {
        (0, 0) => {
            cross(b);
            b.bench([0.16, 0.0], [-1.0, 0.0]);
            b.bench([-0.16, 0.0], [1.0, 0.0]);
            play(b, [0.24, 0.24], 0.09);
        }
        (0, 1) => {
            side(b, 0.38);
            b.bench([-0.2, 0.31], [0.0, 1.0]);
            b.bench([0.2, 0.31], [0.0, 1.0]);
            picnic(b, [0.12, -0.08]);
        }
        (0, _) => {
            cross(b);
            picnic(b, [0.2, 0.2]);
        }
        (1, 0) => {
            cross(b);
            b.band(1.0);
            b.bench([-0.16, 0.08], [1.0, 0.0]);
            b.bench([0.16, -0.08], [-1.0, 0.0]);
        }
        (1, 1) => {
            side(b, 0.0);
            side(b, 0.0);
            for x in [-0.24, 0.0, 0.24] {
                b.bench([x, 0.11], [0.0, -1.0]);
            }
        }
        (1, _) => cross(b),
        (2, 0) | (3, 2) => {
            let kid = KID_LOOKS + 2 * b.folk.0;
            b.add(When::Lit, 1.8, What::Nine { home: [0.0, 0.38], f1: [0.7071, -0.7071], f3: [-0.7071, -0.7071], base: 0.339, fence: 0.8, sides: [kid, kid] });
            // Some on the bleachers.
            for j in 0..4 {
                let s = b.next();
                let look = b.folk.any(s);
                let r = j % 3;
                b.add(When::Fine, 0.9, What::Still { q: [-0.445 + 0.03 * r as f32, 0.03 + 0.065 * j as f32], y: 0.02 * r as f32 - 0.014, d: [1.0, 0.0], look, pose: SIT });
            }
        }
        (2, 1) => {
            b.playground(false);
            b.bench([-0.3, 0.3], [0.0, 1.0]);
        }
        (3, 1) => {
            b.playground(true);
            b.bench([0.3, -0.3], [0.0, -1.0]);
        }
        (2, _) => {
            // The tables, two aside.
            for (x, z) in [(-0.05f32, -0.02f32), (0.07, -0.02), (-0.3, 0.32), (0.26, 0.3)] {
                for (dx, s) in [(-0.02, -1.0f32), (0.02, 1.0)] {
                    let look = b.folk.any(b.next());
                    b.add(When::Fine, 1.1, What::Still { q: [x + dx, z + 0.04 * s], y: -0.012, d: [0.0, -s], look, pose: SIT });
                }
            }
            let look = b.folk.adult(b.next());
            b.add(When::Fine, 1.4, What::Still { q: [0.29, -0.24], y: 0.0, d: [0.5, -0.8], look, pose: READY });
            play(b, [0.06, 0.24], 0.08);
        }
        (3, 0) => {
            let s = b.next();
            let looks = (0..6).map(|j| b.folk.any(s + j)).collect();
            b.add(When::Hot, 2.0, What::Swim { lo: [-0.28, -0.13], hi: [0.28, 0.24], y: 0.013, looks });
            let look = b.folk.kid(s + 9);
            b.add(When::Hot, 2.0, What::Dive { board: [0.0, -0.22], d: [0.0, 1.0], y: 0.046, look });
            let look = b.folk.adult(s + 10);
            b.add(When::Hot, 9.0, What::Still { q: [0.35, 0.04], y: 0.108 - SEAT - 0.014, d: [-1.0, 0.0], look, pose: SIT });
            for x in [-0.185, 0.055, 0.295] {
                let look = b.folk.adult(b.next());
                b.add(When::Hot, 1.6, What::Still { q: [x, 0.345], y: 0.018, d: [0.0, -1.0], look, pose: GROUND });
            }
        }
        (4, 0) => {
            for (x0, x1) in [(-0.42, -0.04), (0.04, 0.42)] {
                let s = b.next();
                let looks = [b.folk.adult(s), b.folk.adult(s + 1)];
                b.add(When::Fine, 1.6, What::Tennis { x0, x1, looks });
            }
        }
        (4, v) => {
            let e = 0.395;
            for _ in 0..3 {
                b.stroll(vec![[-e, -e], [e, -e], [e, e], [-e, e]], true, 0.0);
            }
            let sides = [b.folk.kid(3), b.folk.kid(3) ^ 1];
            if v == 1 {
                b.add(When::Fine, 1.7, What::Kickabout { half: [0.22, 0.14], sides, n: 3, hoops: true });
            } else {
                b.add(When::Fine, 1.7, What::Kickabout { half: [0.27, 0.24], sides, n: 5, hoops: false });
            }
        }
        (_, 0) => {
            for z in [-0.24, -0.16, 0.115] {
                let look = b.folk.kid(b.next());
                b.add(When::Fine, 1.4, What::Pipe { z, look });
            }
            b.bench([-0.14, 0.4], [0.0, 1.0]);
            b.bench([0.14, 0.4], [0.0, 1.0]);
        }
        (_, 1) => {
            let s = b.next();
            let looks = (0..5).map(|j| b.folk.kid(s + j)).collect();
            b.add(When::Hot, 2.0, What::Chase { c: [0.0, 0.0], r: 0.16, looks });
            let d = 0.75 * PI;
            b.bench([0.3, -0.3], [d.sin(), d.cos()]);
        }
        _ => {
            let way = vec![[-0.45, 0.12], [-0.26, 0.2], [-0.06, 0.08], [0.14, -0.06], [0.32, -0.02], [0.45, -0.12]];
            for _ in 0..3 {
                b.stroll(way.clone(), false, 0.01);
            }
            // Somebody at the raised beds.
            for x in [-0.3, 0.06] {
                let look = b.folk.adult(b.next());
                b.add(When::Fine, 1.3, What::Still { q: [x, 0.275], y: 0.0, d: [0.0, 1.0], look, pose: READY });
            }
        }
    }
    // A snowman on any lawn with room for one.
    if matches!((look, var), (0 | 1, _) | (2, 1 | 2) | (3, 1) | (5, 2)) {
        b.add(When::Snow, 0.7, What::Snowman { q: [0.3, 0.42], d: [0.0, 1.0] });
    }
}

fn picnic(b: &mut Book, q: P) {
    let s = b.next();
    let looks = [b.folk.adult(s), b.folk.any(s + 1), b.folk.kid(s + 2)];
    b.add(When::Fine, 1.2, What::Picnic { q, looks, n: 2 + (hash01(s, 5) * 2.0) as usize });
}

/// What's doing in a park laid out over an area.
fn area_scenes(g: &Game, s: &Site) -> Vec<Scene> {
    let l = Layout::of(s);
    let mut b = Book::new(g, Frame::of(&l), s.centre(), 0.028);
    let things = bigparks::park_instances(g, s);
    // The benches, the bandstand, and the swings, where they stand.
    for i in &things {
        let at = [i.pos[0], i.pos[2]];
        b.f = Frame::turned(at, i.yaw, i.scale[0]);
        match i.model {
            Model::Prop(PROP_BENCH) => b.bench([0.0, 0.0], [0.0, 1.0]),
            Model::ParkPiece(PIECE_BANDSTAND) => b.band(i.scale[0]),
            Model::ParkPiece(k @ (PIECE_PLAYGROUND | PIECE_PLAYGROUND_LATER)) => b.playground(k == PIECE_PLAYGROUND_LATER),
            Model::ParkPiece(PIECE_BLEACHERS) => {
                for j in 0..12 {
                    let look = b.folk.any(b.next());
                    let r = j % 4;
                    let (x, z) = (-0.2 + 0.036 * j as f32, 0.022 + 0.05 * r as f32);
                    b.add(When::Lit, 0.75, What::Still { q: [x, z], y: (0.018 + 0.02 * r as f32) * i.scale[1] - SEAT - 0.008, d: [0.0, -1.0], look, pose: SIT });
                }
            }
            _ => {}
        }
    }
    b.f = Frame::of(&l);
    match s.kind {
        Service::Plaza => plaza_scenes(&mut b, &l),
        Service::Playground => {
            let (c, h) = bigparks::play_area(&l);
            let look = b.folk.adult(b.next());
            b.add(When::Out, 1.5, What::Still { q: [c[0] + 0.05, c[1] - h[1] - 0.1], y: 0.0, d: [0.0, 1.0], look, pose: STAND });
            if h[0] > 0.5 {
                let s = b.next();
                let looks = (0..4).map(|j| b.folk.kid(s + j)).collect();
                b.add(When::Out, 2.0, What::Chase { c: [c[0], c[1] + 0.32 * h[1]], r: 0.3 * h[1].min(h[0]), looks });
            }
            b.add(When::Snow, 1.2, What::Snowman { q: [0.2, 0.15], d: [0.0, -1.0] });
        }
        Service::BallFields => {
            for d in bigparks::diamonds(&l) {
                b.add(When::Lit, 2.4, What::Nine { home: d.home, f1: d.f1, f3: d.f3, base: d.base, fence: d.fence, sides: [HOME_SIDE, VISITORS] });
            }
        }
        _ => city_scenes(g, &mut b, &l),
    }
    b.scenes
}

fn plaza_scenes(b: &mut Book, l: &Layout) {
    let (c, r) = bigparks::plaza_middle(l);
    // Across it from side to side, round the middle.
    let n = (l.w * l.d / 2.2).clamp(3.0, 26.0) as usize;
    let edge = |t: f32| match (t * 4.0) as usize {
        0 => [l.w * (4.0 * t).fract(), 0.05],
        1 => [l.w - 0.05, l.d * (4.0 * t).fract()],
        2 => [l.w * (4.0 * t).fract(), l.d - 0.05],
        _ => [0.05, l.d * (4.0 * t).fract()],
    };
    for j in 0..n {
        let s = b.next();
        let from = hash01(s, 11);
        let (p, q) = (edge(from), edge((from + 0.3 + 0.4 * hash01(s, 12)).fract()));
        let keep = r + 0.3;
        let near = {
            let d = sub(q, p);
            let t = (dot(sub(c, p), d) / dot(d, d).max(1e-6)).clamp(0.0, 1.0);
            add(p, mul(d, t))
        };
        let mut way = vec![p];
        if dist(near, c) < keep {
            let out = if dist(near, c) > 1e-3 { norm(sub(near, c)) } else { left(norm(sub(q, p))) };
            let along = mul(norm(sub(q, p)), 0.6 * keep);
            let m = add(c, mul(out, keep));
            way.extend([sub(m, along), add(m, along)]);
        }
        way.push(q);
        b.stroll(way, false, 0.03 * (j % 3) as f32);
    }
    let flocks = if l.w.min(l.d) > 5.0 { 3 } else { 1 };
    for j in 0..flocks {
        let a = TAU * j as f32 / flocks as f32 + 0.7;
        b.add(When::Water, 1.6, What::Pigeons { c: add(c, mul([a.cos(), a.sin()], r + 0.5)), r: 0.28, n: 9 });
    }
}

fn city_scenes(g: &Game, b: &mut Book, l: &Layout) {
    let (c, r) = l.plaza;
    // The ways in: from each gate by its bend to the plaza (two stretches
    // of path each, `Layout::of`).
    let ways: Vec<[P; 3]> = l.paths.iter().filter(|p| p.2 == MAIN).collect::<Vec<_>>().chunks_exact(2).map(|w| [w[0].0, w[0].1, w[1].1]).collect();
    for (i, w) in ways.iter().enumerate() {
        let len = dist(w[0], w[1]) + dist(w[1], w[2]);
        for j in 0..(len / 1.5).ceil() as usize + 1 {
            // In at one gate, round the plaza and out at another.
            let to = ways[(i + 1 + (hash01(b.next(), 13) * ways.len() as f32) as usize) % ways.len()];
            let (a0, a1) = (angle(c, w[2]), angle(c, to[2]));
            let turn = (a1 - a0 + PI).rem_euclid(TAU) - PI;
            let mut way = w.to_vec();
            let steps = (turn.abs() / 0.5).ceil() as usize;
            way.extend((1..steps).map(|k| a0 + turn * k as f32 / steps as f32).map(|a| add(c, mul([a.cos(), a.sin()], 0.82 * r))));
            if to != *w {
                way.extend([to[2], to[1], to[0]]);
            }
            b.stroll(way, false, MAIN * (0.2 + 0.25 * (j % 3) as f32));
        }
    }
    let round: Vec<P> = l.paths.iter().filter(|p| p.2 == LOOP).map(|p| p.0).collect();
    if round.len() == 4 {
        for j in 0..((l.w + l.d) / 2.5) as usize {
            b.stroll(round.clone(), true, LOOP * (0.5 * (j % 3) as f32 - 0.5));
        }
    }
    // On the lawn, where there's room between the trees.
    let trees = bigparks::trees(l);
    let mut taken: Vec<(P, f32)> = Vec::new();
    let mut spot = |seed: usize, room: f32| -> Option<P> {
        (0..40).map(|t| [room + (l.w - 2.0 * room) * hash01(seed + t, 21), room + (l.d - 2.0 * room) * hash01(seed + t, 22)]).find(|&q| {
            let ok = l.off_path(q) > room && dist(q, c) > r + room + 0.25 && !l.by_pond(q, room + 0.1) && trees.iter().all(|t| dist(t.0, q) > room + 0.12 * t.2) && taken.iter().all(|t| dist(t.0, q) > room + t.1);
            if ok {
                taken.push((q, room));
            }
            ok
        })
    };
    let n = (l.w * l.d / 9.0).clamp(2.0, 30.0) as usize;
    for j in 0..n {
        let s = b.next().wrapping_add(j * 131);
        let pick = (j * 5 + (hash01(b.seed, 23) * 8.0) as usize) % 8;
        let room = [0.12, 0.34, 0.3, 0.3, 0.12, 0.4, 0.12, 0.3][pick];
        let Some(q) = spot(s, room) else { continue };
        let f = &b.folk;
        let turn = TAU * hash01(s, 24);
        let d = [turn.cos(), turn.sin()];
        let ends = (add(q, mul(d, -0.28)), add(q, mul(d, 0.28)));
        match pick {
            0 | 4 | 6 => picnic(b, q),
            1 => {
                let looks = (0..3 + (hash01(s, 25) * 3.0) as usize).map(|k| f.kid(s + k)).collect();
                b.add(When::Out, 1.5, What::Chase { c: q, r: 0.24, looks });
            }
            2 | 7 => {
                let (looks, toy) = ([f.any(s), f.any(s + 1)], if f.0 >= 3 && hash01(s, 26) < 0.6 { DISC } else { BALL });
                b.add(When::Fine, 1.4, What::Catch { a: ends.0, b: ends.1, looks, toy });
            }
            3 => {
                let look = f.kid(s);
                b.add(When::Fine, 1.2, What::Kite { q, look });
            }
            _ => {
                // In summer a game with a ball; it's snowballs in winter.
                let sides = [f.kid(2), f.kid(2) ^ 1];
                b.add(When::Fine, 1.5, What::Kickabout { half: [0.32, 0.26], sides, n: 3, hoops: false });
                let last = b.scenes.len() - 1;
                b.scenes[last].f = Frame { o: b.f.at(q), ..b.f };
            }
        }
        if j % 3 == 0 {
            let looks = [b.folk.kid(s + 6), b.folk.kid(s + 7)];
            b.add(When::Snow, 1.2, What::Catch { a: ends.0, b: ends.1, looks, toy: BALL });
            b.add(When::Snow, 1.0, What::Snowman { q: add(q, [0.0, 0.1]), d });
        }
    }
    if let Some(p) = &l.pond {
        let mid = p.iter().fold([0.0, 0.0], |acc, q| add(acc, mul(*q, 1.0 / p.len() as f32)));
        let y = bigparks::pond_level(g, l);
        // (The banks shelve: only as far out as there's water.)
        let wet = |q: P| {
            let w = l.world(q);
            ground_y(&g.map, w[0], w[1]) < y - 0.004
        };
        let shore: Vec<P> = p.iter().map(|&q| lerp(mid, q, (4..=20).rev().map(|i| 0.05 * i as f32).find(|&k| wet(lerp(mid, q, k))).unwrap_or(0.2))).collect();
        let ring = |k: f32| -> Vec<P> { shore.iter().map(|&q| lerp(mid, q, k)).collect() };
        let size = shore.iter().map(|&q| dist(q, mid)).fold(f32::MAX, f32::min);
        for k in [0.8, 0.35] {
            b.add(When::Water, 1.3, What::Ducks { ring: ring(k), y, n: 5 });
        }
        for k in 0..(size / 0.8) as usize {
            let s = b.next();
            let looks = [b.folk.adult(s), b.folk.any(s + 1)];
            b.add(When::Boating, 1.6, What::Boat { ring: ring(0.68 - 0.2 * (k % 3) as f32), y, looks });
        }
        for k in [0.82, 0.62, 0.4] {
            let s = b.next();
            let looks = (0..(size * 4.0 * k).clamp(2.0, 12.0) as usize).map(|j| b.folk.any(s + j)).collect();
            b.add(When::Ice, 2.0, What::Skaters { ring: ring(k), y, looks });
        }
    }
}

fn angle(c: P, q: P) -> f32 {
    (q[1] - c[1]).atan2(q[0] - c[0])
}

/// How fast someone out for a walk goes, and a child running.
const WALK: f32 = 0.055;
const RUN: f32 = 0.16;

/// `s` along a way: where, and which way it heads there.
fn along(way: &[P], round: bool, mut s: f32) -> (P, P) {
    let n = way.len();
    let legs = if round { n } else { n - 1 };
    for i in 0..legs {
        let (a, b) = (way[i], way[(i + 1) % n]);
        let len = dist(a, b);
        if s <= len || i + 1 == legs {
            let d = if len > 1e-5 { mul(sub(b, a), 1.0 / len) } else { [0.0, 1.0] };
            return (add(a, mul(d, s.min(len))), d);
        }
        s -= len;
    }
    (way[0], [0.0, 1.0])
}

fn length(way: &[P], round: bool) -> f32 {
    way.windows(2).map(|w| dist(w[0], w[1])).sum::<f32>() + if round { dist(way[0], way[way.len() - 1]) } else { 0.0 }
}

/// How far through a stretch of time t is: 0 before a, 1 after b.
fn through(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// A scene being played, at a moment.
struct Stage<'a> {
    g: &'a Game,
    s: &'a Scene,
    time: f32,
    /// How long since it was last drawn, and what's heard of it since.
    since: f32,
    heard: &'a mut Vec<(P, Heard)>,
    out: &'a mut Vec<Instance>,
}

impl Stage<'_> {
    /// Something that happened at q, `ago` seconds back, is heard if
    /// that's since it was last drawn.
    fn hear(&mut self, what: Heard, q: P, ago: f32) {
        if (0.0..self.since).contains(&ago) {
            self.heard.push((self.s.f.at(q), what));
        }
    }
    fn hash(&self, k: usize, salt: u32) -> f32 {
        hash01(self.s.seed.wrapping_add(k.wrapping_mul(104_729)), salt)
    }
    /// The floor at a point of the scene's ground, in the world.
    fn floor(&self, q: P) -> [f32; 3] {
        let p = self.s.f.at(q);
        [p[0], ground_y(&self.g.map, p[0], p[1]) + self.s.dy, p[1]]
    }
    /// Something at q, y over the floor, facing d.
    fn put(&mut self, model: Model, q: P, y: f32, d: P) -> &mut Instance {
        let mut p = self.floor(q);
        p[1] += y;
        self.out.push(Instance::new(model, p, self.s.f.yaw(d)));
        self.out.last_mut().unwrap()
    }
    fn pose(&mut self, look: u8, pose: u8, q: P, y: f32, d: P) -> &mut Instance {
        self.put(Model::Player(look.min(ALL_LOOKS - 1), pose), q, y, d)
    }
    /// Someone who has gone `far` (in the world), walking or running.
    fn step(&mut self, look: u8, far: f32, q: P, y: f32, d: P) -> &mut Instance {
        let f = ((far / ped_cycle(look)).rem_euclid(1.0) * PED_FRAMES as f32) as u8 % PED_FRAMES;
        self.put(Model::Pedestrian(look * PED_FRAMES + f), q, y, d)
    }

    /// `on`: there are people at it.
    fn play(&mut self, on: bool) {
        let (t, s) = (self.time, self.s);
        let k = s.f.k;
        match &s.what {
            What::Still { q, y, d, look, pose } => {
                // (Looking about them, a little.)
                let turn = 0.25 * (t * 0.23 + 6.0 * self.hash(0, 1)).sin() * f32::from(*pose != SIT);
                let i = self.pose(*look, *pose, *q, *y, *d);
                i.yaw += turn;
            }
            What::Stroll { way, round, look, with, dog, right, pace } => {
                let len = length(way, *round) * k;
                // Stops for a moment at each end, and turns about.
                let wait = if *round { 0.0 } else { 2.0 * WALK };
                let whole = if *round { len } else { 2.0 * (len + wait) };
                let gone = t * WALK * pace * (0.85 + 0.3 * self.hash(0, 2)) + self.hash(0, 3) * whole;
                let u = gone.rem_euclid(whole);
                let (at, back, going) = match u {
                    u if *round || u < len => (u, false, true),
                    u if u < len + wait => (len, false, false),
                    u if u < 2.0 * len + wait => (2.0 * len + wait - u, true, true),
                    _ => (0.0, true, false),
                };
                let (q, d) = along(way, *round, at / k);
                let d = if back { mul(d, -1.0) } else { d };
                let n = left(d);
                let mut walk = |look: u8, q: P| {
                    if going {
                        self.step(look, gone, q, 0.0, d);
                    } else {
                        self.pose(look, STAND, q, 0.0, d);
                    }
                };
                let q = add(q, mul(n, -right / k));
                walk(*look, q);
                if let Some(w) = with {
                    walk(*w, add(q, mul(n, 0.034 / k)));
                }
                if *dog {
                    let f = if going { (gone / 0.045 * 4.0) as u8 % 4 } else { 1 };
                    let q = add(q, add(mul(n, 0.026 / k), mul(d, (0.045 + 0.02 * (t * 0.7).sin()) / k)));
                    self.put(Model::Toy(DOG + f), q, 0.0, d);
                }
            }
            What::Catch { a, b, looks, toy } => {
                let u = t / if *toy == DISC { 5.2 } else { 4.2 } + self.hash(0, 4);
                let (u, half) = (u.fract() * 2.0, (u.fract() * 2.0) as usize);
                let v = u - half as f32;
                if *toy != DISC {
                    self.hear(Heard::Mitt, if half == 0 { *b } else { *a }, 2.1 * (v - 0.55));
                }
                for (j, (me, you)) in [(a, b), (b, a)].into_iter().enumerate() {
                    let pose = if j == half && v < 0.14 { THROW } else if j != half && v < 0.62 { READY } else { STAND };
                    self.pose(looks[j], pose, *me, 0.0, sub(*you, *me));
                }
                let (from, to) = if half == 0 { (*a, *b) } else { (*b, *a) };
                let far = dist(from, to) * k;
                let f = through(v, 0.14, 0.55);
                let high = 0.075 + 4.0 * f * (1.0 - f) * far * if *toy == DISC { 0.12 } else { 0.3 };
                self.put(Model::Toy(*toy), lerp(from, to, f), high, [0.0, 1.0]);
            }
            What::Kite { q, look } => {
                let q = add(*q, [0.04 * (t * 0.31).sin(), 0.04 * (t * 0.23).cos()]);
                // Down the wind, the same all over town.
                let wind = [0.8, 0.6];
                let ph = 6.0 * self.hash(0, 5);
                let (far, high) = (0.62 + 0.06 * (t * 0.5 + ph).sin(), 0.80 + 0.09 * (t * 0.83 + ph).sin());
                let sway = 0.13 * (t * 0.61 + ph).sin();
                let me = self.floor(q);
                let kite = [me[0] + wind[0] * far - wind[1] * sway, me[1] + high, me[2] + wind[1] * far + wind[0] * sway];
                let small = if ped_small(*look) { 0.74 } else { 1.0 };
                let yaw = wind[0].atan2(wind[1]);
                let (sy, cy) = yaw.sin_cos();
                let hand = [me[0] + small * (0.013 * cy + 0.008 * sy), me[1] + small * 0.112, me[2] + small * (0.008 * cy - 0.013 * sy)];
                let mut child = Instance::new(Model::Player(*look, REACH), me, yaw);
                child.scale = [1.0; 3];
                self.out.push(child);
                let mut i = Instance::new(Model::Toy(KITE), kite, yaw + 0.2 * (t * 1.3 + ph).sin());
                i.scale = [1.5; 3];
                i.pitch = -0.35;
                self.out.push(i);
                self.string(hand, kite);
            }
            What::Picnic { q, looks, n } => {
                self.put(Model::Toy(PICNIC), *q, 0.0, [0.3, 1.0]).scale = [1.3, 1.0, 1.3];
                for (j, look) in looks.iter().enumerate().take(*n) {
                    let a = TAU * (j as f32 / 3.0 + self.hash(j, 6) * 0.12);
                    let d = [a.cos(), a.sin()];
                    self.pose(*look, GROUND, add(*q, mul(d, 0.085 / k)), 0.0, mul(d, -1.0));
                }
            }
            What::Chase { c, r, looks } => {
                let ph = 6.0 * self.hash(0, 7);
                for (j, look) in looks.iter().enumerate() {
                    let at = |t: f32| {
                        let a = t * RUN / (r * k).max(0.03) - 0.75 * j as f32 + ph;
                        add(*c, [r * a.cos() * (0.8 + 0.2 * (0.37 * a).sin()), r * a.sin() * (0.75 + 0.25 * (0.61 * a + 1.0).cos())])
                    };
                    let (p, was) = (at(t), at(t - 0.05));
                    self.step(*look, t * RUN * 0.8 + j as f32, p, 0.0, sub(p, was));
                }
            }
            What::Swings { at, h, looks } => {
                for (j, (q, look)) in at.iter().zip(looks).enumerate() {
                    let rider = on && (j == self.s.seed % 3 || self.hash(j, 8) < 0.7);
                    let w = 2.7 / k.sqrt();
                    let a = if rider { (0.45 + 0.25 * self.hash(j, 9)) * (t * w + 6.0 * self.hash(j, 10)).sin() } else { 0.03 * (t * w + j as f32).sin() };
                    let pivot = self.floor(*q);
                    let pivot = [pivot[0], pivot[1] + (h - 0.014) * k, pivot[2]];
                    let yaw = s.f.yaw([0.0, 1.0]);
                    let mut seat = Instance::new(Model::Toy(SWING), pivot, yaw);
                    (seat.scale, seat.pitch) = ([k; 3], a);
                    self.out.push(seat);
                    if rider {
                        let size = k.clamp(0.8, 1.15);
                        let down = CHAINS * k + 0.74 * SEAT * size;
                        let (sy, cy) = yaw.sin_cos();
                        let p = [pivot[0] + down * sy * a.sin(), pivot[1] - down * a.cos(), pivot[2] + down * cy * a.sin()];
                        let mut child = Instance::new(Model::Player(*look, SIT), p, yaw);
                        (child.scale, child.pitch) = ([size; 3], a);
                        self.out.push(child);
                    }
                }
            }
            What::Slide { looks } => {
                // Up the ladder, down the chute and round again.
                let ways: [(P, f32); 6] = [([0.27, -0.24], 0.0), ([0.24, -0.165], 0.098), ([0.24, 0.05], 0.010), ([0.24, 0.10], 0.0), ([0.34, 0.03], 0.0), ([0.34, -0.2], 0.0)];
                let at_time = [0.0, 0.30, 0.45, 0.55, 0.70, 0.88, 1.0];
                for (j, look) in looks.iter().enumerate() {
                    let u = (t / 7.5 + 0.5 * j as f32 + self.hash(0, 11)).fract();
                    let i = (0..6).rfind(|&i| u >= at_time[i]).unwrap_or(0);
                    let f = through(u, at_time[i], at_time[i + 1]);
                    let ((a, ya), (b, yb)) = (ways[i], ways[(i + 1) % 6]);
                    let (q, y, d) = (lerp(a, b, f), (ya + (yb - ya) * f) * k, sub(b, a));
                    match i {
                        0 => {
                            self.pose(*look, REACH, q, y - 0.014 * f, [-0.2, 1.0]);
                        }
                        1 => {
                            self.pose(*look, SIT, q, y - 0.74 * SEAT * 0.8, d).pitch = -0.38;
                        }
                        _ => {
                            self.step(*look, t * RUN, q, y, d);
                        }
                    }
                }
            }
            What::Roundabout { c, r, y, looks } => {
                for (j, look) in looks.iter().enumerate() {
                    let a = 1.5 * t + TAU * j as f32 / 3.0;
                    let d = [a.cos(), a.sin()];
                    self.pose(*look, SIT, add(*c, mul(d, *r)), (*y - 0.014) * k - 0.74 * SEAT * 0.75, d);
                }
            }
            What::Ducks { ring, y, n } => {
                let len = length(ring, true);
                for j in 0..*n {
                    let at = t * 0.028 + self.hash(0, 12) * len - 0.055 * j as f32 - if j > 0 { 0.03 } else { 0.0 };
                    let (q, d) = along(ring, true, at.rem_euclid(len));
                    let q = add(q, mul(left(d), 0.018 * (t * 0.4 + j as f32 * 2.0).sin()));
                    let i = self.put(Model::Toy(DUCK), q, 0.0, d);
                    i.pos[1] = *y + 0.001 * (t * 1.7 + j as f32).sin();
                    // (Her ducklings.)
                    i.scale = [if j == 0 { 1.35 } else { 0.85 }; 3];
                }
            }
            What::Boat { ring, y, looks } => {
                let len = length(ring, true);
                // Each pull sends it on.
                let stroke = t * 0.42 + self.hash(0, 13);
                let at = 0.12 * (stroke + 0.12 * (TAU * stroke).sin()) + self.hash(0, 14) * len;
                let (q, d) = along(ring, true, at.rem_euclid(len));
                let (_, d2) = along(ring, true, (at + 0.12).rem_euclid(len));
                let d = norm(add(d, d2));
                let a = (1.0 - stroke.fract()) * 4.0;
                let bob = 0.0015 * (t * 1.1).sin();
                let lay = |st: &mut Self, model: Model, q: P, up: f32, d: P| st.put(model, q, 0.0, d).pos[1] = *y + bob + up;
                lay(self, Model::Toy(BOAT + a as u8 % 4), q, 0.0, d);
                let reach = (a / 4.0 * TAU).cos() > 0.0;
                lay(self, Model::Player(looks[0], if reach { ROW } else { ROW + 1 }), q, 0.014 - SEAT, mul(d, -1.0));
                if self.hash(0, 15) < 0.7 {
                    let lift = if ped_small(looks[1]) { 0.26 * SEAT } else { 0.0 };
                    lay(self, Model::Player(looks[1], SIT), sub(q, mul(d, 0.058)), 0.014 - SEAT + lift, d);
                }
            }
            What::Skaters { ring, y, looks } => {
                let len = length(ring, true);
                for (j, look) in looks.iter().enumerate() {
                    let at = t * (0.10 + 0.07 * self.hash(j, 16)) + self.hash(j, 17) * len;
                    let (q, d) = along(ring, true, at.rem_euclid(len));
                    let sway = (t * 2.1 + 6.0 * self.hash(j, 18)).sin();
                    let i = self.pose(*look, if self.hash(j, 19) < 0.7 { BALANCE } else { STAND }, add(q, mul(left(d), 0.02 * sway)), 0.0, d);
                    i.pos[1] = *y;
                    i.yaw += 0.35 * sway;
                }
            }
            What::Nine { home, f1, f3, base, fence, sides } => self.nine(*home, [*f1, *f3], *base, *fence, *sides),
            What::Kickabout { half, sides, n, hoops } => self.kickabout(*half, *sides, *n, *hoops),
            What::Tennis { x0, x1, looks } => {
                let u = t / 1.15 + 7.0 * self.hash(0, 30);
                let (c, v) = (u as usize, u.fract());
                // Where the ball comes down, at alternate ends.
                let land = |c: usize| [x0 + (x1 - x0) * (0.22 + 0.56 * self.hash(c, 31)), if c % 2 == 0 { -0.31 } else { 0.31 }];
                let (a, b) = (land(c), land(c + 1));
                let at = [0, 1].map(|j| {
                    // To where it'll come next, or from where it was.
                    let (from, to) = if c % 2 == j { (land(c), land(c + 2)) } else { (land(c.wrapping_sub(1)), land(c + 1)) };
                    let f = if c % 2 == j { 0.5 * ease(v) } else { 0.5 + 0.5 * ease(v) };
                    lerp(from, to, f)
                });
                for j in 0..2 {
                    let z = if j == 0 { -1.0 } else { 1.0 };
                    let hits = c % 2 == j && v < 0.25;
                    let i = self.pose(looks[j], RACKET, [at[j][0], at[j][1] + 0.03 * z], 0.0, [0.0, -z]);
                    i.yaw += if hits { 0.9 - 5.0 * v } else { 0.0 };
                }
                self.put(Model::Toy(BALL), lerp(a, b, v), 0.05 + 0.16 * v * (1.0 - v), [0.0, 1.0]).tint = [0.85, 0.95, 0.3, 1.0];
                self.hear(Heard::Racket, a, 1.15 * v);
            }
            What::Swim { lo, hi, y, looks } => {
                let n = looks.len();
                for (j, look) in looks.iter().enumerate() {
                    // Up and down in lanes.
                    let len = hi[1] - lo[1];
                    let u = (t * (0.03 + 0.02 * self.hash(j, 32)) + 2.0 * len * self.hash(j, 33)).rem_euclid(2.0 * len);
                    let (z, d) = if u < len { (lo[1] + u, 1.0) } else { (hi[1] - (u - len), -1.0) };
                    let x = lo[0] + (hi[0] - lo[0]) * (j as f32 + 0.5) / n as f32 + 0.02 * d;
                    let arm = ((t * 1.6 + j as f32 * 0.37) as usize % 2) as u8;
                    self.pose(*look, SWIM + arm, [x, z], y - 0.014, [0.0, d]);
                }
            }
            What::Dive { board, d, y, look } => {
                let u = (t / 6.5 + self.hash(0, 34)).fract() * 6.5;
                let on_board = |f: f32| add(*board, mul(*d, 0.12 * f));
                self.hear(Heard::Splash, on_board(1.8), u - 3.0);
                match u {
                    u if u < 2.2 => {
                        self.step(*look, u * 0.06, on_board(ease(u / 2.2)), y - 0.014, *d);
                    }
                    u if u < 3.0 => {
                        let f = (u - 2.2) / 0.8;
                        let i = self.pose(*look, SWIM, add(on_board(1.0), mul(*d, 0.10 * f)), y - 0.014 + 0.16 * f * (1.0 - f) - 0.05 * f * f, *d);
                        i.pitch = 0.9 - 2.2 * f;
                    }
                    u if u > 3.6 => {
                        let f = (u - 3.6) / 2.9;
                        self.pose(*look, SWIM + (t * 1.6) as u8 % 2, add(on_board(1.0), mul(*d, 0.12 + 0.12 * f)), -0.001, *d);
                    }
                    _ => {}
                }
            }
            What::Pipe { z, look } => {
                let a = t * 1.25 + TAU * self.hash(0, 35);
                let x = 0.365 * a.sin();
                let (dir, r) = (if a.cos() >= 0.0 { 1.0 } else { -1.0 }, 0.08);
                // Up the curve of the pipe at either end.
                let bend = ((x.abs() - 0.30) / r).clamp(0.0, 0.95).asin();
                let y = 0.004 + r * (1.0 - bend.cos());
                let up = if x * dir > 0.0 { bend } else { -bend };
                self.put(Model::Toy(BOARD), [x, *z], y, [dir, 0.0]).pitch = up;
                let i = self.pose(*look, BALANCE, [x - 0.006 * bend * x.signum(), *z], y + 0.005, [dir, 0.0]);
                i.pitch = up;
                // (Side on to the way they roll.)
                i.yaw += 0.6;
            }
            What::Band { y, r, looks, crowd } => {
                for (j, look) in looks.iter().enumerate() {
                    let a = 0.5 * PI + 0.75 * (j as f32 - 1.5);
                    let d = [a.cos(), a.sin()];
                    let i = self.pose(*look, READY, mul(d, r / k), y - s.dy, d);
                    i.pitch = 0.05 * (t * 3.1 + j as f32).sin();
                }
                for (j, look) in crowd.iter().enumerate() {
                    let row = j % 3;
                    let a = 0.5 * PI + 1.2 * (2.0 * (j as f32 + 0.5) / crowd.len() as f32 - 1.0);
                    let d = [a.cos(), a.sin()];
                    let far = 0.19 + 0.05 * row as f32 / k + 0.02 * self.hash(j, 36);
                    let i = self.pose(*look, if row == 0 { GROUND } else { STAND }, mul(d, far), 0.0, mul(d, -1.0));
                    i.yaw += 0.12 * (t * 0.6 + j as f32).sin();
                }
            }
            What::Pigeons { c, r, n } => {
                for j in 0..*n {
                    // A few steps now and then, and pecking between.
                    let u = t / (3.0 + 3.0 * self.hash(j, 37)) + 9.0 * self.hash(j, 38);
                    let (e, v) = (u as usize, u.fract());
                    let spot = |e: usize| {
                        let a = TAU * self.hash(j + 17 * e, 39);
                        add(*c, mul([a.cos(), a.sin()], r * self.hash(j + 17 * e, 40).sqrt()))
                    };
                    let (a, b) = (spot(e), spot(e + 1));
                    let f = through(v, 0.72, 1.0);
                    let peck = f == 0.0 && (t * 1.9 + j as f32 * 0.7).sin() > 0.1;
                    let hop = 0.012 * (f * 18.0).sin().abs() * f32::from(f > 0.0);
                    self.put(Model::Toy(if peck { PECKING } else { PIGEON }), lerp(a, b, f), hop, sub(b, a));
                }
            }
            What::Snowman { q, d } => {
                self.put(Model::Toy(SNOWMAN), *q, 0.0, *d);
            }
        }
    }

    /// A string between two points of the world.
    fn string(&mut self, a: [f32; 3], b: [f32; 3]) {
        let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let run = dx.hypot(dz);
        let mut i = Instance::new(Model::Site(CABLE), [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.5 * (a[2] + b[2])], dx.atan2(dz));
        i.scale = [0.0013, 0.0013, run.hypot(dy)];
        i.pitch = dy.atan2(run);
        self.out.push(i);
    }

    /// A game of baseball: a pitch every nine seconds, and what comes of
    /// it (a strike, a ball along the ground to an infielder and thrown to
    /// first, or a fly out to the outfield), the batter off to first when
    /// it's hit.
    fn nine(&mut self, home: P, [f1, f3]: [P; 2], base: f32, fence: f32, sides: [u8; 2]) {
        const PITCH: f32 = 9.0;
        let u = self.time / PITCH + self.hash(0, 41);
        let (c, t) = (u as usize, u.fract() * PITCH);
        let at = |a: f32, b: f32| add(home, add(mul(f1, a * base), mul(f3, b * base)));
        let diag = norm(add(f1, f3));
        let mound = add(home, mul(diag, 0.672 * base * std::f32::consts::SQRT_2));
        let first = at(1.0, 0.0);
        let far = (0.8 * fence / base).min(2.3);
        let deep = |a: f32| at(far * a.cos(), far * a.sin());
        // The pitcher and catcher, the infield, the outfield.
        let field = [mound, add(home, mul(diag, -0.085 * base)), at(1.02, 0.12), at(1.05, 0.55), at(0.55, 1.05), at(0.12, 1.02), deep(0.38), deep(0.785), deep(1.19)];
        let come = self.hash(c, 42);
        let (hit, fly) = (come > 0.38, come > 0.7);
        let (thrown, plate) = (1.2, 1.75);
        let who = if fly { 6 + (self.hash(c, 43) * 3.0) as usize % 3 } else { 3 + (self.hash(c, 43) * 3.0) as usize % 3 };
        let caught = plate + if fly { 2.3 } else { 1.1 };
        let to = add(field[who], mul([self.hash(c, 44) - 0.5, self.hash(c, 45) - 0.5], 0.5 * base));
        let sent = caught + 0.6;
        let there = sent + 0.35 + 0.45 * dist(to, first) / base;
        let team = sides[(c / 12) % 2];
        let other = sides[1 - (c / 12) % 2];
        let mitt = 0.055;
        self.hear(if hit { Heard::Bat } else { Heard::Mitt }, home, t - plate);
        if hit {
            self.hear(Heard::Mitt, to, t - caught);
            self.hear(Heard::Mitt, first, t - there);
        }
        // Where the ball is, and how high.
        let (ball, high) = if t < plate {
            let f = through(t, thrown, plate);
            (lerp(mound, home, f), 0.085 - 0.03 * f)
        } else if !hit {
            let f = through(t, 3.2, 3.9);
            (lerp(field[1], mound, f), mitt + 0.12 * f * (1.0 - f))
        } else if t < caught {
            let f = through(t, plate, caught);
            let along = dist(home, to) * self.s.f.k;
            (lerp(home, to, if fly { f } else { 1.0 - (1.0 - f) * (1.0 - f) }), if fly { mitt + 1.5 * along * f * (1.0 - f) } else { 0.008 + 0.035 * (1.0 - f) * (f * 11.0).sin().abs() })
        } else if t < there {
            let f = through(t, sent, there);
            (lerp(to, first, f), mitt + 0.3 * f * (1.0 - f))
        } else {
            let f = through(t, there + 1.0, there + 1.8);
            (lerp(first, mound, f), mitt + 0.2 * f * (1.0 - f))
        };
        self.put(Model::Toy(BALL), ball, high, [0.0, 1.0]);
        for (j, &spot) in field.iter().enumerate() {
            let look = sub(ball, spot);
            if hit && j == who && t > plate {
                // After it, and back to their place.
                let (go, back) = (through(t, plate, caught - 0.1), through(t, sent + 0.4, sent + 2.4));
                let q = lerp(lerp(spot, to, go), spot, back);
                let gone = (go + back) * dist(spot, to) * self.s.f.k;
                if go > 0.0 && go < 1.0 {
                    self.step(other, gone, q, 0.0, sub(to, spot));
                } else if back > 0.0 && back < 1.0 {
                    self.step(other, gone, q, 0.0, sub(spot, to));
                } else {
                    let throwing = t > sent - 0.35 && t < sent + 0.1;
                    self.pose(other, if throwing { THROW } else if t < sent { READY } else { STAND }, q, 0.0, if t < sent + 0.4 { sub(first, q) } else { sub(home, q) });
                }
                continue;
            }
            let pose = match j {
                0 if t > 0.55 && t < thrown + 0.12 => THROW,
                1 if t < 3.0 || !hit => READY,
                2 if hit && t > sent - 0.5 && t < there + 0.4 => READY,
                _ if t > 0.6 && t < plate + 0.3 => READY,
                _ => STAND,
            };
            self.pose(other, pose, spot, 0.0, if t < plate { sub(home, spot) } else { look });
        }
        // The batter, side on, the pitcher off their left shoulder.
        let m = self.s.f.dir(diag);
        let stance = [m[1], -m[0]];
        let run = |t: f32| through(t, plate + 0.3, plate + 2.9);
        if hit && t > plate + 0.3 {
            let box_ = add(home, mul(left(diag), 0.0));
            let (go, back) = (run(t), through(t, plate + 3.8, PITCH - 0.2));
            let q = lerp(lerp(box_, first, go), box_, back);
            let gone = (go + back) * base * self.s.f.k;
            if go < 1.0 {
                self.step(team, gone, q, 0.0, f1);
            } else if back > 0.0 && back < 1.0 {
                self.step(team, gone, q, 0.0, mul(f1, -1.0));
            } else {
                self.pose(team, STAND, q, 0.0, f3);
            }
        } else {
            let swings = t > plate - 0.08 && t < plate + 0.5;
            let mut p = self.floor(home);
            // (Their feet beside the plate.)
            (p[0], p[2]) = (p[0] - 0.034 * stance[0], p[2] - 0.034 * stance[1]);
            self.out.push(Instance::new(Model::Player(team, if swings { SWUNG } else { BAT }), p, stance[0].atan2(stance[1])));
        }
    }

    /// A game after a ball: it goes from one to another about the pitch,
    /// now and then at a goal (or a hoop), everyone after it.
    fn kickabout(&mut self, half: P, sides: [u8; 2], n: usize, hoops: bool) {
        let t = self.time + 60.0 * self.hash(0, 50);
        let every = if hoops { 1.5 } else { 1.7 };
        let spot = |c: usize| -> P {
            if c % 5 == 4 {
                [half[0] * if (c / 5) % 2 == 0 { 1.0 } else { -1.0 }, 0.0]
            } else {
                [half[0] * 0.8 * (2.0 * self.hash(c, 51) - 1.0), half[1] * 0.85 * (2.0 * self.hash(c, 52) - 1.0)]
            }
        };
        let ball = |t: f32| -> P {
            let u = (t / every).max(0.0);
            let f = u.fract();
            lerp(spot(u as usize), spot(u as usize + 1), 1.0 - (1.0 - f).powi(2))
        };
        let place = |j: usize, t: f32| -> P {
            // Their own part of the pitch, drawn toward the ball (as it
            // was a moment ago).
            let team = j % 2;
            let own = [half[0] * (0.75 * (j / 2) as f32 / n.max(2) as f32 + 0.1) * if team == 0 { 1.0 } else { -1.0 }, half[1] * (1.6 * self.hash(j, 53) - 0.8)];
            let mut b = [0.0, 0.0];
            for q in 0..6 {
                b = add(b, mul(ball(t - 0.15 - 0.12 * q as f32), 1.0 / 6.0));
            }
            let pull = 0.2 + 0.3 * self.hash(j, 54);
            let a = t * 0.8 + 6.0 * self.hash(j, 55);
            add(lerp(own, b, pull), mul([a.cos(), a.sin()], 0.035))
        };
        let (now, u) = (ball(t), (t / every).fract());
        let men: Vec<(P, P)> = (0..2 * n).map(|j| (place(j, t), mul(sub(place(j, t), place(j, t - 0.1)), 10.0))).collect();
        self.hear(if hoops { Heard::Bounce } else { Heard::Kick }, now, every * u);
        if hoops {
            self.hear(Heard::Bounce, now, every * (u - 0.45));
        }
        for (j, (q, v)) in men.into_iter().enumerate() {
            let speed = v[0].hypot(v[1]) * self.s.f.k;
            if speed > 0.05 {
                self.step(sides[j % 2], t * 0.13 + self.hash(j, 56), q, 0.0, v);
            } else {
                self.pose(sides[j % 2], if hoops && j % 3 == 0 { REACH } else { READY }, q, 0.0, sub(now, q));
            }
        }
        let shot = (t / every) as usize % 5 == 3;
        let high = match (hoops, shot) {
            (true, true) => 0.05 + 0.055 * u + 0.36 * u * (1.0 - u),
            (true, false) => 0.012 + 0.045 * (t * 7.5).sin().abs(),
            _ => 0.008,
        };
        self.put(Model::Toy(BIG_BALL), now, high, [0.0, 1.0]).tint = if hoops { [0.95, 0.50, 0.20, 1.0] } else { [1.0; 4] };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> Game {
        let mut g = Game::on(era_world::Map::flat(9, [128.0, 128.0]));
        g.own_all();
        g.money = 1e8;
        assert!(g.build_way(&straight([10.0, 40.0], [100.0, 40.0]), era_world::net::Way::Street, false).problem.is_none());
        g
    }

    fn at(g: &Game, play: &mut Play, time: f32, day: Day) -> Vec<Instance> {
        let mut out = Vec::new();
        play.draw(g, g.year() as u64, time, &day, ([50.0, 45.0], 100.0), &mut out);
        out
    }
    const NOON: Day = Day { hour: 13.0, month: 6.5, snow: 0.0, falling: 0.0 };

    fn people(v: &[Instance]) -> usize {
        v.iter().filter(|i| matches!(i.model, Model::Pedestrian(_) | Model::Player(..))).count()
    }

    #[test]
    fn parks_fill_on_a_summers_day_and_empty_at_night_and_in_the_rain() {
        // Kyle: "Parks should get played in / show activity."
        let mut g = town();
        g.build_area(Service::CityPark, [20.0, 40.7], [40.0, 56.5]).unwrap();
        for year in [1890, 1930, 1960, 1985, 2010] {
            g.year_set(year);
            let mut play = Play::default();
            let noon = people(&at(&g, &mut play, 100.0, NOON));
            assert!(noon > 60, "{year}: {noon} at noon");
            let night = people(&at(&g, &mut play, 100.0, Day { hour: 2.0, ..NOON }));
            let rain = people(&at(&g, &mut play, 100.0, Day { falling: 1.0, ..NOON }));
            assert!(night == 0 && rain * 4 < noon, "{year}: {night} at night, {rain} in the rain, {noon} at noon");
        }
        // Boats on the pond in summer, skaters in January.
        let mut play = Play::default();
        let boats = |v: &[Instance]| v.iter().filter(|i| matches!(i.model, Model::Toy(BOAT..=7))).count();
        assert!(boats(&at(&g, &mut play, 100.0, NOON)) > 0);
        let winter = at(&g, &mut play, 100.0, Day { month: 0.4, snow: 1.0, ..NOON });
        assert!(boats(&winter) == 0 && winter.iter().any(|i| i.model == Model::Toy(SNOWMAN)));
        assert!(winter.iter().filter(|i| matches!(i.model, Model::Player(_, BALANCE))).count() > 3);
    }

    #[test]
    fn every_kind_of_park_has_its_own_goings_on_and_nobody_jumps_about() {
        let mut g = town();
        for (kind, x, w, d) in [(Service::Plaza, 12.0, 6.0, 6.0), (Service::Playground, 22.0, 3.0, 2.5), (Service::BallFields, 30.0, 6.0, 6.0), (Service::CityPark, 42.0, 14.0, 12.0)] {
            g.build_area(kind, [x, 40.7], [x + w, 40.5 + d]).unwrap();
        }
        for year in [1890, 1930, 1960, 1985, 2010] {
            g.year_set(year);
            let mut play = Play::default();
            // Each park has people in it, on its own ground.
            for s in &g.services {
                let mut out = Vec::new();
                play.draw(&g, year as u64, 50.0, &NOON, (s.centre(), 0.0), &mut out);
                let reach = dist(s.centre(), s.corners[0]);
                assert!(people(&out) > 3, "{year} {:?}: {}", s.kind, people(&out));
                for i in out.iter().filter(|i| matches!(i.model, Model::Pedestrian(_) | Model::Player(..))) {
                    assert!(dist([i.pos[0], i.pos[2]], s.centre()) < reach + 0.2 || play.parks.iter().filter(|p| dist(p.at, s.centre()) < p.reach).count() > 1, "{year} {:?}: {:?} strays", s.kind, i.model);
                }
            }
            // A sixtieth of a second on, nobody has moved far (they're
            // drawn in the same order while who's there is the same).
            let mut t = 31.0;
            let mut was = at(&g, &mut play, t, NOON);
            let mut jumps = 0;
            for _ in 0..600 {
                t += 1.0 / 60.0;
                let now = at(&g, &mut play, t, NOON);
                if now.len() == was.len() {
                    jumps += now.iter().zip(&was).filter(|(a, b)| (0..3).map(|k| (a.pos[k] - b.pos[k]).powi(2)).sum::<f32>().sqrt() > 0.06).count();
                }
                was = now;
            }
            // (A new ball for the next pitch may come from another hand.)
            assert!(jumps < 40, "{year}: {jumps} jumps");
        }
    }

    /// Each hit is heard once, however the time's cut up, and nothing for
    /// a stretch that's skipped.
    #[test]
    fn games_are_heard_as_theyre_played() {
        let mut g = town();
        g.build_area(Service::CityPark, [20.0, 40.7], [40.0, 56.5]).unwrap();
        g.build_area(Service::BallFields, [45.0, 40.7], [62.0, 54.0]).unwrap();
        g.year_set(1960);
        let count = |fps: f32| {
            let mut play = Play::default();
            let mut heard: Vec<Heard> = Vec::new();
            for k in 0..(60.0 * fps) as usize {
                play.draw(&g, 1, 100.0 + k as f32 / fps, &NOON, ([50.0, 45.0], 100.0), &mut Vec::new());
                heard.extend(play.heard.iter().map(|h| h.1));
            }
            play.draw(&g, 1, 400.0, &NOON, ([50.0, 45.0], 100.0), &mut Vec::new());
            assert!(play.heard.is_empty(), "heard what was skipped");
            [Heard::Bat, Heard::Mitt, Heard::Kick].map(|h| heard.iter().filter(|x| **x == h).count() as i32)
        };
        let (a, b) = (count(60.0), count(23.0));
        assert!(a.iter().all(|&n| n > 3), "{a:?}");
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 3), "{a:?} at 60 frames a second, {b:?} at 23");
    }
}
