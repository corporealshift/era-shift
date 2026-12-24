//! Buildings going up (Kyle: "Buildings should get constructed, not just
//! pop into existence with some dust"): the ground broken, a frame of
//! timber or steel, then the walls rising floor by floor behind
//! scaffolding with builders on it, a derrick or a tower crane over the
//! tall ones, and the scaffolding coming down again. The building itself
//! is drawn cut off at the height it has got to (`cut`: the surface shader
//! flattens what's above it into a working deck).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, RwLock};

use crate::freetown::model_box;
use crate::freeworld::ground_y;
use crate::mesh::{code_of, mat, rot_y};
use crate::models::site as parts;
use crate::scene::Instance;
use crate::Model;
use era_world::game::Game;

/// Taller than this, drawn, and it's built with a crane rather than
/// scaffolded all the way up.
const TALL: f32 = 1.35;
/// A storey, drawn; and how far apart posts and poles stand.
const STOREY: f32 = 0.15;
const BAY: f32 = 0.21;

/// How long a building `h` high takes to go up, in seconds at the clock's
/// slowest, from `from` high (0: from the ground).
pub fn seconds(h: f32, from: f32) -> f32 {
    let all = (5.0 + 6.0 * h).clamp(6.0, 26.0);
    all * (1.0 - 0.75 * (from / h.max(0.01)).clamp(0.0, 1.0))
}

fn ramp(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

/// How high its walls have got, `t` (0..1) of the way through going up.
fn walls(h: f32, from: f32, t: f32) -> f32 {
    let start = from.max(0.012);
    start + (h * 1.02 - start) * ramp(t, if from > 0.0 { 0.08 } else { 0.26 }, 0.86)
}

/// Cut a standing building off `h` above its foot, for the surface shader:
/// in with its wear, where its reach would be (see `Instance::ground`),
/// and whether its floors are boards or concrete.
fn cut(inst: &mut Instance, h: f32, concrete: bool) {
    let look = (inst.ground[3] / crate::freetown::WEAR_STEP).floor() * crate::freetown::WEAR_STEP;
    inst.ground[3] = look + 1.0 + if concrete { 4.0 } else { 0.0 } + 4.0 * (h / 20.0).clamp(0.0, 0.999);
}

/// What a model's walls enclose, row by row up it (each a sixteenth of its
/// height): x and z extents. And its roof: where the eaves are, and which
/// way the ridge runs if it's pitched.
struct Shape {
    rows: [[f32; 4]; ROWS],
    top: f32,
    /// How high it's more than a chimney or a mast.
    frame: f32,
    eave: f32,
    pitched: bool,
    along_x: bool,
}
const ROWS: usize = 16;

fn shape(m: Model) -> Arc<Shape> {
    static SHAPES: LazyLock<RwLock<HashMap<Model, Arc<Shape>>>> = LazyLock::new(Default::default);
    if let Some(s) = SHAPES.read().unwrap().get(&m) {
        return Arc::clone(s);
    }
    let mesh = m.build();
    let (bounds, eave, pitched, along_x) = crate::chunks::roof_shape(m);
    let top = bounds[4].max(0.05);
    const NONE: [f32; 4] = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    let mut rows = [NONE; ROWS];
    for tri in mesh.indices.chunks_exact(3) {
        let i = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        if matches!(code_of(mesh.colors[i[0]]), mat::GRASS | mat::DIRT | mat::ASPHALT | mat::PAVING | mat::FOLIAGE | mat::LEAVES | mat::BARK) || mesh.normals[i[0]][1].abs() > 0.45 {
            continue;
        }
        let p = i.map(|k| mesh.positions[k]);
        let (lo, hi) = (p.iter().map(|q| q[1]).fold(f32::MAX, f32::min), p.iter().map(|q| q[1]).fold(f32::MIN, f32::max));
        // (Fences and steps aside: only what stands on well up it.)
        if hi < (0.28 * top).min(0.2) {
            continue;
        }
        for (r, row) in rows.iter_mut().enumerate() {
            let y = (r as f32 + 0.5) / ROWS as f32 * top;
            if lo <= y && y <= hi {
                for q in p {
                    *row = [row[0].min(q[0]), row[1].max(q[0]), row[2].min(q[2]), row[3].max(q[2])];
                }
            }
        }
    }
    let whole = [bounds[0], bounds[1], bounds[2], bounds[3]];
    for r in 0..ROWS {
        if rows[r][0] >= rows[r][1] || rows[r][2] >= rows[r][3] {
            rows[r] = if r == 0 { whole } else { rows[r - 1] };
        }
    }
    // (A chimney, a flagpole or a mast isn't framed or scaffolded.)
    let area = |r: &[f32; 4]| (r[1] - r[0]) * (r[3] - r[2]);
    let most = rows.iter().map(area).fold(0.0, f32::max);
    let up_to = |share: f32| rows.iter().rposition(|r| area(r) >= share * most).map_or(top, |r| (r + 1) as f32 / ROWS as f32 * top);
    let eave = eave.min(up_to(0.35));
    let s = Arc::new(Shape { rows, top, frame: up_to(0.12), eave, pitched, along_x });
    SHAPES.write().unwrap().insert(m, Arc::clone(&s));
    s
}

impl Shape {
    /// The walls' box at a share of its height.
    fn at(&self, f: f32) -> [f32; 4] {
        self.rows[((f * ROWS as f32) as usize).min(ROWS - 1)]
    }
}

/// One building going up.
pub struct Going<'a> {
    pub g: &'a Game,
    /// It as it will stand, and its model.
    pub inst: Instance,
    pub model: Model,
    /// How far along (0..1), and how high what's built on already was.
    pub t: f32,
    pub from: f32,
    /// Something of its own to vary it by, and the time (for its builders
    /// and cranes).
    pub seed: usize,
    pub time: f32,
    /// Whether it's near enough to draw what's about it.
    pub near: bool,
    /// Half its lot's width: whether there's room for scaffolding at its
    /// sides.
    pub half: f32,
}

