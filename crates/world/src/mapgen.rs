//! Varied seeded valleys on the free world: coastal bays, river estuaries,
//! landlocked river bends, glacial lake districts, highland gorges, and
//! twin-shore peninsulas, with varied rail corridors, approach roads,
//! elevation profiles, and forest cover. Seeds 1 and 9 preserve the classic
//! tutorial/test valley geometry.

use crate::geom::*;
use crate::ground::{line_distance, poly_distance, Ground};
pub use crate::regiongen::{preview_rgba, MapGenOptions, PreviewInfo, RegionalBeyond};
use crate::water::{wet, River, Water, SHORE};
use crate::{Map, MapSummary, ValleyKind};

/// The classic map: 128 units a side, with a 64-unit valley in the middle
/// where the town starts (the generator lays out only this size).
pub const CLASSIC: P = [128.0, 128.0];
const SIZE: P = CLASSIC;
const OX: f32 = 32.0;
const OY: f32 = 32.0;
const VW: f32 = 64.0;
const VH: f32 = 64.0;
/// How far the road in runs beside the railway, centre to centre: the
/// gap it had beside a single track (3.0, with a bed 0.3 each side),
/// widened by as much as double track widened the bed, so the strip of
/// land between the two keeps its width.
const ROAD_OFF: f32 = 3.0 + crate::net::Way::Rail.half() - 0.3;

/// Smooth value noise in 0..1 at (x, y), `scale` units per cell.
pub(crate) fn value_noise(seed: u64, x: f32, y: f32, scale: f32) -> f32 {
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
    fn pick_idx(&mut self, n: usize) -> usize {
        ((self.next() * n as f32) as usize).min(n - 1)
    }
}

/// Lay out a fresh valley for `seed`, retrying until there is room for a
/// town near the end of the road.
pub fn generate(seed: u64) -> Map {
    generate_laid(seed).0
}

/// The valley for `seed` and how it was laid out.
fn generate_laid(seed: u64) -> (Map, Laid) {
    let mut attempt = 0u64;
    loop {
        let s = seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(attempt);
        let laid = if seed == 1 || seed == 9 { lay_out_classic(s) } else { lay_out_varied(seed, s, attempt) };
        let m = laid.classic(seed);
        if playable(&m) || attempt > 24 {
            return (m, laid);
        }
        attempt += 1;
    }
}

/// What a valley's layout decides before its ground is shaped.
#[derive(Clone)]
struct Laid {
    water: Water,
    rail: Vec<P>,
    road: Vec<P>,
    summary: MapSummary,
    shape: Shape,
}

/// How a valley's ground is shaped (see `sculpt_ground`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Shape {
    s: u64,
    gorge_at: Option<P>,
    hill_amp: f32,
    hill_scale: f32,
    forest_cut: f32,
    wood_scale: f32,
    slope_lim: f32,
    ridge_gorge: bool,
}

impl Laid {
    /// The classic map: the valley on its own, 128 units a side.
    fn classic(&self, seed: u64) -> Map {
        let g = sculpt_ground(&self.water, &[self.rail.clone(), self.road.clone()], &self.shape, SIZE, [OX, OY], None);
        Map { seed, ground: g, water: self.water.clone(), rail: self.rail.clone(), road: self.road.clone(), summary: self.summary, valley: ([OX, OY], [VW, VH]), beyond: None }
    }
}

/// Classic valley layout preserved for tutorial (seed 1) and core test fixtures (seed 9).
fn lay_out_classic(s: u64) -> Laid {
    let mut r = Rng(s | 1);
    for _ in 0..4 {
        r.next();
    }
    let (ox, oy) = (OX, OY);
    let rail_y = oy + r.range(24.5, 38.5);
    let coast_north = r.next() < 0.5;
    let mut water = Water::default();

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

    let mut lakes = 0u8;
    let n = (r.next() * 3.0) as usize;
    for _ in 0..n {
        let c = [r.range(8.0, VW - 9.0) + ox, r.range(8.0, VH - 9.0) + oy];
        let rad = 2.0 + r.next() * 2.5;
        if (c[1] - rail_y).abs() < 7.0 {
            continue;
        }
        let outline = make_lake(&s, c, rad, 1.2);
        water.lakes.push(outline);
        lakes += 1;
    }

    let rail = vec![[0.0, rail_y], [SIZE[0], rail_y]];
    let side = if coast_north { ROAD_OFF } else { -ROAD_OFF };
    let mut road_y = rail_y + side;
    if water.edge_distance([0.5, road_y]) < 1.0 {
        road_y = rail_y - side;
    }
    let road = vec![[0.0, road_y], [ox + 14.5, road_y]];

    let hill_amp = 1.8 + 2.2 * r.next();
    let forest_cut = 0.5 + 0.12 * r.next();
    let shape = Shape { s, gorge_at: None, hill_amp, hill_scale: 16.0, forest_cut, wood_scale: 9.0, slope_lim: 0.7, ridge_gorge: false };

    let summary = MapSummary { coast_north, river: has_river && hi > lo, lakes, kind: ValleyKind::Coastal, has_sea: true };
    Laid { water, rail, road, summary, shape }
}

fn make_lake(s: &u64, c: P, rad: f32, rough: f32) -> Vec<P> {
    (0..24)
        .map(|k| {
            let a = k as f32 / 24.0 * std::f32::consts::TAU;
            let dir = [a.cos(), a.sin()];
            let edge = rad + rough * (fbm(s ^ 0x1A4E ^ ((c[0] * 13.0) as u64), c[0] + dir[0] * rad - OX, c[1] + dir[1] * rad - OY, 3.5) - 0.5);
            add(c, mul(dir, edge.max(1.0)))
        })
        .collect()
}

/// Distance of a candidate rail/road segment to the sea polygon (always `>= 1e6` if landlocked).
fn sea_clearance(water: &Water, a: P, b: P) -> f32 {
    if water.sea.len() < 3 {
        return 1e6;
    }
    let mut min_d = f32::MAX;
    for i in 0..=40 {
        let p = lerp(a, b, i as f32 / 40.0);
        min_d = min_d.min(poly_distance(&water.sea, p));
    }
    min_d
}

