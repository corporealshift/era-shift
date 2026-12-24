//! City parks laid out over an area (`era_world::parks`), drawn whole: a
//! mown lawn; paths in from its entrances to a plaza at its heart with the
//! era's centrepiece (the soldiers' monument, the bandstand, then the
//! fountain) and, in a bigger one, a loop of path just inside its edge; a
//! pond in a big one, reeds round it; groves of trees on the open lawn and
//! a row along the loop; benches and lamps along the paths. All of it is
//! laid out from the site alone, so it is the same each time it's drawn.

use crate::freeworld::ground_y;
use crate::mesh::{mat, with, Mesh, Rgba};
use crate::models::{CONIFERS, PIECE_BACKSTOP, PIECE_BANDSTAND, PIECE_BLEACHERS, PIECE_FOUNTAIN, PIECE_MAST, PIECE_MONUMENT, PIECE_PLAYGROUND, PIECE_PLAYGROUND_LATER, PROP_BENCH, PROP_FLOWERS, PROP_GAS_LAMP, PROP_STREET_LIGHT, TREE_VARIANTS};
use crate::scene::Instance;
use crate::terrain::{hash, hash01};
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use era_world::parks::{Layout, LOOP, LOOP_IN, MAIN};
use era_world::services::{Service, Site};

const LAWN: Rgba = with([0.33, 0.55, 0.27, 1.0], mat::GRASS);
const GRAVEL: Rgba = with([0.80, 0.74, 0.58, 1.0], mat::PAVING);
const WALK: Rgba = with([0.74, 0.73, 0.70, 1.0], mat::CONCRETE);
const WATER: Rgba = with([0.24, 0.42, 0.50, 1.0], mat::WATER);
const BANK: Rgba = with([0.44, 0.38, 0.28, 1.0], mat::DIRT);

/// Heights above the ground: the lawn, the paths and plaza on it, the
/// pond's bank on those.
const LAWN_Y: f32 = 0.02;
const PATH_Y: f32 = 0.028;
const PLAZA_Y: f32 = 0.03;
const BANK_Y: f32 = 0.031;

/// The park's look by its era (plot parks' looks, `park_look`).
fn look(g: &Game) -> u8 {
    crate::models::park_look(g.tech_for(Service::Park))
}

/// Smooth noise, 0..1, for where the groves stand.
fn noise(x: f32, z: f32, seed: usize) -> f32 {
    let (xi, zi) = (x.floor(), z.floor());
    let (fx, fz) = (x - xi, z - zi);
    let at = |a: f32, b: f32| hash01(seed ^ ((a as i64 as usize).wrapping_mul(73_856_093) ^ (b as i64 as usize).wrapping_mul(19_349_663)), 91);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sz) = (s(fx), s(fz));
    let top = at(xi, zi) + (at(xi + 1.0, zi) - at(xi, zi)) * sx;
    let bot = at(xi, zi + 1.0) + (at(xi + 1.0, zi + 1.0) - at(xi, zi + 1.0)) * sx;
    top + (bot - top) * sz
}

/// Where a city park's trees stand: (place, variety, size, turn).
pub(crate) fn trees(l: &Layout) -> Vec<(P, u8, f32, f32)> {
    let mut out = Vec::new();
    let step = 0.6;
    let (nx, nz) = ((l.w / step) as usize, (l.d / step) as usize);
    let clear = |q: P, m: f32| {
        q[0] > 0.3 && q[0] < l.w - 0.3 && q[1] > 0.3 && q[1] < l.d - 0.3 && l.off_path(q) >= m && dist(q, l.plaza.0) >= l.plaza.1 + 0.35 && !l.by_pond(q, 0.35)
    };
    let variety = |k: usize| {
        let v = (hash(k, 3) % TREE_VARIANTS as u32) as u8;
        // Mostly broad-leaved, the odd conifer.
        if CONIFERS.contains(&v) && hash01(k, 4) > 0.25 { [0u8, 1, 2, 5, 6, 7][(hash(k, 6) % 6) as usize] } else { v }
    };
    for j in 0..nz {
        for i in 0..nx {
            let k = l.seed.wrapping_mul(7919) ^ (j * nx + i);
            let q = [(i as f32 + 0.5) * step + (hash01(k, 1) - 0.5) * 0.4, (j as f32 + 0.5) * step + (hash01(k, 2) - 0.5) * 0.4];
            // Groves, and the odd tree standing alone on the lawn.
            let grove = noise(q[0] / 4.0, q[1] / 4.0, l.seed);
            if hash01(k, 5) >= ((grove - 0.36) * 2.6).clamp(0.04, 0.92) || !clear(q, 0.3) {
                continue;
            }
            // Grown park trees, broad: 10 to 16 m across.
            out.push((q, variety(k), 1.5 + 0.8 * hash01(k, 8), hash01(k, 9) * 6.3));
        }
    }
    // A row along the loop, just inside it.
    if l.w.min(l.d) >= 6.0 {
        let i = LOOP_IN + LOOP + 0.3;
        let (a, b) = (i, [l.w - i, l.d - i]);
        let k4 = [[a, a], [b[0], a], b, [a, b[1]]];
        for e in 0..4 {
            let (p, q) = (k4[e], k4[(e + 1) % 4]);
            let n = (dist(p, q) / 1.1) as usize;
            for t in 1..n {
                let x = lerp(p, q, t as f32 / n as f32);
                let k = l.seed.wrapping_add(10_000 + e * 1000 + t);
                if l.off_path(x) >= 0.12 && !l.by_pond(x, 0.3) {
                    out.push((x, variety(k), 1.4 + 0.3 * hash01(k, 8), hash01(k, 9) * 6.3));
                }
            }
        }
    }
    out
}

/// The ground of a park laid out over an area.
pub(crate) fn park_ground(m: &mut Mesh, g: &Game, s: &Site) {
    match s.kind {
        Service::Plaza => plaza_ground(m, g, s),
        Service::Playground => playground_ground(m, g, s),
        Service::BallFields => fields_ground(m, g, s),
        _ => city_ground(m, g, s),
    }
}

