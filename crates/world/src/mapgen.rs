//! A seeded valley on the free world: a coast on the north or south edge,
//! a meandering river, the odd lake, rolling hills and woods, and the line
//! of a railway across the map with a road in from the west edge (laid as
//! networks from milestone B on; here only their lines). It follows the
//! tile game's generator, so a seed gives a valley of the same character.

use crate::geom::*;
use crate::ground::{line_distance, Ground};
use crate::water::{wet, River, Water, SHORE};
use crate::{Map, MapSummary, OX, OY, SIZE, VH, VW};

/// Smooth value noise in 0..1 at (x, y), `scale` units per cell.
fn value_noise(seed: u64, x: f32, y: f32, scale: f32) -> f32 {
    let (fx, fy) = (x / scale, y / scale);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let corner = |cx: f32, cy: f32| -> f32 {
        let mut z = seed ^ ((cx as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ ((cy as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    };
    let a = corner(x0, y0) + (corner(x0 + 1.0, y0) - corner(x0, y0)) * s(tx);
    let b = corner(x0, y0 + 1.0) + (corner(x0 + 1.0, y0 + 1.0) - corner(x0, y0 + 1.0)) * s(tx);
    a + (b - a) * s(ty)
}

/// Fractal noise: a few octaves of value noise, 0..1.
pub fn fbm(seed: u64, x: f32, y: f32, scale: f32) -> f32 {
    let (mut sum, mut amp, mut norm, mut sc) = (0.0, 1.0, 0.0, scale);
    for o in 0..4 {
        sum += amp * value_noise(seed.wrapping_add(o * 7919), x, y, sc);
        norm += amp;
        amp *= 0.5;
        sc *= 0.5;
    }
    sum / norm
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next() * (hi - lo)
    }
}

/// Lay out a fresh valley for `seed`, retrying until there is room for a
/// town near the end of the road.
pub fn generate(seed: u64) -> Map {
    let mut attempt = 0u64;
    loop {
        let s = seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(attempt);
        let m = lay_out(seed, s);
        if playable(&m) || attempt > 20 {
            return m;
        }
        attempt += 1;
    }
}

fn lay_out(seed: u64, s: u64) -> Map {
    let mut r = Rng(s | 1);
    for _ in 0..4 {
        r.next();
    }
    let (ox, oy) = (OX, OY);
    let rail_y = oy + r.range(24.5, 38.5);
    let coast_north = r.next() < 0.5;
    let mut water = Water::default();

    // The coast: a ragged shore 4 to 9 units deep along one edge; the sea
    // polygon runs out past the map's edge.
    let depth = r.range(4.0, 9.0);
    let mut shore: Vec<P> = Vec::new();
    for k in 0..=64 {
        let x = k as f32 * SIZE[0] / 64.0;
        let d = (depth + 4.0 * (fbm(s ^ 0xC0A5, x - ox, 0.0, 14.0) - 0.5) * 2.0).clamp(2.0, 11.0);
        shore.push([x, if coast_north { oy + d } else { oy + VH - d }]);
    }
    let far = if coast_north { -10.0 } else { SIZE[1] + 10.0 };
    let mut sea = vec![[-10.0, shore[0][1]]];
    sea.extend(shore.iter().copied());
    sea.push([SIZE[0] + 10.0, shore[64][1]]);
    sea.push([SIZE[0] + 10.0, far]);
    sea.push([-10.0, far]);
    if !coast_north {
        sea.reverse();
    }
    water.sea = sea;

    // A river winding east to west, on the roomier side of the railway.
    let has_river = r.next() < 0.8;
    let (lo, hi) = {
        let (flo, fhi) = if coast_north { (rail_y + 6.0, oy + VH - 10.0) } else { (oy + 12.0, rail_y - 6.0) };
        if fhi > flo + 4.0 { (flo, fhi) } else { (oy + 14.0, rail_y - 6.0) }
    };
    if has_river && hi > lo {
        let mid = (lo + hi) / 2.0;
        let amp = (hi - lo) / 2.0 - 1.0;
        let width = if r.next() < 0.5 { 1.2 } else { 2.2 };
        let line = (0..=128)
            .map(|k| {
                let x = k as f32 * SIZE[0] / 128.0;
                let wob = (fbm(s ^ 0x51DE, x - ox, 3.0, 18.0) - 0.5) * 2.4;
                [x, mid + amp * wob.clamp(-1.0, 1.0)]
            })
            .collect();
        water.rivers.push(River { line, width });
    }

    // A lake or two, away from the railway.
    let mut lakes = 0u8;
    let n = (r.next() * 3.0) as usize;
    for _ in 0..n {
        let c = [r.range(8.0, VW - 9.0) + ox, r.range(8.0, VH - 9.0) + oy];
        let rad = 2.0 + r.next() * 2.5;
        if (c[1] - rail_y).abs() < 7.0 {
            continue;
        }
        let outline = (0..24)
            .map(|k| {
                let a = k as f32 / 24.0 * std::f32::consts::TAU;
                let dir = [a.cos(), a.sin()];
                let edge = rad + 1.2 * (fbm(s ^ 0x1A4E, c[0] + dir[0] * rad - ox, c[1] + dir[1] * rad - oy, 3.0) - 0.5);
                add(c, mul(dir, edge))
            })
            .collect();
        water.lakes.push(outline);
        lakes += 1;
    }

    // The railway straight across; the road in from the west edge three
    // units off it, on the side with more room.
    let rail = vec![[0.0, rail_y], [SIZE[0], rail_y]];
    let side = if coast_north { 3.0 } else { -3.0 };
    let mut road_y = rail_y + side;
    if water.edge_distance([0.5, road_y]) < 1.0 {
        road_y = rail_y - side;
    }
    let road = vec![[0.0, road_y], [ox + 14.5, road_y]];

    // Water gives way to the railway and the road (their beds are raised
    // below, after the beds of the water are carved).
    let lines = [rail.clone(), road.clone()];

    // Hills and woods.
    let mut g = Ground::flat(SIZE);
    let hill_amp = 1.8 + 2.2 * r.next();
    let forest_cut = 0.5 + 0.12 * r.next();
    let edge_taper = |p: P| (p[0].min(p[1]).min(SIZE[0] - p[0]).min(SIZE[1] - p[1]) / 6.0).clamp(0.0, 1.0);
    let size = g.size;
    g.height.each_near([0.0, 0.0], size, 0.0, |p, h| {
        // The valley floor stays flat near the railway.
        let flat = (((p[1] - rail_y).abs() - 3.0).max(0.0) / 8.0).min(1.0);
        let n = fbm(s ^ 0x4111, p[0] - ox, p[1] - oy, 16.0);
        let hill = (((n - 0.42) * 2.4).max(0.0) * hill_amp * flat).min(4.0);
        // Hills fall away to the water.
        let near = (water.edge_distance(p) / 3.0).clamp(0.0, 1.0);
        *h = SHORE + hill * near * edge_taper(p);
    });
    limit_slope(&mut g, 0.7);
    water.carve(&mut g, 1.5);
    // Railway and road on dry, level beds.
    for l in &lines {
        let y = SHORE;
        g.height.each_near([0.0, l[0][1] - 1.0], [SIZE[0], l[0][1] + 1.0], 0.0, |p, h| {
            let d = line_distance(l, p);
            if d < 0.7 {
                *h = y;
            } else if d < 1.5 {
                let t = (d - 0.7) / 0.8;
                *h = y + (*h - y) * t;
            }
        });
    }
    let hg = g.height.clone();
    let wsize = g.size;
    g.woods.each_near([0.0, 0.0], wsize, 0.0, |p, v| {
        let h = hg.sample(p);
        if h < SHORE * 0.5 {
            *v = 0.0;
            return;
        }
        let f = fbm(s ^ 0xF0E5, p[0] - ox, p[1] - oy, 9.0) + 0.15 * (h - SHORE);
        let clear = lines.iter().map(|l| line_distance(l, p)).fold(f32::MAX, f32::min);
        let mut v2 = ((f - forest_cut) * 4.0).clamp(0.0, 1.0);
        if clear < 1.5 {
            v2 *= 0.3;
        }
        *v = v2;
    });

    let summary = MapSummary { coast_north, river: has_river && hi > lo, lakes };
    Map { seed, ground: g, water, rail, road, summary }
}

/// Keep hillsides walkable: no point more than `rise` per unit above its
/// lowest neighbour.
fn limit_slope(g: &mut Ground, rise: f32) {
    let f = &mut g.height;
    let max = rise * f.step;
    for _ in 0..12 {
        for j in 0..f.ny {
            for i in 0..f.nx {
                let mut low = f32::MAX;
                for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i as i32 + di, j as i32 + dj);
                    if a >= 0 && b >= 0 && (a as usize) < f.nx && (b as usize) < f.ny {
                        low = low.min(f.at(a as usize, b as usize));
                    }
                }
                if f.at(i, j) > low + max {
                    f.set(i, j, low + max);
                }
            }
        }
    }
}

/// Room for a town: plenty of dry, gentle land near the road's end.
fn playable(m: &Map) -> bool {
    let end = *m.road.last().unwrap();
    let mut good = 0;
    let mut wet_n = 0;
    let mut total = 0;
    for j in 0..(SIZE[1] as usize) {
        for i in 0..(SIZE[0] as usize) {
            let p = [i as f32 + 0.5, j as f32 + 0.5];
            total += 1;
            if wet(&m.ground, p) {
                wet_n += 1;
                continue;
            }
            if (p[0] - end[0]).abs() + (p[1] - end[1]).abs() <= 14.0 && m.ground.height(p) < SHORE + 0.6 && m.ground.slope(p) < 0.5 {
                good += 1;
            }
        }
    }
    good >= 220 && wet_n < total / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valleys_have_water_dry_land_and_a_dry_line() {
        for seed in [1u64, 2, 9, 42, 1234] {
            let m = generate(seed);
            let wet_at = |p: P| wet(&m.ground, p);
            assert!(m.rail.iter().all(|&p| !wet_at([p[0].clamp(0.5, 127.5), p[1]])), "seed {seed}: rail dry");
            for k in 0..128 {
                let p = [k as f32 + 0.5, m.rail[0][1]];
                assert!(!wet_at(p), "seed {seed}: rail wet at {p:?}");
            }
            let end = *m.road.last().unwrap();
            assert!(!wet_at(end), "seed {seed}");
            // The sea is where the summary says.
            let probe = if m.summary.coast_north { [64.0, OY + 0.5] } else { [64.0, OY + VH - 0.5] };
            assert!(wet_at(probe), "seed {seed}: sea at {probe:?}");
            // Hills somewhere, and no cliffs.
            let top = m.ground.height.v.iter().cloned().fold(0.0, f32::max);
            assert!(top > SHORE + 0.5, "seed {seed}: hills");
            assert!(m.ground.height.v.iter().all(|h| h.is_finite()));
            // Determinism.
            assert_eq!(generate(seed).ground, m.ground);
        }
    }
}