/// Varied valley generation across all 6 geography archetypes.
fn lay_out_varied(seed: u64, s: u64, attempt: u64) -> Laid {
    let mut r = Rng(s | 1);
    for _ in 0..4 {
        r.next();
    }
    const CLASSIC_KINDS: [ValleyKind; 6] = [
        ValleyKind::Coastal,
        ValleyKind::Estuary,
        ValleyKind::RiverBend,
        ValleyKind::LakeDistrict,
        ValleyKind::Highland,
        ValleyKind::Peninsula,
    ];
    let kind = CLASSIC_KINDS[(seed.wrapping_add(attempt) as usize) % CLASSIC_KINDS.len()];
    let (ox, oy) = (OX, OY);
    let mut water = Water::default();
    let mut coast_north = r.next() < 0.5;
    let has_sea;
    let coastal_band = |north: bool, depth: f32, amp: f32| -> Vec<P> {
        let mut shore: Vec<P> = Vec::new();
        for k in 0..=64 {
            let x = k as f32 * SIZE[0] / 64.0;
            let d = (depth + amp * (fbm(s ^ 0xC0A5, x - ox, 0.0, 14.0) - 0.5) * 2.0).clamp(2.0, 15.0);
            shore.push([x, if north { oy + d } else { oy + VH - d }]);
        }
        let far = if north { -10.0 } else { SIZE[1] + 10.0 };
        let mut sea = vec![[-10.0, shore[0][1]]];
        sea.extend(shore.iter().copied());
        sea.push([SIZE[0] + 10.0, shore[64][1]]);
        sea.push([SIZE[0] + 10.0, far]);
        sea.push([-10.0, far]);
        if !north {
            sea.reverse();
        }
        sea
    };

    // Optional rail orientation / edge hints before picking lines.
    // Default rail passes through the center zone so towns have central access.
    let mut rail_p0 = [0.0f32, oy + r.range(24.0, 40.0)];
    let mut rail_p1 = [SIZE[0], oy + r.range(24.0, 40.0)];
    let mut road_p0 = [0.0f32, rail_p0[1] + ROAD_OFF];
    let mut road_p1 = [ox + r.range(14.0, 24.0), rail_p0[1] + ROAD_OFF];
    let mut ridge_gorge = false;
    let mut hill_amp = 1.6 + 2.2 * r.next();
    let mut hill_scale = r.range(12.0, 21.0);
    let mut forest_cut = r.range(0.42, 0.62);
    let mut wood_scale = r.range(8.0, 12.0);
    let mut slope_lim = 0.7;
    let mut lakes = 0u8;

    match kind {
        ValleyKind::Coastal => {
            has_sea = true;
            let edge = r.pick_idx(3); // 0 north, 1 south, 2 east
            let depth = r.range(4.0, 10.0);
            let bay = r.range(3.5, 6.0);
            if edge < 2 {
                coast_north = edge == 0;
                water.sea = coastal_band(coast_north, depth, bay);
                if r.next() < 0.75 {
                    let mid = if coast_north { oy + VH - r.range(12.0, 20.0) } else { oy + r.range(12.0, 20.0) };
                    let amp = r.range(3.0, 6.0);
                    let width = r.range(1.2, 2.4);
                    let line = (0..=128)
                        .map(|k| {
                            let x = k as f32 * SIZE[0] / 128.0;
                            let wob = (fbm(s ^ 0x51DE, x - ox, 3.0, 18.0) - 0.5) * 2.2;
                            [x, mid + amp * wob.clamp(-1.0, 1.0)]
                        })
                        .collect();
                    water.rivers.push(River { line, width });
                }
            } else {
                // East-facing harbor coast.
                coast_north = false;
                let mut shore: Vec<P> = Vec::new();
                for k in 0..=64 {
                    let y = k as f32 * SIZE[1] / 64.0;
                    let d = (depth + bay * (fbm(s ^ 0xEA57, 0.0, y - oy, 14.0) - 0.5) * 2.0).clamp(2.0, 14.0);
                    shore.push([ox + VW - d, y]);
                }
                let mut sea = vec![[shore[0][0], -10.0]];
                sea.extend(shore.iter().copied());
                sea.push([shore[64][0], SIZE[1] + 10.0]);
                sea.push([SIZE[0] + 10.0, SIZE[1] + 10.0]);
                sea.push([SIZE[0] + 10.0, -10.0]);
                water.sea = sea;
                // North-South railway inland from the East harbor.
                let rx0 = ox + r.range(18.0, 32.0);
                let rx1 = ox + r.range(18.0, 32.0);
                rail_p0 = [rx0, 0.0];
                rail_p1 = [rx1, SIZE[1]];
                let from_south = r.next() < 0.5;
                let side = if rx0 < ox + 25.0 { ROAD_OFF } else { -ROAD_OFF };
                let end_y = if from_south { oy + r.range(36.0, 44.0) } else { oy + r.range(16.0, 26.0) };
                let x_at = rx0 + (rx1 - rx0) * (end_y / SIZE[1]);
                road_p0 = [rx0 + side, if from_south { SIZE[1] } else { 0.0 }];
                road_p1 = [x_at + side, end_y];
                if r.next() < 0.7 {
                    let rx = ox + r.range(8.0, 14.0);
                    let line = (0..=128)
                        .map(|k| {
                            let y = k as f32 * SIZE[1] / 128.0;
                            let wob = (fbm(s ^ 0x51DF, 4.0, y - oy, 18.0) - 0.5) * 5.0;
                            [rx + wob, y]
                        })
                        .collect();
                    water.rivers.push(River { line, width: r.range(1.2, 2.2) });
                }
            }
        }
        ValleyKind::Estuary => {
            has_sea = true;
            water.sea = coastal_band(coast_north, r.range(5.0, 8.5), r.range(3.5, 5.5));
            // Broad tidal river curving down toward the sea coast or sweeping wide across the basin.
            let mid = if coast_north { oy + VH - r.range(14.0, 22.0) } else { oy + r.range(14.0, 22.0) };
            let slope = if r.next() < 0.5 { r.range(-6.0, 6.0) } else { 0.0 };
            let main_line: Vec<P> = (0..=128)
                .map(|k| {
                    let t = k as f32 / 128.0;
                    let x = t * SIZE[0];
                    let wob = (fbm(s ^ 0xE57A, x - ox, 2.0, 16.0) - 0.5) * 9.0;
                    [x, mid + slope * (t - 0.5) + wob]
                })
                .collect();
            water.rivers.push(River { line: main_line, width: r.range(2.8, 4.2) });
            // Feeder stream curving from the opposite highland edge into the wide river.
            let feeder_x = ox + r.range(12.0, VW - 12.0);
            let start_y = if coast_north { SIZE[1] } else { 0.0 };
            let trib: Vec<P> = (0..=48)
                .map(|k| {
                    let t = k as f32 / 48.0;
                    let y = start_y + (mid - start_y) * t;
                    let wob = (fbm(s ^ 0x71B0, t * 40.0, 0.0, 10.0) - 0.5) * 7.0;
                    [feeder_x + wob, y]
                })
                .collect();
            water.rivers.push(River { line: trib, width: r.range(1.1, 1.6) });
            hill_amp = r.range(1.0, 2.4);
            forest_cut = r.range(0.48, 0.63);
        }
        ValleyKind::RiverBend => {
            // Landlocked valley shaped by a prominent S-curving river (+ optional tributary).
            has_sea = false;
            coast_north = false;
            let y_or_x = r.next() < 0.5;
            if y_or_x {
                // Big east-west meander; railway runs north-south or offset from the bend.
                let mid = oy + r.range(24.0, 40.0);
                let amp = r.range(10.0, 18.0);
                let line: Vec<P> = (0..=128)
                    .map(|k| {
                        let t = k as f32 / 128.0;
                        let x = t * SIZE[0];
                        let s_curve = (t * std::f32::consts::TAU * 1.15 + r.next() * 0.2).sin() * 0.55;
                        let wob = (fbm(s ^ 0xBEE0, x - ox, 5.0, 20.0) - 0.5) * 1.4;
                        [x, mid + amp * (s_curve + wob).clamp(-1.0, 1.0)]
                    })
                    .collect();
                water.rivers.push(River { line, width: r.range(2.2, 3.4) });
                let rx = ox + r.range(20.0, 42.0);
                rail_p0 = [rx, 0.0];
                rail_p1 = [rx + r.range(-6.0, 6.0), SIZE[1]];
                let from_south = r.next() < 0.5;
                road_p0 = [rx + ROAD_OFF, if from_south { SIZE[1] } else { 0.0 }];
                let end_y = oy + if from_south { r.range(36.0, 44.0) } else { r.range(18.0, 26.0) };
                road_p1 = [rx + ROAD_OFF, end_y];
            } else {
                // Wide north-south river winding across an east-west rail valley.
                let mid = ox + r.range(24.0, 40.0);
                let amp = r.range(10.0, 18.0);
                let line: Vec<P> = (0..=128)
                    .map(|k| {
                        let t = k as f32 / 128.0;
                        let y = t * SIZE[1];
                        let s_curve = (t * std::f32::consts::TAU * 1.1).sin() * 0.55;
                        let wob = (fbm(s ^ 0xBEE1, 5.0, y - oy, 20.0) - 0.5) * 1.4;
                        [mid + amp * (s_curve + wob).clamp(-1.0, 1.0), y]
                    })
                    .collect();
                water.rivers.push(River { line, width: r.range(2.2, 3.4) });
                let ry = oy + r.range(24.0, 38.0);
                rail_p0 = [0.0, ry];
                rail_p1 = [SIZE[0], ry + r.range(-8.0, 8.0)];
                let from_east = r.next() < 0.5;
                road_p0 = [if from_east { SIZE[0] } else { 0.0 }, ry - ROAD_OFF];
                road_p1 = [ox + if from_east { r.range(36.0, 46.0) } else { r.range(14.0, 24.0) }, ry - ROAD_OFF];
            }
            if r.next() < 0.55 {
                let fy = oy + r.range(12.0, VH - 12.0);
                let line: Vec<P> = (0..=64)
                    .map(|k| {
                        let x = k as f32 * SIZE[0] / 64.0;
                        [x, fy + (fbm(s ^ 0x721B, x, 0.0, 14.0) - 0.5) * 10.0]
                    })
                    .collect();
                water.rivers.push(River { line, width: r.range(1.1, 1.6) });
            }
            hill_amp = r.range(1.6, 3.4);
        }
        ValleyKind::LakeDistrict => {
            // Landlocked lake country with 3-6 large glacial lakes and dense woods.
            has_sea = false;
            coast_north = false;
            let ry = oy + r.range(26.0, 38.0);
            rail_p0 = [0.0, ry];
            rail_p1 = [SIZE[0], ry + r.range(-6.0, 6.0)];
            let from_east = r.next() < 0.5;
            road_p0 = [if from_east { SIZE[0] } else { 0.0 }, ry + ROAD_OFF];
            road_p1 = [ox + if from_east { r.range(38.0, 48.0) } else { r.range(14.0, 24.0) }, ry + ROAD_OFF];
            let target_lakes = 3 + r.pick_idx(4); // 3..=6 lakes
            for _ in 0..(target_lakes * 4) {
                if lakes >= target_lakes as u8 {
                    break;
                }
                let c = [ox + r.range(6.0, VW - 6.0), oy + r.range(6.0, VH - 6.0)];
                let rad = r.range(3.0, 6.4);
                if line_distance(&[rail_p0, rail_p1], c) < rad + 4.0 || dist(c, road_p1) < rad + 4.5 {
                    continue;
                }
                if water.lakes.iter().any(|l| poly_distance(l, c) < rad + 2.0) {
                    continue;
                }
                water.lakes.push(make_lake(&s, c, rad, 1.8));
                lakes += 1;
            }
            if r.next() < 0.5 {
                let sy = if ry > oy + 32.0 { oy + 12.0 } else { oy + VH - 12.0 };
                let line: Vec<P> = (0..=96)
                    .map(|k| {
                        let x = k as f32 * SIZE[0] / 96.0;
                        [x, sy + (fbm(s ^ 0x57EA, x, 1.0, 14.0) - 0.5) * 6.0]
                    })
                    .collect();
                water.rivers.push(River { line, width: 1.2 });
            }
            hill_amp = r.range(1.2, 2.8);
            forest_cut = r.range(0.39, 0.54);
            wood_scale = r.range(7.5, 11.0);
        }
        ValleyKind::Highland => {
            // Dramatic mountain pass & forested ridges (70% landlocked, 30% fjord coast).
            has_sea = r.next() < 0.30;
            if has_sea {
                water.sea = coastal_band(coast_north, r.range(4.0, 7.0), r.range(4.5, 7.5));
            } else {
                coast_north = false;
            }
            ridge_gorge = true;
            let ry = oy + r.range(27.0, 37.0);
            rail_p0 = [0.0, ry];
            rail_p1 = [SIZE[0], ry + r.range(-5.0, 5.0)];
            let side = if coast_north { ROAD_OFF } else { -ROAD_OFF };
            road_p0 = [if r.next() < 0.5 { 0.0 } else { SIZE[0] }, ry + side];
            road_p1 = [if road_p0[0] < 1.0 { ox + r.range(15.0, 24.0) } else { ox + r.range(38.0, 48.0) }, ry + side];
            let r_mid = ry + if coast_north { 11.0 } else { -11.0 };
            let line: Vec<P> = (0..=128)
                .map(|k| {
                    let x = k as f32 * SIZE[0] / 128.0;
                    [x, r_mid + (fbm(s ^ 0x4168, x - ox, 2.0, 16.0) - 0.5) * 5.0]
                })
                .collect();
            water.rivers.push(River { line, width: r.range(1.1, 1.7) });
            hill_amp = r.range(3.2, 4.9);
            hill_scale = r.range(11.0, 16.0);
            forest_cut = r.range(0.40, 0.54);
            slope_lim = 0.78;
        }
        _ => {
            // Peninsula (or fallback): twin shorelines on two sides.
            // L-shaped sound/ocean wrapping two adjacent sides around the peninsula valley.
            has_sea = true;
            let north = coast_north;
            let east = r.next() < 0.5;
            let nd = r.range(2.5, 6.5);
            let sd = r.range(2.5, 6.5);
            let corner_x = if east { ox + VW - sd } else { ox + sd };
            let corner_y = if north { oy + nd } else { oy + VH - nd };
            let far_y = if north { -10.0 } else { SIZE[1] + 10.0 };
            let far_x = if east { SIZE[0] + 10.0 } else { -10.0 };
            let opp_x = if east { -10.0 } else { SIZE[0] + 10.0 };
            let opp_y = if north { SIZE[1] + 10.0 } else { -10.0 };
            // Build monotonic L-shore in valley coordinates without self-intersection.
            let mut shore: Vec<P> = Vec::new();
            for k in 0..=40 {
                let t = k as f32 / 40.0;
                let x = opp_x + (corner_x - opp_x) * t;
                let n = (fbm(s ^ 0xAA01, x - ox, 0.0, 12.0) - 0.5) * 4.5;
                let y = if north { (oy + nd + n).clamp(oy + 1.5, oy + 9.0) } else { (oy + VH - nd - n).clamp(oy + VH - 9.0, oy + VH - 1.5) };
                shore.push([x, y]);
            }
            for k in 1..=40 {
                let t = k as f32 / 40.0;
                let y = corner_y + (opp_y - corner_y) * t;
                let n = (fbm(s ^ 0xBB02, 0.0, y - oy, 12.0) - 0.5) * 4.5;
                let x = if east { (ox + VW - sd - n).clamp(ox + VW - 9.0, ox + VW - 1.5) } else { (ox + sd + n).clamp(ox + 1.5, ox + 9.0) };
                shore.push([x, y]);
            }
            let mut sea = vec![[opp_x, far_y], [far_x, far_y], [far_x, opp_y]];
            sea.extend(shore.iter().rev().copied());
            water.sea = sea;
            // Diagonal rail cutting cleanly across the dry inland neck, clear of both shores.
            let dry_y0 = if north { oy + 32.0 + r.range(0.0, 10.0) } else { oy + 20.0 + r.range(0.0, 10.0) };
            let dry_x1 = if east { ox + 22.0 + r.range(0.0, 12.0) } else { ox + 30.0 + r.range(0.0, 12.0) };
            if east {
                rail_p0 = [0.0, dry_y0];
                rail_p1 = [dry_x1, opp_y.clamp(0.0, SIZE[1])];
            } else {
                rail_p0 = [dry_x1, opp_y.clamp(0.0, SIZE[1])];
                rail_p1 = [SIZE[0], dry_y0];
            }
            let mid = lerp(rail_p0, rail_p1, 0.45);
            let dir = norm(sub(rail_p1, rail_p0));
            let perp = mul(left(dir), if north == east { -ROAD_OFF } else { ROAD_OFF });
            let start_edge = if east { [0.0, (rail_p0[1] + perp[1]).clamp(oy + 15.0, oy + VH - 15.0)] } else { [SIZE[0], (rail_p1[1] + perp[1]).clamp(oy + 15.0, oy + VH - 15.0)] };
            road_p0 = start_edge;
            road_p1 = add(mid, perp);
            hill_amp = r.range(1.1, 2.4);
            forest_cut = r.range(0.46, 0.62);
        }
    }

    // Extra random lakes where none were specifically laid out.
    if !matches!(kind, ValleyKind::LakeDistrict) {
        let extra = (r.next() * 2.5) as usize;
        for _ in 0..extra {
            let c = [r.range(8.0, VW - 9.0) + ox, r.range(8.0, VH - 9.0) + oy];
            let rad = 1.8 + r.next() * 2.5;
            if line_distance(&[rail_p0, rail_p1], c) < rad + 4.5 || dist(c, road_p1) < rad + 4.0 {
                continue;
            }
            if water.sea.len() >= 3 && poly_distance(&water.sea, c) < rad + 2.0 {
                continue;
            }
            water.lakes.push(make_lake(&s, c, rad, 1.3));
            lakes += 1;
        }
    }

    let rail = vec![rail_p0, rail_p1];
    let mut road = vec![road_p0, road_p1];
    // Guarantee road approach isn't soaked by the sea if random offset pushed near shore.
    if sea_clearance(&water, road[0], road[1]) < 1.0 {
        let dir = norm(sub(rail_p1, rail_p0));
        let perp = left(dir);
        road[0] = add(road_p0, mul(perp, 2.0 * ROAD_OFF));
        road[1] = add(road_p1, mul(perp, 2.0 * ROAD_OFF));
    }

    let gorge_at = ridge_gorge.then_some(road_p1);
    let shape = Shape { s, gorge_at, hill_amp, hill_scale, forest_cut, wood_scale, slope_lim, ridge_gorge };

    let summary = MapSummary { coast_north, river: !water.rivers.is_empty(), lakes, kind, has_sea };
    Laid { water, rail, road, summary, shape }
}