/// What stands in a park laid out over an area.
pub(crate) fn park_instances(g: &Game, s: &Site) -> Vec<Instance> {
    match s.kind {
        Service::Plaza => plaza_instances(g, s),
        Service::Playground => playground_instances(g, s),
        Service::BallFields => fields_instances(g, s),
        _ => city_instances(g, s),
    }
}

/// The ground of a city park: its lawn, paths and plaza, and its pond.
fn city_ground(m: &mut Mesh, g: &Game, s: &Site) {
    let l = Layout::of(s);
    let path = if look(g) <= 1 { GRAVEL } else { WALK };
    let w = |q: P| l.world(q);
    drape_grid(m, g, [w([0.0, 0.0]), w([l.w, 0.0]), w([l.w, l.d]), w([0.0, l.d])], LAWN_Y, LAWN, 0.35);
    for &(a, b, h) in &l.paths {
        drape_band(m, g, w(a), w(b), h, PATH_Y, path);
    }
    let (c, r) = l.plaza;
    let ring: Vec<P> = (0..20).map(|k| std::f32::consts::TAU * k as f32 / 20.0).map(|a| w([c[0] + r * a.cos(), c[1] + r * a.sin()])).collect();
    drape_fan(m, g, &ring, PLAZA_Y, path);
    if let Some(p) = &l.pond {
        let mid = p.iter().fold([0.0, 0.0], |acc, q| add(acc, mul(*q, 1.0 / p.len() as f32)));
        let bank: Vec<P> = p.iter().map(|&q| w(add(q, mul(norm(sub(q, mid)), 0.12)))).collect();
        drape_fan(m, g, &bank, BANK_Y, BANK);
        let water: Vec<P> = p.iter().map(|&q| w(q)).collect();
        flat_fan(m, &water, pond_level(g, &l), WATER);
    }
}

/// How high the water in a park's pond lies: level, just over the highest
/// of its bed (dug out below its rim, `Game::shape_park`).
pub(crate) fn pond_level(g: &Game, l: &Layout) -> f32 {
    let Some(p) = &l.pond else { return 0.0 };
    let w = |q: P| l.world(q);
    {
        let (lo, hi) = p.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), q| ([a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])]));
        let mut y = f32::MIN;
        let (nx, nz) = (((hi[0] - lo[0]) / 0.25) as usize, ((hi[1] - lo[1]) / 0.25) as usize);
        for j in 0..=nz {
            for i in 0..=nx {
                let q = [lo[0] + 0.25 * i as f32, lo[1] + 0.25 * j as f32];
                if era_world::ground::poly_distance(p, q) < -0.15 {
                    let at = w(q);
                    y = y.max(ground_y(&g.map, at[0], at[1]));
                }
            }
        }
        if y > f32::MIN { y + 0.025 } else { p.iter().map(|&q| w(q)).map(|q| ground_y(&g.map, q[0], q[1])).fold(f32::MAX, f32::min) - 0.025 }
    }
}

/// What stands in a city park: its trees, its centrepiece, benches and
/// lamps along the paths, flowers round the plaza, reeds round the pond.
fn city_instances(g: &Game, s: &Site) -> Vec<Instance> {
    let l = Layout::of(s);
    let mut out = Vec::new();
    let at = |q: P, dy: f32| {
        let p = l.world(q);
        [p[0], ground_y(&g.map, p[0], p[1]) + dy, p[1]]
    };
    // A turn facing the frame's direction d.
    let facing = |d: P| {
        let f = add(mul(l.along, d[0]), mul(l.back, d[1]));
        f[0].atan2(f[1])
    };
    for (q, var, size, turn) in trees(&l) {
        let mut t = Instance::new(Model::Tree(var), at(q, LAWN_Y), turn);
        t.scale = [size; 3];
        out.push(t);
    }
    let lk = look(g);
    let (c, r) = l.plaza;
    let piece = match lk {
        0 => PIECE_MONUMENT,
        1 => PIECE_BANDSTAND,
        _ => PIECE_FOUNTAIN,
    };
    let mut p = Instance::new(Model::ParkPiece(piece), at(c, PLAZA_Y), facing([0.0, -1.0]));
    let k = if piece == PIECE_FOUNTAIN { (0.6 * r / 0.3).clamp(1.0, 3.0) } else { (r / 0.5).clamp(1.0, 2.5) };
    p.scale = [k; 3];
    out.push(p);
    // Beds of flowers round the plaza, between the paths in.
    let n = (std::f32::consts::TAU * (r + 0.14) / 0.09) as usize;
    for i in 0..n {
        let a = std::f32::consts::TAU * (i as f32 + 0.5) / n as f32;
        for (dr, s) in [(0.1, 1.6), (0.2, 1.3)] {
            let q = [c[0] + (r + dr) * a.cos(), c[1] + (r + dr) * a.sin()];
            if l.off_path(q) > 0.08 {
                let mut f = Instance::new(Model::Prop(PROP_FLOWERS), at(q, PLAZA_Y), a + dr * 9.0);
                f.scale = [s; 3];
                out.push(f);
            }
        }
    }
    let lamp = if g.year() < 1925 { PROP_GAS_LAMP } else { PROP_STREET_LIGHT };
    for &(a, b, h) in &l.paths {
        let len = dist(a, b);
        let d = norm(sub(b, a));
        let n = left(d);
        // Along the paths in, every 20 m or so a bench on one side and a
        // lamp on the other; along the loop, sparer, the benches inside it
        // (it runs about the park leftward-turning: inside is to its left).
        let main = h == MAIN;
        let k = (len / if main { 1.25 } else { 2.4 }).round().max(1.0) as usize;
        for t in 0..k {
            let x = lerp(a, b, (t as f32 + 0.5) / k as f32);
            let side = if !main || t % 2 == 0 { 1.0 } else { -1.0 };
            let q = add(x, mul(n, side * (h + 0.09)));
            if dist(q, c) > r + 0.2 && !l.by_pond(q, 0.15) {
                out.push(Instance::new(Model::Prop(PROP_BENCH), at(q, PATH_Y), facing(mul(n, -side))));
            }
            let q = add(x, mul(n, -side * (h + 0.06)));
            if t % 2 == 0 && dist(q, c) > r + 0.2 && !l.by_pond(q, 0.15) {
                out.push(Instance::new(Model::Prop(lamp), at(q, PATH_Y), facing(d)));
            }
        }
    }
    if let Some(p) = &l.pond {
        for (i, &q) in p.iter().enumerate().step_by(2) {
            if hash01(l.seed.wrapping_add(i), 21) < 0.6 {
                out.push(Instance::new(Model::Reeds((i % 2) as u8), at(q, BANK_Y), hash01(l.seed.wrapping_add(i), 22) * 6.3));
            }
        }
    }
    out
}

