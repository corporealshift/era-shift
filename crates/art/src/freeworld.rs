//! Drawing the free world (stage 3): the ground straight from the height
//! field, the water over it, the land around the map, and woods from the
//! woods field. Heights are drawn with the shore line at y = 0, the water
//! at `WATER_Y`, as in the tile game.

use crate::mesh::{darken, mat, mix, with, Mesh, Rgba};
use crate::models::{CONIFERS, PROP_BUSH, TREE_VARIANTS};
use crate::scene::Instance;
use crate::terrain::{hash, hash01, WATER_Y};
use crate::Model;
use era_world::water::{SHORE, WATER_LEVEL};
use era_world::Map;
use std::collections::HashMap;
use std::sync::Arc;

type P = era_world::geom::P;

const GRASS: Rgba = with([0.42, 0.58, 0.30, 1.0], mat::GRASS);
const GRASS_VALLEY: Rgba = with([0.35, 0.55, 0.25, 1.0], mat::GRASS);
const SAND: Rgba = with([0.80, 0.74, 0.55, 1.0], mat::SAND);
const BED: Rgba = with([0.55, 0.50, 0.38, 1.0], mat::SAND);
const RIVER_BED: Rgba = with([0.28, 0.26, 0.21, 1.0], mat::BALLAST);
const BANK_EARTH: Rgba = with([0.46, 0.41, 0.30, 1.0], mat::DIRT);
const WATER: Rgba = [0.20, 0.42, 0.60, 1.0];
const ROCK: Rgba = with([0.48, 0.46, 0.42, 1.0], mat::STONE);
const ROCK_DARK: Rgba = with([0.33, 0.32, 0.31, 1.0], mat::STONE);
const ALPINE_TURF: Rgba = with([0.44, 0.48, 0.34, 1.0], mat::GRASS);
const PEAK_SNOW: Rgba = with([0.90, 0.92, 0.95, 1.0], mat::PLAIN);
/// Muddy floodwater, silt-brown (see `flood`).
const FLOODWATER: Rgba = with([0.40, 0.36, 0.27, 1.0], mat::FLOOD);

/// Surface colour for a terrain vertex (shared between `freeworld` chunks and `beyond` horizon tiles).
/// Distinguishes carved pebble riverbeds & earthy riverbanks from coastal sand beaches,
/// renders stratified granite cliff faces on steep slopes, and dusts alpine peaks (> 10.4u).
pub(crate) fn ground_colour(h: f32, slope: f32, open_d: f32, riv_d: f32, woods: f32, speckle: f32) -> Rgba {
    let valley_t = (1.0 - (riv_d / 12.0).clamp(0.0, 1.0)) * 0.55;
    let grass_base = mix(GRASS, GRASS_VALLEY, valley_t);
    let grass = mix(grass_base, [0.50, 0.62, 0.32, 1.0], speckle * 0.15);
    let steep = ((slope - 0.38) / 0.40).clamp(0.0, 1.0);
    let is_river_side = riv_d < open_d;
    if h < WATER_LEVEL {
        let depth = ((WATER_LEVEL - h) / 0.55).clamp(0.0, 1.0);
        if is_river_side {
            mix(BANK_EARTH, RIVER_BED, depth)
        } else {
            mix(SAND, BED, depth)
        }
    } else if !is_river_side && open_d < 1.1 && steep < 0.48 {
        // Sandy coastal / lake beach transitioning into grass.
        let sand_t = 0.78 * (1.0 - open_d / 1.1).clamp(0.0, 1.0) * (1.0 - steep / 0.48);
        mix(grass, SAND, sand_t)
    } else if is_river_side && riv_d < 2.2 {
        // Natural earthy/pebble riverbank rising smoothly into lush valley meadow.
        let bank_t = 0.80 * (1.0 - riv_d / 2.2).clamp(0.0, 1.0);
        let c = mix(darken(grass, 1.0 - 0.16 * woods), BANK_EARTH, bank_t);
        mix(c, ROCK, (steep * 0.7).clamp(0.0, 1.0))
    } else {
        let alpine = ((h - 6.0) / 3.8).clamp(0.0, 1.0);
        let base_turf = mix(darken(grass, 1.0 - 0.18 * woods), ALPINE_TURF, alpine * 0.75);
        // Subtle geological rock strata on steep cliffs & canyon walls.
        let strata = (0.5 + 0.5 * (h * 2.4 + speckle * 2.0).sin()) * 0.35;
        let sheer = ((slope - 0.75) / 0.65).clamp(0.0, 1.0);
        let cliff_col = mix(ROCK, ROCK_DARK, (sheer * 0.65 + strata).clamp(0.0, 1.0));
        let rock_mix = (steep * 0.92 + alpine * 0.35).clamp(0.0, 1.0);
        let mut col = mix(base_turf, cliff_col, rock_mix);
        // Keep stone material roughness on exposed steep rock faces.
        if rock_mix > 0.55 {
            col[3] = ROCK[3];
        }
        // High alpine summit snow caps above ~10.4u on upper ridges, leaving dramatic dark rocky peaks & cliffs exposed.
        let snow_line = 10.4 + (speckle - 0.5) * 1.1;
        let peak_snow = ((h - snow_line) / 2.8).clamp(0.0, 1.0) * (1.0 - ((slope - 0.55) / 0.55).clamp(0.0, 1.0));
        if peak_snow > 0.01 {
            col = mix(col, PEAK_SNOW, peak_snow);
            if peak_snow > 0.45 {
                col[3] = PEAK_SNOW[3];
            }
        }
        col
    }
}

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
/// hillsides, darker under woods); and the water surface over it. The
/// whole map at once (tests and pictures; the game draws it in chunks, see
/// `terrain_chunk`).
pub fn terrain(map: &Map) -> Mesh {
    let f = map.ground.drawn();
    let shores = shore_distances(map);
    let mut m = ground_patch(map, [0, 0], [f.nx - 1, f.ny - 1], 1, false, &|i, j| shores[j * f.nx + i]);
    // The water: one sheet over the whole map at the water line; dry land
    // stands above it.
    m.append(&water_sheet(map), 0.0, [0.0, 0.0, 0.0]);
    m
}

