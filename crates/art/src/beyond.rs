//! The land beyond a region's edges, out to the horizon
//! (`era_world::mapgen::Beyond`): drawn in square tiles, finest along the
//! region's edge (a sample a unit) and coarser farther out (64 units
//! apart at the far end), each with a skirt hanging down round it so no
//! gap shows where tiles of different detail meet. It is coloured as the
//! region's ground is where no trees are drawn (grass, darker in the
//! woods, rock on steep slopes, sand at the water). The rivers that ran
//! off the region, and the railway and the road in, carry on as strips
//! laid over it; the sea is the animated sea's plane, carried on as far.
//! Along the edge the land starts at the region's own drawn heights and
//! eases into the generator's over `BLEND` units.

use crate::freeworld::draw_y;
use crate::mesh::{darken, mix, Mesh, Rgba};
use crate::terrain::{hash01, ASPHALT, BALLAST, WATER_Y};
use era_world::geom::P;
use era_world::mapgen::Beyond;
use era_world::water::{SHORE, WATER_LEVEL};
use era_world::Map;

const GRASS: Rgba = crate::mesh::with([0.42, 0.58, 0.30, 1.0], crate::mesh::mat::GRASS);
const SAND: Rgba = crate::mesh::with([0.80, 0.74, 0.55, 1.0], crate::mesh::mat::SAND);
const BED: Rgba = crate::mesh::with([0.55, 0.50, 0.38, 1.0], crate::mesh::mat::SAND);
const ROCK: Rgba = [0.52, 0.50, 0.46, 1.0];

/// Over how many units past the edge the land eases from the region's
/// drawn heights into the generator's.
const BLEND: f32 = 4.0;

/// The biggest tile, and the region's side must be a whole number of them.
const ROOT: f32 = 512.0;

/// Quads across a tile.
const QUADS: usize = 16;

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// How far out p lies from the region (`size` across): 0 on or inside it.
fn outside(size: P, p: P) -> f32 {
    let dx = (-p[0]).max(p[0] - size[0]).max(0.0);
    let dz = (-p[1]).max(p[1] - size[1]).max(0.0);
    dx.hypot(dz)
}

/// The sample spacing wanted `d` out from the region: a unit along the
/// edge, doubling every so often out to 64.
fn spacing(d: f32) -> f32 {
    let k = ((d + 16.0) / 16.0).log2().floor().clamp(0.0, 6.0);
    2f32.powi(k as i32)
}

/// The tiles: (corner, side, quads across). Cells `ROOT` across round the
/// region out to `past` beyond it, each split in four while it is coarser
/// than `spacing` asks for where it comes nearest the region.
fn tiles(size: P, past: f32) -> Vec<(P, f32, usize)> {
    let mut out = Vec::new();
    let n = (past / ROOT).ceil() as i32;
    let (nx, nz) = ((size[0] / ROOT).round() as i32, (size[1] / ROOT).round() as i32);
    fn split(size: P, lo: P, side: f32, out: &mut Vec<(P, f32, usize)>) {
        // Inside the region: nothing.
        if lo[0] >= 0.0 && lo[1] >= 0.0 && lo[0] + side <= size[0] && lo[1] + side <= size[1] {
            return;
        }
        let near = {
            let dx = (lo[0] - size[0]).max(-lo[0] - side).max(0.0);
            let dz = (lo[1] - size[1]).max(-lo[1] - side).max(0.0);
            dx.hypot(dz)
        };
        let sp = spacing(near);
        if side <= sp * QUADS as f32 || side <= 16.0 {
            let quads = ((side / sp).round() as usize).clamp(4, QUADS);
            out.push((lo, side, quads));
            return;
        }
        let h = side / 2.0;
        for (a, b) in [(0.0, 0.0), (h, 0.0), (0.0, h), (h, h)] {
            split(size, [lo[0] + a, lo[1] + b], h, out);
        }
    }
    for j in -n..nz + n {
        for i in -n..nx + n {
            split(size, [i as f32 * ROOT, j as f32 * ROOT], ROOT, &mut out);
        }
    }
    out
}