// ---- The everyday parks: a plaza, a playground, ball fields. ----

/// Something standing at q of a park's frame (`Layout::world`), dy over
/// the ground, turned to face the frame's direction d.
fn stand(g: &Game, l: &Layout, model: Model, q: P, dy: f32, d: P, scale: f32) -> Instance {
    let p = l.world(q);
    let f = add(mul(l.along, d[0]), mul(l.back, d[1]));
    let mut i = Instance::new(model, [p[0], ground_y(&g.map, p[0], p[1]) + dy, p[1]], f[0].atan2(f[1]));
    i.scale = [scale; 3];
    i
}

/// A rectangle of the frame, [u0, v0] to [u1, v1], in the world.
fn rect(l: &Layout, lo: P, hi: P) -> [P; 4] {
    [l.world(lo), l.world([hi[0], lo[1]]), l.world(hi), l.world([lo[0], hi[1]])]
}

/// A circle of the frame, in the world.
fn ring(l: &Layout, c: P, r: f32, n: usize) -> Vec<P> {
    (0..n).map(|k| std::f32::consts::TAU * k as f32 / n as f32).map(|a| l.world([c[0] + r * a.cos(), c[1] + r * a.sin()])).collect()
}

/// A tree's variety: broad-leaved, as a town plants them (the
/// ornamental trees of its medians).
fn street_tree(k: usize) -> u8 {
    [0u8, 1, 2, 5, 6][(hash(k, 6) % 5) as usize]
}

const PAVE_Y: f32 = 0.022;
const PAVE_TOP: f32 = 0.026;

/// A plaza's paving by its era: setts, then concrete slabs, then brick
/// pavers; and the darker joints and border.
fn paving(look: u8) -> (Rgba, Rgba) {
    match look {
        0 | 1 => (with([0.55, 0.52, 0.48, 1.0], mat::SETTS), with([0.42, 0.40, 0.37, 1.0], mat::SETTS)),
        2 | 3 => (with([0.78, 0.77, 0.73, 1.0], mat::PAVING), with([0.62, 0.61, 0.58, 1.0], mat::PAVING)),
        _ => (with([0.66, 0.50, 0.42, 1.0], mat::PAVING), with([0.52, 0.42, 0.38, 1.0], mat::PAVING)),
    }
}

/// A plaza's middle, and the round of paving its centrepiece stands on.
pub(crate) fn plaza_middle(l: &Layout) -> (P, f32) {
    ([0.5 * l.w, 0.5 * l.d], (0.12 * l.w.min(l.d)).clamp(0.3, 1.4))
}

/// Where a plaza's trees stand: in rows just inside its edges, if it's
/// big enough for them, clear of the middle.
fn plaza_trees(l: &Layout) -> Vec<P> {
    let mut out = Vec::new();
    if l.w.min(l.d) < 2.5 {
        return out;
    }
    let (c, r) = plaza_middle(l);
    let i = 0.45;
    let k = [[i, i], [l.w - i, i], [l.w - i, l.d - i], [i, l.d - i]];
    for e in 0..4 {
        let (a, b) = (k[e], k[(e + 1) % 4]);
        let n = (dist(a, b) / 0.9).round().max(1.0) as usize;
        for t in 0..n {
            let q = lerp(a, b, t as f32 / n as f32);
            if dist(q, c) > r + 0.45 {
                out.push(q);
            }
        }
    }
    out
}

/// A big plaza's lawn beds, one in each quarter.
fn plaza_beds(l: &Layout) -> Vec<(P, P)> {
    if l.w.min(l.d) < 6.0 {
        return Vec::new();
    }
    let (hw, hd) = (0.1 * l.w, 0.1 * l.d);
    [[0.27, 0.27], [0.73, 0.27], [0.73, 0.73], [0.27, 0.73]].iter().map(|f| [f[0] * l.w, f[1] * l.d]).map(|c| ([c[0] - hw, c[1] - hd], [c[0] + hw, c[1] + hd])).collect()
}