/// The water: one sheet over the whole map at the water line; dry land
/// stands above it.
pub fn water_sheet(map: &Map) -> Mesh {
    let mut m = Mesh::new();
    let size = map.size();
    m.flat(-0.5, -0.5, size[0] + 0.5, size[1] + 0.5, WATER_Y, WATER);
    m
}

/// The side of a square of ground drawn as one mesh, in units.
pub const CHUNK: f32 = 64.0;

/// Coarser ground for chunks farther off: their samples this many
/// height samples apart (each a power of two), by `lod`.
pub const STRIDES: [usize; 4] = [1, 2, 4, 8];

/// The chunks across and down a map.
pub fn chunks(map: &Map) -> (i32, i32) {
    let s = map.size();
    ((s[0] / CHUNK).ceil().max(1.0) as i32, (s[1] / CHUNK).ceil().max(1.0) as i32)
}

/// A chunk's ground samples: the first and last across and down (the
/// last shared with the next chunk, so they meet).
pub fn chunk_samples(map: &Map, (cx, cz): (i32, i32)) -> ([usize; 2], [usize; 2]) {
    let f = map.ground.drawn();
    let per = (CHUNK / f.step).round() as usize;
    let lo = [cx.max(0) as usize * per, cz.max(0) as usize * per];
    let hi = [(lo[0] + per).min(f.nx - 1), (lo[1] + per).min(f.ny - 1)];
    (lo, hi)
}

/// A content key for a chunk's ground: its drawn heights and woods, and
/// the water (so it is drawn again only when one of those changes there).
pub fn chunk_key(map: &Map, chunk: (i32, i32)) -> u64 {
    let f = map.ground.drawn();
    let (lo, hi) = chunk_samples(map, chunk);
    let mut h: u64 = 1469598103934665603 ^ water_key(map);
    let mut mixk = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(1099511628211);
    };
    for j in lo[1]..=hi[1] {
        for v in &f.v[j * f.nx + lo[0]..=j * f.nx + hi[0]] {
            mixk(v.to_bits() as u64);
        }
    }
    let w = &map.ground.woods;
    let (x0, x1) = ((lo[0] as f32 * f.step / w.step) as usize, ((hi[0] as f32 * f.step / w.step).ceil() as usize).min(w.nx - 1));
    let (z0, z1) = ((lo[1] as f32 * f.step / w.step) as usize, ((hi[1] as f32 * f.step / w.step).ceil() as usize).min(w.ny - 1));
    for j in z0..=z1 {
        for v in &w.v[j * w.nx + x0..=j * w.nx + x1] {
            mixk(v.to_bits() as u64);
        }
    }
    h
}

/// One chunk of the ground, its samples `STRIDES[lod]` apart, with a skirt
/// hanging down round its edges so no gap shows where it meets a chunk
/// drawn coarser or finer.
pub fn terrain_chunk(map: &Map, chunk: (i32, i32), lod: usize) -> Mesh {
    let (lo, hi) = chunk_samples(map, chunk);
    let w = &map.water;
    let f = map.ground.drawn();
    ground_patch(map, lo, hi, STRIDES[lod.min(STRIDES.len() - 1)], true, &|i, j| w.edge_distances(f.pos(i, j)))
}