/// The ground of a map `size` across: hills from noise measured from `o`
/// (the valley's corner), flattened by the railway and towards the water,
/// the water's beds carved, the railway and road on level beds, and the
/// woods. In a region (`ridges`: the start square's corner) ridges rise
/// away from the start square and the beds stop short of the water (the
/// lines bridge it).
/// The hills at p, before the water flattens them (see `sculpt_ground`):
/// the valley's own (`sh`, its noise from `o`), kept low by the railway
/// (`rail`), and with `ridges` the ridges rising away from the start
/// square with that corner.
fn hills(sh: &Shape, rail: &[P], o: P, ridges: Option<P>, p: P) -> f32 {
    let Shape { s, gorge_at, hill_amp, hill_scale, ridge_gorge, .. } = *sh;
    let (ox, oy) = (o[0], o[1]);
    let d_rail = line_distance(rail, p);
    // Level out to the road in beside the railway, rising past it.
    let flat = ((d_rail - ROAD_OFF).max(0.0) / 8.0).min(1.0);
    let town_flat = if let Some(c) = gorge_at { ((dist(p, c) - 10.0).max(0.0) / 8.0).min(1.0) } else { 1.0 };
    let n = fbm(s ^ 0x4111, p[0] - ox, p[1] - oy, hill_scale);
    let mut hill = (((n - 0.42) * 2.4).max(0.0) * hill_amp * flat).min(if ridge_gorge { 5.0 } else { 4.0 });
    if ridge_gorge {
        // Twin valley walls rising farther back from the rail pass.
        let wall = ((d_rail - 14.0).max(0.0) / 22.0).min(1.0) * 2.4;
        hill = (hill + wall * (0.4 + 0.6 * n) * town_flat).min(5.0);
    }
    if let Some(c) = ridges {
        // Ridges, none within 8 units of the start square, at full
        // height 64 out: crests where broad noise crosses its middle.
        let fade = ((outside_square(c, p) - 8.0) / 56.0).clamp(0.0, 1.0);
        if fade > 0.0 {
            let crest = (1.0 - ((fbm(s ^ 0x41D6, p[0] - ox, p[1] - oy, 90.0) - 0.5) * 4.0).abs().min(1.0)).powi(2);
            let tall = fbm(s ^ 0x41D7, p[0] - ox, p[1] - oy, 150.0);
            hill = (hill + crest * (1.0 + 5.0 * tall) * fade * flat).min(7.0);
        }
    }
    hill
}

