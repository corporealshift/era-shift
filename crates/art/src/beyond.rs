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

use crate::freeworld::{draw_y, ground_colour};
use crate::mesh::{Mesh, Rgba};
use crate::terrain::{hash01, ASPHALT, BALLAST, WATER_Y};
use era_world::geom::P;
use era_world::mapgen::Beyond;
use era_world::water::{seg_distance, SHORE, WATER_LEVEL};
use era_world::Map;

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

/// The coarsest spacing wanted in the box lo..hi (at one of its corners).
fn coarsest(size: P, lo: P, hi: P) -> f32 {
    [lo, hi, [lo[0], hi[1]], [hi[0], lo[1]]].iter().map(|&p| spacing(outside(size, p))).fold(1.0, f32::max)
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

/// The stretches of river near a part of the land: (from, to, half the
/// river's width). `Water::edge_distances` only knows distances up to its
/// reach, less than the spacing of the land's samples far out.
type Reaches = Vec<(P, P, f32)>;

/// The rivers' stretches that can matter (`level_by_rivers`) to ground in
/// the box lo..hi, sampled at most every `sp` units.
fn reaches(b: &Beyond, lo: P, hi: P, sp: f32) -> Reaches {
    let mut out = Vec::new();
    for r in &b.water.rivers {
        let half = r.width * 0.5;
        let pad = half + sp * (LEVEL + RISE);
        for w in r.line.windows(2) {
            let (a, c) = (w[0], w[1]);
            if (0..2).all(|k| a[k].max(c[k]) >= lo[k] - pad && a[k].min(c[k]) <= hi[k] + pad) {
                out.push((a, c, half));
            }
        }
    }
    out
}

/// Beside a river the land is level for this many sample spacings (a
/// square's diagonal and a little, so no triangle with a corner on higher
/// ground reaches over the water), and rises to its own height over
/// `RISE` more.
const LEVEL: f32 = 1.45;
const RISE: f32 = 1.0;

/// The height `h` at p, brought down to the level the rivers are drawn at
/// near one, for land sampled every `sp` units.
fn level_by_rivers(near: &Reaches, p: P, h: f32, sp: f32) -> f32 {
    if h <= SHORE || near.is_empty() {
        return h;
    }
    let d = near.iter().map(|&(a, c, half)| seg_distance(a, c, p) - half).fold(f32::MAX, f32::min);
    let t = ((d / sp - LEVEL) / RISE).clamp(0.0, 1.0);
    SHORE + (h - SHORE) * t * t * (3.0 - 2.0 * t)
}

/// The ground at p beyond the region: its height (drawn as the region's
/// along the edge, eased into the generator's), and the distances to the
/// sea or a lake and to a river.
fn ground(b: &Beyond, map: &Map, near: &Reaches, p: P) -> (f32, f32, f32) {
    let size = map.size();
    let e = outside(size, p);
    let f = map.ground.drawn();
    let edge = || f.sample([p[0].clamp(0.0, size[0]), p[1].clamp(0.0, size[1])]);
    if e <= 0.0 {
        let (open, river) = map.water.edge_distances(p);
        return (edge(), open, river);
    }
    let (h, open, river) = b.ground(p, spacing(e));
    let h = level_by_rivers(near, p, h, spacing(e));
    if e < BLEND {
        let t = e / BLEND;
        let t = t * t * (3.0 - 2.0 * t);
        let h0 = edge();
        let h = h0 + (h - h0) * t;
        // Where a river leaves at a slant, the edge's heights carried
        // straight out would lay its bank across it: keep under the water.
        let over = if river < 0.7 { (h - SHORE - (river_y(size, p) - 0.01)).max(0.0) } else { 0.0 };
        return (h - over * e.min(1.0), open, river);
    }
    (h, open, river)
}

/// The height the rivers are drawn at beyond the region: from its water
/// line at the edge up onto the level land beside them.
fn river_y(size: P, p: P) -> f32 {
    let t = (outside(size, p) / BLEND).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    (WATER_Y + 0.015) + (draw_y(SHORE) + 0.02 - (WATER_Y + 0.015)) * t
}

/// The colour of the ground at p: matches `freeworld::ground_colour` so
/// mountains, cliffs, riverbanks, beaches and woods blend invisibly at the region edge.
fn colour(b: &Beyond, p: P, h: f32, slope: f32, open: f32, river: f32, k: usize) -> Rgba {
    let woods = if h >= WATER_LEVEL { b.woods(p, h) } else { 0.0 };
    ground_colour(h, slope, open, river, woods, hash01(k, 1))
}

/// One tile: `quads` across, its corner at `lo`, `side` across.
fn tile(b: &Beyond, map: &Map, lo: P, side: f32, quads: usize) -> Mesh {
    let mut m = Mesh::new();
    let sp = side / quads as f32;
    // The heights with a ring of samples round them, for the slopes.
    let w = quads + 3;
    let at = |i: usize, j: usize| [lo[0] + (i as f32 - 1.0) * sp, lo[1] + (j as f32 - 1.0) * sp];
    let mut hs = vec![(0.0f32, 0.0f32, 0.0f32); w * w];
    let (first, last) = (at(0, 0), at(w - 1, w - 1));
    let near = reaches(b, first, last, coarsest(map.size(), first, last));
    for j in 0..w {
        for i in 0..w {
            hs[j * w + i] = ground(b, map, &near, at(i, j));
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
            // The bank's bare earth is 2.2 units wide: samples farther
            // apart than that would smear it over whole squares.
            let river = river.max((2.2 * (sp - 1.0) / 3.0).min(2.2));
            m.colors.push(colour(b, p, h, slope, open, river, k as usize));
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
    let all = reaches(b, [-b.past; 2], [size[0] + b.past, size[1] + b.past], 0.0);
    let laid = |p: P| draw_y(ground(b, map, &all, p).0).max(0.0) + 0.03;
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
            // A point a unit where the river climbs, however long its pieces.
            let mut pts = vec![run[0]];
            for w in run.windows(2) {
                let climbs = outside(size, w[0]).min(outside(size, w[1])) < BLEND;
                pts.extend(along(w[0], w[1], if climbs { 1.0 } else { ROOT }).into_iter().skip(1));
            }
            strip(&mut rivers, &pts, r.width * 0.5, [0.20, 0.42, 0.60, 1.0], &|p| river_y(size, p));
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
    let lo = [(c.0 * chunk) as f32, (c.1 * chunk) as f32];
    let hi = [lo[0] + chunk as f32, lo[1] + chunk as f32];
    let near = reaches(b, lo, hi, coarsest(size, lo, hi));
    for j in c.1 * chunk..(c.1 + 1) * chunk {
        for i in c.0 * chunk..(c.0 + 1) * chunk {
            let cell = [i as f32 + 0.5, j as f32 + 0.5];
            if outside(size, cell) <= 0.0 {
                continue;
            }
            // A key apart from the region's cells' (j * side + i).
            let k = ((j + (1 << 13)) as usize) << 14 | (i + (1 << 13)) as usize;
            let k = k + (1 << 28);
            let (hc, _, _) = ground(b, map, &near, cell);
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
                let (h, open, river) = ground(b, map, &near, p);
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
                let (h, _, _) = ground(b, &map, &Vec::new(), [p[0] + if p[0] >= 512.0 { 1e-3 } else { 0.0 }, p[1] - if p[1] <= 0.0 { 1e-3 } else { 0.0 }]);
                assert!((h - f.sample(q)).abs() < 1e-2, "at {p:?}: {h} beyond, {} in the region", f.sample(q));
            }
        }
        let (land, rivers) = beyond(&map).unwrap();
        assert!(land.positions.len() > 50_000 && land.positions.len() < 400_000, "{} vertices", land.positions.len());
        let has_outside_river = b.water.rivers.iter().any(|rv| rv.line.iter().any(|p| !map.on_map(*p)));
        assert_eq!(!rivers.positions.is_empty(), has_outside_river, "beyond rivers mesh matches rivers exiting map 47");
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

    /// A mesh's triangles by the 16-unit squares they lie in, to find how
    /// high it is at a point.
    struct Under<'a> {
        m: &'a Mesh,
        by: std::collections::HashMap<(i32, i32), Vec<[u32; 3]>>,
    }

    impl<'a> Under<'a> {
        fn new(m: &'a Mesh) -> Self {
            let mut by: std::collections::HashMap<(i32, i32), Vec<[u32; 3]>> = Default::default();
            for t in m.indices.chunks(3) {
                let q = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
                let lo = |a: usize| (q.iter().map(|p| p[a]).fold(f32::MAX, f32::min) / 16.0).floor() as i32;
                let hi = |a: usize| (q.iter().map(|p| p[a]).fold(f32::MIN, f32::max) / 16.0).floor() as i32;
                for j in lo(2)..=hi(2) {
                    for i in lo(0)..=hi(0) {
                        by.entry((i, j)).or_default().push([t[0], t[1], t[2]]);
                    }
                }
            }
            Under { m, by }
        }

        /// The highest the mesh is at p.
        fn top(&self, p: P) -> Option<f32> {
            let list = self.by.get(&((p[0] / 16.0).floor() as i32, (p[1] / 16.0).floor() as i32))?;
            let mut top: Option<f32> = None;
            for t in list {
                let [a, b, c] = t.map(|k| self.m.positions[k as usize]);
                let det = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
                if det.abs() < 1e-6 {
                    continue;
                }
                let u = ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[2])) / det;
                let v = ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[2])) / det;
                let w = 1.0 - u - v;
                if u.min(v).min(w) >= -1e-4 {
                    let y = a[1] * u + b[1] * v + c[1] * w;
                    top = Some(top.map_or(y, |t| t.max(y)));
                }
            }
            top
        }
    }

    /// Where a river beyond the edge is drawn under the land (or not at
    /// all): (point, how far out, the river's height, the land's).
    #[allow(clippy::type_complexity)]
    fn hidden_river(seed: u64) -> (usize, Vec<(P, f32, Option<f32>, f32)>) {
        let map = Map::region(seed);
        let b = map.beyond.as_ref().unwrap();
        let size = map.size();
        let (land, rivers) = beyond(&map).unwrap();
        let (land, water) = (Under::new(&land), Under::new(&rivers));
        let (mut n, mut hidden) = (0, Vec::new());
        for r in &b.water.rivers {
            for w in r.line.windows(2) {
                for p in along(w[0], w[1], 1.0) {
                    let e = outside(size, p);
                    // (The first unit is the region's own bank, easing out.)
                    if e <= 1.0 || e > 2000.0 || b.water.edge_distances(p).0 < 0.0 {
                        continue;
                    }
                    // The railway and road cross over it.
                    if b.lines.iter().any(|l| era_world::ground::line_distance(l, p) < 1.0) {
                        continue;
                    }
                    n += 1;
                    let (y, g) = (water.top(p), land.top(p).unwrap_or(f32::MIN));
                    if y.is_none_or(|y| y < g) {
                        hidden.push((p, e, y, g));
                    }
                }
            }
        }
        (n, hidden)
    }

    #[test]
    fn rivers_beyond_the_edge_show_all_along() {
        let seeds = [1, 9, 3, 7, 12, 25];
        let found = std::thread::scope(|s| {
            let hs = seeds.map(|seed| s.spawn(move || (seed, hidden_river(seed))));
            hs.map(|h| h.join().unwrap())
        });
        assert!(found.iter().map(|f| f.1.0).sum::<usize>() > 10_000, "rivers to look at");
        for (seed, (n, hidden)) in &found {
            assert!(hidden.is_empty(), "map {seed}: {} of {n} points of river hidden, the first {:?}", hidden.len(), hidden[0]);
        }
    }
}