/// How far a chunk's skirt hangs below its edge.
const SKIRT: f32 = 0.6;

/// The ground over samples lo..=hi (inclusive), every `stride` samples
/// (and always the last), with `shore(i, j)` the distance from sample
/// (i, j) to the water's edge; with a skirt round its edges if asked.
fn ground_patch(map: &Map, lo: [usize; 2], hi: [usize; 2], stride: usize, skirt: bool, shore: &dyn Fn(usize, usize) -> (f32, f32)) -> Mesh {
    let mut m = Mesh::new();
    let f = map.ground.drawn();
    let along = |a: usize, b: usize| -> Vec<usize> {
        let mut v: Vec<usize> = (a..=b).step_by(stride).collect();
        if *v.last().unwrap() != b {
            v.push(b);
        }
        v
    };
    let (is, js) = (along(lo[0], hi[0]), along(lo[1], hi[1]));
    let nx = is.len();
    for &j in &js {
        for &i in &is {
            let p = f.pos(i, j);
            let h = f.at(i, j);
            let g = f.gradient(p);
            let n = era_art_norm([-g[0], 1.0, -g[1]]);
            let k = j * f.nx + i;
            let (open_d, riv_d) = shore(i, j);
            let slope = (g[0] * g[0] + g[1] * g[1]).sqrt();
            let woods = if h >= WATER_LEVEL { map.ground.woods.sample(p) } else { 0.0 };
            let c = ground_colour(h, slope, open_d, riv_d, woods, hash01(k, 1));
            m.positions.push([p[0], draw_y(h), p[1]]);
            m.normals.push(n);
            m.colors.push(c);
            m.woods.push(woods);
        }
    }
    for j in 0..js.len() - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let b = a + 1;
            let d = a + nx as u32;
            let c = d + 1;
            m.indices.extend_from_slice(&[a, d, b, b, d, c]);
        }
    }
    if skirt {
        // Round the edge, each vertex again lower down, joined to it.
        let ring: Vec<usize> = (0..nx)
            .chain((1..js.len()).map(|j| j * nx + nx - 1))
            .chain((0..nx - 1).rev().map(|i| (js.len() - 1) * nx + i))
            .chain((1..js.len() - 1).rev().map(|j| j * nx))
            .collect();
        let base = m.positions.len() as u32;
        for &v in &ring {
            let p = m.positions[v];
            m.positions.push([p[0], p[1] - SKIRT, p[2]]);
            m.normals.push(m.normals[v]);
            m.colors.push(m.colors[v]);
            m.woods.push(m.woods[v]);
        }
        let n = ring.len();
        for r in 0..n {
            let (a, b) = (ring[r] as u32, ring[(r + 1) % n] as u32);
            let (a2, b2) = (base + r as u32, base + ((r + 1) % n) as u32);
            // Both faces, so it hides the gap from either side.
            m.indices.extend_from_slice(&[a, a2, b, b, a2, b2, a, b, a2, b, b2, a2]);
        }
    }
    m
}

/// A key for the water's shape (where it is and how wide the rivers).
fn water_key(map: &Map) -> u64 {
    let mut h: u64 = 1469598103934665603;
    let mut mixk = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(1099511628211);
    };
    let w = &map.water;
    for p in w
        .sea
        .iter()
        .chain(w.islands.iter().flatten())
        .chain(w.rivers.iter().flat_map(|r| r.line.iter()))
        .chain(w.lakes.iter().flatten())
    {
        mixk(p[0].to_bits() as u64 ^ ((p[1].to_bits() as u64) << 32));
    }
    for r in &w.rivers {
        mixk(r.width.to_bits() as u64 ^ (r.line.len() as u64) << 32);
    }
    mixk(w.sea.len() as u64 ^ ((w.lakes.len() as u64) << 20) ^ ((w.islands.len() as u64) << 40));
    h
}