/// How wooded p is, 0..1, with the ground `h` high there and `clear` the
/// distance to the nearest railway or road (see `sculpt_ground`).
fn woods_at(sh: &Shape, o: P, h: f32, clear: f32, p: P) -> f32 {
    if h < SHORE * 0.5 {
        return 0.0;
    }
    let f = fbm(sh.s ^ 0xF0E5, p[0] - o[0], p[1] - o[1], sh.wood_scale) + 0.15 * (h - SHORE);
    let mut v = ((f - sh.forest_cut) * 4.0).clamp(0.0, 1.0);
    if clear < 1.5 {
        v *= 0.3;
    }
    v
}

/// The ground for a valley or a region: hills (`hills`), flattened by the
/// water, kept walkable, the water's beds carved, the railway and road on
/// level beds, and woods. The classic map's hills sink to the shore's
/// height at its edges; a region's run on past them (`Beyond`).
fn sculpt_ground(water: &Water, lines: &[Vec<P>; 2], sh: &Shape, size: P, o: P, ridges: Option<P>) -> Ground {
    let slope_lim = sh.slope_lim;
    let rail = &lines[0];
    let mut g = Ground::flat(size);
    let edge_taper = |p: P| if ridges.is_some() { 1.0 } else { (p[0].min(p[1]).min(size[0] - p[0]).min(size[1] - p[1]) / 6.0).clamp(0.0, 1.0) };
    g.height.each_near([0.0, 0.0], size, 0.0, |p, h| {
        let hill = hills(sh, rail, o, ridges, p);
        let near = (water.edge_distance(p) / 3.0).clamp(0.0, 1.0);
        *h = SHORE + hill * near * edge_taper(p);
    });
    limit_slope(&mut g, slope_lim);
    water.carve(&mut g, 1.5);
    // Railway and road on dry, level beds over their true bounding boxes.
    for l in lines {
        let y = SHORE;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in l {
            min_x = min_x.min(q[0]);
            min_y = min_y.min(q[1]);
            max_x = max_x.max(q[0]);
            max_y = max_y.max(q[1]);
        }
        g.height.each_near(
            [(min_x - 2.0).max(0.0), (min_y - 2.0).max(0.0)],
            [(max_x + 2.0).min(size[0]), (max_y + 2.0).min(size[1])],
            0.0,
            |p, h| {
                if ridges.is_some() && water.edge_distance(p) < 1.5 {
                    return;
                }
                let d = line_distance(l, p);
                if d < 0.7 {
                    *h = y;
                } else if d < 1.5 {
                    let t = (d - 0.7) / 0.8;
                    *h = y + (*h - y) * t;
                }
            },
        );
    }
    let hg = g.height.clone();
    let wsize = g.size;
    g.woods.each_near([0.0, 0.0], wsize, 0.0, |p, v| {
        let h = hg.sample(p);
        let clear = if h < SHORE * 0.5 { f32::MAX } else { lines.iter().map(|l| line_distance(l, p)).fold(f32::MAX, f32::min) };
        *v = woods_at(sh, o, h, clear, p);
    });
    g
}