fn plaza_ground(m: &mut Mesh, g: &Game, s: &Site) {
    let l = Layout::of(s);
    let (pave, joint) = paving(look(g));
    drape_grid(m, g, rect(&l, [0.0, 0.0], [l.w, l.d]), PAVE_Y, pave, 0.35);
    // Its border, and the joints a unit apart.
    let k = [[0.06, 0.06], [l.w - 0.06, 0.06], [l.w - 0.06, l.d - 0.06], [0.06, l.d - 0.06]];
    for e in 0..4 {
        drape_band(m, g, l.world(k[e]), l.world(k[(e + 1) % 4]), 0.06, PAVE_Y + 0.002, joint);
    }
    let mut u = 1.0;
    while u < l.w - 0.3 {
        drape_band(m, g, l.world([u, 0.12]), l.world([u, l.d - 0.12]), 0.007, PAVE_Y + 0.001, joint);
        u += 1.0;
    }
    let mut v = 1.0;
    while v < l.d - 0.3 {
        drape_band(m, g, l.world([0.12, v]), l.world([l.w - 0.12, v]), 0.007, PAVE_Y + 0.001, joint);
        v += 1.0;
    }
    let (c, r) = plaza_middle(&l);
    drape_fan(m, g, &ring(&l, c, r + 0.08, 24), PAVE_TOP, joint);
    drape_fan(m, g, &ring(&l, c, r, 24), PAVE_TOP + 0.002, with([0.80, 0.78, 0.72, 1.0], mat::STONE));
    // Tree grates, and the beds' lawns.
    for q in plaza_trees(&l) {
        drape_grid(m, g, rect(&l, [q[0] - 0.1, q[1] - 0.1], [q[0] + 0.1, q[1] + 0.1]), PAVE_TOP, with([0.22, 0.22, 0.23, 1.0], mat::METAL), 0.2);
    }
    for (lo, hi) in plaza_beds(&l) {
        drape_grid(m, g, rect(&l, [lo[0] - 0.05, lo[1] - 0.05], [hi[0] + 0.05, hi[1] + 0.05]), PAVE_TOP, joint, 0.35);
        drape_grid(m, g, rect(&l, lo, hi), PAVE_TOP + 0.002, LAWN, 0.35);
    }
}

fn plaza_instances(g: &Game, s: &Site) -> Vec<Instance> {
    let l = Layout::of(s);
    let mut out = Vec::new();
    let lk = look(g);
    let (c, r) = plaza_middle(&l);
    let (piece, k) = match lk {
        0 => (PIECE_MONUMENT, (r / 0.3).clamp(1.0, 3.0)),
        1 => (PIECE_BANDSTAND, (r / 0.18).clamp(1.2, 3.0)),
        _ => (PIECE_FOUNTAIN, (0.85 * r / 0.3).clamp(0.8, 4.0)),
    };
    out.push(stand(g, &l, Model::ParkPiece(piece), c, PAVE_TOP, [0.0, -1.0], k));
    let trees = plaza_trees(&l);
    for (n, &q) in trees.iter().enumerate() {
        let kk = l.seed.wrapping_add(n * 7);
        out.push(stand(g, &l, Model::Tree(street_tree(l.seed.wrapping_add(n / 6))), q, PAVE_TOP, [hash01(kk, 3) - 0.5, 0.5], 1.15 + 0.2 * hash01(kk, 4)));
    }
    // Benches between the trees, facing in; lamps at the corners and
    // halfway along.
    let lamp = if g.year() < 1925 { PROP_GAS_LAMP } else { PROP_STREET_LIGHT };
    if l.w.min(l.d) >= 2.5 {
        let i = 0.75;
        let k = [[i, i], [l.w - i, i], [l.w - i, l.d - i], [i, l.d - i]];
        for e in 0..4 {
            let (a, b) = (k[e], k[(e + 1) % 4]);
            let inward = left(norm(sub(b, a)));
            let n = (dist(a, b) / 1.8).round().max(1.0) as usize;
            for t in 0..n {
                let q = lerp(a, b, (t as f32 + 0.5) / n as f32);
                if dist(q, c) > r + 0.35 {
                    out.push(stand(g, &l, Model::Prop(PROP_BENCH), q, PAVE_Y, inward, 1.0));
                }
            }
        }
        for (q, d) in [([0.3, 0.3], [1.0, 1.0]), ([l.w - 0.3, 0.3], [-1.0, 1.0]), ([l.w - 0.3, l.d - 0.3], [-1.0, -1.0]), ([0.3, l.d - 0.3], [1.0, -1.0])] {
            out.push(stand(g, &l, Model::Prop(lamp), q, PAVE_Y, d, 1.0));
        }
    } else {
        out.push(stand(g, &l, Model::Prop(lamp), [0.2, 0.2], PAVE_Y, [1.0, 1.0], 1.0));
    }
    // Flowers round the middle, and in the beds.
    let n = (std::f32::consts::TAU * (r + 0.16) / 0.1) as usize;
    for i in 0..n {
        let a = std::f32::consts::TAU * (i as f32 + 0.5) / n as f32;
        out.push(stand(g, &l, Model::Prop(PROP_FLOWERS), [c[0] + (r + 0.16) * a.cos(), c[1] + (r + 0.16) * a.sin()], PAVE_TOP, [a.cos(), a.sin()], 1.4));
    }
    for (lo, hi) in plaza_beds(&l) {
        let mid = lerp(lo, hi, 0.5);
        out.push(stand(g, &l, Model::Tree(street_tree(l.seed)), mid, PAVE_TOP, [0.0, 1.0], 1.6));
        for t in 0..12 {
            let a = std::f32::consts::TAU * t as f32 / 12.0;
            let q = [mid[0] + 0.42 * (hi[0] - lo[0]) * a.cos(), mid[1] + 0.42 * (hi[1] - lo[1]) * a.sin()];
            out.push(stand(g, &l, Model::Prop(PROP_FLOWERS), q, PAVE_TOP, [a.cos(), a.sin()], 1.4));
        }
    }
    out
}

/// A playground's play area: its middle and half sizes.
pub(crate) fn play_area(l: &Layout) -> (P, P) {
    // (About 30 by 20 m at most: a big playground keeps its lawn.)
    let (pw, pd) = ((l.w - 0.8).clamp(0.5, 2.0), (l.d - 0.9).clamp(0.5, 1.3));
    let lo = 0.45 + 0.5 * pd;
    let hi = l.d - 0.25 - 0.5 * pd;
    let cz = if hi > lo { (0.55 * l.d).clamp(lo, hi) } else { 0.5 * l.d };
    ([0.5 * l.w, cz], [0.5 * pw.min(l.w - 0.1), 0.5 * pd.min(l.d - 0.1)])
}

