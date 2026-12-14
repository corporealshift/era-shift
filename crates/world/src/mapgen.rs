//! Varied seeded valleys on the free world: coastal bays, river estuaries,
//! landlocked river bends, glacial lake districts, highland gorges, and
//! twin-shore peninsulas, with varied rail corridors, approach roads,
//! elevation profiles, and forest cover. Seeds 1 and 9 preserve the classic
//! tutorial/test valley geometry.

use crate::geom::*;
use crate::ground::{line_distance, poly_distance, Ground};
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
    fn pick_idx(&mut self, n: usize) -> usize {
        ((self.next() * n as f32) as usize).min(n - 1)
    }
}

/// Lay out a fresh valley for `seed`, retrying until there is room for a
/// town near the end of the road.
pub fn generate(seed: u64) -> Map {
    let mut attempt = 0u64;
    loop {
        let s = seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(attempt);
        let m = if seed == 1 || seed == 9 { lay_out_classic(seed, s) } else { lay_out_varied(seed, s, attempt) };
        if playable(&m) || attempt > 24 {
            return m;
        }
        attempt += 1;
    }
}

/// Classic valley layout preserved for tutorial (seed 1) and core test fixtures (seed 9).
fn lay_out_classic(seed: u64, s: u64) -> Map {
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
    let side = if coast_north { 3.0 } else { -3.0 };
    let mut road_y = rail_y + side;
    if water.edge_distance([0.5, road_y]) < 1.0 {
        road_y = rail_y - side;
    }
    let road = vec![[0.0, road_y], [ox + 14.5, road_y]];

    let hill_amp = 1.8 + 2.2 * r.next();
    let forest_cut = 0.5 + 0.12 * r.next();
    let g = sculpt_ground(s, &water, &[rail.clone(), road.clone()], None, hill_amp, 16.0, forest_cut, 9.0, 0.7, false, &rail);

    let summary = MapSummary { coast_north, river: has_river && hi > lo, lakes, kind: ValleyKind::Coastal, has_sea: true };
    Map { seed, ground: g, water, rail, road, summary }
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
fn lay_out_varied(seed: u64, s: u64, attempt: u64) -> Map {
    let mut r = Rng(s | 1);
    for _ in 0..4 {
        r.next();
    }
    let kind = ValleyKind::ALL[(seed.wrapping_add(attempt) as usize) % ValleyKind::ALL.len()];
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
    let mut road_p0 = [0.0f32, rail_p0[1] + 3.0];
    let mut road_p1 = [ox + r.range(14.0, 24.0), rail_p0[1] + 3.0];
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
                let side = if rx0 < ox + 25.0 { 3.0 } else { -3.0 };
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
                road_p0 = [rx + 3.0, if from_south { SIZE[1] } else { 0.0 }];
                let end_y = oy + if from_south { r.range(36.0, 44.0) } else { r.range(18.0, 26.0) };
                road_p1 = [rx + 3.0, end_y];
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
                road_p0 = [if from_east { SIZE[0] } else { 0.0 }, ry - 3.0];
                road_p1 = [ox + if from_east { r.range(36.0, 46.0) } else { r.range(14.0, 24.0) }, ry - 3.0];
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
            road_p0 = [if from_east { SIZE[0] } else { 0.0 }, ry + 3.0];
            road_p1 = [ox + if from_east { r.range(38.0, 48.0) } else { r.range(14.0, 24.0) }, ry + 3.0];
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
            let side = if coast_north { 3.0 } else { -3.0 };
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
        ValleyKind::Peninsula => {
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
            let perp = mul(left(dir), if north == east { -3.0 } else { 3.0 });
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
        road[0] = add(road_p0, mul(perp, 6.0));
        road[1] = add(road_p1, mul(perp, 6.0));
    }

    let lines = [rail.clone(), road.clone()];
    let gorge_ref = ridge_gorge.then_some(road_p1);
    let g = sculpt_ground(s, &water, &lines, gorge_ref, hill_amp, hill_scale, forest_cut, wood_scale, slope_lim, ridge_gorge, &rail);

    let summary = MapSummary { coast_north, river: !water.rivers.is_empty(), lakes, kind, has_sea };
    Map { seed, ground: g, water, rail, road, summary }
}

#[allow(clippy::too_many_arguments)]
fn sculpt_ground(s: u64, water: &Water, lines: &[Vec<P>; 2], gorge_at: Option<P>, hill_amp: f32, hill_scale: f32, forest_cut: f32, wood_scale: f32, slope_lim: f32, ridge_gorge: bool, rail: &[P]) -> Ground {
    let mut g = Ground::flat(SIZE);
    let (ox, oy) = (OX, OY);
    let edge_taper = |p: P| (p[0].min(p[1]).min(SIZE[0] - p[0]).min(SIZE[1] - p[1]) / 6.0).clamp(0.0, 1.0);
    let size = g.size;
    g.height.each_near([0.0, 0.0], size, 0.0, |p, h| {
        let d_rail = line_distance(rail, p);
        let flat = ((d_rail - 3.0).max(0.0) / 8.0).min(1.0);
        let town_flat = if let Some(c) = gorge_at { ((dist(p, c) - 10.0).max(0.0) / 8.0).min(1.0) } else { 1.0 };
        let n = fbm(s ^ 0x4111, p[0] - ox, p[1] - oy, hill_scale);
        let mut hill = (((n - 0.42) * 2.4).max(0.0) * hill_amp * flat).min(if ridge_gorge { 5.0 } else { 4.0 });
        if ridge_gorge {
            // Twin valley walls rising farther back from the rail pass.
            let wall = ((d_rail - 14.0).max(0.0) / 22.0).min(1.0) * 2.4;
            hill = (hill + wall * (0.4 + 0.6 * n) * town_flat).min(5.0);
        }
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
            [(max_x + 2.0).min(SIZE[0]), (max_y + 2.0).min(SIZE[1])],
            0.0,
            |p, h| {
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
        if h < SHORE * 0.5 {
            *v = 0.0;
            return;
        }
        let f = fbm(s ^ 0xF0E5, p[0] - ox, p[1] - oy, wood_scale) + 0.15 * (h - SHORE);
        let clear = lines.iter().map(|l| line_distance(l, p)).fold(f32::MAX, f32::min);
        let mut v2 = ((f - forest_cut) * 4.0).clamp(0.0, 1.0);
        if clear < 1.5 {
            v2 *= 0.3;
        }
        *v = v2;
    });
    g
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
        assert_eq!(kinds.len(), ValleyKind::ALL.len(), "expected all 6 archetypes in seeds 1..=60");
        assert!(landlocked > 0 && coastal > 0, "expected both landlocked and coastal valleys: {landlocked}/{coastal}");
    }
}