/// How far p lies outside the start square with corner c (0 inside).
fn outside_square(c: P, p: P) -> f32 {
    let dx = (c[0] - p[0]).max(p[0] - c[0] - CLASSIC[0]).max(0.0);
    let dy = (c[1] - p[1]).max(p[1] - c[1] - CLASSIC[1]).max(0.0);
    dx.hypot(dy)
}

/// A region's side: four start squares across, 16 in all.
pub const REGION: f32 = 512.0;

/// The region for `seed`, `REGION` units a side: seeds 1 and 9 preserve the
/// classic tutorial/test valley layout, while all other seeds use the dynamic
/// region-first generator (`regiongen::generate_region`).
pub fn region(seed: u64) -> Map {
    region_with(seed, MapGenOptions::default())
}

/// The region for `seed` with explicit player options (`MapGenOptions`).
pub fn region_with(seed: u64, opts: MapGenOptions) -> Map {
    if (seed == 1 || seed == 9) && opts == MapGenOptions::default() {
        return region_classic(seed);
    }
    crate::regiongen::generate_region(seed, opts)
}

/// Legacy classic-valley-extended-to-region generator (preserved for seeds 1 & 9).
fn region_classic(seed: u64) -> Map {
    let (classic, laid) = generate_laid(seed);
    let size = [REGION, REGION];
    let corner = start_corner(&classic);
    let mv = |p: P| add(p, corner);
    let mut r = Rng((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5E61_0A11) | 1);
    let s = laid.shape.s;

    // The railway and the road in, straight on to the region's edges.
    let rail = laid.rail.iter().map(|&p| mv(p)).collect::<Vec<P>>();
    let rail = vec![to_edge(rail[0], sub(rail[0], rail[1]), size), to_edge(rail[1], sub(rail[1], rail[0]), size)];
    let road = laid.road.iter().map(|&p| mv(p)).collect::<Vec<P>>();
    let road = vec![to_edge(road[0], sub(road[0], road[1]), size), road[1]];
    let lines = [rail.clone(), road.clone()];
    let from_lines = |p: P| line_distance(&rail, p).min(line_distance(&road, p));

    // The sea's shore carried on both ways, clear of the lines; and on to
    // the horizon.
    let sea = carry_sea_on(&laid.water.sea, corner, size, PAST, s ^ 0x5EA0, &from_lines);
    let in_sea = |p: P| sea.len() >= 3 && poly_distance(&sea, p) < 0.0;
    let far_sea = carry_sea_on(&laid.water.sea, corner, size, BEYOND, s ^ 0x5EA0, &from_lines);
    let far_water = Water::new(far_sea.clone(), Vec::new(), Vec::new());
    let in_far_sea = |p: P| far_sea.len() >= 3 && far_water.edge_distance(p) < 0.0;
    let mut far_rivers: Vec<River> = Vec::new();

    // The rivers carried on from the ends that ran off the square, as far
    // as the sea.
    let mut rivers: Vec<River> = Vec::new();
    let mut carried: Vec<(usize, Vec<P>)> = Vec::new();
    for (k, rv) in laid.water.rivers.iter().enumerate() {
        let line: Vec<P> = rv.line.iter().map(|&p| mv(p)).collect();
        let mut front = Vec::new();
        let mut back = Vec::new();
        let (mut far_front, mut far_back) = (Vec::new(), Vec::new());
        for at_start in [true, false] {
            let n = line.len();
            if n < 2 {
                continue;
            }
            let (end, prev) = if at_start { (line[0], line[(6).min(n - 1)]) } else { (line[n - 1], line[n - 1 - (6).min(n - 1)]) };
            let local = norm(sub(end, prev));
            let Some(out) = way_out(sub(end, corner), local) else { continue };
            let far = carry_on(end, local, out, size, BEYOND, s ^ (0x7173 + 2 * k as u64 + at_start as u64), 0.9, 1.0, &|_| f32::MAX);
            // As far as `PAST` beyond the edge it's the river in the region.
            let outside = |p: P| p[0] < -PAST || p[1] < -PAST || p[0] > size[0] + PAST || p[1] > size[1] + PAST;
            let mut more: Vec<P> = far.iter().position(|&p| outside(p)).map_or(far.clone(), |k| far[..=k].to_vec());
            if let Some(cut) = more.iter().position(|&p| in_sea(p)) {
                more.truncate(cut + 2);
            }
            let mut far = far;
            if let Some(cut) = far.iter().position(|&p| in_far_sea(p)) {
                far.truncate(cut + 2);
            }
            if at_start {
                front = more;
                far_front = far;
            } else {
                back = more;
                far_back = far;
            }
        }
        let mut whole: Vec<P> = front.iter().rev().copied().collect();
        whole.extend(&line);
        whole.extend(&back);
        let mut far_whole: Vec<P> = far_front.iter().rev().copied().collect();
        far_whole.extend(&line);
        far_whole.extend(&far_back);
        far_rivers.push(River { line: far_whole, width: rv.width });
        let mut ext = front;
        ext.extend(back);
        carried.push((rivers.len(), ext));
        rivers.push(River { line: whole, width: rv.width });
    }

    // Branches into the rivers carried on, from well away from the square.
    let mut branches = Vec::new();
    for (k, ext) in &carried {
        let width = rivers[*k].width;
        let tries = if width >= 2.0 { 3 } else { 1 };
        for b in 0..tries {
            if ext.len() < 40 || r.next() < 0.35 {
                continue;
            }
            let i = 10 + r.pick_idx(ext.len() - 20);
            let j = ext[i];
            if outside_square(corner, j) < 30.0 {
                continue;
            }
            let along = norm(sub(ext[i + 1], ext[i - 1]));
            let side = if r.next() < 0.5 { 1.0 } else { -1.0 };
            let turn = r.range(-0.5, 0.5);
            let n = mul(left(along), side);
            let dir = norm(add(mul(n, turn.cos()), mul(along, turn.sin())));
            let length = r.range(60.0, 150.0);
            let src = add(j, mul(dir, length));
            let line = branch(src, j, s ^ (0xB4A0 + b as u64 + 8 * *k as u64), length * 0.18);
            let clear = line.iter().all(|&p| outside_square(corner, p) > 16.0 && !in_sea(p) && p[0] > 2.0 && p[1] > 2.0 && p[0] < size[0] - 2.0 && p[1] < size[1] - 2.0);
            if clear {
                branches.push(River { line, width: r.range(1.1, 1.8) });
            }
        }
    }
    rivers.extend(branches);

    // Lakes about the region, clear of the square, the lines and the water.
    let mut lakes: Vec<Vec<P>> = laid.water.lakes.iter().map(|l| l.iter().map(|&p| mv(p)).collect()).collect();
    let want = 3 + r.pick_idx(6);
    let mut placed = 0;
    for _ in 0..want * 6 {
        if placed >= want {
            break;
        }
        let c = [r.range(16.0, size[0] - 16.0), r.range(16.0, size[1] - 16.0)];
        let rad = r.range(3.0, 9.0);
        let clear = outside_square(corner, c) > rad + 12.0
            && from_lines(c) > rad + 5.0
            && (sea.len() < 3 || poly_distance(&sea, c) > rad + 4.0)
            && rivers.iter().all(|rv| line_distance(&rv.line, c) - rv.width * 0.5 > rad + 3.0)
            && lakes.iter().all(|l| poly_distance(l, c) > rad + 3.0);
        if clear {
            lakes.push(make_lake(&s, c, rad, 1.6));
            placed += 1;
        }
    }

    // Beyond the edge: the rivers that ran off it carried on to the
    // horizon (with the region's branches and lakes, for the edge), the
    // sea, and the railway and road straight on.
    far_rivers.extend(rivers[far_rivers.len()..].iter().cloned());
    let o = add(corner, [OX, OY]);
    let beyond = Beyond {
        past: BEYOND,
        shape: laid.shape,
        o,
        corner,
        water: Water::new(far_sea, far_rivers, lakes.clone()),
        lines: [straight_on(&rail, size, BEYOND), straight_on(&road, size, BEYOND)],
        regional: None,
    };
    let water = Water::new(sea, rivers, lakes);
    let ground = sculpt_ground(&water, &lines, &laid.shape, size, o, Some(corner));
    Map { seed, ground, water, rail, road, summary: laid.summary, valley: (o, [VW, VH]), beyond: Some(beyond) }
}