fn playground_ground(m: &mut Mesh, g: &Game, s: &Site) {
    let l = Layout::of(s);
    let lk = look(g);
    let (c, h) = play_area(&l);
    let (lo, hi) = (sub(c, h), add(c, h));
    // Sand, then bark, then the rubber matting; the path in from the
    // front. (One grid, so none of it lies under another.)
    let floor = match lk {
        0..=2 => with([0.86, 0.78, 0.58, 1.0], mat::SAND),
        3 | 4 => with([0.48, 0.34, 0.24, 1.0], mat::DIRT),
        _ => with([0.30, 0.48, 0.52, 1.0], mat::PAINT),
    };
    let path = if lk <= 1 { GRAVEL } else { WALK };
    let half = 0.07;
    drape_cells(m, g, &l, [&[lo[0], hi[0], c[0] - half, c[0] + half], &[lo[1], hi[1]]], 0.3, LAWN_Y, |q| {
        if q[0] > lo[0] && q[0] < hi[0] && q[1] > lo[1] && q[1] < hi[1] {
            floor
        } else if (q[0] - c[0]).abs() < half && q[1] < lo[1] {
            path
        } else {
            LAWN
        }
    });
    // A low fence round it, a gate in its front.
    let fence = if lk <= 2 { with([0.14, 0.15, 0.15, 1.0], mat::METAL) } else { with([0.20, 0.36, 0.24, 1.0], mat::PAINT) };
    let k = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
    let y = |q: P| ground_y(&g.map, q[0], q[1]);
    for e in 0..4 {
        let (a, b) = (k[e], k[(e + 1) % 4]);
        let n = (dist(a, b) / 0.3).ceil().max(1.0) as usize;
        for t in 0..n {
            let (q0, q1) = (lerp(a, b, t as f32 / n as f32), lerp(a, b, (t + 1) as f32 / n as f32));
            // (The gate.)
            if e == 0 && (lerp(q0, q1, 0.5)[0] - c[0]).abs() < 0.14 {
                continue;
            }
            let (w0, w1) = (l.world(q0), l.world(q1));
            let (y0, y1) = (y(w0), y(w1));
            m.beam([w0[0], y0, w0[1]], [w0[0], y0 + 0.07, w0[1]], 0.004, fence);
            for hgt in [0.035, 0.065] {
                m.beam([w0[0], y0 + hgt, w0[1]], [w1[0], y1 + hgt, w1[1]], 0.0025, fence);
            }
        }
    }
}

fn playground_instances(g: &Game, s: &Site) -> Vec<Instance> {
    let l = Layout::of(s);
    let mut out = Vec::new();
    let lk = look(g);
    let (c, h) = play_area(&l);
    let piece = if lk >= 3 { PIECE_PLAYGROUND_LATER } else { PIECE_PLAYGROUND };
    let (nx, nz) = (((2.0 * h[0]) / 0.8).floor().clamp(1.0, 2.0) as usize, 1);
    let (cw, cd) = (2.0 * h[0] / nx as f32, 2.0 * h[1] / nz as f32);
    let k = (cw.min(cd) / 0.7).clamp(0.6, 1.3);
    for j in 0..nz {
        for i in 0..nx {
            let q = [c[0] - h[0] + (i as f32 + 0.5) * cw, c[1] - h[1] + (j as f32 + 0.5) * cd];
            let d = if (i + j) % 2 == 0 { [0.0, 1.0] } else { [0.0, -1.0] };
            out.push(stand(g, &l, Model::ParkPiece(piece), q, PATH_Y, d, k));
        }
    }
    // Benches by the gate for the grown-ups, a lamp.
    let (lo, hi) = (sub(c, h), add(c, h));
    for dx in [-0.35f32, 0.35] {
        let q = [c[0] + dx, lo[1] - 0.12];
        if q[1] > 0.08 {
            out.push(stand(g, &l, Model::Prop(PROP_BENCH), q, LAWN_Y, [0.0, 1.0], 1.0));
        }
    }
    let lamp = if g.year() < 1925 { PROP_GAS_LAMP } else { PROP_STREET_LIGHT };
    if lo[1] > 0.2 {
        out.push(stand(g, &l, Model::Prop(lamp), [c[0] + 0.15, 0.1], LAWN_Y, [0.0, 1.0], 1.0));
    }
    // Trees on the lawn round it, for shade.
    let step = 0.6;
    for j in 0..(l.d / step) as usize {
        for i in 0..(l.w / step) as usize {
            let kk = l.seed.wrapping_mul(31) ^ (j * 1000 + i);
            let q = [(i as f32 + 0.5) * step + (hash01(kk, 1) - 0.5) * 0.3, (j as f32 + 0.5) * step + (hash01(kk, 2) - 0.5) * 0.3];
            let out_of_play = q[0] < lo[0] - 0.35 || q[0] > hi[0] + 0.35 || q[1] < lo[1] - 0.35 || q[1] > hi[1] + 0.35;
            let edge = q[0].min(l.w - q[0]).min(q[1]).min(l.d - q[1]);
            if out_of_play && edge > 0.25 && (q[0] - c[0]).abs() > 0.3 && hash01(kk, 5) < 0.55 {
                out.push(stand(g, &l, Model::Tree(street_tree(kk)), q, LAWN_Y, [hash01(kk, 3) - 0.5, 0.5], 1.3 + 0.5 * hash01(kk, 4)));
            }
        }
    }
    out
}

/// A ball diamond: home plate, the foul lines' directions (along the
/// frame's axes, into the field), the base path's length, and the
/// outfield fence's radius from home.
pub(crate) struct Diamond {
    pub home: P,
    pub f1: P,
    pub f3: P,
    pub base: f32,
    pub fence: f32,
}

