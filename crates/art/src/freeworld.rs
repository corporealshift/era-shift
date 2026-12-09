//! Drawing the free world (stage 3): the ground straight from the height
//! field, the water over it, the land around the map, and woods from the
//! woods field. Heights are drawn with the shore line at y = 0, the water
//! at `WATER_Y`, as in the tile game.

use crate::mesh::{darken, mat, mix, with, Mesh, Rgba};
use crate::models::{CONIFERS, TREE_VARIANTS};
use crate::scene::Instance;
use crate::terrain::{hash, hash01, WATER_Y};
use crate::Model;
use era_world::water::{SHORE, WATER_LEVEL};
use era_world::{Map, SIZE};

const GRASS: Rgba = with([0.42, 0.58, 0.30, 1.0], mat::GRASS);
const SAND: Rgba = with([0.80, 0.74, 0.55, 1.0], mat::SAND);
const BED: Rgba = with([0.55, 0.50, 0.38, 1.0], mat::SAND);
const WATER: Rgba = [0.20, 0.42, 0.60, 1.0];
const ROCK: Rgba = [0.52, 0.50, 0.46, 1.0];

/// Drawn height of a ground height: the shore line at 0.
pub fn draw_y(h: f32) -> f32 {
    h - SHORE
}

/// The drawn ground height at any point (the ground as drawn: see
/// `Ground::look`).
pub fn ground_y(map: &Map, x: f32, z: f32) -> f32 {
    draw_y(map.ground.drawn().sample([x, z]))
}

/// The drawn surface at a point: the ground, or the water over it.
pub fn surface_y(map: &Map, x: f32, z: f32) -> f32 {
    ground_y(map, x, z).max(WATER_Y)
}

/// The ground: one vertex per height sample, coloured by what the land is
/// (sand at the water's edge, the beds under water, bare rock on steep
/// hillsides, darker under woods); and the water surface over it.
pub fn terrain(map: &Map) -> Mesh {
    let mut m = Mesh::new();
    let f = map.ground.drawn();
    let shores = shore_distances(map);
    let shore = |k: usize| shores[k];
    for j in 0..f.ny {
        for i in 0..f.nx {
            let p = f.pos(i, j);
            let h = f.at(i, j);
            let g = f.gradient(p);
            let n = era_art_norm([-g[0], 1.0, -g[1]]);
            let k = j * f.nx + i;
            let grass = mix(GRASS, [0.50, 0.62, 0.32, 1.0], hash01(k, 1) * 0.15);
            let d = shore(k);
            let c = if h < WATER_LEVEL {
                mix(SAND, BED, ((WATER_LEVEL - h) / 0.3).min(1.0))
            } else if d < 0.7 {
                mix(grass, SAND, 0.75 * (1.0 - d / 0.7).clamp(0.0, 1.0) + 0.0)
            } else {
                let woods = map.ground.woods.sample(p);
                // The slope from the gradient already taken (as Ground::slope).
                let steep = (((g[0] * g[0] + g[1] * g[1]).sqrt() - 0.5) / 0.4).clamp(0.0, 1.0);
                mix(darken(grass, 1.0 - 0.18 * woods), ROCK, steep * 0.7)
            };
            m.positions.push([p[0], draw_y(h), p[1]]);
            m.normals.push(n);
            m.colors.push(c);
        }
    }
    for j in 0..f.ny - 1 {
        for i in 0..f.nx - 1 {
            let a = (j * f.nx + i) as u32;
            let b = a + 1;
            let d = a + f.nx as u32;
            let c = d + 1;
            m.indices.extend_from_slice(&[a, d, b, b, d, c]);
        }
    }
    // The water: one sheet over the whole map at the water line; dry land
    // stands above it.
    m.flat(-0.5, -0.5, SIZE[0] + 0.5, SIZE[1] + 0.5, WATER_Y, WATER);
    m
}

/// How far each height sample lies from the water's edge. The water's
/// shapes are fixed when the map is made, so this is worked out once per
/// map and kept: it was two thirds of the ground's redraw, which comes
/// round with every road built.
fn shore_distances(map: &Map) -> std::rc::Rc<Vec<f32>> {
    use std::cell::RefCell;
    use std::rc::Rc;
    thread_local! {
        static KEPT: RefCell<Option<(u64, Rc<Vec<f32>>)>> = const { RefCell::new(None) };
    }
    let f = &map.ground.height;
    let mut h: u64 = 1469598103934665603;
    let mut mixk = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(1099511628211);
    };
    mixk(f.nx as u64 ^ ((f.ny as u64) << 32));
    mixk(f.step.to_bits() as u64);
    let w = &map.water;
    for p in w.sea.iter().chain(w.rivers.iter().flat_map(|r| r.line.iter())).chain(w.lakes.iter().flatten()) {
        mixk(p[0].to_bits() as u64 ^ ((p[1].to_bits() as u64) << 32));
    }
    for r in &w.rivers {
        mixk(r.width.to_bits() as u64 ^ (r.line.len() as u64) << 32);
    }
    mixk(w.sea.len() as u64 ^ (w.lakes.len() as u64) << 32);
    KEPT.with(|kept| {
        if let Some((k, d)) = kept.borrow().as_ref()
            && *k == h
        {
            return d.clone();
        }
        let mut d = Vec::with_capacity(f.nx * f.ny);
        for j in 0..f.ny {
            for i in 0..f.nx {
                d.push(w.edge_distance(f.pos(i, j)));
            }
        }
        let d = Rc::new(d);
        *kept.borrow_mut() = Some((h, d.clone()));
        d
    })
}