/// How far past a region's edge its lines are carried (`carry_on`): the
/// rivers and the sea's shore that ran off it.
pub(crate) const PAST: f32 = 10.0;

/// How far past a region's edge the land beyond goes (`Beyond`): seven
/// regions' sides, so the haze has swallowed it before it ends.
pub const BEYOND: f32 = 3584.0;

pub(crate) fn straight_on_pub(line: &[P], size: P, past: f32) -> Vec<P> {
    straight_on(line, size, past)
}

/// A line through a region (its ends at the region's edges, or within it)
/// carried straight on from each end at an edge, `past` units beyond.
fn straight_on(line: &[P], size: P, past: f32) -> Vec<P> {
    let n = line.len();
    if n < 2 {
        return line.to_vec();
    }
    let at_edge = |p: P| p[0] <= 0.01 || p[1] <= 0.01 || p[0] >= size[0] - 0.01 || p[1] >= size[1] - 0.01;
    let big = [size[0] + 2.0 * past, size[1] + 2.0 * past];
    let on = |p: P, d: P| sub(to_edge(add(p, [past, past]), d, big), [past, past]);
    let mut out = Vec::with_capacity(n + 2);
    if at_edge(line[0]) {
        out.push(on(line[0], sub(line[0], line[1])));
    }
    out.extend_from_slice(line);
    if at_edge(line[n - 1]) {
        out.push(on(line[n - 1], sub(line[n - 1], line[n - 2])));
    }
    out
}

/// The land beyond a region's edges, out to the horizon (`past` units
/// beyond): the same generator's, so the hills and woods, the sea, the
/// rivers that ran off the region, and the railway and road in, carry on.
/// Only drawn: nothing is built there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Beyond {
    pub past: f32,
    shape: Shape,
    /// Where the valley's noise is measured from, and the start square's
    /// corner (the ridges rise away from it).
    o: P,
    corner: P,
    /// The sea and the rivers carried on to the horizon, and the region's
    /// lakes.
    pub water: Water,
    /// The railway and the road in, carried on.
    pub lines: [Vec<P>; 2],
    /// Continuous regional macro terrain recipe for format-14 dynamic maps.
    #[serde(default, deserialize_with = "crate::save::since_14", serialize_with = "crate::save::write_since_14")]
    regional: Option<RegionalBeyond>,
}

impl Beyond {
    pub fn is_regional(&self) -> bool {
        self.regional.is_some()
    }

    pub(crate) fn from_regional(past: f32, rb: RegionalBeyond, o: P, corner: P, water: Water, lines: [Vec<P>; 2]) -> Self {
        let shape = Shape {
            s: rb.seed,
            gorge_at: None,
            hill_amp: rb.hill_amp,
            hill_scale: rb.hill_scale,
            forest_cut: rb.forest_cut,
            wood_scale: rb.wood_scale,
            slope_lim: 1.4,
            ridge_gorge: false,
        };
        Self { past, shape, o, corner, water, lines, regional: Some(rb) }
    }

    /// The ground's height at p, as the region's generator shapes it,
    /// for ground sampled every `step` units there: hills flattened near
    /// water (and level for a step either side of a river, rising over
    /// half a step more, so a river drawn over the land lies on level
    /// ground however coarse), the sea's and lakes' beds, and the railway
    /// and road on level beds; with the distances from p to the sea or a
    /// lake and to a river (`Water::edge_distances`). The rivers aren't
    /// carved: they are drawn over the land.
    pub fn ground(&self, p: P, step: f32) -> (f32, f32, f32) {
        let w = &self.water;
        let (open, river) = w.edge_distances(p);
        if let Some(rb) = &self.regional {
            let level = step.min(crate::water::WATER_REACH * 0.6);
            let rise = (0.5 * step).clamp(3.0, crate::water::WATER_REACH - level);
            let nt = (open / 5.0).clamp(0.0, 1.0);
            let near_open = nt * nt * (3.0 - 2.0 * nt);
            let near_riv = (river / 18.0).clamp(0.0, 1.0).powf(0.85).min(((river - level) / rise).clamp(0.0, 1.0));
            let hill = rb.raw_hill(p) * near_open.min(near_riv);
            let mut h = if open < 0.0 {
                -1.25 * (1.0 - (open * 0.45).exp())
            } else {
                let b_open = 0.28 * ((open / 3.2).clamp(0.0, 1.0)) + 0.42 * ((open - 3.2).max(0.0) / 18.0).clamp(0.0, 1.0);
                let b_riv = 0.34 * ((river / 2.4).clamp(0.0, 1.0)) + 0.48 * ((river - 2.4).max(0.0) / 18.0).clamp(0.0, 1.0);
                let shore_rise = b_open.min(b_riv);
                let d_min = open.min(river);
                let bt = (d_min / 3.5).clamp(0.0, 1.0);
                let bt = bt * bt * (3.0 - 2.0 * bt);
                shore_rise + (SHORE + hill - shore_rise).max(0.0) * bt
            };
            if open < 0.0 {
                h = h.max(-1.25);
            }
            return (h, open, river);
        }
        let hill = hills(&self.shape, &self.lines[0], self.o, Some(self.corner), p);
        let level = step.min(crate::water::WATER_REACH * 0.6);
        let rise = (0.5 * step).clamp(3.0, crate::water::WATER_REACH - level);
        let near = (open.min(river) / 3.0).clamp(0.0, 1.0).min(((river - level) / rise).clamp(0.0, 1.0));
        let mut h = SHORE + hill * near;
        // The sea's and lakes' beds (as `Water::carve`, bank 1.5).
        if open < 0.0 {
            h = (crate::water::WATER_LEVEL + open * 0.6).max(crate::water::BED);
        } else if open < 1.5 {
            let t = open / 1.5;
            let t = t * t * (3.0 - 2.0 * t);
            h = crate::water::WATER_LEVEL + open * 0.6 + (h - crate::water::WATER_LEVEL - open * 0.6) * t;
        }
        // The railway and road on level beds (as `sculpt_ground`).
        if open.min(river) >= 1.5 {
            for l in &self.lines {
                let d = line_distance(l, p);
                if d < 0.7 {
                    h = SHORE;
                } else if d < 1.5 {
                    h = SHORE + (h - SHORE) * (d - 0.7) / 0.8;
                }
            }
        }
        (h, open, river)
    }

    /// How wooded p is, 0..1, with the ground `h` high there.
    pub fn woods(&self, p: P, h: f32) -> f32 {
        let clear = if h < SHORE * 0.5 { f32::MAX } else { self.lines.iter().map(|l| line_distance(l, p)).fold(f32::MAX, f32::min) };
        if let Some(rb) = &self.regional {
            rb.woods_at(p, h, 0.0, clear)
        } else {
            woods_at(&self.shape, self.o, h, clear, p)
        }
    }
}