impl Diamond {
    fn diag(&self) -> P {
        norm(add(self.f1, self.f3))
    }
    /// The pitcher's mound.
    fn mound(&self) -> P {
        add(self.home, mul(self.diag(), 0.672 * self.base * std::f32::consts::SQRT_2))
    }
    /// The bases: first, second, third.
    fn bases(&self) -> [P; 3] {
        [add(self.home, mul(self.f1, self.base)), add(self.home, mul(add(self.f1, self.f3), self.base)), add(self.home, mul(self.f3, self.base))]
    }
    /// The infield's dirt: from home out along the foul lines to the arc
    /// round the mound.
    fn infield(&self) -> Vec<P> {
        let (m, r) = (self.mound(), 1.05 * self.base);
        let cut = |f: P| {
            let a = dot(sub(m, self.home), f);
            let perp = dist(add(self.home, mul(f, a)), m);
            add(self.home, mul(f, a + (r * r - perp * perp).max(0.0).sqrt()))
        };
        let (p1, p3) = (cut(self.f1), cut(self.f3));
        let ang = |p: P| (p[1] - m[1]).atan2(p[0] - m[0]);
        let (a1, mut a3) = (ang(p1), ang(p3));
        // The long way round, through the outfield.
        let mid = ang(add(m, self.diag()));
        let within = |a: f32, b: f32, x: f32| {
            let (b, x) = ((b - a).rem_euclid(std::f32::consts::TAU), (x - a).rem_euclid(std::f32::consts::TAU));
            x < b
        };
        if !within(a1, a3, mid) {
            a3 -= std::f32::consts::TAU;
        }
        let span = if a3 >= a1 { a3 - a1 } else { a3 - a1 + std::f32::consts::TAU };
        let mut out = vec![self.home, p1];
        for k in 1..16 {
            let a = a1 + span * k as f32 / 16.0;
            out.push([m[0] + r * a.cos(), m[1] + r * a.sin()]);
        }
        out.push(p3);
        out
    }
    /// The outfield fence, foul line to foul line.
    fn arc(&self, r: f32, n: usize) -> Vec<P> {
        (0..=n).map(|k| k as f32 / n as f32 * std::f32::consts::FRAC_PI_2).map(|a| add(self.home, add(mul(self.f1, r * a.cos()), mul(self.f3, r * a.sin())))).collect()
    }
}

/// The diamonds ball fields have room for: the ground cut into fields 4
/// to 6 units (65 to 100 m) square, each with home toward the middle so
/// they fan out from it (one alone: home at its front corner).
pub(crate) fn diamonds(l: &Layout) -> Vec<Diamond> {
    let n = |len: f32| ((len / 5.0).round() as usize).min((len / 4.0).floor() as usize).max(1);
    let (nx, nz) = (n(l.w), n(l.d));
    let (cw, cd) = (l.w / nx as f32, l.d / nz as f32);
    let mut out = Vec::new();
    for j in 0..nz {
        for i in 0..nx {
            let (x0, z0) = (i as f32 * cw, j as f32 * cd);
            let west = if nx == 1 { true } else { x0 + 0.5 * cw >= 0.5 * l.w };
            let front = if nz == 1 { true } else { z0 + 0.5 * cd >= 0.5 * l.d };
            let inset = 0.35;
            let hx = if west { x0 + inset } else { x0 + cw - inset };
            let hz = if front { z0 + inset } else { z0 + cd - inset };
            let f1 = [if west { 1.0 } else { -1.0 }, 0.0];
            let f3 = [0.0, if front { 1.0 } else { -1.0 }];
            let f = cw.min(cd);
            out.push(Diamond { home: [hx, hz], f1, f3, base: (0.26 * f).min(1.7), fence: f - inset - 0.3 });
        }
    }
    out
}

fn fields_ground(m: &mut Mesh, g: &Game, s: &Site) {
    let l = Layout::of(s);
    drape_grid(m, g, rect(&l, [0.0, 0.0], [l.w, l.d]), LAWN_Y, LAWN, 0.35);
    let mown = with([0.38, 0.62, 0.30, 1.0], mat::GRASS);
    let dirt = with([0.64, 0.45, 0.31, 1.0], mat::DIRT);
    let chalk = with([0.95, 0.95, 0.92, 1.0], mat::PAINT);
    let w = |ps: &[P]| ps.iter().map(|&q| l.world(q)).collect::<Vec<P>>();
    for dm in diamonds(&l) {
        // Fair ground, mown; the infield's dirt and grass; the mound and
        // home's circle; the bases; the foul lines.
        let mut fair = vec![dm.home];
        fair.extend(dm.arc(dm.fence - 0.02, 20));
        drape_fan(m, g, &w(&fair), LAWN_Y + 0.006, mown);
        drape_fan(m, g, &w(&dm.infield()), LAWN_Y + 0.012, dirt);
        let [b1, b2, b3] = dm.bases();
        let mid = lerp(dm.home, b2, 0.5);
        let grass: Vec<P> = [dm.home, b1, b2, b3].iter().map(|&q| add(mid, mul(sub(q, mid), 0.8))).collect();
        drape_fan(m, g, &w(&grass), LAWN_Y + 0.018, mown);
        drape_fan(m, g, &ring(&l, dm.mound(), 0.09 * dm.base, 12), LAWN_Y + 0.024, dirt);
        drape_fan(m, g, &ring(&l, dm.home, 0.2 * dm.base, 14), LAWN_Y + 0.024, dirt);
        for b in [b1, b2, b3, dm.home] {
            drape_grid(m, g, rect(&l, sub(b, [0.025, 0.025]), add(b, [0.025, 0.025])), LAWN_Y + 0.03, chalk, 0.1);
        }
        for f in [dm.f1, dm.f3] {
            drape_band(m, g, l.world(dm.home), l.world(add(dm.home, mul(f, dm.fence))), 0.012, LAWN_Y + 0.028, chalk);
        }
        // The outfield fence.
        let fence = with([0.18, 0.32, 0.22, 1.0], mat::PAINT);
        let arc = w(&dm.arc(dm.fence, 24));
        for k in 0..arc.len() - 1 {
            let (a, b) = (arc[k], arc[k + 1]);
            let (ya, yb) = (ground_y(&g.map, a[0], a[1]), ground_y(&g.map, b[0], b[1]));
            let inside = l.world(dm.home);
            let iy = ground_y(&g.map, inside[0], inside[1]);
            m.quad_out([a[0], ya, a[1]], [b[0], yb, b[1]], [b[0], yb + 0.07, b[1]], [a[0], ya + 0.07, a[1]], fence, [inside[0], iy + 0.03, inside[1]]);
            m.quad_out([a[0], ya, a[1]], [b[0], yb, b[1]], [b[0], yb + 0.07, b[1]], [a[0], ya + 0.07, a[1]], fence, add3_out(a, b, inside, iy));
        }
    }
}