/// The ground at p beyond the region: its height (drawn as the region's
/// along the edge, eased into the generator's), and the distances to the
/// sea or a lake and to a river.
fn ground(b: &Beyond, map: &Map, p: P) -> (f32, f32, f32) {
    let size = map.size();
    let e = outside(size, p);
    let f = map.ground.drawn();
    let edge = || f.sample([p[0].clamp(0.0, size[0]), p[1].clamp(0.0, size[1])]);
    if e <= 0.0 {
        let (open, river) = map.water.edge_distances(p);
        return (edge(), open, river);
    }
    let (h, open, river) = b.ground(p, spacing(e));
    if e < BLEND {
        let t = e / BLEND;
        let t = t * t * (3.0 - 2.0 * t);
        let h0 = edge();
        return (h0 + (h - h0) * t, open, river);
    }
    (h, open, river)
}

/// The colour of the ground at p: as `freeworld::ground_patch` colours the
/// region's, from the height, the slope, the water near and the woods.
fn colour(b: &Beyond, p: P, h: f32, slope: f32, water: f32, k: usize) -> Rgba {
    let grass = mix(GRASS, [0.50, 0.62, 0.32, 1.0], hash01(k, 1) * 0.15);
    let steep = ((slope - 0.42) / 0.38).clamp(0.0, 1.0);
    if h < WATER_LEVEL {
        mix(SAND, BED, ((WATER_LEVEL - h) / 0.3).min(1.0))
    } else if water < 0.7 && steep < 0.45 {
        let sand_t = 0.75 * (1.0 - water / 0.7).clamp(0.0, 1.0) * (1.0 - steep / 0.45);
        mix(grass, SAND, sand_t)
    } else {
        let woods = b.woods(p, h);
        mix(darken(grass, 1.0 - 0.18 * woods), ROCK, steep * 0.75)
    }
}

/// One tile: `quads` across, its corner at `lo`, `side` across.
fn tile(b: &Beyond, map: &Map, lo: P, side: f32, quads: usize) -> Mesh {
    let mut m = Mesh::new();
    let sp = side / quads as f32;
    // The heights with a ring of samples round them, for the slopes.
    let w = quads + 3;
    let at = |i: usize, j: usize| [lo[0] + (i as f32 - 1.0) * sp, lo[1] + (j as f32 - 1.0) * sp];
    let mut hs = vec![(0.0f32, 0.0f32, 0.0f32); w * w];
    for j in 0..w {
        for i in 0..w {
            hs[j * w + i] = ground(b, map, at(i, j));
        }
    }
    let n = quads + 1;
    for j in 1..=n {
        for i in 1..=n {
            let p = at(i, j);
            let (h, open, river) = hs[j * w + i];
            let g = [(hs[j * w + i + 1].0 - hs[j * w + i - 1].0) / (2.0 * sp), (hs[(j + 1) * w + i].0 - hs[(j - 1) * w + i].0) / (2.0 * sp)];
            let nrm = norm3([-g[0], 1.0, -g[1]]);
            let slope = (g[0] * g[0] + g[1] * g[1]).sqrt();
            // A key for the grass's speckle, by where the sample is.
            let k = ((p[0] * 4.0) as i64 as u64).wrapping_mul(0x9E37_79B9) ^ ((p[1] * 4.0) as i64 as u64).wrapping_mul(0x85EB_CA6B);
            m.positions.push([p[0], draw_y(h), p[1]]);
            m.normals.push(nrm);
            // Sand by the sea and lakes (a river's banks are under its
            // strip, or too fine to sample out here).
            let _ = river;
            m.colors.push(colour(b, p, h, slope, open, k as usize));
        }
    }
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let bb = a + 1;
            let d = a + n as u32;
            let c = d + 1;
            m.indices.extend_from_slice(&[a, d, bb, bb, d, c]);
        }
    }
    // A skirt round the edge, deeper for coarser tiles.
    let skirt = 0.6 + 0.15 * sp;
    let ring: Vec<usize> = (0..n)
        .chain((1..n).map(|j| j * n + n - 1))
        .chain((0..n - 1).rev().map(|i| (n - 1) * n + i))
        .chain((1..n - 1).rev().map(|j| j * n))
        .collect();
    let base = m.positions.len() as u32;
    for &v in &ring {
        let p = m.positions[v];
        m.positions.push([p[0], p[1] - skirt, p[2]]);
        m.normals.push(m.normals[v]);
        m.colors.push(m.colors[v]);
    }
    let r = ring.len();
    for k in 0..r {
        let (a, bb) = (ring[k] as u32, ring[(k + 1) % r] as u32);
        let (a2, b2) = (base + k as u32, base + ((k + 1) % r) as u32);
        m.indices.extend_from_slice(&[a, a2, bb, bb, a2, b2, a, bb, a2, bb, b2, a2]);
    }
    m
}