fn era_art_norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// The land and sea out to the horizon beyond the map's edges: the sea
/// carries on past the coast, the land past everything else.
pub fn surroundings(map: &Map) -> Mesh {
    let mut m = Mesh::new();
    let far = 400.0;
    let (w, h) = (SIZE[0], SIZE[1]);
    let grass = darken(GRASS, 0.95);
    // A strip along each edge: water where the map's edge is under water.
    let n = 64;
    for k in 0..n {
        let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        for side in 0..4 {
            let (p, q, out) = match side {
                0 => ([t0 * w, 0.0], [t1 * w, 0.0], [0.0, -far]),
                1 => ([t0 * w, h], [t1 * w, h], [0.0, far]),
                2 => ([0.0, t0 * h], [0.0, t1 * h], [-far, 0.0]),
                _ => ([w, t0 * h], [w, t1 * h], [far, 0.0]),
            };
            let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let wet = map.wet([mid[0].clamp(0.5, w - 0.5), mid[1].clamp(0.5, h - 0.5)]);
            let (y, c) = if wet { (WATER_Y, WATER) } else { (ground_y(map, mid[0], mid[1]).max(0.0), grass) };
            let a = [p[0], y, p[1]];
            let b = [q[0], y, q[1]];
            let c2 = [q[0] + out[0], y, q[1] + out[1]];
            let d = [p[0] + out[0], y, p[1] + out[1]];
            m.quad_out(a, b, c2, d, c, [mid[0], y - 1.0, mid[1]]);
        }
    }
    // The corners out to the horizon, as the map's corner nearest them.
    for (x0, z0, cx, cz) in [(-far, -far, 0.5, 0.5), (w, -far, w - 0.5, 0.5), (-far, h, 0.5, h - 0.5), (w, h, w - 0.5, h - 0.5)] {
        let (y, c) = if map.wet([cx, cz]) { (WATER_Y, WATER) } else { (0.0, grass) };
        m.flat(x0, z0, x0 + far, z0 + far, y, c);
    }
    m
}

/// Trees in the woods: a few per unit of land, more where the woods are
/// thick, conifers on the hills.
/// `clear` marks where the ways run (no trees there).
pub fn trees(map: &Map, clear: &era_world::ground::Field) -> Vec<Instance> {
    let mut out = Vec::new();
    for j in 0..SIZE[1] as usize {
        for i in 0..SIZE[0] as usize {
            let k = j * SIZE[0] as usize + i;
            let c = [i as f32 + 0.5, j as f32 + 0.5];
            let woods = map.ground.woods.sample(c);
            if woods < 0.05 || hash01(k, 11) > woods.min(0.9) + 0.05 {
                continue;
            }
            let n = 1 + (hash(k, 12) % 3) as usize + (woods * 5.0) as usize;
            for t in 0..n {
                let p = [c[0] + hash01(k, 20 + t as u32) * 0.9 - 0.45, c[1] + hash01(k, 30 + t as u32) * 0.9 - 0.45];
                let h = map.height(p);
                if h < SHORE + 0.01 || clear.sample(p) > 0.05 || map.water.edge_distance(p) < 0.6 {
                    continue;
                }
                let hill = h - SHORE;
                let variety = if woods > 0.3 && (hill > 0.6 || hash01(k, 80 + t as u32) < 0.4) {
                    CONIFERS[(hash(k, 90 + t as u32) % 2) as usize]
                } else {
                    (hash(k, 40 + t as u32) % TREE_VARIANTS as u32) as u8
                };
                let mut tr = Instance::new(Model::Tree(variety), [p[0], draw_y(h), p[1]], hash01(k, 50 + t as u32) * 6.0);
                let s = 0.8 + 0.6 * hash01(k, 60 + t as u32) + 0.3 * woods;
                tr.scale = [s, s, s];
                out.push(tr);
            }
        }
    }
    out
}