/// A point beyond a fence's stretch a to b, away from the inside point, to
/// face its other side out.
fn add3_out(a: P, b: P, inside: P, iy: f32) -> [f32; 3] {
    let m = lerp(a, b, 0.5);
    let o = add(m, sub(m, inside));
    [o[0], iy + 0.03, o[1]]
}

fn fields_instances(g: &Game, s: &Site) -> Vec<Instance> {
    let l = Layout::of(s);
    let mut out = Vec::new();
    let lk = look(g);
    let ds = diamonds(&l);
    for dm in &ds {
        let k = (dm.base / 1.2).clamp(0.8, 1.4);
        out.push(stand(g, &l, Model::ParkPiece(PIECE_BACKSTOP), dm.home, LAWN_Y, mul(dm.diag(), -1.0), k));
        // Bleachers along the lines from home, outside them, facing in.
        out.push(stand(g, &l, Model::ParkPiece(PIECE_BLEACHERS), add(add(dm.home, mul(dm.f1, 0.6 * dm.base)), mul(dm.f3, -0.26)), LAWN_Y, mul(dm.f3, -1.0), k));
        out.push(stand(g, &l, Model::ParkPiece(PIECE_BLEACHERS), add(add(dm.home, mul(dm.f3, 0.6 * dm.base)), mul(dm.f1, -0.26)), LAWN_Y, mul(dm.f1, -1.0), k));
        // Lit for night games from the 1950s.
        if lk >= 3 {
            let km = (dm.fence / 2.0).clamp(1.2, 2.5);
            let r = dm.fence + 0.12;
            let a = 0.35f32;
            for q in [
                add(add(dm.home, mul(dm.f1, 0.55 * dm.fence)), mul(dm.f3, -0.2)),
                add(add(dm.home, mul(dm.f3, 0.55 * dm.fence)), mul(dm.f1, -0.2)),
                add(dm.home, add(mul(dm.f1, r * a.cos()), mul(dm.f3, r * a.sin()))),
                add(dm.home, add(mul(dm.f1, r * a.sin()), mul(dm.f3, r * a.cos()))),
            ] {
                out.push(stand(g, &l, Model::ParkPiece(PIECE_MAST), q, LAWN_Y, sub(dm.mound(), q), km));
            }
        }
    }
    // Trees on the ground the fields leave.
    let clear = |q: P| ds.iter().all(|dm| {
        let r = sub(q, dm.home);
        let (a, b) = (dot(r, dm.f1), dot(r, dm.f3));
        // Outside its fence, or behind home and the bleachers.
        (a < -0.45 || b < -0.45 || a.hypot(b) > dm.fence + 0.35) && dist(q, dm.home) > 0.6
    });
    let step = 0.7;
    for j in 0..(l.d / step) as usize {
        for i in 0..(l.w / step) as usize {
            let kk = l.seed.wrapping_mul(37) ^ (j * 1000 + i);
            let q = [(i as f32 + 0.5) * step + (hash01(kk, 1) - 0.5) * 0.3, (j as f32 + 0.5) * step + (hash01(kk, 2) - 0.5) * 0.3];
            let edge = q[0].min(l.w - q[0]).min(q[1]).min(l.d - q[1]);
            if edge > 0.2 && clear(q) && hash01(kk, 5) < 0.5 {
                out.push(stand(g, &l, Model::Tree(street_tree(kk)), q, LAWN_Y, [hash01(kk, 3) - 0.5, 0.5], 1.3 + 0.5 * hash01(kk, 4)));
            }
        }
    }
    out
}

/// The ground's height at p, or higher close by (within r): what's draped
/// over it stays over the ground between its corners, where the ground
/// bends (a bank, a terrace's edge).
fn high_y(g: &Game, p: P, r: f32) -> f32 {
    [[0.0, 0.0], [r, 0.0], [-r, 0.0], [0.0, r], [0.0, -r]].iter().map(|d| ground_y(&g.map, p[0] + d[0], p[1] + d[1])).fold(f32::MIN, f32::max)
}

/// A park's ground as one grid over its frame, each cell coloured by what
/// lies at its middle (so nothing on it lies under another, to show
/// through where the ground bends): cut along u and along v at `cuts`,
/// and every `cell` or so between.
fn drape_cells(m: &mut Mesh, g: &Game, l: &Layout, [us, vs]: [&[f32]; 2], cell: f32, dy: f32, col: impl Fn(P) -> Rgba) {
    let split = |cuts: &[f32], len: f32| {
        let mut c: Vec<f32> = cuts.iter().copied().filter(|x| *x > 0.0 && *x < len).chain([0.0, len]).collect();
        c.sort_by(f32::total_cmp);
        c.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let mut out = vec![0.0];
        for w in c.windows(2) {
            let n = ((w[1] - w[0]) / cell).ceil().max(1.0) as usize;
            out.extend((1..=n).map(|k| w[0] + (w[1] - w[0]) * k as f32 / n as f32));
        }
        out
    };
    let (xs, zs) = (split(us, l.w), split(vs, l.d));
    let row: Vec<Vec<[f32; 3]>> = zs
        .iter()
        .map(|&v| {
            xs.iter()
                .map(|&u| {
                    let p = l.world([u, v]);
                    [p[0], high_y(g, p, 0.5 * cell) + dy, p[1]]
                })
                .collect()
        })
        .collect();
    for j in 0..zs.len() - 1 {
        for i in 0..xs.len() - 1 {
            let (a, b, c, d) = (row[j][i], row[j][i + 1], row[j + 1][i + 1], row[j + 1][i]);
            let colour = col([0.5 * (xs[i] + xs[i + 1]), 0.5 * (zs[j] + zs[j + 1])]);
            let below = [0.25 * (a[0] + b[0] + c[0] + d[0]), 0.25 * (a[1] + b[1] + c[1] + d[1]) - 1.0, 0.25 * (a[2] + b[2] + c[2] + d[2])];
            m.quad_out(a, b, c, d, colour, below);
        }
    }
}