/// A strip `half` either side of the line through `pts`, at `y(p, t)`
/// (t from 0 where it leaves the region), coloured `c`.
fn strip(m: &mut Mesh, pts: &[P], half: f32, c: Rgba, y: &dyn Fn(P) -> f32) {
    if pts.len() < 2 {
        return;
    }
    let base = m.positions.len() as u32;
    for k in 0..pts.len() {
        let (a, bb) = (pts[k.saturating_sub(1)], pts[(k + 1).min(pts.len() - 1)]);
        let d = [bb[0] - a[0], bb[1] - a[1]];
        let l = d[0].hypot(d[1]).max(1e-6);
        let side = [-d[1] / l * half, d[0] / l * half];
        let p = pts[k];
        let h = y(p);
        m.positions.push([p[0] + side[0], h, p[1] + side[1]]);
        m.positions.push([p[0] - side[0], h, p[1] - side[1]]);
        for _ in 0..2 {
            m.normals.push([0.0, 1.0, 0.0]);
            m.colors.push(c);
        }
    }
    for k in 0..pts.len() as u32 - 1 {
        let (a, bb, c2, d) = (base + 2 * k, base + 2 * k + 1, base + 2 * k + 2, base + 2 * k + 3);
        m.indices.extend_from_slice(&[a, c2, bb, bb, c2, d]);
    }
}

/// The part of a line beyond the region (`size` across): from the last
/// point inside before it leaves, on; for each stretch it is outside.
fn runs_outside(line: &[P], size: P) -> Vec<Vec<P>> {
    let mut runs = Vec::new();
    let mut cur: Vec<P> = Vec::new();
    for k in 0..line.len() {
        let out = outside(size, line[k]) > 0.0;
        if out {
            if cur.is_empty() && k > 0 {
                cur.push(line[k - 1]);
            }
            cur.push(line[k]);
        } else if !cur.is_empty() {
            cur.push(line[k]);
            runs.push(std::mem::take(&mut cur));
        }
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    runs
}

/// Points every `step` units along a straight run a..b.
fn along(a: P, b: P, step: f32) -> Vec<P> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let n = (l / step).ceil().max(1.0) as usize;
    (0..=n).map(|k| {
        let t = k as f32 / n as f32;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }).collect()
}