/// A stick from one point to another in the building's own frame.
struct Sticks<'a> {
    inst: Instance,
    out: &'a mut Vec<Instance>,
}

impl Sticks<'_> {
    fn world(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let w = rot_y([x, 0.0, z], self.inst.yaw);
        [self.inst.pos[0] + w[0], self.inst.pos[1] + y, self.inst.pos[2] + w[2]]
    }
    fn put(&mut self, kind: u8, at: [f32; 3], scale: [f32; 3], yaw: f32, pitch: f32) {
        let mut i = Instance::new(Model::Site(kind), self.world(at), self.inst.yaw + yaw);
        i.scale = scale;
        i.pitch = pitch;
        self.out.push(i);
    }
    /// Upright, from y0 to y1.
    fn post(&mut self, kind: u8, x: f32, z: f32, y0: f32, y1: f32, w: f32) {
        if y1 > y0 + 0.005 {
            self.put(kind, [x, y0, z], [w, y1 - y0, w], 0.0, 0.0);
        }
    }
    /// Level, along x or z.
    fn along_x(&mut self, kind: u8, x0: f32, x1: f32, y: f32, z: f32, [h, w]: [f32; 2]) {
        self.put(kind, [0.5 * (x0 + x1), y, z], [(x1 - x0).abs(), h, w], 0.0, 0.0);
    }
    fn along_z(&mut self, kind: u8, x: f32, y: f32, z0: f32, z1: f32, [h, w]: [f32; 2]) {
        self.put(kind, [x, y, 0.5 * (z0 + z1)], [w, h, (z1 - z0).abs()], 0.0, 0.0);
    }
    /// A rafter, from the eaves at one point up to another over it (both
    /// in a plane of x, or of z).
    fn rafter(&mut self, a: [f32; 3], b: [f32; 3], w: f32) {
        let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let run = dx.hypot(dz);
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.5 * (a[2] + b[2])];
        self.put(parts::TIMBER, mid, [w, w, run.hypot(dy)], dx.atan2(dz), dy.atan2(run));
    }
}

/// Where to stand things `n` or so apart from a to b, ends and all.
fn spaced(a: f32, b: f32, gap: f32) -> impl Iterator<Item = f32> {
    let n = ((b - a) / gap).round().max(1.0) as usize;
    (0..=n).map(move |i| a + (b - a) * i as f32 / n as f32)
}