/// Floodwater while the river is up: one sheet at the flood's level over
/// all the low ground it reaches, plots, streets, fields and bare land
/// alike, meeting the ground where that rises out of it; kept off the sea
/// and lakes and out from behind levees, and easing down into the ground
/// at the edge of its reach.
pub fn flood(g: &era_world::game::Game) -> Mesh {
    let mut m = Mesh::new();
    let Some(fw) = g.floodwater() else { return m };
    let f = g.map.ground.drawn();
    let w = &g.map.water;
    if w.rivers.is_empty() {
        return m;
    }
    let top = draw_y(fw.level);
    let has_sea = w.sea.len() >= 3;
    let has_levees = !g.utilities.levees.is_empty();
    let lake_boxes: Vec<([f32; 2], [f32; 2])> = w
        .lakes
        .iter()
        .map(|l| {
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for q in l {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
            (lo, hi)
        })
        .collect();
    let in_sea_or_lake = |p: P| -> bool {
        if has_sea && w.sea_distance(p) < 0.0 {
            return true;
        }
        for (l, &(lo, hi)) in w.lakes.iter().zip(&lake_boxes) {
            if p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] && era_world::ground::poly_distance(l, p) < 0.0 {
                return true;
            }
        }
        false
    };
    let cell = |v: f32, n: usize| ((v / f.step).floor().max(0.0) as usize).min(n - 1);

    // Bitmask per grid vertex:
    //   bits 0..2: 0 = unseen, 1 = checked non-wet, 2 = wet flood corner
    //   bit 2 (4): quad (i, j) already emitted
    let mut flags = vec![0u8; f.nx * f.ny];
    let mut wet_cells: Vec<(usize, usize)> = Vec::new();

    // Pass 1: visit ONLY cells inside each river segment's tight capsule AABB,
    // rejecting dry ground above `fw.level` in a single array lookup.
    for rv in &w.rivers {
        let max_r = rv.width * 0.5 + fw.reach;
        let max_r2 = max_r * max_r;
        for seg in rv.line.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let ab = [b[0] - a[0], b[1] - a[1]];
            let ab2 = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12);
            let i0 = cell(a[0].min(b[0]) - max_r, f.nx);
            let i1 = cell(a[0].max(b[0]) + max_r + f.step, f.nx);
            let j0 = cell(a[1].min(b[1]) - max_r, f.ny);
            let j1 = cell(a[1].max(b[1]) + max_r + f.step, f.ny);
            for j in j0..=j1 {
                let row = j * f.nx;
                for i in i0..=i1 {
                    let idx = row + i;
                    if flags[idx] != 0 {
                        continue;
                    }
                    if f.v[idx] >= fw.level {
                        continue;
                    }
                    let p = f.pos(i, j);
                    let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / ab2).clamp(0.0, 1.0);
                    let dx = p[0] - (a[0] + ab[0] * t);
                    let dy = p[1] - (a[1] + ab[1] * t);
                    if dx * dx + dy * dy > max_r2 {
                        continue;
                    }
                    let open = !in_sea_or_lake(p) && (!has_levees || g.flood_reaches(&fw, p));
                    if open {
                        flags[idx] = 2;
                        wet_cells.push((i, j));
                    } else {
                        flags[idx] = 1;
                    }
                }
            }
        }
    }

    if wet_cells.is_empty() {
        return m;
    }

    // Pass 2: emit only quads touching at least one wet flood corner, lazily
    // resolving 1-ring boundary corners so the flood sheet tucks neatly under
    // rising banks and behind levees.
    let mut vert_idx: std::collections::HashMap<usize, u32> = std::collections::HashMap::with_capacity(wet_cells.len() * 2);
    for (wi, wj) in wet_cells {
        let qj0 = wj.saturating_sub(1);
        let qj1 = wj.min(f.ny - 2);
        let qi0 = wi.saturating_sub(1);
        let qi1 = wi.min(f.nx - 2);
        for qj in qj0..=qj1 {
            for qi in qi0..=qi1 {
                let qk = qj * f.nx + qi;
                if flags[qk] & 4 != 0 {
                    continue;
                }
                flags[qk] |= 4;
                let corners = [
                    (qi, qj),
                    (qi + 1, qj),
                    (qi, qj + 1),
                    (qi + 1, qj + 1),
                ];
                let mut v = [0u32; 4];
                for (n, &(ci, cj)) in corners.iter().enumerate() {
                    let cidx = cj * f.nx + ci;
                    let id = *vert_idx.entry(cidx).or_insert_with(|| {
                        let p = f.pos(ci, cj);
                        let y = if flags[cidx] & 3 == 2 {
                            top
                        } else {
                            let h = draw_y(f.v[cidx]);
                            let open = !in_sea_or_lake(p) && g.flood_reaches(&fw, p);
                            if open { top } else { top.min(h - 0.03) }
                        };
                        let id = m.positions.len() as u32;
                        m.positions.push([p[0], y, p[1]]);
                        m.normals.push([0.0, 1.0, 0.0]);
                        m.colors.push(FLOODWATER);
                        id
                    });
                    v[n] = id;
                }
                m.indices.extend_from_slice(&[v[0], v[2], v[1], v[1], v[2], v[3]]);
            }
        }
    }
    m
}