/// The land beyond `map`'s edges (None for a map with none): the ground,
/// with the railway and road laid over it, and the rivers, to be drawn
/// with the water's material.
pub fn beyond(map: &Map) -> Option<(Mesh, Mesh)> {
    let b = map.beyond.as_ref()?;
    let size = map.size();
    let list = tiles(size, b.past);
    // Made on every core: the generator's noise for 100,000 or so samples.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let per = list.len().div_ceil(threads);
    let parts: Vec<Mesh> = std::thread::scope(|s| {
        let hs: Vec<_> = list
            .chunks(per.max(1))
            .map(|part| {
                s.spawn(move || {
                    let mut m = Mesh::new();
                    for &(lo, side, quads) in part {
                        m.append(&tile(b, map, lo, side, quads), 0.0, [0.0; 3]);
                    }
                    m
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("a tile of the land beyond")).collect()
    });
    let mut land = Mesh::new();
    for p in &parts {
        land.append(p, 0.0, [0.0; 3]);
    }
    // The railway and the road in, straight on, on their level beds, as
    // far as the sea or a lake.
    let laid = |p: P| draw_y(ground(b, map, p).0).max(0.0) + 0.03;
    for (k, l) in b.lines.iter().enumerate() {
        let (half, c) = if k == 0 { (0.55, BALLAST) } else { (0.5, ASPHALT) };
        for run in runs_outside(l, size) {
            let mut pts: Vec<P> = Vec::new();
            for w in run.windows(2) {
                pts.extend(along(w[0], w[1], 4.0).into_iter().skip(usize::from(!pts.is_empty())));
            }
            let dry = pts.iter().position(|&p| outside(size, p) > BLEND && b.water.edge_distances(p).0 < 0.5).unwrap_or(pts.len());
            strip(&mut land, &pts[..dry], half, c, &laid);
        }
    }
    // The rivers that ran off the region, carried on: from the region's
    // water line at its edge up onto the level land beside them.
    let mut rivers = Mesh::new();
    for r in &b.water.rivers {
        for run in runs_outside(&r.line, size) {
            let y = |p: P| {
                let t = (outside(size, p) / BLEND).clamp(0.0, 1.0);
                let t = t * t * (3.0 - 2.0 * t);
                (WATER_Y + 0.015) + (draw_y(SHORE) + 0.02 - (WATER_Y + 0.015)) * t
            };
            strip(&mut rivers, &run, r.width * 0.5, [0.20, 0.42, 0.60, 1.0], &y);
        }
    }
    Some((land, rivers))
}

/// The trees on the land beyond the region in chunk `c`
/// (`freeworld::CHUNK` across; chunks over the region have none), as
/// `freeworld::trees` sets them in the region's woods: by the same rule,
/// from the generator's woods, kept off the water and the railway and
/// road. (No boulders, reeds or bushes out here.)
pub fn trees(map: &Map, c: (i32, i32)) -> Vec<crate::scene::Instance> {
    use crate::models::{CONIFERS, TREE_VARIANTS};
    use crate::terrain::hash;
    let mut out = Vec::new();
    let Some(b) = map.beyond.as_ref() else { return out };
    let size = map.size();
    let chunk = crate::freeworld::CHUNK as i32;
    for j in c.1 * chunk..(c.1 + 1) * chunk {
        for i in c.0 * chunk..(c.0 + 1) * chunk {
            let cell = [i as f32 + 0.5, j as f32 + 0.5];
            if outside(size, cell) <= 0.0 {
                continue;
            }
            // A key apart from the region's cells' (j * side + i).
            let k = ((j + (1 << 13)) as usize) << 14 | (i + (1 << 13)) as usize;
            let k = k + (1 << 28);
            let (hc, _, _) = ground(b, map, cell);
            let woods = b.woods(cell, hc);
            if woods < 0.05 || hash01(k, 11) > woods.min(0.9) + 0.05 {
                continue;
            }
            let n = 1 + (hash(k, 12) % 3) as usize + (woods * 5.0) as usize;
            for t in 0..n {
                let p = [cell[0] + hash01(k, 20 + t as u32) * 0.9 - 0.45, cell[1] + hash01(k, 30 + t as u32) * 0.9 - 0.45];
                if outside(size, p) <= 0.0 {
                    continue;
                }
                let (h, open, river) = ground(b, map, p);
                if h < SHORE + 0.01 || open.min(river) < 0.6 || b.lines.iter().any(|l| era_world::ground::line_distance(l, p) < 1.2) {
                    continue;
                }
                let hill = h - SHORE;
                let variety = if woods > 0.3 && (hill > 0.6 || hash01(k, 80 + t as u32) < 0.4) {
                    CONIFERS[(hash(k, 90 + t as u32) % 2) as usize]
                } else {
                    (hash(k, 40 + t as u32) % TREE_VARIANTS as u32) as u8
                };
                let mut tr = crate::scene::Instance::new(crate::Model::Tree(variety), [p[0], draw_y(h), p[1]], hash01(k, 50 + t as u32) * 6.0);
                let s = 0.8 + 0.6 * hash01(k, 60 + t as u32) + 0.3 * woods;
                tr.scale = [s, s, s];
                out.push(tr);
            }
        }
    }
    out
}

/// A key for what `beyond` draws: the region's drawn heights along its
/// edges (where the land beyond starts), and the land beyond itself.
pub fn key(map: &Map) -> Option<u64> {
    let b = map.beyond.as_ref()?;
    let f = map.ground.drawn();
    let mut h: u64 = 1469598103934665603 ^ map.seed ^ (b.past.to_bits() as u64) << 20;
    let mut mixk = |v: u32| {
        h ^= v as u64;
        h = h.wrapping_mul(1099511628211);
    };
    for i in 0..f.nx {
        mixk(f.at(i, 0).to_bits());
        mixk(f.at(i, f.ny - 1).to_bits());
    }
    for j in 0..f.ny {
        mixk(f.at(0, j).to_bits());
        mixk(f.at(f.nx - 1, j).to_bits());
    }
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_cover_the_land_beyond_once_and_nothing_inside() {
        let size = [512.0, 512.0];
        let list = tiles(size, 3584.0);
        let area: f32 = list.iter().map(|t| t.1 * t.1).sum();
        let whole = (512.0 + 2.0 * 3584.0f32).powi(2) - 512.0 * 512.0;
        assert!((area - whole).abs() < 1.0, "{area} against {whole}");
        for &(lo, side, quads) in &list {
            let inside = lo[0] >= 0.0 && lo[1] >= 0.0 && lo[0] + side <= 512.0 && lo[1] + side <= 512.0;
            assert!(!inside, "a tile inside at {lo:?}");
            assert!((4..=QUADS).contains(&quads));
        }
        // Fine along the edge: a sample a unit.
        let edge = list.iter().filter(|t| t.0[1] + t.1 == 0.0 && t.0[0] >= 0.0 && t.0[0] < 512.0).map(|t| t.1 / t.2 as f32).fold(0.0f32, f32::max);
        assert_eq!(edge, 1.0);
    }

    #[test]
    fn the_land_beyond_meets_the_region_at_its_edge() {
        let map = Map::region(47);
        let b = map.beyond.as_ref().unwrap();
        let f = map.ground.drawn();
        for k in 0..64 {
            let x = 4.0 + k as f32 * 7.9;
            for (p, q) in [([x, 0.0], [x, 0.0]), ([512.0, x], [512.0, x])] {
                let (h, _, _) = ground(b, &map, [p[0] + if p[0] >= 512.0 { 1e-3 } else { 0.0 }, p[1] - if p[1] <= 0.0 { 1e-3 } else { 0.0 }]);
                assert!((h - f.sample(q)).abs() < 1e-2, "at {p:?}: {h} beyond, {} in the region", f.sample(q));
            }
        }
        let (land, rivers) = beyond(&map).unwrap();
        assert!(land.positions.len() > 50_000 && land.positions.len() < 400_000, "{} vertices", land.positions.len());
        assert!(rivers.positions.is_empty(), "map 47's region has no river running off it");
        assert!(beyond(&Map::new(47)).is_none());
    }

    #[test]
    fn trees_grow_beyond_the_edge_but_not_over_the_region() {
        let map = Map::region(1);
        assert!(trees(&map, (2, 2)).is_empty(), "a chunk over the region");
        let n: usize = [(-1, 2), (8, 2), (2, -1), (2, 8), (-2, -2)].iter().map(|&c| trees(&map, c).len()).sum();
        assert!(n > 1000, "only {n} trees in five chunks beyond");
        for t in trees(&map, (-1, 3)) {
            assert!(t.pos[0] < 0.0);
        }
    }
}