/// Where the start square goes in the region: against the side (or two)
/// its edge is mostly sea along, otherwise in the middle (on the 16-unit
/// land grid).
fn start_corner(m: &Map) -> P {
    let sea = |p: P| m.water.sea.len() >= 3 && poly_distance(&m.water.sea, p) < 0.0;
    let c = CLASSIC[0];
    let share = |f: &dyn Fn(f32) -> P| (0..=32).filter(|&k| sea(f(k as f32 * c / 32.0))).count() as f32 / 33.0;
    let (west, east) = (share(&|t| [0.5, t]), share(&|t| [c - 0.5, t]));
    let (north, south) = (share(&|t| [t, 0.5]), share(&|t| [t, c - 0.5]));
    let middle = ((REGION - c) / 2.0 / 16.0).round() * 16.0;
    let pick = |lo: f32, hi: f32| {
        if lo > 0.6 && lo >= hi {
            0.0
        } else if hi > 0.6 {
            REGION - c
        } else {
            middle
        }
    };
    [pick(west, east), pick(north, south)]
}

/// The way out of the start square from q (start-square coordinates) on
/// or beyond its edge, heading `dir`: the outward side it's at that dir
/// heads most along (None if q isn't at an edge).
fn way_out(q: P, dir: P) -> Option<P> {
    let c = CLASSIC[0];
    [([-1.0, 0.0], q[0]), ([1.0, 0.0], c - q[0]), ([0.0, -1.0], q[1]), ([0.0, 1.0], c - q[1])]
        .into_iter()
        .filter(|&(_, inside)| inside < 1.5)
        .max_by(|a, b| dot(a.0, dir).total_cmp(&dot(b.0, dir)))
        .map(|(n, _)| n)
}

/// From p along d to the edge of a map `size` across (p itself if it's on
/// the edge already).
fn to_edge(p: P, d: P, size: P) -> P {
    if p[0] <= 0.0 || p[1] <= 0.0 || p[0] >= size[0] || p[1] >= size[1] {
        return [p[0].clamp(0.0, size[0]), p[1].clamp(0.0, size[1])];
    }
    let d = norm(d);
    let mut t = f32::MAX;
    for i in 0..2 {
        if d[i] > 1e-6 {
            t = t.min((size[i] - p[i]) / d[i]);
        } else if d[i] < -1e-6 {
            t = t.min(-p[i] / d[i]);
        }
    }
    let q = add(p, mul(d, t));
    [q[0].clamp(0.0, size[0]), q[1].clamp(0.0, size[1])]
}

/// Smallest turn from heading b to heading a, in -PI..PI.
fn turn(a: f32, b: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut d = (a - b) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    d
}

/// A line carried on from `from` (heading `local`) out past a region
/// `size` across (`past` units beyond its edge): a point every `step` units,
/// wandering up to about `wander` radians either side of `out` (the way
/// out of the start square, which it never turns more than 69 degrees
/// from, so it never comes back), and steering clear of anything closer
/// than 6 units by `keep_off`.
/// Carried farther (`past` more), the line is the same as far as it went,
/// and goes on.
#[allow(clippy::too_many_arguments)]
fn carry_on(from: P, local: P, out: P, size: P, past: f32, seed: u64, wander: f32, step: f32, keep_off: &dyn Fn(P) -> f32) -> Vec<P> {
    let heading = |d: P| d[1].atan2(d[0]);
    let a_out = heading(out);
    let a_local = a_out + turn(heading(local), a_out).clamp(-1.2, 1.2);
    let w0 = fbm(seed, 0.0, 0.0, 40.0);
    let within = |p: P| p[0] >= -past && p[1] >= -past && p[0] <= size[0] + past && p[1] <= size[1] + past;
    let most = 4 * (size[0] + size[1] + 4.0 * (past - PAST)) as usize;
    let (mut p, mut t, mut pts) = (from, 0.0f32, Vec::new());
    while within(p) && pts.len() < most {
        t += step;
        let w = (fbm(seed, t, 0.0, 40.0) - w0) * 2.5 * wander;
        let k = (t / 16.0).min(1.0);
        let want = a_local + turn(a_out + w, a_local) * k;
        let here = keep_off(p);
        let mut next = None;
        for d in [0.0f32, 0.25, -0.25, 0.5, -0.5, 0.75, -0.75, 1.0, -1.0, 1.25, -1.25, 1.5, -1.5] {
            let a = a_out + turn(want + d, a_out).clamp(-1.2, 1.2);
            let q = add(p, [a.cos() * step, a.sin() * step]);
            let clear = keep_off(q);
            if clear >= 6.0 || clear >= here {
                next = Some(q);
                break;
            }
        }
        let a = a_out + turn(want, a_out).clamp(-1.2, 1.2);
        p = next.unwrap_or_else(|| add(p, [a.cos() * step, a.sin() * step]));
        pts.push(p);
    }
    pts
}

/// The sea's shore carried on both ways out `past` units beyond the
/// region's edges, and the sea closed round there on its side. `sea` is
/// the start square's (start-square coordinates): its shore is the run of
/// points not beyond the square at both coordinates.
fn carry_sea_on(sea: &[P], corner: P, size: P, past: f32, seed: u64, keep_off: &dyn Fn(P) -> f32) -> Vec<P> {
    let n = sea.len();
    if n < 3 {
        return Vec::new();
    }
    let c = CLASSIC[0];
    let beyond = |q: P| (q[0] < -0.5 || q[0] > c + 0.5) && (q[1] < -0.5 || q[1] > c + 0.5);
    // The longest run of shore points, round the polygon.
    let mut best: Option<(usize, usize)> = None;
    for i in 0..n {
        if beyond(sea[i]) || !beyond(sea[(i + n - 1) % n]) {
            continue;
        }
        let mut len = 0;
        while len < n && !beyond(sea[(i + len) % n]) {
            len += 1;
        }
        if best.is_none_or(|b| len > b.1) {
            best = Some((i, len));
        }
    }
    let Some((i0, len)) = best.filter(|b| b.1 >= 3) else {
        return sea.iter().map(|&p| add(p, corner)).collect();
    };
    let shore: Vec<P> = (0..len).map(|k| sea[(i0 + k) % n]).collect();
    // A point just off the middle of the shore, on the sea's side.
    let m = len / 2;
    let nrm = left(norm(sub(shore[m + 1], shore[m])));
    let mid = lerp(shore[m], shore[m + 1], 0.5);
    let wet = [add(mid, mul(nrm, 1.0)), add(mid, mul(nrm, -1.0))].into_iter().find(|&p| poly_distance(sea, p) < 0.0).unwrap_or(add(mid, mul(nrm, 1.0)));
    let wet = add(wet, corner);
    // On both ways.
    let at = |k: usize, back: usize| (shore[k], shore[back]);
    let mut ends = Vec::new();
    for (k, (end, prev)) in [at(0, (6).min(len - 1)), at(len - 1, len - 1 - (6).min(len - 1))].into_iter().enumerate() {
        let local = norm(sub(end, prev));
        let more = match way_out(end, local) {
            Some(out) => carry_on(add(end, corner), local, out, size, past, seed + k as u64, 0.6, 2.0, keep_off),
            None => Vec::new(),
        };
        ends.push(more);
    }
    let mut line: Vec<P> = ends[0].iter().rev().copied().collect();
    line.extend(shore.iter().map(|&p| add(p, corner)));
    line.extend(&ends[1]);
    // Closed round the box `past` units beyond the region's edge,
    // whichever way round holds the sea.
    let (lo, hi) = (-past, size[0] + past);
    let onto = |p: P| {
        let p = [p[0].clamp(lo, hi), p[1].clamp(lo, hi)];
        let gaps = [p[1] - lo, hi - p[0], hi - p[1], p[0] - lo];
        let side = (0..4).min_by(|&a, &b| gaps[a].total_cmp(&gaps[b])).unwrap();
        match side {
            0 => [p[0], lo],
            1 => [hi, p[1]],
            2 => [p[0], hi],
            _ => [lo, p[1]],
        }
    };
    let (first, last) = (onto(line[0]), onto(*line.last().unwrap()));
    line[0] = first;
    *line.last_mut().unwrap() = last;
    let side_len = hi - lo;
    let along = |p: P| {
        if (p[1] - lo).abs() < 1e-3 {
            p[0] - lo
        } else if (p[0] - hi).abs() < 1e-3 {
            side_len + p[1] - lo
        } else if (p[1] - hi).abs() < 1e-3 {
            2.0 * side_len + hi - p[0]
        } else {
            3.0 * side_len + hi - p[1]
        }
    };
    let corners = [([lo, lo], 0.0), ([hi, lo], side_len), ([hi, hi], 2.0 * side_len), ([lo, hi], 3.0 * side_len)];
    let round = 4.0 * side_len;
    let (a, b) = (along(last), along(first));
    let mut ways = Vec::new();
    for forward in [true, false] {
        let mut poly = line.clone();
        let mut cs: Vec<(P, f32)> = corners
            .iter()
            .map(|&(q, t)| (q, if forward { (t - a).rem_euclid(round) } else { (a - t).rem_euclid(round) }))
            .filter(|&(_, d)| d > 0.0 && d < if forward { (b - a).rem_euclid(round) } else { (a - b).rem_euclid(round) })
            .collect();
        cs.sort_by(|x, y| x.1.total_cmp(&y.1));
        poly.extend(cs.into_iter().map(|(q, _)| q));
        ways.push(poly);
    }
    ways.into_iter().find(|p| poly_distance(p, wet) < 0.0).unwrap_or_default()
}