/// What `flood` draws from: the floodwater (if any) and the levees.
pub fn flood_key(g: &era_world::game::Game) -> u64 {
    let Some(fw) = g.floodwater() else { return 0 };
    let mut h = 1469598103934665603u64 ^ fw.level.to_bits() as u64 ^ ((fw.reach.to_bits() as u64) << 32);
    for l in &g.utilities.levees {
        for q in l {
            h = (h ^ q[0].to_bits() as u64 ^ ((q[1].to_bits() as u64) << 32)).wrapping_mul(1099511628211);
        }
    }
    h.max(1)
}

/// How far each height sample lies from the water's edge. The water's
/// shapes are fixed when the map is made, so this is worked out once per
/// map and kept: it was two thirds of the ground's redraw, which comes
/// round with every road built.
fn shore_distances(map: &Map) -> std::rc::Rc<Vec<(f32, f32)>> {
    use std::cell::RefCell;
    use std::rc::Rc;
    thread_local! {
        static KEPT: RefCell<Option<(u64, Rc<Vec<(f32, f32)>>)>> = const { RefCell::new(None) };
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
    for p in w
        .sea
        .iter()
        .chain(w.islands.iter().flatten())
        .chain(w.rivers.iter().flat_map(|r| r.line.iter()))
        .chain(w.lakes.iter().flatten())
    {
        mixk(p[0].to_bits() as u64 ^ ((p[1].to_bits() as u64) << 32));
    }
    for r in &w.rivers {
        mixk(r.width.to_bits() as u64 ^ (r.line.len() as u64) << 32);
    }
    mixk(w.sea.len() as u64 ^ ((w.lakes.len() as u64) << 20) ^ ((w.islands.len() as u64) << 40));
    KEPT.with(|kept| {
        if let Some((k, d)) = kept.borrow().as_ref()
            && *k == h
        {
            return d.clone();
        }
        let mut d = Vec::with_capacity(f.nx * f.ny);
        for j in 0..f.ny {
            for i in 0..f.nx {
                d.push(w.edge_distances(f.pos(i, j)));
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
    let [w, h] = map.size();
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

/// Trees in the woods and natural scatter (hillside boulders, shoreline
/// reeds, wild shrubs): `clear` marks where ways and buildings run.
pub fn trees(map: &Map, clear: &era_world::ground::Field) -> Vec<Instance> {
    let mut out = Vec::new();
    let size = map.size();
    trees_in(map, clear, [0, 0, size[0] as usize, size[1] as usize], &mut out);
    out
}

/// `trees` for the unit cells i0..i1, j0..j1 (`r`), row by row.
fn trees_in(map: &Map, clear: &era_world::ground::Field, r: [usize; 4], out: &mut Vec<Instance>) {
    let size = map.size();
    for j in r[1]..r[3] {
        for i in r[0]..r[2] {
            let k = j * size[0] as usize + i;
            let c = [i as f32 + 0.5, j as f32 + 0.5];
            let woods = map.ground.woods.sample(c);
            if woods >= 0.05 && hash01(k, 11) <= woods.min(0.9) + 0.05 {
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
            // Natural scatter (boulders on rocky slopes, reeds on calm shores, wild bushes near woods).
            let p = [c[0] + hash01(k, 101) * 0.7 - 0.35, c[1] + hash01(k, 102) * 0.7 - 0.35];
            let h = map.height(p);
            if h < SHORE - 0.02 || clear.sample(p) > 0.05 {
                continue;
            }
            let slope = map.ground.slope(p);
            let edge = map.water.edge_distance(p);
            if slope > 0.35 && h > SHORE + 0.05 && hash01(k, 103) < 0.14 {
                let mut b = Instance::new(Model::Boulder((hash(k, 104) % 3) as u8), [p[0], draw_y(h) - 0.01, p[1]], hash01(k, 105) * 6.28);
                let s = 0.8 + 0.8 * hash01(k, 106);
                b.scale = [s, s * (0.85 + 0.3 * hash01(k, 107)), s];
                out.push(b);
            } else if (0.04..0.38).contains(&edge) && slope < 0.25 && hash01(k, 108) < 0.32 {
                let mut r = Instance::new(Model::Reeds((hash(k, 109) % 2) as u8), [p[0], draw_y(h).max(WATER_Y), p[1]], hash01(k, 110) * 6.28);
                let s = 0.85 + 0.45 * hash01(k, 111);
                r.scale = [s, s, s];
                out.push(r);
            } else if woods > 0.02 && woods < 0.35 && slope < 0.35 && edge > 0.6 && hash01(k, 112) < 0.055 {
                let mut sh = Instance::new(Model::Prop(PROP_BUSH), [p[0], draw_y(h), p[1]], hash01(k, 113) * 6.28);
                let s = 0.85 + 0.55 * hash01(k, 114);
                sh.scale = [s, s, s];
                out.push(sh);
            }
        }
    }
}

/// The trees and scatter (`trees`) chunk by chunk (`CHUNK` across), each
/// chunk's made again only when what they're made from has changed there:
/// the woods, the ground and the water, and the ways, cleared plots and
/// services that keep trees off it (`freetown::clear_mask`, kept too).
/// Making them all again after every road built took a seventh of a
/// second on a region's map.
#[derive(Default)]
pub struct TreesKept {
    clear: Option<era_world::ground::Field>,
    /// Every chunk (those with no trees too): its key and its trees.
    chunks: HashMap<(i32, i32), Keyed>,
}

/// Trees with the key of what they're made from.
type Keyed = (u64, Arc<Vec<Instance>>);

/// A chunk of trees: which it is, a key of what they're made from, and
/// the trees, in the order `trees` gives them.
pub type TreeChunk = ((i32, i32), u64, Arc<Vec<Instance>>);

/// Something that keeps trees off the ground near it: a way (its curve and
/// half width with a margin) or a cleared plot or service (its outline).
enum Clears<'a> {
    Way(era_world::geom::Bez, f32),
    Poly(&'a [P]),
}

/// FNV-1a over words.
fn fnv(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x100_0000_01b3)
}

/// The lattice points of `f` `each_near` goes over for the box lo..hi and
/// reach r (i0, j0, i1, j1).
fn near_range(f: &era_world::ground::Field, lo: P, hi: P, r: f32) -> [usize; 4] {
    let i0 = (((lo[0] - r) / f.step).floor().max(0.0)) as usize;
    let j0 = (((lo[1] - r) / f.step).floor().max(0.0)) as usize;
    let i1 = (((hi[0] + r) / f.step).ceil() as usize).min(f.nx - 1);
    let j1 = (((hi[1] + r) / f.step).ceil() as usize).min(f.ny - 1);
    [i0, j0, i1, j1]
}

/// Mark where `c` keeps trees off (as `clear_mask` does) in the lattice
/// points of `f` within `r`.
fn clear_in(f: &mut era_world::ground::Field, c: &Clears, r: [usize; 4]) {
    let mut mark = |lo: P, hi: P, reach: f32, hit: &dyn Fn(P) -> bool| {
        let q = near_range(f, lo, hi, reach);
        for j in q[1].max(r[1])..=q[3].min(r[3]) {
            for i in q[0].max(r[0])..=q[2].min(r[2]) {
                let p = f.pos(i, j);
                if hit(p) {
                    f.v[j * f.nx + i] = 1.0;
                }
            }
        }
    };
    match c {
        Clears::Way(b, h) => {
            for w in era_world::geom::samples(b).windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let lo = [a[0].min(b[0]), a[1].min(b[1])];
                let hi = [a[0].max(b[0]), a[1].max(b[1])];
                mark(lo, hi, *h, &|q| era_world::ground::line_distance(&[a, b], q) < *h);
            }
        }
        Clears::Poly(poly) => {
            let (mut lo, mut hi) = (poly[0], poly[0]);
            for q in poly.iter() {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
            mark(lo, hi, 0.5, &|q| era_world::ground::poly_distance(poly, q) < 0.3);
        }
    }
}

impl TreesKept {
    /// Every chunk with trees in it, those whose sources have changed made
    /// again.
    pub fn update(&mut self, g: &era_world::game::Game) -> Vec<TreeChunk> {
        let map = &g.map;
        let size = map.size();
        let (cw, chh) = (size[0] as usize, size[1] as usize);
        let c = CHUNK as usize;
        let (tx, ty) = (cw.div_ceil(c), chh.div_ceil(c));
        // What keeps trees off the ground, as `clear_mask` takes it, each
        // with a hash of itself.
        let mut items: Vec<(u64, Clears)> = Vec::new();
        for s in 0..g.net.segs.len() {
            let b = g.net.bez(s);
            let h = g.net.segs[s].way.half() + 0.12;
            let mut k = fnv(0xcbf2_9ce4_8422_2325, 0x3a7);
            b.iter().for_each(|q| k = fnv(k, q[0].to_bits() as u64 | (q[1].to_bits() as u64) << 32));
            items.push((fnv(k, h.to_bits() as u64), Clears::Way(b, h)));
        }
        let polys = g.plots.iter().filter(|p| p.cleared()).map(|p| p.poly.as_slice()).chain(g.services.iter().map(|s| s.corners.as_slice()));
        for poly in polys {
            let mut k = fnv(0xcbf2_9ce4_8422_2325, 0x9017);
            poly.iter().for_each(|q| k = fnv(k, q[0].to_bits() as u64 | (q[1].to_bits() as u64) << 32));
            items.push((k, Clears::Poly(poly)));
        }
        // The water's shapes (the trees keep back from its edges).
        let mut water = fnv(0xcbf2_9ce4_8422_2325, (size[0].to_bits() as u64) << 32 | size[1].to_bits() as u64);
        let w = &map.water;
        for line in std::iter::once(&w.sea)
            .chain(w.islands.iter())
            .chain(w.rivers.iter().map(|r| &r.line))
            .chain(w.lakes.iter())
        {
            water = fnv(water, line.len() as u64);
            line.iter().for_each(|q| water = fnv(water, q[0].to_bits() as u64 | (q[1].to_bits() as u64) << 32));
        }
        w.rivers.iter().for_each(|r| water = fnv(water, r.width.to_bits() as u64));
        // The clear mask's lattice, made whole the first time.
        let whole = self.clear.as_ref().is_none_or(|f| f.nx != (size[0] / 0.5).ceil() as usize + 1 || f.ny != (size[1] / 0.5).ceil() as usize + 1);
        if whole {
            self.clear = Some(crate::freetown::clear_mask(g));
            self.chunks.clear();
        }
        let clear = self.clear.as_mut().expect("made above");
        // Each chunk: its cells, the clear mask's lattice points they read,
        // and its key.
        let cells = |t: usize| {
            let (ti, tj) = (t % tx, t / tx);
            [ti * c, tj * c, ((ti + 1) * c).min(cw), ((tj + 1) * c).min(chh)]
        };
        let lattice = |f: &era_world::ground::Field, r: [usize; 4]| [2 * r[0], 2 * r[1], (2 * r[2]).min(f.nx - 1), (2 * r[3]).min(f.ny - 1)];
        let mut keys: Vec<u64> = Vec::with_capacity(tx * ty);
        let (wf, hf) = (&map.ground.woods, &map.ground.height);
        let per = (1.0 / hf.step).round() as usize;
        for t in 0..tx * ty {
            let r = cells(t);
            let mut k = fnv(water, 0x0007_4ee1);
            // The woods at the cells' corners.
            for j in r[1]..=r[3].min(wf.ny - 1) {
                for i in r[0]..=r[2].min(wf.nx - 1) {
                    k = fnv(k, wf.v[j * wf.nx + i].to_bits() as u64);
                }
            }
            // The ground's heights under them, and a lattice step round
            // (for the slopes).
            let (i0, j0) = ((r[0] * per).saturating_sub(1), (r[1] * per).saturating_sub(1));
            let (i1, j1) = ((r[2] * per + 1).min(hf.nx - 1), (r[3] * per + 1).min(hf.ny - 1));
            for j in j0..=j1 {
                let row = &hf.v[j * hf.nx + i0..=j * hf.nx + i1];
                for pair in row.chunks(2) {
                    k = fnv(k, pair[0].to_bits() as u64 | (pair.get(1).map_or(0, |v| v.to_bits()) as u64) << 32);
                }
            }
            keys.push(k);
        }
        // What keeps trees off each chunk's lattice points, in order.
        let mut touching: Vec<Vec<usize>> = vec![Vec::new(); tx * ty];
        for (n, (h, it)) in items.iter().enumerate() {
            let q = match it {
                Clears::Way(b, hw) => {
                    let (lo, hi) = era_world::net::bbox(b);
                    near_range(clear, lo, hi, *hw)
                }
                Clears::Poly(poly) => {
                    let (mut lo, mut hi) = (poly[0], poly[0]);
                    for p in poly.iter() {
                        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
                        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
                    }
                    near_range(clear, lo, hi, 0.5)
                }
            };
            if q[0] > q[2] || q[1] > q[3] {
                continue;
            }
            // (Chunks whose lattice points, a lattice step past them
            // included, it reaches.)
            let tile = |x: usize, n: usize| (x / (2 * c)).min(n - 1);
            for tj in tile(q[1].saturating_sub(1), ty)..=tile(q[3] + 1, ty) {
                for ti in tile(q[0].saturating_sub(1), tx)..=tile(q[2] + 1, tx) {
                    let t = tj * tx + ti;
                    keys[t] = fnv(keys[t], *h);
                    touching[t].push(n);
                }
            }
        }
        let dirty: Vec<usize> = (0..tx * ty).filter(|&t| self.chunks.get(&((t % tx) as i32, (t / tx) as i32)).is_none_or(|e| e.0 != keys[t])).collect();
        if !whole {
            // The clear mask again where it may have changed.
            for &t in &dirty {
                let l = lattice(clear, cells(t));
                for j in l[1]..=l[3] {
                    clear.v[j * clear.nx + l[0]..=j * clear.nx + l[2]].iter_mut().for_each(|v| *v = 0.0);
                }
                for &n in &touching[t] {
                    clear_in(clear, &items[n].1, l);
                }
            }
        }
        for &t in &dirty {
            let id = ((t % tx) as i32, (t / tx) as i32);
            let mut v = Vec::new();
            trees_in(map, clear, cells(t), &mut v);
            self.chunks.insert(id, (keys[t], Arc::new(v)));
        }
        // Chunks a smaller map no longer has.
        self.chunks.retain(|id, _| (id.0 as usize) < tx && (id.1 as usize) < ty);
        let mut out: Vec<TreeChunk> = self.chunks.iter().filter(|(_, (_, v))| !v.is_empty()).map(|(&id, (k, v))| (id, *k, v.clone())).collect();
        out.sort_by_key(|e| (e.0.1, e.0.0));
        out
    }
}

#[cfg(test)]
mod flood_tests {
    use super::*;

    #[test]
    fn floodwater_is_one_sheet_at_the_flood_level_over_bare_ground_too() {
        let mut g = (1..40).map(era_world::game::Game::open).find(|g| !g.map.water.rivers.is_empty()).expect("a map with a river");
        assert!(flood(&g).indices.is_empty(), "no flood, no water");
        let mut r = 0.5f32;
        g.flood_now(false, &mut || {
            r = (r * 9.7).fract();
            r
        });
        let t0 = std::time::Instant::now();
        let m = flood(&g);
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        eprintln!("flood() on {}x{} map: {} verts in {ms:.1} ms", g.map.size()[0], g.map.size()[1], m.positions.len());
        assert!(ms < 250.0, "flood() took {ms:.1} ms (should not stall the game)");
        assert!(!m.indices.is_empty());
        let top = draw_y(era_world::utilities::FLOOD_H);
        let mut bare = 0;
        for p in &m.positions {
            // At the flood's level, or tucked under the ground at its edge.
            let ground = ground_y(&g.map, p[0], p[2]);
            assert!((p[1] - top).abs() < 1e-5 || p[1] < ground, "water at {p:?}, ground {ground}");
            let q = [p[0], p[2]];
            if (p[1] - top).abs() < 1e-5 && ground < top && !g.plots.iter().any(|pl| era_world::ground::poly_distance(&pl.poly, q) < 0.0) {
                bare += 1;
            }
        }
        assert!(bare > 100, "floodwater over ground with no plot on it: {bare}");
    }

    #[test]
    fn the_ground_drawn_in_chunks_is_the_ground_drawn_whole() {
        // Chunk by chunk at full detail, the same points and colours as
        // the whole map drawn at once; coarser, fewer of them, still
        // reaching the chunk's edges.
        let g = era_world::game::Game::classic(1);
        let f = g.map.ground.drawn();
        let whole = terrain(&g.map);
        let (cx, cz) = chunks(&g.map);
        assert_eq!((cx, cz), (2, 2));
        let mut seen = 0;
        for c in (0..cz).flat_map(|z| (0..cx).map(move |x| (x, z))) {
            let m = terrain_chunk(&g.map, c, 0);
            let (lo, hi) = chunk_samples(&g.map, c);
            let n = (hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1);
            for (k, p) in m.positions.iter().take(n).enumerate() {
                let (i, j) = (lo[0] + k % (hi[0] - lo[0] + 1), lo[1] + k / (hi[0] - lo[0] + 1));
                let w = j * f.nx + i;
                assert_eq!((*p, m.colors[k]), (whole.positions[w], whole.colors[w]), "chunk {c:?} sample {i},{j}");
            }
            seen += n;
            let far = terrain_chunk(&g.map, c, 3);
            assert!(far.positions.len() * 30 < m.positions.len());
            let edge = |m: &crate::mesh::Mesh, x: f32| m.positions.iter().any(|p| (p[0] - x).abs() < 1e-4);
            assert!(edge(&far, lo[0] as f32 * f.step) && edge(&far, hi[0] as f32 * f.step));
        }
        // Each sample once, but those on the edges between the four
        // chunks twice and the one in the middle four times.
        assert_eq!(seen, f.nx * f.ny + f.nx + f.ny + 1);
    }
}
