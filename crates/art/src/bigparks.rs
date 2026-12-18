//! City parks laid out over an area (`era_world::parks`), drawn whole: a
//! mown lawn; paths in from its entrances to a plaza at its heart with the
//! era's centrepiece (the soldiers' monument, the bandstand, then the
//! fountain) and, in a bigger one, a loop of path just inside its edge; a
//! pond in a big one, reeds round it; groves of trees on the open lawn and
//! a row along the loop; benches and lamps along the paths. All of it is
//! laid out from the site alone, so it is the same each time it's drawn.

use crate::freeworld::ground_y;
use crate::mesh::{mat, with, Mesh, Rgba};
use crate::models::{CONIFERS, PIECE_BANDSTAND, PIECE_FOUNTAIN, PIECE_MONUMENT, PROP_BENCH, PROP_FLOWERS, PROP_GAS_LAMP, PROP_STREET_LIGHT, TREE_VARIANTS};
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
fn trees(l: &Layout) -> Vec<(P, u8, f32, f32)> {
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

/// The ground of a city park: its lawn, paths and plaza, and its pond.
pub(crate) fn park_ground(m: &mut Mesh, g: &Game, s: &Site) {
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
        // The water lies level, just over the highest of its bed (dug out
        // below its rim, `Game::shape_park`).
        let water: Vec<P> = p.iter().map(|&q| w(q)).collect();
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
        let y = if y > f32::MIN { y + 0.025 } else { water.iter().map(|q| ground_y(&g.map, q[0], q[1])).fold(f32::MAX, f32::min) - 0.025 };
        flat_fan(m, &water, y, WATER);
    }
}

/// What stands in a city park: its trees, its centrepiece, benches and
/// lamps along the paths, flowers round the plaza, reeds round the pond.
pub(crate) fn park_instances(g: &Game, s: &Site) -> Vec<Instance> {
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

/// A quad draped over the ground in cells about `cell` across.
fn drape_grid(m: &mut Mesh, g: &Game, q: [P; 4], dy: f32, col: Rgba, cell: f32) {
    let nx = (dist(q[0], q[1]).max(dist(q[3], q[2])) / cell).ceil().max(1.0) as usize;
    let nz = (dist(q[0], q[3]).max(dist(q[1], q[2])) / cell).ceil().max(1.0) as usize;
    let pt = |i: usize, j: usize| {
        let (u, v) = (i as f32 / nx as f32, j as f32 / nz as f32);
        let p = lerp(lerp(q[0], q[1], u), lerp(q[3], q[2], u), v);
        [p[0], ground_y(&g.map, p[0], p[1]) + dy, p[1]]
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
    let pt = |q: P| [q[0], ground_y(&g.map, q[0], q[1]) + dy, q[1]];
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