/// A river from `src` down to `to`, wandering up to `amp` either side of
/// the straight way (none at its ends), a point a unit.
fn branch(src: P, to: P, seed: u64, amp: f32) -> Vec<P> {
    let l = dist(src, to);
    let d = norm(sub(to, src));
    let n = left(d);
    let k = l.ceil().max(2.0) as usize;
    (0..=k)
        .map(|i| {
            let t = i as f32 / k as f32;
            let w = (fbm(seed, t * l, 0.0, 30.0) - 0.5) * 2.0 * amp * (t * std::f32::consts::PI).sin();
            add(lerp(src, to, t), mul(n, w))
        })
        .collect()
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

/// Room for a town: plenty of dry, gentle land near the road's end, and dry rails/roads.
fn playable(m: &Map) -> bool {
    let end = *m.road.last().unwrap();
    for line in [&m.rail, &m.road] {
        for w in line.windows(2) {
            for k in 0..=48 {
                let p = lerp(w[0], w[1], k as f32 / 48.0);
                let q = [p[0].clamp(0.5, SIZE[0] - 0.5), p[1].clamp(0.5, SIZE[1] - 0.5)];
                if wet(&m.ground, q) {
                    return false;
                }
            }
        }
    }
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
    good >= 220 && wet_n < total * 56 / 100
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_region_holds_its_valley_and_carries_its_water_and_lines_on() {
        for seed in [1u64, 9] {
            let (m, c) = (region(seed), generate(seed));
            assert_eq!(m.size(), [REGION, REGION]);
            let o = sub(m.valley().0, c.valley().0);
            assert!(o[0] % 16.0 == 0.0 && o[1] % 16.0 == 0.0, "seed {seed}: the square on the land grid: {o:?}");
            assert!(m.rail.iter().all(|&p| crate::rail::on_edge(m.size(), p)), "seed {seed}: the railway runs edge to edge: {:?}", m.rail);
            assert!(crate::rail::on_edge(m.size(), m.road[0]) && m.road[1] == add(c.road[1], o), "seed {seed}: the road in from the edge to where it ended");
            // Well inside the square, the ground is the classic map's (but
            // for the railway or road crossing water: the classic map
            // levels its bed across, the region bridges it).
            let mut worst = 0.0f32;
            for j in 0..=96 {
                for i in 0..=96 {
                    let p = [16.0 + i as f32, 16.0 + j as f32];
                    let lines = crate::ground::line_distance(&c.rail, p).min(crate::ground::line_distance(&c.road, p));
                    if lines < 2.0 && c.water.edge_distance(p) < 3.0 {
                        continue;
                    }
                    worst = worst.max((m.height(add(p, o)) - c.height(p)).abs());
                }
            }
            assert!(worst < 1e-4, "seed {seed}: the start square's ground differs by {worst}");
            // Whatever water ran off the square runs on.
            let dry = |p: P| !m.wet(p);
            for rv in &c.water.rivers {
                for end in [rv.line[0], *rv.line.last().unwrap()] {
                    if way_out(end, [0.0, 0.0]).is_some() {
                        let q = add(end, o);
                        assert!(m.water.rivers.iter().any(|r| r.line.len() > rv.line.len() && crate::ground::line_distance(&r.line, q) < 0.5), "seed {seed}: the river at {end:?} runs on");
                    }
                }
            }
            assert_eq!(m.water.sea.len() >= 3, c.water.sea.len() >= 3);
            for line in [&m.rail, &m.road] {
                for k in 0..=400 {
                    let p = lerp(line[0], line[line.len() - 1], k as f32 / 400.0);
                    assert!(m.water.kind_at(p) != Some(crate::water::WaterKind::Sea), "seed {seed}: a line in the sea at {p:?}");
                }
            }
            assert!(dry(m.road[1]));
        }
    }

    #[test]
    fn valleys_have_water_dry_land_and_a_dry_line() {
        for seed in [1u64, 2, 9, 42, 1234] {
            let m = generate(seed);
            let wet_at = |p: P| wet(&m.ground, p);
            for w in m.rail.windows(2) {
                for k in 0..=64 {
                    let p = lerp(w[0], w[1], k as f32 / 64.0);
                    let q = [p[0].clamp(0.5, SIZE[0] - 0.5), p[1].clamp(0.5, SIZE[1] - 0.5)];
                    assert!(!wet_at(q), "seed {seed}: rail wet at {q:?}");
                }
            }
            let end = *m.road.last().unwrap();
            assert!(!wet_at(end), "seed {seed}");
            if m.summary.has_sea {
                assert!(m.water.sea.len() >= 3, "seed {seed} claims sea");
            }
            // Hills somewhere, and no cliffs.
            let top = m.ground.height.v.iter().cloned().fold(0.0, f32::max);
            assert!(top > SHORE + 0.5, "seed {seed}: hills");
            assert!(m.ground.height.v.iter().all(|h| h.is_finite()));
            // Determinism.
            assert_eq!(generate(seed).ground, m.ground);
        }
    }

    #[test]
    fn seeds_produce_all_valley_archetypes_and_varied_terrain() {
        let mut kinds = BTreeSet::new();
        let (mut landlocked, mut coastal) = (0u32, 0u32);
        for seed in 1u64..=60 {
            let m = generate(seed);
            kinds.insert(m.summary.kind as u8);
            if m.summary.has_sea { coastal += 1; } else { landlocked += 1; }
            assert!(playable(&m), "seed {seed} ({:?}) failed playable check", m.summary.kind);
        }
        assert_eq!(kinds.len(), 6, "expected all 6 classic archetypes in seeds 1..=60");
        assert!(landlocked > 0 && coastal > 0, "expected both landlocked and coastal valleys: {landlocked}/{coastal}");
    }
}