/// Draw a building going up, and all that's about it.
pub fn draw(s: &Going, out: &mut Vec<Instance>) {
    let shape = shape(s.model);
    let [sx, sy, sz] = s.inst.scale;
    let h = model_box(s.model)[4] * sy;
    let roof = shape.top * sy;
    let body = shape.frame * sy;
    let year = s.g.year();
    let t = s.t;
    let up = walls(h, s.from, t);
    let steel = body > TALL || (body > 0.7 && year >= 1890 && !shape.pitched);
    let mut inst = s.inst;
    if t < 0.86 {
        cut(&mut inst, up, steel);
    }
    out.push(inst);
    if !s.near || h < 0.16 {
        return;
    }
    // Its walls' box at a height, drawn.
    let rows = |y: f32| {
        let r = shape.at((y / roof.max(0.01)).clamp(0.0, 1.0));
        [r[0] * sx, r[1] * sx, r[2] * sz, r[3] * sz]
    };
    let foot = rows(0.12);
    let eave = shape.eave * sy;
    let hash = |q: usize| (((s.seed * 7919 + q * 104_729 + 13) % 1000) as f32) / 1000.0;
    let mut st = Sticks { inst: s.inst, out };

    // The frame, ahead of the walls.
    let frame = if steel {
        s.from.max(body * ramp(t, 0.05, 0.70))
    } else {
        eave * ramp(t, 0.07, 0.2)
    };
    if steel {
        let top = frame.min(body - 0.02);
        if top > up + 0.01 {
            // Posts and girders over what's walled in already, following
            // it in where it steps back.
            let floors = (up / STOREY).floor() as usize..=(top / STOREY).ceil() as usize;
            for f in floors {
                let (y0, y1) = ((f as f32 * STOREY).max(up - 0.02), ((f + 1) as f32 * STOREY).min(top));
                let [x0, x1, z0, z1] = rows(0.5 * (y0 + y1));
                let (x0, x1, z0, z1) = (x0 + 0.02, x1 - 0.02, z0 + 0.02, z1 - 0.02);
                if y1 <= y0 || x1 <= x0 || z1 <= z0 {
                    continue;
                }
                for x in spaced(x0, x1, BAY) {
                    st.post(parts::GIRDER, x, z0, y0, y1, 0.017);
                    st.post(parts::GIRDER, x, z1, y0, y1, 0.017);
                    st.along_z(parts::GIRDER, x, y1 - 0.012, z0, z1, [0.012, 0.012]);
                }
                for z in spaced(z0, z1, BAY) {
                    st.post(parts::GIRDER, x0, z, y0, y1, 0.017);
                    st.post(parts::GIRDER, x1, z, y0, y1, 0.017);
                }
                st.along_x(parts::GIRDER, x0, x1, y1 - 0.012, z0, [0.014, 0.012]);
                st.along_x(parts::GIRDER, x0, x1, y1 - 0.012, z1, [0.014, 0.012]);
            }
        }
    } else if s.from == 0.0 && up < roof {
        let [x0, x1, z0, z1] = [foot[0] + 0.018, foot[1] - 0.018, foot[2] + 0.018, foot[3] - 0.018];
        let base = (up - 0.02).max(0.0);
        for x in spaced(x0, x1, 0.105) {
            st.post(parts::TIMBER, x, z0, base, frame, 0.011);
            st.post(parts::TIMBER, x, z1, base, frame, 0.011);
        }
        for z in spaced(z0, z1, 0.105).skip(1) {
            st.post(parts::TIMBER, x0, z, base, frame, 0.011);
            st.post(parts::TIMBER, x1, z, base, frame, 0.011);
        }
        // Plates round it at each floor there is.
        let mut y = STOREY.min(eave);
        while y <= frame + 1e-3 {
            if y > up {
                for z in [z0, z1] {
                    st.along_x(parts::TIMBER, x0, x1, y - 0.012, z, [0.012, 0.015]);
                }
                for x in [x0, x1] {
                    st.along_z(parts::TIMBER, x, y - 0.012, z0, z1, [0.012, 0.015]);
                }
            }
            if y >= eave - 1e-3 {
                break;
            }
            y = (y + STOREY).min(eave);
        }
        // The rafters, a pair at a time from one end.
        let r = ramp(t, 0.19, 0.29);
        if shape.pitched && r > 0.0 && up < eave {
            let (ridge, w) = (roof - 0.015, 0.009);
            let (cx, cz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
            let (a, b) = if shape.along_x { (x0, x1) } else { (z0, z1) };
            let at: Vec<f32> = spaced(a, b, 0.105).collect();
            let n = (r * at.len() as f32).ceil() as usize;
            for &q in &at[..n.min(at.len())] {
                if shape.along_x {
                    st.rafter([q, eave, z0], [q, ridge, cz], w);
                    st.rafter([q, eave, z1], [q, ridge, cz], w);
                } else {
                    st.rafter([x0, eave, q], [cx, ridge, q], w);
                    st.rafter([x1, eave, q], [cx, ridge, q], w);
                }
            }
            let end = at[n.min(at.len()) - 1];
            if shape.along_x {
                st.along_x(parts::TIMBER, a, end, ridge - 0.004, cz, [0.013, 0.008]);
            } else {
                st.along_z(parts::TIMBER, cx, ridge - 0.004, a, end, [0.013, 0.008]);
            }
        }
    }

    // Scaffolding, a lift above the walls, down again at the end; round
    // the first floors only of what a crane builds.
    let most = if body > TALL { 3.0 * STOREY } else { eave + 0.03 };
    let lifts = ((up + 0.09).min(most) * ramp(t, 0.2, 0.26) * (1.0 - ramp(t, 0.87, 0.97)) / STOREY).ceil();
    let mut deck = None;
    if lifts >= 1.0 {
        let pole = if year < 1935 { parts::POLE } else { parts::TUBE };
        let high = lifts * STOREY;
        let gap = 0.034;
        let [x0, x1, z0, z1] = [foot[0] - gap, foot[1] + gap, foot[2] - gap, foot[3] + gap];
        let sides = x0 > -s.half - 0.01 && x1 < s.half + 0.01;
        let (x0, x1) = if sides { (x0, x1) } else { (foot[0] + 0.01, foot[1] - 0.01) };
        // (Down to the ground, which falls away under some.)
        let down = |st: &Sticks, x: f32, z: f32| {
            let w = st.world([x, 0.0, z]);
            (ground_y(&s.g.map, w[0], w[2]) - st.inst.pos[1]).clamp(-1.2, 0.1)
        };
        for z in [z0, z1] {
            for x in spaced(x0, x1, BAY) {
                let y0 = down(&st, x, z);
                st.post(pole, x, z, y0, high + 0.055, 0.0085);
            }
        }
        if sides {
            for x in [x0, x1] {
                for z in spaced(z0, z1, BAY).skip(1) {
                    if z < z1 - 0.01 {
                        let y0 = down(&st, x, z);
                        st.post(pole, x, z, y0, high + 0.055, 0.0085);
                    }
                }
            }
        }
        for l in 1..=lifts as usize {
            let y = l as f32 * STOREY - 0.03;
            for (z, o) in [(z0, 0.018), (z1, -0.018)] {
                st.along_x(parts::BOARD, x0, x1, y, z + o, [0.006, 0.034]);
                st.along_x(pole, x0 - 0.015, x1 + 0.015, y + 0.055, z, [0.006, 0.006]);
            }
            if sides {
                for (x, o) in [(x0, 0.018), (x1, -0.018)] {
                    st.along_z(parts::BOARD, x + o, y, z0, z1, [0.006, 0.034]);
                    st.along_z(pole, x, y + 0.055, z0 - 0.015, z1 + 0.015, [0.006, 0.006]);
                }
            }
        }
        deck = Some((lifts * STOREY - 0.024, x0 + 0.03, x1 - 0.03, z0 + 0.016, z1 - 0.016));
    }

    // Stacks of what it's built with, out front and used up as it goes.
    let left = 1.0 - ramp(t, 0.3, 0.85);
    if left > 0.05 {
        let z = (foot[3] + 0.085).min(0.47);
        let ground = |st: &Sticks, x: f32| {
            let w = st.world([x, 0.0, z]);
            ground_y(&s.g.map, w[0], w[2]) - st.inst.pos[1]
        };
        let x = foot[0] + 0.12;
        let y = ground(&st, x);
        for j in 0..(3.0 * left).ceil() as usize {
            st.along_x(if steel { parts::GIRDER } else { parts::TIMBER }, x - 0.09, x + 0.09, y + 0.014 * j as f32, z + 0.006 * (j % 2) as f32, [0.012, 0.045]);
        }
        let x = foot[1] - 0.1;
        let y = ground(&st, x);
        st.put(parts::BRICKS, [x, y, z], [0.07, 0.05 * left + 0.01, 0.045], 0.1, 0.0);
    }

    // Builders: along the top boards, or about the open floor; one on the
    // ground.
    if (0.03..0.95).contains(&t) {
        let look = match year {
            ..1915 => 2,
            1915..1945 => 6,
            1945..1970 => 10,
            1970..2000 => 14,
            _ => 19,
        };
        let n = if roof > 0.8 { 4 } else { 3 };
        for q in 0..n {
            // To and fro, stopping to work at each end.
            let (period, off) = (7.0 + 4.0 * hash(q), hash(q + 9));
            let c = (s.time / period + off).fract();
            let (f, walking, back) = match c {
                c if c < 0.3 => (c / 0.3, true, false),
                c if c < 0.5 => (1.0, false, false),
                c if c < 0.8 => (1.0 - (c - 0.5) / 0.3, true, true),
                _ => (0.0, false, true),
            };
            let span = 0.35 + 0.4 * hash(q + 20);
            let start = hash(q + 30) * (1.0 - span);
            let (y, x0, x1, z) = match (q, deck) {
                (0, _) => (f32::NAN, foot[0], foot[1], (foot[3] + 0.05).min(0.47)),
                (_, Some((y, x0, x1, z0, z1))) if body <= TALL => (y, x0, x1, if q % 2 == 0 { z0 } else { z1 }),
                _ if up > 0.03 && t < 0.84 => {
                    let r = rows(up);
                    (up, r[0] + 0.05, r[1] - 0.05, r[2] + (r[3] - r[2]) * (0.2 + 0.6 * hash(q + 40)))
                }
                _ => continue,
            };
            let x = x0 + (x1 - x0) * (start + span * f);
            let mut p = st.world([x, 0.0, z]);
            p[1] = if y.is_nan() { ground_y(&s.g.map, p[0], p[2]) + 0.004 } else { st.inst.pos[1] + y };
            let step = if walking { ((x - x0) / crate::models::ped_cycle(look)).rem_euclid(1.0) } else { 0.0 };
            let frame = (step * crate::models::PED_FRAMES as f32) as u8 % crate::models::PED_FRAMES;
            let face = if walking { if back { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 } } else { std::f32::consts::PI * (z > 0.0) as u8 as f32 };
            st.out.push(Instance::new(Model::Pedestrian(look * crate::models::PED_FRAMES + frame), p, s.inst.yaw + face));
        }
    }

    // A crane over a tall one: a derrick on the frame it's raising, or
    // from the 1950s a tower crane beside it.
    if body > TALL && t < 0.93 {
        let slew = |k: f32| 1.5 * (s.time * 0.21 * k + 6.0 * hash(50)).sin() + 0.7 * (s.time * 0.13 + 6.0 * hash(51)).sin();
        let lift = 0.5 + 0.5 * (s.time * 0.33 + 6.0 * hash(52)).sin();
        if year < 1950 {
            let top = frame.max(up).min(body);
            let r = rows(top);
            let at = [0.5 * (r[0] + r[1]), top, 0.5 * (r[2] + r[3])];
            let yaw = slew(1.0);
            st.put(parts::DERRICK, at, [1.0; 3], yaw, 0.0);
            let tip = rot_y([0.0, 0.0, parts::BOOM.0], yaw);
            let len = 0.12 + (0.5 + 0.4 * top.min(1.5)) * lift;
            let hook = [at[0] + tip[0], top + parts::BOOM.1 - len, at[2] + tip[2]];
            st.put(parts::CABLE, hook, [0.003, len, 0.003], 0.0, 0.0);
            st.put(parts::LOAD, hook, [1.0; 3], yaw * 0.6, 0.0);
        } else {
            // It's put up before the frame, and climbs with it.
            let reach = frame.max(up.min(body)).max(0.4) + 0.42;
            let high = (reach * ramp(t, 0.0, 0.05)).max(0.1) * (1.0 - ramp(t, 0.88, 0.93));
            let (x, z) = (foot[1] - 0.10, foot[2] - 0.055);
            let n = (high / parts::MAST_H).floor() as usize;
            for j in 0..=n {
                // (The top section slides up out of the one under it.)
                let y = if j == n { (high - parts::MAST_H).max(0.0) } else { j as f32 * parts::MAST_H };
                st.put(parts::MAST, [x, y, z], [1.0; 3], 0.0, 0.0);
            }
            let yaw = slew(1.0) + 0.6;
            st.put(parts::TOP, [x, high, z], [1.0; 3], yaw, 0.0);
            let out = parts::JIB.0 + (parts::JIB.1 - parts::JIB.0) * (0.5 + 0.5 * (s.time * 0.17 + 6.0 * hash(53)).sin());
            let tip = rot_y([0.0, 0.0, out], yaw);
            let len = 0.1 + (high - up - 0.15).max(0.05) * lift;
            let hook = [x + tip[0], high + 0.035 - len, z + tip[2]];
            st.put(parts::CABLE, hook, [0.003, len, 0.003], 0.0, 0.0);
            st.put(parts::LOAD, hook, [1.0; 3], yaw * 0.6, 0.0);
        }
    }
}