/// A quad draped over the ground in cells about `cell` across.
fn drape_grid(m: &mut Mesh, g: &Game, q: [P; 4], dy: f32, col: Rgba, cell: f32) {
    let nx = (dist(q[0], q[1]).max(dist(q[3], q[2])) / cell).ceil().max(1.0) as usize;
    let nz = (dist(q[0], q[3]).max(dist(q[1], q[2])) / cell).ceil().max(1.0) as usize;
    let pt = |i: usize, j: usize| {
        let (u, v) = (i as f32 / nx as f32, j as f32 / nz as f32);
        let p = lerp(lerp(q[0], q[1], u), lerp(q[3], q[2], u), v);
        [p[0], high_y(g, p, 0.5 * cell) + dy, p[1]]
    };
    let row: Vec<Vec<[f32; 3]>> = (0..=nz).map(|j| (0..=nx).map(|i| pt(i, j)).collect()).collect();
    for j in 0..nz {
        for i in 0..nx {
            let (a, b, c, d) = (row[j][i], row[j][i + 1], row[j + 1][i + 1], row[j + 1][i]);
            let below = [0.25 * (a[0] + b[0] + c[0] + d[0]), 0.25 * (a[1] + b[1] + c[1] + d[1]) - 1.0, 0.25 * (a[2] + b[2] + c[2] + d[2])];
            m.quad_out(a, b, c, d, col, below);
        }
    }
}

/// A band from a to b, `half` each side, draped over the ground.
fn drape_band(m: &mut Mesh, g: &Game, a: P, b: P, half: f32, dy: f32, col: Rgba) {
    let n = mul(left(norm(sub(b, a))), half);
    // Its ends run on a little, to meet the next.
    let e = mul(norm(sub(b, a)), 0.5 * half);
    let (a, b) = (sub(a, e), add(b, e));
    drape_grid(m, g, [sub(a, n), sub(b, n), add(b, n), add(a, n)], dy, col, 0.4);
}

/// A level shape at height y: a fan from its middle.
fn flat_fan(m: &mut Mesh, edge: &[P], y: f32, col: Rgba) {
    let mid = edge.iter().fold([0.0, 0.0], |acc, q| add(acc, mul(*q, 1.0 / edge.len() as f32)));
    for k in 0..edge.len() {
        let (a, b) = (edge[k], edge[(k + 1) % edge.len()]);
        m.tri_out([mid[0], y, mid[1]], [a[0], y, a[1]], [b[0], y, b[1]], col, [mid[0], y - 1.0, mid[1]]);
    }
}

/// A shape draped over the ground: a fan from its middle, in rings so it
/// follows the ground.
fn drape_fan(m: &mut Mesh, g: &Game, edge: &[P], dy: f32, col: Rgba) {
    let mid = edge.iter().fold([0.0, 0.0], |acc, q| add(acc, mul(*q, 1.0 / edge.len() as f32)));
    let rings = (edge.iter().map(|&q| dist(q, mid)).fold(0.0f32, f32::max) / 0.5).ceil().max(1.0) as usize;
    let pt = |q: P| [q[0], high_y(g, q, 0.2) + dy, q[1]];
    let n = edge.len();
    for k in 0..n {
        let (e0, e1) = (edge[k], edge[(k + 1) % n]);
        for r in 0..rings {
            let (t0, t1) = (r as f32 / rings as f32, (r + 1) as f32 / rings as f32);
            let (a0, a1, b0, b1) = (lerp(mid, e0, t0), lerp(mid, e1, t0), lerp(mid, e0, t1), lerp(mid, e1, t1));
            let below = |p: [f32; 3]| [p[0], p[1] - 1.0, p[2]];
            if r == 0 {
                let c = pt(mid);
                m.tri_out(c, pt(b0), pt(b1), col, below(c));
            } else {
                let c = pt(lerp(a0, b1, 0.5));
                m.quad_out(pt(a0), pt(b0), pt(b1), pt(a1), col, below(c));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(w: f32, d: f32) -> Site {
        let mut g = Game::on(era_world::Map::flat(9, [128.0, 128.0]));
        g.own_all();
        g.money = 1e7;
        assert!(g.build_way(&straight([10.0, 40.0], [100.0, 40.0]), era_world::net::Way::Street, false).problem.is_none());
        g.build_area(Service::CityPark, [20.0, 40.7], [20.0 + w, 40.5 + d]).unwrap().site
    }

    #[test]
    fn a_city_park_has_paths_to_its_heart_trees_off_them_and_a_pond_when_big() {
        let small = Layout::of(&site(4.0, 4.0));
        assert!(small.pond.is_none() && !small.paths.is_empty());
        let big = Layout::of(&site(24.0, 18.0));
        let pond = big.pond.as_ref().expect("a big park has a pond");
        for &q in pond {
            assert!(q[0] > 0.5 && q[0] < big.w - 0.5 && q[1] > 0.5 && q[1] < big.d - 0.5, "the pond stays inside: {q:?}");
        }
        let trees = trees(&big);
        assert!(trees.len() > 100, "{} trees", trees.len());
        for (q, ..) in &trees {
            assert!(big.off_path(*q) > 0.1 && !big.by_pond(*q, 0.2), "a tree on a path or in the pond at {q:?}");
        }
        // Some lawn is left open.
        let area = big.w * big.d;
        assert!((trees.len() as f32) < 0.6 * area / 0.25, "{} trees on {area}", trees.len());
    }
}
