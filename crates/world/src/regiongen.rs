//! Region-first dynamic `512×512` map generator (Issue #14).
//!
//! Shapes the whole 512-unit region directly across 12 distinct landforms
//! (coastal bays, estuaries, inland river valleys, lake country, highland
//! gorges, peninsulas, islands, archipelagos, fjords, river deltas, flat
//! prairies, and mountain basins), routes real downhill merging river
//! networks via Priority-Flood + D8 flow accumulation so rivers widen below
//! every confluence, preserves steep impassable mountain slopes and gorges,
//! and provides a fast top-down preview renderer for the New Town screen.

use crate::geom::*;
use crate::ground::{line_distance, poly_distance, Ground};
use crate::mapgen::{fbm, value_noise, BEYOND, CLASSIC, PAST, REGION};
use crate::water::{wet, River, Water, BED, SHORE, WATER_LEVEL};
use crate::{Map, MapSummary, ValleyKind};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const ROAD_OFF: f32 = 3.0 + crate::net::Way::Rail.half() - 0.3;
const GRID_N: usize = 128;
const GRID_STEP: f32 = REGION / GRID_N as f32; // 4.0u per watershed cell

/// Player-configurable options for dynamic map generation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapGenOptions {
    /// `None` picks the archetype from a non-cyclic hash of the seed.
    pub kind: Option<ValleyKind>,
    /// `0.0` = flatlands, `0.5` = archetype default, `1.0` = alpine mountains & cliffs.
    pub terrain: f32,
    /// `0.0` = dry / fewer rivers & lakes, `0.5` = default, `1.0` = wet / wider rivers, bays & lakes.
    pub water: f32,
    /// `0.0` = open country, `0.5` = default, `1.0` = dense forests.
    pub woods: f32,
}

impl Default for MapGenOptions {
    fn default() -> Self {
        Self { kind: None, terrain: 0.5, water: 0.5, woods: 0.5 }
    }
}

/// Summary metadata returned alongside the New Town top-down preview image.
#[derive(Clone, Debug)]
pub struct PreviewInfo {
    pub kind: ValleyKind,
    pub has_sea: bool,
    pub rivers: usize,
    pub lakes: usize,
    pub islands: usize,
    pub max_height: f32,
    pub steep_share: f32,
}

/// Serializable continuous terrain recipe carried into `Beyond` so the land
/// past the 512×512 region's edges continues mountain ranges, plains, and
/// forests seamlessly out to the horizon.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RegionalBeyond {
    pub seed: u64,
    pub kind: ValleyKind,
    /// Quarter-turn rotation (`0..4`) applied to canonical coordinates around `[256, 256]`.
    pub orient: u8,
    pub hill_amp: f32,
    pub mountain_amp: f32,
    pub hill_scale: f32,
    pub mountain_scale: f32,
    pub forest_cut: f32,
    pub wood_scale: f32,
    pub town_center: P,
    pub flat_radius: f32,
    pub range_offset: f32,
    pub gorge_y: f32,
    pub gorge_depth: f32,
    pub plateau_boost: f32,
    pub sea_side_y: f32,
}

/// SplitMix64 hash for uniform, non-cyclic pseudo-randomness from any seed.
#[inline]
pub(crate) fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(splitmix(seed))
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = splitmix(self.0);
        self.0
    }
    fn next(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next() * (hi - lo)
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.next_u64() as usize) % n.max(1)).min(n.saturating_sub(1))
    }
}

/// Ridged multifractal noise in `0..1` with crisp 4-octave alpine ridge crests.
fn ridged_fbm(seed: u64, x: f32, y: f32, scale: f32) -> f32 {
    let (mut sum, mut amp, mut norm, mut sc) = (0.0f32, 1.0f32, 0.0f32, scale);
    let mut weight = 1.0f32;
    for o in 0..4u64 {
        let n = value_noise(seed.wrapping_add(o * 104729), x, y, sc);
        let r = 1.0 - (2.0 * n - 1.0).abs();
        let r = (r * r) * weight;
        weight = (r * 1.6).clamp(0.25, 1.0);
        sum += r * amp;
        norm += amp;
        amp *= 0.48;
        sc *= 0.48;
    }
    (sum / norm).clamp(0.0, 1.0)
}

/// Smoothstep in `0..1`.
#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Rotate point `p` around the region center `[256, 256]` by `orient * 90°`.
#[inline]
fn rot_pt(p: P, orient: u8) -> P {
    let c = REGION * 0.5;
    let (dx, dy) = (p[0] - c, p[1] - c);
    match orient & 3 {
        0 => p,
        1 => [c - dy, c + dx],
        2 => [c - dx, c - dy],
        _ => [c + dy, c - dx],
    }
}

/// Inverse of `rot_pt` (maps world coordinate back into canonical space).
#[inline]
fn unrot_pt(p: P, orient: u8) -> P {
    rot_pt(p, (4 - (orient & 3)) & 3)
}

/// Rotate a polygon or polyline by `orient * 90°`.
fn rot_poly(pts: &[P], orient: u8) -> Vec<P> {
    pts.iter().map(|&p| rot_pt(p, orient)).collect()
}

/// Pick a non-cyclic `ValleyKind` from a seed hash, balancing coastal/island/peninsula
/// (~55%) and inland (~45%) landforms.
fn hash_kind(seed: u64) -> ValleyKind {
    let h = splitmix(seed ^ 0xA1CE_5EED_4F21_9903);
    // Weighted table: islands & peninsulas appear as often as inland valleys.
    const TABLE: [ValleyKind; 16] = [
        ValleyKind::Coastal,
        ValleyKind::Estuary,
        ValleyKind::Peninsula,
        ValleyKind::Peninsula,
        ValleyKind::Island,
        ValleyKind::Island,
        ValleyKind::Archipelago,
        ValleyKind::Fjord,
        ValleyKind::Delta,
        ValleyKind::RiverBend,
        ValleyKind::RiverBend,
        ValleyKind::LakeDistrict,
        ValleyKind::Highland,
        ValleyKind::Highland,
        ValleyKind::Prairie,
        ValleyKind::MountainBasin,
    ];
    TABLE[(h as usize) % TABLE.len()]
}

impl RegionalBeyond {
    /// Evaluate raw land elevation above sea level (before water carving & rail bed leveling)
    /// at any world coordinate `p` (works both inside `[0, 512]` and out to the horizon!).
    pub fn raw_hill(&self, p: P) -> f32 {
        let cp = unrot_pt(p, self.orient);
        let (x, y) = (cp[0], cp[1]);
        let s = self.seed;

        // Domain warp so mountain ridges & hill belts curve organically instead of lining up with axes.
        let wx = x + (fbm(s ^ 0x1011, x, y, 110.0) - 0.5) * 70.0;
        let wy = y + (fbm(s ^ 0x2022, x, y, 110.0) - 0.5) * 70.0;

        let base_n = fbm(s ^ 0x3033, wx, wy, self.hill_scale);
        let detail_n = fbm(s ^ 0x4044, x, y, 22.0);
        let ridge = ridged_fbm(s ^ 0x5055, wx, wy, self.mountain_scale);
        let macro_belt = fbm(s ^ 0x6066, x, y, 220.0);

        // Rolling hills baseline.
        let mut h = ((base_n - 0.34).max(0.0) * 2.1 + (detail_n - 0.45).max(0.0) * 0.45) * self.hill_amp;

        // Macro landform shaping per archetype — sculpted alpine peaks & ridges (never flat plateaus!).
        let peak_detail = ridged_fbm(s ^ 0x5077, wx * 1.1, wy * 1.1, self.mountain_scale * 0.45);
        let alpine_peaks = (0.62 * ridge.powf(1.45) + 0.38 * peak_detail.powf(1.35)).clamp(0.0, 1.0);

        let mtn = match self.kind {
            ValleyKind::Prairie => {
                // Vast gentle flatlands with a subtle distant foothill rise along one far edge.
                let far = smoothstep(350.0, 490.0, wy);
                h *= 0.30 + 0.55 * far;
                alpine_peaks * self.mountain_amp * 0.42 * far
            }
            ValleyKind::Delta => {
                // Broad low coastal alluvial fan rising gradually far inland.
                let inland = smoothstep(230.0, 470.0, wy);
                h *= 0.24 + 0.85 * inland;
                alpine_peaks * self.mountain_amp * 0.65 * inland
            }
            ValleyKind::Coastal | ValleyKind::Estuary => {
                // Gentle coast near sea (-Y), climbing into coastal hills and an inland mountain range (+Y).
                let inland = smoothstep(self.sea_side_y + 45.0, 430.0, wy);
                let range_band = smoothstep(0.36, 0.78, macro_belt) * inland;
                h *= 0.45 + 0.75 * inland;
                alpine_peaks * self.mountain_amp * (0.28 * inland + 0.92 * range_band)
            }
            ValleyKind::Peninsula => {
                // Hilly spine down the peninsula center, mountains rising across the mainland (+Y).
                let spine = 1.0 - smoothstep(22.0, 120.0, (x - 256.0 + self.range_offset * 0.3).abs());
                let inland = smoothstep(315.0, 470.0, wy);
                alpine_peaks * self.mountain_amp * (0.48 * spine + 0.88 * inland)
            }
            ValleyKind::Island | ValleyKind::Archipelago => {
                // Scenic volcanic/coastal hills rising toward island interiors, varied summits.
                let m_belt = smoothstep(0.38, 0.80, macro_belt);
                alpine_peaks * self.mountain_amp * (0.35 + 0.72 * m_belt)
            }
            ValleyKind::Fjord => {
                // Dramatic sculpted alpine mountain ranges flanking a deep central fjord corridor!
                let dist_fjord = (x - (256.0 + (fbm(s ^ 0xF10D, 0.0, y, 160.0) - 0.5) * 60.0)).abs();
                let wall = smoothstep(26.0, 130.0, dist_fjord);
                let head_flat = 1.0 - smoothstep(25.0, 95.0, dist([x, y], [256.0, 345.0]));
                let walls = wall * (1.0 - 0.78 * head_flat);
                h *= 0.50 + 0.65 * walls;
                (0.14 + 0.96 * alpine_peaks) * self.mountain_amp * 1.08 * walls
            }
            ValleyKind::Highland => {
                // Rugged mountain chains & steep-sided valleys dividing the region.
                let pass = smoothstep(32.0, 130.0, (wy - (256.0 + self.range_offset)).abs());
                let range = 0.25 + 0.75 * pass;
                (0.12 + 0.96 * alpine_peaks) * self.mountain_amp * 1.06 * range
            }
            ValleyKind::MountainBasin => {
                // Broad buildable alpine basin floor encircled by towering jagged mountain peaks!
                let dx = (x - 256.0) / 155.0;
                let dy = (y - 256.0) / 145.0;
                let r = (dx * dx + dy * dy).sqrt();
                let rim = smoothstep(0.65, 1.32, r + (base_n - 0.5) * 0.30);
                h *= 0.38 + 0.65 * rim;
                (0.14 + 0.98 * alpine_peaks) * self.mountain_amp * 1.15 * rim
            }
            ValleyKind::LakeDistrict => {
                // Glaciated rolling hills with scattered rocky ridges and low lake basins.
                let band = smoothstep(0.45, 0.84, macro_belt);
                h *= 0.72;
                alpine_peaks * self.mountain_amp * 0.78 * band
            }
            ValleyKind::RiverBend => {
                // Wide alluvial valley floor with flanking hill/mountain walls on the sides.
                let valley_d = (wy - (256.0 + self.range_offset * 0.4)).abs();
                let flanks = smoothstep(45.0, 190.0, valley_d);
                h *= 0.42 + 0.75 * flanks;
                alpine_peaks * self.mountain_amp * 0.95 * flanks
            }
        };

        h += mtn;

        // Optional stepped plateau/escarpment ledges for dramatic impassable cliff walls.
        if self.plateau_boost > 0.05 && h > 2.4 {
            let t = smoothstep(2.4, 5.0, h);
            h += t * self.plateau_boost * 0.75;
        }

        // Optional dry canyon / gorge slicing through part of the region away from the start pocket.
        if self.gorge_depth > 0.1 {
            let gy = self.gorge_y + (fbm(s ^ 0x9099, x, 0.0, 95.0) - 0.5) * 36.0;
            let gd = (y - gy).abs();
            if gd < 18.0 && h > 1.8 {
                let carve = (1.0 - smoothstep(3.5, 18.0, gd)) * self.gorge_depth;
                h = (h - carve).max(0.35);
            }
        }

        // Keep the immediate starter town pocket gentle and buildable.
        let d_town = dist(p, self.town_center);
        let town_ease = smoothstep(self.flat_radius * 0.55, self.flat_radius * 1.65, d_town);
        let h_gentle = (h * 0.18).min(0.65);
        h = h_gentle + (h - h_gentle) * town_ease;

        // Soft asymptotic peak compression (~16u ceiling) so tall summits stay pointed & craggy, never flat-topped!
        let ceil = 16.5;
        if h > 8.0 {
            let excess = h - 8.0;
            h = 8.0 + (ceil - 8.0) * (excess / (excess + (ceil - 8.0)));
        }
        h.max(0.0)
    }

    /// Forest cover density `0..1` at world point `p`, thinning out on sheer cliffs & high alpine peaks.
    pub fn woods_at(&self, p: P, h: f32, slope: f32, clear: f32) -> f32 {
        if h < SHORE * 0.5 || slope > 0.72 {
            return 0.0;
        }
        // Thin out naturally above alpine treeline (`h > 7.5u`) and on steep rocky slopes.
        let treeline = 1.0 - smoothstep(6.8, 10.5, h);
        let slope_ok = 1.0 - smoothstep(0.45, 0.72, slope);
        let f = fbm(self.seed ^ 0xF0E5, p[0], p[1], self.wood_scale) + 0.08 * (h - SHORE).clamp(0.0, 4.0);
        let mut v = ((f - self.forest_cut) * 3.8).clamp(0.0, 1.0) * treeline * slope_ok;
        if clear < 1.5 {
            v *= 0.25;
        }
        v
    }
}

/// Internal layout plan before full `Ground` sculpting (also used directly by `preview_rgba`).
struct RegionPlan {
    seed: u64,
    kind: ValleyKind,
    water: Water,
    far_water: Water,
    rail: Vec<P>,
    road: Vec<P>,
    valley_corner: P,
    start_corner: P,
    beyond: RegionalBeyond,
    summary: MapSummary,
    slope_cap: f32,
}

/// Build an organic closed polygon centered at `c` with radii `(rx, ry)` and multi-scale coastal detail.
fn blob_poly(seed: u64, c: P, rx: f32, ry: f32, rough: f32, pts: usize, angle: f32) -> Vec<P> {
    let n = (pts * 2).max(56);
    let (ca, sa) = (angle.cos(), angle.sin());
    let base_scale = (rx.min(ry) * 0.72).max(10.0);
    (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let (ux, uy) = (a.cos(), a.sin());
            let nx = c[0] + ux * rx;
            let ny = c[1] + uy * ry;
            let broad = (fbm(seed, nx, ny, base_scale) - 0.5) * 2.0;
            let coves = (fbm(seed ^ 0xC07E, nx, ny, (base_scale * 0.35).max(5.0)) - 0.5) * 0.65;
            let wobble = 1.0 + rough * (broad + coves);
            let lx = ux * rx * wobble.clamp(0.58, 1.42);
            let ly = uy * ry * wobble.clamp(0.58, 1.42);
            [c[0] + lx * ca - ly * sa, c[1] + lx * sa + ly * ca]
        })
        .collect()
}

/// Build a coastal sea polygon on the `-Y` side of canonical space, reaching out to `margin`
/// past `[0, REGION]`. `shore_fn(x)` returns the shore Y coordinate along `x`.
fn north_sea_poly(margin: f32, steps: usize, shore_fn: impl Fn(f32) -> f32) -> Vec<P> {
    let lo = -margin;
    let hi = REGION + margin;
    let mut poly = Vec::with_capacity(steps + 4);
    poly.push([lo, lo]);
    poly.push([hi, lo]);
    for i in (0..=steps).rev() {
        let x = lo + (hi - lo) * (i as f32 / steps as f32);
        poly.push([x, shore_fn(x)]);
    }
    poly
}

/// Build a full surrounding sea box reaching `margin` past `[0, REGION]` (for islands/archipelagos).
fn full_sea_box(margin: f32) -> Vec<P> {
    let lo = -margin;
    let hi = REGION + margin;
    vec![[lo, lo], [hi, lo], [hi, hi], [lo, hi]]
}

/// Chaikin corner-cutting smoothing for river polylines while keeping endpoints pinned.
fn smooth_line(pts: &[P], passes: usize) -> Vec<P> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut cur = pts.to_vec();
    for _ in 0..passes {
        let mut next = Vec::with_capacity(cur.len() * 2);
        next.push(cur[0]);
        for w in cur.windows(2) {
            next.push(lerp(w[0], w[1], 0.25));
            next.push(lerp(w[0], w[1], 0.75));
        }
        next.push(*cur.last().unwrap());
        cur = next;
    }
    cur
}

/// Resample a polyline to roughly `spacing` units between consecutive points.
fn resample_line(pts: &[P], spacing: f32) -> Vec<P> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut acc = 0.0f32;
    for w in pts.windows(2) {
        let seg = dist(w[0], w[1]);
        if seg < 1e-4 {
            continue;
        }
        let mut t = spacing - acc;
        while t <= seg {
            out.push(lerp(w[0], w[1], t / seg));
            t += spacing;
        }
        acc = seg - (t - spacing);
    }
    if dist(*out.last().unwrap(), *pts.last().unwrap()) > 0.25 {
        out.push(*pts.last().unwrap());
    }
    out
}

/// Synthesize sea polygon, islands, and base coastal geometry for a given archetype.
fn build_coast_and_islands(
    seed: u64,
    kind: ValleyKind,
    orient: u8,
    water_lvl: f32,
    r: &mut Rng,
) -> (Vec<P>, Vec<P>, Vec<Vec<P>>, f32, bool, Option<P>) {
    // `water_lvl` in 0..1 adjusts bay depth, fjord width, island spacing, etc.
    let w_shift = (water_lvl - 0.5) * 48.0;
    let mut sea_c: Vec<P> = Vec::new();
    let mut far_sea_c: Vec<P> = Vec::new();
    let mut islands_c: Vec<Vec<P>> = Vec::new();
    let mut sea_side_y = 0.0f32;
    let has_sea;
    let mut island_home: Option<P> = None;

    match kind {
        ValleyKind::Coastal => {
            has_sea = true;
            let bay_x = r.range(165.0, 345.0);
            let bay_w = r.range(65.0, 125.0);
            let bay_depth = (r.range(55.0, 105.0) + w_shift * 0.7).clamp(35.0, 140.0);
            let base_y = (r.range(72.0, 118.0) + w_shift * 0.6).clamp(48.0, 155.0);
            let head_x = if bay_x < 256.0 { bay_x + bay_w * 1.15 } else { bay_x - bay_w * 1.15 };
            sea_side_y = base_y;
            let shore = |x: f32| {
                let bay = (-((x - bay_x) / bay_w).powi(2)).exp() * bay_depth;
                let headland = (-((x - head_x) / 55.0).powi(2)).exp() * 44.0;
                let wob = (fbm(seed ^ 0xC0A5, x, 0.0, 68.0) - 0.5) * 42.0
                    + (fbm(seed ^ 0xC0A6, x, 12.0, 22.0) - 0.5) * 14.0;
                (base_y + bay - headland + wob).clamp(18.0, 245.0)
            };
            sea_c = north_sea_poly(PAST, 96, shore);
            far_sea_c = north_sea_poly(BEYOND, 180, shore);
            // 1–2 scenic offshore islands in the bay.
            let n_isl = if water_lvl > 0.25 { 1 + r.pick(2) } else { 0 };
            for k in 0..n_isl {
                let ix = (bay_x + r.range(-120.0, 120.0)).clamp(55.0, REGION - 55.0);
                let sy = shore(ix);
                let iy = (sy - r.range(32.0, 65.0)).max(22.0);
                let rad = r.range(14.0, 28.0);
                if iy + rad + 10.0 < sy {
                    islands_c.push(blob_poly(seed ^ (0x151A + k as u64), [ix, iy], rad * 1.25, rad * 0.85, 0.28, 28, r.range(0.0, 3.14)));
                }
            }
        }
        ValleyKind::Estuary => {
            has_sea = true;
            let mouth_x = r.range(190.0, 322.0);
            let base_y = (r.range(64.0, 102.0) + w_shift * 0.5).clamp(44.0, 138.0);
            let cut_depth = (r.range(125.0, 185.0) + w_shift * 0.8).clamp(95.0, 225.0);
            let mouth_w = (r.range(48.0, 82.0) + w_shift * 0.3).clamp(36.0, 105.0);
            sea_side_y = base_y;
            let shore = |x: f32| {
                let funnel = (-((x - mouth_x) / mouth_w).powi(2)).exp() * cut_depth;
                let wob = (fbm(seed ^ 0xE570, x, 0.0, 58.0) - 0.5) * 34.0
                    + (fbm(seed ^ 0xE571, x, 8.0, 19.0) - 0.5) * 12.0;
                (base_y + funnel + wob).clamp(20.0, 310.0)
            };
            sea_c = north_sea_poly(PAST, 110, shore);
            far_sea_c = north_sea_poly(BEYOND, 190, shore);
        }
        ValleyKind::Delta => {
            has_sea = true;
            let base_y = (r.range(88.0, 134.0) + w_shift * 0.6).clamp(62.0, 168.0);
            let fan_x = r.range(200.0, 312.0);
            sea_side_y = base_y;
            // Broad convex alluvial delta lobe bulging gently out into the sea.
            let shore = |x: f32| {
                let lobe = (-((x - fan_x) / 140.0).powi(2)).exp() * 42.0;
                let wob = (fbm(seed ^ 0xDE17, x, 0.0, 55.0) - 0.5) * 30.0
                    + (fbm(seed ^ 0xDE18, x, 9.0, 18.0) - 0.5) * 12.0;
                (base_y - lobe + wob).clamp(28.0, 210.0)
            };
            sea_c = north_sea_poly(PAST, 104, shore);
            far_sea_c = north_sea_poly(BEYOND, 180, shore);
            // Low barrier sandbar islands offshore of the delta mouth.
            for k in 0..2 {
                let ix = fan_x + if k == 0 { -68.0 } else { 72.0 } + r.range(-18.0, 18.0);
                let sy = shore(ix);
                let iy = (sy - r.range(24.0, 42.0)).max(20.0);
                if iy + 14.0 < sy {
                    islands_c.push(blob_poly(seed ^ (0xBA40 + k as u64), [ix, iy], r.range(24.0, 40.0), r.range(9.0, 14.0), 0.25, 24, r.range(-0.3, 0.3)));
                }
            }
        }
        ValleyKind::Peninsula => {
            has_sea = true;
            let pen_x = r.range(205.0, 307.0);
            let pen_w = (r.range(68.0, 96.0) - w_shift * 0.35).clamp(52.0, 118.0);
            let pen_tip_y = (r.range(62.0, 108.0) + w_shift * 0.4).clamp(42.0, 138.0);
            let base_y = (r.range(285.0, 345.0) + w_shift * 0.3).clamp(250.0, 375.0);
            sea_side_y = pen_tip_y;
            // Sea wraps deep down both flanks of the peninsula (`x` away from `pen_x`).
            let shore = |x: f32| {
                let dx = (x - pen_x).abs();
                let pen = 1.0 - smoothstep(pen_w * 0.55, pen_w * 1.45, dx);
                let wob = (fbm(seed ^ 0xBE1A, x, 0.0, 62.0) - 0.5) * 38.0
                    + (fbm(seed ^ 0xBE1B, x, 14.0, 20.0) - 0.5) * 14.0;
                (base_y - pen * (base_y - pen_tip_y) + wob).clamp(26.0, 395.0)
            };
            sea_c = north_sea_poly(PAST, 112, shore);
            far_sea_c = north_sea_poly(BEYOND, 196, shore);
            // Offshore island in one of the flanking sounds.
            let side = if r.next() < 0.5 { -1.0 } else { 1.0 };
            let ix = (pen_x + side * (pen_w + r.range(58.0, 95.0))).clamp(55.0, REGION - 55.0);
            let iy = r.range(110.0, 210.0);
            if iy + 32.0 < shore(ix) {
                islands_c.push(blob_poly(seed ^ 0xBE1C, [ix, iy], r.range(24.0, 38.0), r.range(20.0, 34.0), 0.28, 28, r.range(0.0, 3.14)));
            }
        }
        ValleyKind::Fjord => {
            has_sea = true;
            let fjord_x = r.range(220.0, 292.0);
            let fjord_w = (r.range(26.0, 44.0) + w_shift * 0.25).clamp(20.0, 58.0);
            let fjord_len = (r.range(265.0, 335.0) + w_shift * 0.5).clamp(220.0, 365.0);
            let outer_y = (r.range(48.0, 82.0) + w_shift * 0.3).clamp(32.0, 108.0);
            sea_side_y = outer_y;
            let shore = |x: f32| {
                let bend = (fbm(seed ^ 0xF10E, x, 0.0, 90.0) - 0.5) * 18.0;
                let dx = (x - (fjord_x + bend)).abs();
                // Steep narrow deep-water fjord finger cutting far inland!
                let cut = (1.0 - smoothstep(fjord_w * 0.45, fjord_w * 1.45, dx)) * (fjord_len - outer_y);
                let side_cove = (-((x - (fjord_x + 95.0)) / 36.0).powi(2)).exp() * 68.0;
                let wob = (fbm(seed ^ 0xF10F, x, 10.0, 32.0) - 0.5) * 18.0;
                (outer_y + cut + side_cove + wob).clamp(22.0, 385.0)
            };
            sea_c = north_sea_poly(PAST, 128, shore);
            far_sea_c = north_sea_poly(BEYOND, 210, shore);
        }
        ValleyKind::Island => {
            has_sea = true;
            // Mainland along the south (`+Y`, `y >= 340..390`), wide open sea north of it,
            // with a large habitable starter island separated by a bridgeable `18..28u` sound!
            let mainland_y = (r.range(345.0, 385.0) + w_shift * 0.35).clamp(320.0, 405.0);
            sea_side_y = mainland_y;
            let shore = |x: f32| {
                let wob = (fbm(seed ^ 0x1510, x, 0.0, 75.0) - 0.5) * 44.0
                    + (fbm(seed ^ 0x1511, x, 9.0, 24.0) - 0.5) * 14.0;
                (mainland_y + wob).clamp(295.0, 435.0)
            };
            sea_c = north_sea_poly(PAST, 96, shore);
            far_sea_c = north_sea_poly(BEYOND, 180, shore);

            // Large habitable starter island (`~185u × 150u`) sitting just offshore of the mainland!
            let main_x = r.range(210.0, 302.0);
            let main_rx = (r.range(88.0, 114.0) - w_shift * 0.25).clamp(74.0, 126.0);
            let main_ry = (r.range(74.0, 96.0) - w_shift * 0.20).clamp(64.0, 106.0);
            let sound_gap = (r.range(16.0, 28.0) + w_shift * 0.2).clamp(13.0, 36.0);
            let main_y = (shore(main_x) - sound_gap - main_ry).clamp(130.0, 265.0);
            islands_c.push(blob_poly(seed ^ 0x1512, [main_x, main_y], main_rx, main_ry, 0.22, 44, r.range(-0.4, 0.4)));
            island_home = Some([main_x, main_y]);

            // 2–3 neighbor islands flanking the main island so the city can bridge outward.
            let candidates: [(f32, f32, f32, f32); 3] = [
                (main_x - main_rx - r.range(48.0, 76.0), main_y + r.range(-40.0, 30.0), r.range(32.0, 52.0), r.range(26.0, 44.0)),
                (main_x + main_rx + r.range(48.0, 76.0), main_y + r.range(-30.0, 40.0), r.range(34.0, 54.0), r.range(26.0, 44.0)),
                (main_x + r.range(-65.0, 65.0), main_y - main_ry - r.range(42.0, 64.0), r.range(36.0, 56.0), r.range(24.0, 38.0)),
            ];
            for (k, (ix, iy, rx, ry)) in candidates.into_iter().enumerate() {
                if ix - rx > 18.0 && ix + rx < REGION - 18.0 && iy - ry > 18.0 && iy + ry + 14.0 < shore(ix) {
                    islands_c.push(blob_poly(seed ^ (0x1520 + k as u64), [ix, iy], rx, ry, 0.26, 32, r.range(0.0, 3.14)));
                }
            }
        }
        ValleyKind::Archipelago => {
            has_sea = true;
            // Open ocean across the entire region & horizon, filled with a rich archipelago of 6–9 islands!
            sea_c = full_sea_box(PAST);
            far_sea_c = full_sea_box(BEYOND);
            sea_side_y = 256.0;

            // Central habitable starter island (`~150u × 125u`) so the starting town thrives and bridges outward.
            let cx = r.range(228.0, 284.0);
            let cy = r.range(228.0, 284.0);
            let crx = (r.range(68.0, 88.0) - w_shift * 0.22).clamp(58.0, 98.0);
            let cry = (r.range(60.0, 78.0) - w_shift * 0.18).clamp(52.0, 86.0);
            islands_c.push(blob_poly(seed ^ 0xA4C0, [cx, cy], crx, cry, 0.24, 40, r.range(0.0, 3.14)));
            island_home = Some([cx, cy]);

            // Ring of 6–8 neighboring islands at bridgeable strait distances (`14..32u` apart!).
            let count = 6 + r.pick(3);
            let mut centers: Vec<(P, f32)> = vec![([cx, cy], crx.max(cry))];
            for k in 0..count {
                let base_ang = (k as f32 / count as f32) * std::f32::consts::TAU + r.range(-0.22, 0.22);
                let rx = r.range(36.0, 66.0);
                let ry = r.range(30.0, 56.0);
                let rad = rx.max(ry);
                let ring_d = crx.max(cry) + rad + r.range(16.0, 34.0);
                let ix = (cx + base_ang.cos() * ring_d).clamp(rx + 18.0, REGION - rx - 18.0);
                let iy = (cy + base_ang.sin() * ring_d).clamp(ry + 18.0, REGION - ry - 18.0);
                let ok = centers.iter().all(|&(oc, or)| dist([ix, iy], oc) > or + rad + 10.0);
                if ok {
                    islands_c.push(blob_poly(seed ^ (0xA4C1 + k as u64), [ix, iy], rx, ry, 0.27, 32, r.range(0.0, 3.14)));
                    centers.push(([ix, iy], rad));
                }
            }
            // Add 2–3 outer islands near the corners/edges so bridges reach across the whole 512×512 map.
            for k in 0..4 {
                let ix = r.range(60.0, REGION - 60.0);
                let iy = r.range(60.0, REGION - 60.0);
                let rx = r.range(30.0, 54.0);
                let ry = r.range(26.0, 48.0);
                let rad = rx.max(ry);
                if centers.iter().all(|&(oc, or)| dist([ix, iy], oc) > or + rad + 12.0) {
                    islands_c.push(blob_poly(seed ^ (0xA4D0 + k as u64), [ix, iy], rx, ry, 0.28, 28, r.range(0.0, 3.14)));
                    centers.push(([ix, iy], rad));
                }
            }
        }
        ValleyKind::RiverBend | ValleyKind::LakeDistrict | ValleyKind::Highland | ValleyKind::Prairie | ValleyKind::MountainBasin => {
            has_sea = false;
        }
    }

    let sea = rot_poly(&sea_c, orient);
    let far_sea = rot_poly(&far_sea_c, orient);
    let islands: Vec<Vec<P>> = islands_c.iter().map(|isl| rot_poly(isl, orient)).collect();
    let home = island_home.map(|p| rot_pt(p, orient));
    (sea, far_sea, islands, sea_side_y, has_sea, home)
}

/// Real Priority-Flood + D8 flow-accumulation watershed solver on a `128×128` grid (`4u` cells).
/// Produces merging river networks whose channels run downhill and widen after every confluence!
fn build_watershed_rivers(
    seed: u64,
    kind: ValleyKind,
    beyond: &RegionalBeyond,
    sea_water: &Water,
    water_lvl: f32,
    r: &mut Rng,
) -> Vec<River> {
    let n = GRID_N;
    let total = n * n;
    let cell_p = |i: usize, j: usize| -> P { [(i as f32 + 0.5) * GRID_STEP, (j as f32 + 0.5) * GRID_STEP] };

    // 1. Sample macro heightfield + sea mask on the 128×128 watershed grid.
    let mut elev = vec![0.0f32; total];
    let mut is_sea = vec![false; total];
    let mut visited = vec![false; total];
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::with_capacity(total);
    let key = |h: f32| ((h + 100.0).max(0.0) * 10000.0) as u32;

    for j in 0..n {
        for i in 0..n {
            let idx = j * n + i;
            let p = cell_p(i, j);
            let sd = sea_water.sea_distance(p);
            if sd < 0.0 {
                is_sea[idx] = true;
                elev[idx] = -2.0;
                visited[idx] = true;
                heap.push(Reverse((key(-2.0), idx)));
            } else {
                // Subtle regional drainage tilt so flatlands (Prairie/Delta/Coastal) still drain cleanly!
                let cp = unrot_pt(p, beyond.orient);
                let tilt = if sea_water.sea.len() >= 3 {
                    // Gently tilt dry land toward the sea.
                    (cp[1] / REGION) * 0.55
                } else {
                    // Gently tilt inland maps across one axis so major rivers sweep across the whole region.
                    (cp[0] / REGION) * 0.45 + ((cp[1] - 256.0).abs() / 256.0) * 0.35
                };
                let h = beyond.raw_hill(p) + tilt + (fbm(seed ^ 0xD801, p[0], p[1], 72.0) - 0.5) * 0.35;
                elev[idx] = h;
                if i == 0 || j == 0 || i == n - 1 || j == n - 1 {
                    visited[idx] = true;
                    heap.push(Reverse((key(h), idx)));
                }
            }
        }
    }

    // 2. Priority-Flood depression filling (guarantees every cell drains strictly downhill!).
    let mut filled = elev.clone();
    const DIRS: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
    while let Some(Reverse((_, idx))) = heap.pop() {
        let (ci, cj) = ((idx % n) as i32, (idx / n) as i32);
        let ch = filled[idx];
        for (di, dj) in DIRS {
            let (ni, nj) = (ci + di, cj + dj);
            if ni < 0 || nj < 0 || ni >= n as i32 || nj >= n as i32 {
                continue;
            }
            let nidx = nj as usize * n + ni as usize;
            if visited[nidx] {
                continue;
            }
            visited[nidx] = true;
            let eps = if di != 0 && dj != 0 { 0.0014 } else { 0.001 };
            if filled[nidx] <= ch + eps {
                filled[nidx] = ch + eps;
            }
            heap.push(Reverse((key(filled[nidx]), nidx)));
        }
    }

    // 3. D8 steepest-descent flow direction for every dry cell.
    let mut flow_to = vec![usize::MAX; total];
    for j in 0..n {
        for i in 0..n {
            let idx = j * n + i;
            if is_sea[idx] {
                continue;
            }
            let ch = filled[idx];
            let mut best_slope = 0.0f32;
            let mut best_next = usize::MAX;
            for (di, dj) in DIRS {
                let (ni, nj) = (i as i32 + di, j as i32 + dj);
                if ni < 0 || nj < 0 || ni >= n as i32 || nj >= n as i32 {
                    continue;
                }
                let nidx = nj as usize * n + ni as usize;
                let step_d = if di != 0 && dj != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                let drop = (ch - filled[nidx]) / step_d;
                if drop > best_slope {
                    best_slope = drop;
                    best_next = nidx;
                }
            }
            flow_to[idx] = best_next;
        }
    }

    // 4. Topological high-to-low flow accumulation (`accum[idx]` = upstream drainage cell count).
    let mut order: Vec<usize> = (0..total).filter(|&i| !is_sea[i]).collect();
    order.sort_by(|&a, &b| filled[b].total_cmp(&filled[a]));
    let mut accum = vec![1u32; total];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); total];
    for &idx in &order {
        let nxt = flow_to[idx];
        if nxt != usize::MAX {
            accum[nxt] = accum[nxt].saturating_add(accum[idx]);
            children[nxt].push(idx);
        }
    }

    // Determine how many river systems & tributaries this archetype + water slider wants.
    if water_lvl < 0.08 && matches!(kind, ValleyKind::Island | ValleyKind::Archipelago | ValleyKind::Prairie) {
        return Vec::new();
    }
    let want_systems: usize = match kind {
        ValleyKind::Archipelago => if water_lvl > 0.55 { 1 } else { 0 },
        ValleyKind::Island => if water_lvl > 0.30 { 1 } else { 0 },
        ValleyKind::Peninsula => if water_lvl > 0.35 { 1 } else { 0 },
        ValleyKind::Delta | ValleyKind::Estuary => 1 + usize::from(water_lvl > 0.65),
        ValleyKind::RiverBend | ValleyKind::Prairie | ValleyKind::Highland | ValleyKind::MountainBasin => {
            if water_lvl < 0.25 { 1 } else { 2 }
        }
        ValleyKind::Coastal | ValleyKind::Fjord | ValleyKind::LakeDistrict => {
            if water_lvl < 0.30 { 1 } else if water_lvl > 0.72 { 3 } else { 2 }
        }
    };
    if want_systems == 0 {
        return Vec::new();
    }

    // Find top outlet cells (dry cells flowing directly into sea or onto map border).
    let mut outlets: Vec<(u32, usize)> = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let idx = j * n + i;
            if is_sea[idx] {
                continue;
            }
            let nxt = flow_to[idx];
            let enters_sea = nxt != usize::MAX && is_sea[nxt];
            let exits_edge = nxt == usize::MAX && (i == 0 || j == 0 || i == n - 1 || j == n - 1);
            if (enters_sea || exits_edge) && accum[idx] >= 120 {
                outlets.push((accum[idx], idx));
            }
        }
    }
    outlets.sort_by(|a, b| b.0.cmp(&a.0));

    let mut chosen_outlets: Vec<usize> = Vec::new();
    for &(_, idx) in &outlets {
        if chosen_outlets.len() >= want_systems {
            break;
        }
        let p = cell_p(idx % n, idx / n);
        if chosen_outlets.iter().all(|&o| dist(p, cell_p(o % n, o / n)) > 85.0) {
            chosen_outlets.push(idx);
        }
    }

    // 5. Recursively trace upstream river trees, splitting at confluences so downstream reaches widen!
    let width_scale = 0.72 + water_lvl * 0.62;
    let extra_wide = if matches!(kind, ValleyKind::Estuary | ValleyKind::Delta) { 1.32 } else { 1.0 };
    let trib_min_accum: u32 = ((220.0 - water_lvl * 120.0).clamp(75.0, 260.0)) as u32;
    let head_min_accum: u32 = ((70.0 - water_lvl * 35.0).clamp(28.0, 95.0)) as u32;

    let mut raw_reaches: Vec<(Vec<P>, f32)> = Vec::new();
    let mut used = vec![false; total];
    let mut total_reaches = 0usize;
    let max_reaches = 14usize;

    let mut queue: Vec<(usize, Option<P>, u8)> = Vec::new();
    for &out_idx in &chosen_outlets {
        let nxt = flow_to[out_idx];
        let anchor = if nxt != usize::MAX {
            // Extend 3u into the sea so the river mouth merges smoothly into open water!
            let p0 = cell_p(out_idx % n, out_idx / n);
            let p1 = cell_p(nxt % n, nxt / n);
            Some(add(p1, mul(norm(sub(p1, p0)), 3.0)))
        } else {
            // Extend slightly past the map edge.
            let (i, j) = (out_idx % n, out_idx / n);
            let p = cell_p(i, j);
            let mut d = [0.0f32, 0.0];
            if i == 0 { d[0] = -1.0; } else if i == n - 1 { d[0] = 1.0; }
            if j == 0 { d[1] = -1.0; } else if j == n - 1 { d[1] = 1.0; }
            Some(add(p, mul(norm(d), 6.0)))
        };
        queue.push((out_idx, anchor, 0));
    }

    while let Some((start_idx, downstream_anchor, depth)) = queue.pop() {
        if total_reaches >= max_reaches || used[start_idx] {
            continue;
        }
        // Trace upstream along the dominant child until either a major confluence or headwater.
        let mut pts: Vec<P> = Vec::new();
        if let Some(a) = downstream_anchor {
            pts.push(a);
        }
        let mut cur = start_idx;
        let mut max_acc = accum[cur];
        let mut reach_cells = 0usize;
        let mut branches_here: Vec<(usize, P)> = Vec::new();

        loop {
            if used[cur] {
                break;
            }
            used[cur] = true;
            let p = cell_p(cur % n, cur / n);
            pts.push(p);
            reach_cells += 1;
            max_acc = max_acc.max(accum[cur]);

            let mut kids: Vec<(u32, usize)> = children[cur]
                .iter()
                .filter(|&&c| !used[c] && accum[c] >= head_min_accum)
                .map(|&c| (accum[c], c))
                .collect();
            if kids.is_empty() {
                break;
            }
            kids.sort_by(|a, b| b.0.cmp(&a.0));

            // Check if a significant tributary joins here!
            let has_major_trib = depth < 2
                && reach_cells >= 5
                && kids.len() >= 2
                && kids[1].0 >= trib_min_accum
                && total_reaches + queue.len() < max_reaches;

            if has_major_trib {
                // Split the river right at this confluence so the reach downstream is WIDER
                // than BOTH incoming branches!
                branches_here.push((kids[0].1, p));
                branches_here.push((kids[1].1, p));
                break;
            } else {
                // Also spawn minor side tributaries if large enough without splitting the trunk.
                if depth < 2 && kids.len() >= 2 && kids[1].0 >= trib_min_accum && total_reaches + queue.len() < max_reaches {
                    queue.push((kids[1].1, Some(p), depth + 1));
                }
                cur = kids[0].1;
            }
        }

        if pts.len() >= 5 {
            // Reverse so river flows upstream -> downstream (optional, tidy convention).
            pts.reverse();
            // Hydrological width scaling: `accum^0.36` so rivers grow unmistakably below each join!
            let w = ((max_acc as f32).powf(0.36) * 0.24 * width_scale * extra_wide).clamp(1.0, 5.4);
            // Terrain-aware meander: gentle S-curves on flat ground, straighter in steep gorges.
            let smooth = smooth_line(&pts, 2);
            let resampled = resample_line(&smooth, 2.0);
            let mut meandered = Vec::with_capacity(resampled.len());
            let r_seed = seed ^ (0x51A0 + total_reaches as u64 * 97);
            for (k, &q) in resampled.iter().enumerate() {
                if k == 0 || k + 1 == resampled.len() {
                    meandered.push(q);
                    continue;
                }
                let prev = resampled[k - 1];
                let next = resampled[k + 1];
                let nrm = left(norm(sub(next, prev)));
                let t = k as f32 / (resampled.len() - 1) as f32;
                let end_fade = (t * 6.0).min((1.0 - t) * 6.0).clamp(0.0, 1.0);
                // Measure local terrain steepness: straighter in mountains, wider meanders on flats!
                let gx = beyond.raw_hill([q[0] + 3.0, q[1]]) - beyond.raw_hill([q[0] - 3.0, q[1]]);
                let gy = beyond.raw_hill([q[0], q[1] + 3.0]) - beyond.raw_hill([q[0], q[1] - 3.0]);
                let local_slope = (gx * gx + gy * gy).sqrt() / 6.0;
                let flat_factor = 1.0 - smoothstep(0.15, 0.55, local_slope);
                let amp = if matches!(kind, ValleyKind::Prairie | ValleyKind::RiverBend | ValleyKind::Delta) {
                    8.5 * flat_factor
                } else {
                    4.5 * flat_factor
                };
                let off = (fbm(r_seed, k as f32 * 2.0, 0.0, 26.0) - 0.5) * 2.0 * amp * end_fade;
                meandered.push(add(q, mul(nrm, off)));
            }
            raw_reaches.push((meandered, w));
            total_reaches += 1;
            for (b_idx, join_p) in branches_here {
                queue.push((b_idx, Some(join_p), depth + 1));
            }
        }
    }

    // For River Delta: fork 2 distributary channels off the widest lower river near the sea!
    if kind == ValleyKind::Delta {
        if let Some((main_line, main_w)) = raw_reaches.iter().max_by(|a, b| a.1.total_cmp(&b.1)).cloned() {
            if main_line.len() >= 18 {
                let split_i = main_line.len() * 2 / 3;
                let fork_p = main_line[split_i];
                let mouth_p = *main_line.last().unwrap();
                let dir = norm(sub(mouth_p, fork_p));
                let side_n = left(dir);
                let span = dist(fork_p, mouth_p).max(45.0);
                for (bi, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                    let spread = r.range(32.0, 58.0) * side;
                    let target = add(add(fork_p, mul(dir, span + 18.0)), mul(side_n, spread));
                    let mut dist_line = Vec::new();
                    let steps = 28usize;
                    for k in 0..=steps {
                        let t = k as f32 / steps as f32;
                        let wob = (fbm(seed ^ (0xDE90 + bi as u64), t * 60.0, 0.0, 20.0) - 0.5) * 14.0 * (t * std::f32::consts::PI).sin();
                        let q = add(lerp(fork_p, target, t), mul(side_n, wob));
                        dist_line.push(q);
                        if k > 6 && sea_water.sea_distance(q) < -4.0 {
                            break;
                        }
                    }
                    raw_reaches.push((dist_line, (main_w * 0.58).clamp(1.4, 3.2)));
                }
            }
        }
    }

    raw_reaches
        .into_iter()
        .map(|(line, width)| River { line, width })
        .collect()
}

/// Choose a strong, buildable starting town center and `16u`-grid-aligned `start_corner`
/// matching the archetype (on the main island for Island/Archipelago, beside the waterfront
/// for Coastal/Estuary/Peninsula/Fjord/Delta, or on a valley floor for inland maps).
fn choose_start_pocket(
    kind: ValleyKind,
    beyond: &RegionalBeyond,
    water: &Water,
    island_home: Option<P>,
    r: &mut Rng,
) -> (P, P) {
    let mut best_score = f32::MIN;
    let mut best_p = [256.0, 256.0];

    let (x0, x1, y0, y1) = if let Some(ih) = island_home {
        ((ih[0] - 52.0).max(80.0), (ih[0] + 52.0).min(REGION - 80.0), (ih[1] - 52.0).max(80.0), (ih[1] + 52.0).min(REGION - 80.0))
    } else {
        (96.0, REGION - 96.0, 96.0, REGION - 96.0)
    };

    let mut y = y0;
    while y <= y1 {
        let mut x = x0;
        while x <= x1 {
            let p = [x, y];
            let wd = water.edge_distance(p);
            if wd >= 8.0 {
                let h = beyond.raw_hill(p);
                let gx = beyond.raw_hill([x + 6.0, y]) - beyond.raw_hill([x - 6.0, y]);
                let gy = beyond.raw_hill([x, y + 6.0]) - beyond.raw_hill([x, y - 6.0]);
                let slope = (gx * gx + gy * gy).sqrt() / 12.0;

                // Count dry gentle neighbors in a 24u radius.
                let mut dry_room = 0.0f32;
                for (dx, dy) in [(-18.0, 0.0), (18.0, 0.0), (0.0, -18.0), (0.0, 18.0), (-14.0, -14.0), (14.0, -14.0), (-14.0, 14.0), (14.0, 14.0)] {
                    let q = [x + dx, y + dy];
                    if water.edge_distance(q) > 2.5 && beyond.raw_hill(q) < 4.5 {
                        dry_room += 1.0;
                    }
                }

                // Reward coastal access on sea maps, river access on river maps, and central room!
                let sea_d = water.sea_distance(p);
                let coast_bonus = if matches!(kind, ValleyKind::Coastal | ValleyKind::Estuary | ValleyKind::Peninsula | ValleyKind::Fjord | ValleyKind::Delta) {
                    if (12.0..=52.0).contains(&sea_d) { 3.5 } else { -(sea_d - 32.0).abs() * 0.03 }
                } else if matches!(kind, ValleyKind::Island | ValleyKind::Archipelago) {
                    if (16.0..=64.0).contains(&sea_d) { 3.0 } else { 0.0 }
                } else {
                    0.0
                };
                let river_d = water.edge_distances(p).1;
                let river_bonus = if (10.0..=44.0).contains(&river_d) { 2.2 } else { 0.0 };
                let center_bias = -dist(p, [256.0, 256.0]) * 0.008;
                let jitter = (fbm(beyond.seed ^ 0x57A7, x, y, 40.0) - 0.5) * 1.2;

                let score = dry_room * 1.6 - h * 0.9 - slope * 8.0 + coast_bonus + river_bonus + center_bias + jitter;
                if score > best_score {
                    best_score = score;
                    best_p = p;
                }
            }
            x += 12.0;
        }
        y += 12.0;
    }

    // Snap the 128×128 start square cleanly to the 16-unit land grid, enclosing `best_p`.
    let sx = (((best_p[0] - CLASSIC[0] * 0.5) / 16.0).round() * 16.0).clamp(0.0, REGION - CLASSIC[0]);
    let sy = (((best_p[1] - CLASSIC[1] * 0.5) / 16.0).round() * 16.0).clamp(0.0, REGION - CLASSIC[1]);
    let _ = r;
    (best_p, [sx, sy])
}

/// Trace a terrain-following lowest-cost path on the `128×128` regional grid from `start`
/// out to the map edge in preferred general direction `pref_dir`, winding around mountains,
/// following gentle valleys, and seeking narrow bridge crossings over rivers & island sounds.
fn trace_corridor_to_edge(
    kind: ValleyKind,
    beyond: &RegionalBeyond,
    water: &Water,
    start: P,
    pref_dir: P,
    forbid_back: P,
) -> Vec<P> {
    let n = GRID_N;
    let total = n * n;
    let to_cell = |p: P| -> (usize, usize) {
        (
            ((p[0] / GRID_STEP).floor() as i32).clamp(0, n as i32 - 1) as usize,
            ((p[1] / GRID_STEP).floor() as i32).clamp(0, n as i32 - 1) as usize,
        )
    };
    let cell_p = |i: usize, j: usize| -> P { [(i as f32 + 0.5) * GRID_STEP, (j as f32 + 0.5) * GRID_STEP] };

    // Precompute cell elevation & water penalties once for this Dijkstra search.
    let mut h_grid = vec![0.0f32; total];
    let mut sea_grid = vec![false; total];
    let mut water_grid = vec![false; total];
    for j in 0..n {
        for i in 0..n {
            let idx = j * n + i;
            let p = cell_p(i, j);
            let (od, rd) = water.edge_distances(p);
            if od < 0.0 || rd < 0.0 {
                water_grid[idx] = true;
                sea_grid[idx] = od < 0.0 && water.sea_distance(p) < 0.0;
                h_grid[idx] = SHORE;
            } else {
                let near_o = smoothstep(0.0, 5.0, od);
                let near_r = (rd / 18.0).clamp(0.0, 1.0).powf(0.85);
                h_grid[idx] = SHORE + beyond.raw_hill(p) * near_o.min(near_r);
            }
        }
    }

    let (si, sj) = to_cell(start);
    let start_idx = sj * n + si;
    let mut dist_g = vec![f32::MAX; total];
    let mut parent = vec![usize::MAX; total];
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
    dist_g[start_idx] = 0.0;
    heap.push(Reverse((0, start_idx)));

    let is_island = matches!(kind, ValleyKind::Island | ValleyKind::Archipelago);
    const DIRS: [(i32, i32, f32); 8] = [
        (-1, 0, 1.0),
        (1, 0, 1.0),
        (0, -1, 1.0),
        (0, 1, 1.0),
        (-1, -1, std::f32::consts::SQRT_2),
        (1, -1, std::f32::consts::SQRT_2),
        (-1, 1, std::f32::consts::SQRT_2),
        (1, 1, std::f32::consts::SQRT_2),
    ];

    let mut goal_idx = usize::MAX;
    while let Some(Reverse((c_u32, idx))) = heap.pop() {
        let cur_cost = c_u32 as f32 * 0.01;
        if cur_cost > dist_g[idx] + 0.05 {
            continue;
        }
        let (ci, cj) = (idx % n, idx / n);
        let cp = cell_p(ci, cj);
        let at_edge = ci == 0 || cj == 0 || ci == n - 1 || cj == n - 1;
        // Stop once we reach a map edge in the forward hemisphere (preferring dry edge!).
        if at_edge && dot(sub(cp, start), pref_dir) > 25.0 {
            if !sea_grid[idx] || is_island {
                goal_idx = idx;
                break;
            }
        }
        let ch = h_grid[idx];
        for (di, dj, step_mul) in DIRS {
            let (ni, nj) = (ci as i32 + di, cj as i32 + dj);
            if ni < 0 || nj < 0 || ni >= n as i32 || nj >= n as i32 {
                continue;
            }
            let nidx = nj as usize * n + ni as usize;
            let np = cell_p(ni as usize, nj as usize);
            // Don't loop back through the opposite half of the start spine!
            if dist(np, forbid_back) < 18.0 {
                continue;
            }
            let nh = h_grid[nidx];
            let dh = (nh - ch).abs();
            // Base distance + gentle forward heading bias + heavy climb/mountain avoidance + bridge cost.
            let step_dir = norm([di as f32, dj as f32]);
            let align = (1.0 - dot(step_dir, pref_dir)).max(0.0);
            let mut cost = step_mul * (1.0 + 0.55 * align);
            if water_grid[nidx] {
                cost += if sea_grid[nidx] {
                    if is_island { 3.2 * step_mul } else { 32.0 * step_mul }
                } else {
                    // Rivers & lakes: bridgeable at narrow crossings, avoided lengthwise!
                    4.8 * step_mul
                };
            } else {
                // Strongly prefer gentle terrain and valley floors; avoid cliffs and high peaks!
                cost += (nh * 1.45 + nh * nh * 0.35 + dh * 24.0) * step_mul;
            }
            let nc = cur_cost + cost;
            if nc < dist_g[nidx] {
                dist_g[nidx] = nc;
                parent[nidx] = idx;
                heap.push(Reverse(((nc * 100.0).min(u32::MAX as f32 - 1.0) as u32, nidx)));
            }
        }
    }

    if goal_idx == usize::MAX {
        return vec![start, to_edge(start, pref_dir, [REGION, REGION])];
    }

    // Reconstruct cell path start -> edge.
    let mut raw = Vec::new();
    let mut cur = goal_idx;
    while cur != usize::MAX {
        raw.push(cell_p(cur % n, cur / n));
        cur = parent[cur];
    }
    raw.reverse();
    if let Some(first) = raw.first_mut() {
        *first = start;
    }
    // Snap last point cleanly onto the exact region boundary [0..REGION].
    if let Some(last) = raw.last_mut() {
        let p = *last;
        let d_left = p[0];
        let d_right = REGION - p[0];
        let d_top = p[1];
        let d_bot = REGION - p[1];
        let m = d_left.min(d_right).min(d_top).min(d_bot);
        if (m - d_left).abs() < 1e-3 {
            last[0] = 0.0;
        } else if (m - d_right).abs() < 1e-3 {
            last[0] = REGION;
        } else if (m - d_top).abs() < 1e-3 {
            last[1] = 0.0;
        } else {
            last[1] = REGION;
        }
    }

    // Smooth dry portions gently, then sample clean terrain-following waypoints (~22u apart)
    // while keeping EVERY waypoint strictly on dry land so water crossings are clean bridges!
    let smooth = smooth_line(&raw, 2);
    let mut out = vec![smooth[0]];
    let mut last_dry = smooth[0];
    let mut in_water = false;
    for k in 1..smooth.len() {
        let p = smooth[k];
        let is_last = k + 1 == smooth.len();
        let dry = water.edge_distance(p) >= 2.2;
        if is_last {
            if dist(*out.last().unwrap(), p) > 2.0 {
                out.push(p);
            }
            break;
        }
        if !dry {
            if !in_water {
                // Anchor dry bank waypoint just before entering the water!
                if dist(*out.last().unwrap(), last_dry) > 5.0 {
                    out.push(last_dry);
                }
                in_water = true;
            }
        } else {
            if in_water {
                // Anchor dry bank waypoint right upon emerging from the water -> clean single bridge span!
                if dist(*out.last().unwrap(), p) > 5.0 {
                    out.push(p);
                }
                in_water = false;
            } else if dist(*out.last().unwrap(), p) >= 24.0 {
                out.push(p);
            }
            last_dry = p;
        }
    }
    out
}

/// Route terrain-following county railway (edge-to-edge) and parallel approach road
/// through `town_center`, following gentle valleys and creating clean bridges over water!
fn route_rail_and_road(
    kind: ValleyKind,
    beyond: &RegionalBeyond,
    water: &Water,
    town_center: P,
    orient: u8,
) -> (Vec<P>, Vec<P>) {
    // Pick the gentlest local valley axis across the starter town (`±16u` straight spine).
    let mut best_cost = f32::MAX;
    let mut best_angle = (orient as f32) * std::f32::consts::FRAC_PI_2;
    for k in 0..12 {
        let ang = k as f32 * (std::f32::consts::PI / 12.0);
        let dir = [ang.cos(), ang.sin()];
        let mut cost = 0.0f32;
        for s in -8..=8 {
            let p = add(town_center, mul(dir, s as f32 * 4.0));
            if water.edge_distance(p) < 2.0 {
                cost += 6.0;
            } else {
                cost += beyond.raw_hill(p);
            }
        }
        if cost < best_cost {
            best_cost = cost;
            best_angle = ang;
        }
    }

    let dir = [best_angle.cos(), best_angle.sin()];
    let perp = left(dir);
    let mut rail_mid = add(town_center, mul(perp, -ROAD_OFF));
    if water.edge_distance(rail_mid) < 2.5 {
        rail_mid = add(town_center, mul(perp, ROAD_OFF));
    }

    // Keep a straight ~24u spine right through the starting town so stations & grids align cleanly.
    let spine_a = add(rail_mid, mul(dir, -12.0));
    let spine_b = add(rail_mid, mul(dir, 12.0));
    let start_a = if water.edge_distance(spine_a) >= 2.2 { spine_a } else { rail_mid };
    let start_b = if water.edge_distance(spine_b) >= 2.2 { spine_b } else { rail_mid };

    let leg_a = trace_corridor_to_edge(kind, beyond, water, start_a, mul(dir, -1.0), start_b);
    let leg_b = trace_corridor_to_edge(kind, beyond, water, start_b, dir, start_a);

    // Pick which half (A or B) is gentler / closer to dry land for the county road entrance!
    let leg_cost = |pts: &[P]| -> f32 {
        pts.iter()
            .map(|&p| if water.sea_distance(p) < 0.0 { 4.5 } else { beyond.raw_hill(p) * 0.5 })
            .sum::<f32>()
            / pts.len().max(1) as f32
    };
    let (in_leg, out_leg) = if leg_cost(&leg_a) <= leg_cost(&leg_b) {
        (leg_a, leg_b)
    } else {
        (leg_b, leg_a)
    };

    // Combine into full edge-to-edge railway polyline: edge -> in_leg -> town spine -> out_leg -> edge.
    let mut rail: Vec<P> = in_leg.iter().rev().copied().collect();
    for &p in &out_leg {
        if dist(*rail.last().unwrap(), p) > 2.5 {
            rail.push(p);
        }
    }

    // Build parallel terrain-following county road beside the incoming half of the railway!
    let in_pts: Vec<P> = in_leg.iter().rev().copied().collect();
    let mut road_side = 1.0f32;
    let end_dir = if in_pts.len() >= 2 {
        norm(sub(*in_pts.last().unwrap(), in_pts[in_pts.len() - 2]))
    } else {
        dir
    };
    let cand_pos = add(*in_pts.last().unwrap(), mul(left(end_dir), ROAD_OFF));
    let cand_neg = add(*in_pts.last().unwrap(), mul(left(end_dir), -ROAD_OFF));
    if dist(cand_neg, town_center) < dist(cand_pos, town_center) && water.edge_distance(cand_neg) >= 2.2 {
        road_side = -1.0;
    } else if water.edge_distance(cand_pos) < 2.2 && water.edge_distance(cand_neg) >= 2.2 {
        road_side = -1.0;
    }

    let mut road = Vec::with_capacity(in_pts.len());
    for (k, &p) in in_pts.iter().enumerate() {
        let tang = if k == 0 && in_pts.len() > 1 {
            norm(sub(in_pts[1], p))
        } else if k + 1 == in_pts.len() && k > 0 {
            norm(sub(p, in_pts[k - 1]))
        } else if in_pts.len() > 2 {
            norm(add(norm(sub(p, in_pts[k - 1])), norm(sub(in_pts[k + 1], p))))
        } else {
            dir
        };
        let mut rp = add(p, mul(left(tang), road_side * ROAD_OFF));
        if k == 0 {
            // Pin the road's entrance cleanly to the exact map boundary!
            let d_l = rp[0].abs();
            let d_r = (REGION - rp[0]).abs();
            let d_t = rp[1].abs();
            let d_b = (REGION - rp[1]).abs();
            let m = d_l.min(d_r).min(d_t).min(d_b);
            if (m - d_l).abs() < 1e-3 {
                rp[0] = 0.0;
            } else if (m - d_r).abs() < 1e-3 {
                rp[0] = REGION;
            } else if (m - d_t).abs() < 1e-3 {
                rp[1] = 0.0;
            } else {
                rp[1] = REGION;
            }
            rp = [rp[0].clamp(0.0, REGION), rp[1].clamp(0.0, REGION)];
        } else {
            rp = [rp[0].clamp(2.0, REGION - 2.0), rp[1].clamp(2.0, REGION - 2.0)];
            // Avoid putting an interior road waypoint inside water; snap to dry bank if needed.
            if water.edge_distance(rp) < 1.8 && k + 1 < in_pts.len() {
                continue;
            }
        }
        if road.last().is_none_or(|&prev| dist(prev, rp) > 3.0) {
            road.push(rp);
        }
    }
    if road.len() < 2 {
        let end = add(rail_mid, mul(left(end_dir), road_side * ROAD_OFF));
        road = vec![to_edge(end, mul(end_dir, -1.0), [REGION, REGION]), end];
    }

    (rail, road)
}

/// Build the full `RegionPlan` for `(seed, opts, attempt)`.
fn plan_region(seed: u64, opts: MapGenOptions, attempt: u64) -> RegionPlan {
    let s = splitmix(seed ^ attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut r = Rng::new(s);
    let kind = opts.kind.unwrap_or_else(|| hash_kind(seed));
    let orient = (r.next_u64() & 3) as u8;

    let terrain_t = opts.terrain.clamp(0.0, 1.0);
    let water_t = opts.water.clamp(0.0, 1.0);
    let woods_t = opts.woods.clamp(0.0, 1.0);

    // Base hill & mountain amplitudes per archetype, scaled smoothly by `opts.terrain`.
    let (base_hill, base_mtn, base_plateau, has_gorge) = match kind {
        ValleyKind::Prairie => (1.1, 2.2, 0.0, false),
        ValleyKind::Delta => (1.3, 3.8, 0.0, false),
        ValleyKind::Coastal => (2.1, 7.2, 0.5, r.next() < 0.35),
        ValleyKind::Estuary => (2.0, 6.8, 0.4, r.next() < 0.30),
        ValleyKind::RiverBend => (2.4, 8.5, 0.6, r.next() < 0.40),
        ValleyKind::LakeDistrict => (2.2, 7.6, 0.4, r.next() < 0.25),
        ValleyKind::Peninsula => (2.3, 8.0, 0.6, r.next() < 0.30),
        ValleyKind::Island => (2.2, 7.4, 0.5, r.next() < 0.25),
        ValleyKind::Archipelago => (2.1, 6.8, 0.4, false),
        ValleyKind::Fjord => (3.0, 13.5, 1.4, true),
        ValleyKind::Highland => (3.2, 13.2, 1.5, true),
        ValleyKind::MountainBasin => (2.6, 14.5, 1.6, true),
    };
    let hill_mult = 0.25 + terrain_t * 1.55; // 0.25× at flat, 1.02× at 0.5, 1.80× at 1.0
    let mtn_mult = if terrain_t < 0.5 {
        0.15 + (terrain_t / 0.5) * 0.85
    } else {
        1.0 + ((terrain_t - 0.5) / 0.5) * 0.72
    };
    let hill_amp = base_hill * hill_mult * r.range(0.85, 1.18);
    let mountain_amp = (base_mtn * mtn_mult * r.range(0.88, 1.16)).clamp(0.4, 18.5);
    let plateau_boost = if terrain_t >= 0.35 { base_plateau * (0.4 + terrain_t) } else { 0.0 };
    let gorge_depth = if has_gorge && terrain_t >= 0.30 { r.range(2.4, 4.6) * terrain_t } else { 0.0 };

    // Forest cover cutoffs driven by `opts.woods` (lower cutoff = denser forests).
    let forest_cut = (0.76 - woods_t * 0.44 + r.range(-0.04, 0.04)).clamp(0.28, 0.82);

    // 1. Coastlines & islands.
    let (sea, far_sea, islands, sea_side_y, has_sea, island_home) =
        build_coast_and_islands(s, kind, orient, water_t, &mut r);

    // Preliminary continuous terrain model (before exact town_center smoothing).
    let mut beyond = RegionalBeyond {
        seed: s,
        kind,
        orient,
        hill_amp,
        mountain_amp,
        hill_scale: r.range(48.0, 78.0),
        mountain_scale: r.range(115.0, 175.0),
        forest_cut,
        wood_scale: r.range(22.0, 38.0),
        town_center: island_home.unwrap_or([256.0, 256.0]),
        flat_radius: 18.0,
        range_offset: r.range(-55.0, 55.0),
        gorge_y: r.range(140.0, 372.0),
        gorge_depth,
        plateau_boost,
        sea_side_y,
    };

    let sea_only = Water::with_islands(sea.clone(), islands.clone(), Vec::new(), Vec::new());

    // 2. Real terrain-first hydrological merging river network!
    let rivers = build_watershed_rivers(s, kind, &beyond, &sea_only, water_t, &mut r);

    // 3. Natural glacial / oxbow / upland lakes (clear of sea & main rivers).
    let mut lakes: Vec<Vec<P>> = Vec::new();
    let want_lakes: usize = match kind {
        ValleyKind::LakeDistrict => (6.0 + water_t * 6.0) as usize,
        ValleyKind::Archipelago => if water_t > 0.65 { 1 } else { 0 },
        ValleyKind::Island | ValleyKind::Peninsula => (water_t * 3.0) as usize,
        _ => (1.0 + water_t * 5.0) as usize,
    };
    for k in 0..(want_lakes * 8) {
        if lakes.len() >= want_lakes {
            break;
        }
        let c = [r.range(36.0, REGION - 36.0), r.range(36.0, REGION - 36.0)];
        let rad = if kind == ValleyKind::LakeDistrict { r.range(9.0, 22.0) } else { r.range(5.0, 14.0) };
        let clear = sea_only.sea_distance(c) > rad + 10.0
            && beyond.raw_hill(c) < 4.5
            && rivers.iter().all(|rv| line_distance(&rv.line, c) - rv.width * 0.5 > rad + 4.0)
            && lakes.iter().all(|l| poly_distance(l, c) > rad + 8.0);
        if clear {
            lakes.push(blob_poly(s ^ (0x1A4E + k as u64), c, rad * r.range(0.85, 1.35), rad * r.range(0.75, 1.2), 0.30, 26, r.range(0.0, 3.14)));
        }
    }

    let water = Water::with_islands(sea, islands.clone(), rivers.clone(), lakes.clone());

    // 4. Pick optimal buildable start pocket & update `beyond.town_center`.
    let (town_center, start_corner) = choose_start_pocket(kind, &beyond, &water, island_home, &mut r);
    beyond.town_center = town_center;
    let valley_corner = [start_corner[0] + 32.0, start_corner[1] + 32.0];

    // 5. Route railway & county road through the town center along the gentlest corridor.
    let (rail, road) = route_rail_and_road(kind, &beyond, &water, town_center, orient);

    // 6. Carry rivers running off the map edge out toward the horizon (`far_water`).
    let mut far_rivers = Vec::with_capacity(rivers.len());
    for rv in &rivers {
        let mut line = rv.line.clone();
        if line.len() >= 2 {
            // Extend any endpoint close to the region edge straight out past the horizon.
            let near_edge = |p: P| p[0] <= 12.0 || p[1] <= 12.0 || p[0] >= REGION - 12.0 || p[1] >= REGION - 12.0;
            if near_edge(line[0]) {
                let d = norm(sub(line[0], line[1]));
                line.insert(0, add(line[0], mul(d, BEYOND * 0.5)));
            }
            let n = line.len();
            if near_edge(line[n - 1]) && sea_only.sea_distance(line[n - 1]) > 0.0 {
                let d = norm(sub(line[n - 1], line[n - 2]));
                line.push(add(line[n - 1], mul(d, BEYOND * 0.5)));
            }
        }
        far_rivers.push(River { line, width: rv.width });
    }
    let far_water = Water::with_islands(far_sea, islands, far_rivers, lakes);

    // Slope limit: keep prairies gentle, allow steep impassable cliffs/mountain walls (up to 2.2) elsewhere!
    let slope_cap = match kind {
        ValleyKind::Prairie => 0.48 + terrain_t * 0.85,
        ValleyKind::Delta => 0.55 + terrain_t * 1.10,
        ValleyKind::Fjord | ValleyKind::Highland | ValleyKind::MountainBasin => 1.35 + terrain_t * 1.25,
        _ => 0.85 + terrain_t * 1.35,
    };

    let summary = MapSummary {
        coast_north: orient == 0,
        river: !water.rivers.is_empty(),
        lakes: water.lakes.len().min(255) as u8,
        kind,
        has_sea,
    };

    RegionPlan { seed, kind, water, far_water, rail, road, valley_corner, start_corner, beyond, summary, slope_cap }
}

/// Sculpt the full `512×512` `Ground` heightfield & woods from a `RegionPlan`.
/// Leaves the terrain completely natural (no artificial flat trenches carved under county rail/road!)
/// and carves realistic concave riverbeds with banks that slope smoothly upward away from water.
fn sculpt_regional_ground(plan: &RegionPlan) -> Ground {
    let size = [REGION, REGION];
    let mut g = Ground::flat(size);
    let lines = [&plan.rail, &plan.road];

    // 1. Evaluate macro heights across the entire 512×512 region in parallel,
    //    allowing terrain to rise naturally and smoothly away from rivers, lakes, and coasts.
    let shore_ease = if plan.kind == ValleyKind::Fjord { 7.5 } else { 5.0 };
    let _ = plan.water.edge_distance([0.0, 0.0]); // warm spatial index once before parallel reads
    let (nx, ny, step) = (g.height.nx, g.height.ny, g.height.step);
    let rows = crate::par::map(ny, 8, |j| {
        let y = j as f32 * step;
        let mut row = Vec::with_capacity(nx);
        for i in 0..nx {
            let p = [i as f32 * step, y];
            let hill = plan.beyond.raw_hill(p);
            let (open_d, riv_d) = plan.water.edge_distances(p);
            let near_open = smoothstep(0.0, shore_ease, open_d);
            // Wide natural V-valley around rivers so terrain slopes smoothly upward from every riverbank!
            let near_riv = (riv_d / 18.0).clamp(0.0, 1.0).powf(0.85);
            let near_w = near_open.min(near_riv);
            row.push(SHORE + hill * near_w);
        }
        row
    });
    for (j, row) in rows.into_iter().enumerate() {
        g.height.v[j * nx..(j + 1) * nx].copy_from_slice(&row);
    }

    // 2. Light spike-limiting pass (`plan.slope_cap`, preserving steep impassable cliffs & gorges).
    limit_slope_regional(&mut g, plan.slope_cap);

    // 3. Carve realistic concave riverbeds, shelving seabeds, natural riverbanks, and upward-sloping shores.
    plan.water.carve_regional(&mut g);

    // 4. Populate woods field in parallel (respecting treeline, cliff slopes, and rail/road clearance).
    let hg = g.height.clone();
    let (wnx, wny, wstep) = (g.woods.nx, g.woods.ny, g.woods.step);
    let wrows = crate::par::map(wny, 8, |j| {
        let y = j as f32 * wstep;
        let mut row = Vec::with_capacity(wnx);
        for i in 0..wnx {
            let p = [i as f32 * wstep, y];
            let h = hg.sample(p);
            let gr = hg.gradient(p);
            let slope = (gr[0] * gr[0] + gr[1] * gr[1]).sqrt();
            let clear = if h < SHORE * 0.5 {
                f32::MAX
            } else {
                lines.iter().map(|l| line_distance(l, p)).fold(f32::MAX, f32::min)
            };
            row.push(plan.beyond.woods_at(p, h, slope, clear));
        }
        row
    });
    for (j, row) in wrows.into_iter().enumerate() {
        g.woods.v[j * wnx..(j + 1) * wnx].copy_from_slice(&row);
    }

    g
}

fn limit_slope_regional(g: &mut Ground, rise: f32) {
    let f = &mut g.height;
    let max = rise * f.step;
    for _ in 0..6 {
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

/// Playability verification on a `RegionPlan` (fast enough to run before full 512×512 sculpting!).
fn plan_playable(plan: &RegionPlan) -> bool {
    let end = *plan.road.last().unwrap();
    if plan.water.edge_distance(end) < 2.5 {
        return false;
    }
    // Count dry gentle cells around the town center.
    let mut good = 0u32;
    for dj in -14i32..=14 {
        for di in -14i32..=14 {
            if di.abs() + dj.abs() > 14 {
                continue;
            }
            let p = [end[0] + di as f32, end[1] + dj as f32];
            if p[0] < 4.0 || p[1] < 4.0 || p[0] > REGION - 4.0 || p[1] > REGION - 4.0 {
                continue;
            }
            if plan.water.edge_distance(p) > 0.5 && plan.beyond.raw_hill(p) < 1.8 {
                good += 1;
            }
        }
    }
    if good < 180 {
        return false;
    }
    // Ensure the whole 512×512 region still offers substantial buildable dry land.
    let mut dry_total = 0u32;
    let mut samples = 0u32;
    let mut y = 16.0;
    while y < REGION {
        let mut x = 16.0;
        while x < REGION {
            samples += 1;
            if plan.water.edge_distance([x, y]) > 0.5 {
                dry_total += 1;
            }
            x += 16.0;
        }
        y += 16.0;
    }
    let min_dry = if matches!(plan.kind, ValleyKind::Archipelago | ValleyKind::Island) { 18 } else { 28 };
    dry_total * 100 >= samples * min_dry
}

/// Generate a complete, playable `512×512` dynamic region for `(seed, opts)`.
pub fn generate_region(seed: u64, opts: MapGenOptions) -> Map {
    let plan = pick_playable_plan(seed, opts);
    let ground = sculpt_regional_ground(&plan);

    // Ensure the road's end is truly dry in the sculpted ground.
    debug_assert!(!wet(&ground, *plan.road.last().unwrap()));

    let size = [REGION, REGION];
    let beyond = crate::mapgen::Beyond::from_regional(
        BEYOND,
        plan.beyond,
        plan.valley_corner,
        plan.start_corner,
        plan.far_water,
        [crate::mapgen::straight_on_pub(&plan.rail, size, BEYOND), crate::mapgen::straight_on_pub(&plan.road, size, BEYOND)],
    );

    Map {
        seed: plan.seed,
        ground,
        water: plan.water,
        rail: plan.rail,
        road: plan.road,
        summary: plan.summary,
        valley: (plan.valley_corner, [64.0, 64.0]),
        beyond: Some(beyond),
    }
}

fn pick_playable_plan(seed: u64, opts: MapGenOptions) -> RegionPlan {
    for attempt in 0..16u64 {
        let plan = plan_region(seed, opts, attempt);
        if plan_playable(&plan) || attempt == 15 {
            return plan;
        }
    }
    unreachable!()
}

/// Fast top-down hillshaded RGBA8 preview of a `512×512` region for the New Town screen!
/// Runs in ~8–15ms at `px = 128` without allocating the full 1025×1025 `Ground` mesh.
pub fn preview_rgba(seed: u64, opts: MapGenOptions, px: usize) -> (Vec<u8>, PreviewInfo) {
    // Classic seeds 1 & 9 with default options render their actual classic region!
    if (seed == 1 || seed == 9) && opts == MapGenOptions::default() {
        let m = crate::mapgen::region(seed);
        return preview_from_map(&m, px);
    }

    let plan = pick_playable_plan(seed, opts);
    let n = px.max(16);
    let step = REGION / n as f32;
    let mut heights = vec![0.0f32; n * n];
    let mut open_d = vec![0.0f32; n * n];
    let mut riv_d = vec![0.0f32; n * n];
    let mut max_h = 0.0f32;

    let shore_ease = if plan.kind == ValleyKind::Fjord { 7.5 } else { 5.0 };
    for j in 0..n {
        for i in 0..n {
            let p = [(i as f32 + 0.5) * step, (j as f32 + 0.5) * step];
            let (od, rd) = plan.water.edge_distances(p);
            let wd = od.min(rd);
            let idx = j * n + i;
            open_d[idx] = od;
            riv_d[idx] = rd;
            if wd < 0.0 {
                heights[idx] = (WATER_LEVEL + wd * 0.6).max(BED);
            } else {
                let hill = plan.beyond.raw_hill(p);
                let near_open = smoothstep(0.0, shore_ease, od);
                let near_riv = (rd / 18.0).clamp(0.0, 1.0).powf(0.85);
                let riv_rise = 0.34 * smoothstep(0.0, 2.4, rd) + 0.48 * smoothstep(2.4, 20.0, rd);
                let open_rise = 0.28 * smoothstep(0.0, 3.2, od) + 0.42 * smoothstep(3.2, 20.0, od);
                let shore_rise = riv_rise.min(open_rise);
                let bt = smoothstep(0.0, 3.5, wd);
                let h = shore_rise + (SHORE + hill * near_open.min(near_riv) - shore_rise).max(0.0) * bt;
                heights[idx] = h;
                max_h = max_h.max(h);
            }
        }
    }

    let mut rgba = vec![0u8; n * n * 4];
    let mut steep_n = 0u32;
    let mut dry_n = 0u32;

    for j in 0..n {
        for i in 0..n {
            let idx = j * n + i;
            let p = [(i as f32 + 0.5) * step, (j as f32 + 0.5) * step];
            let h = heights[idx];
            let od = open_d[idx];
            let rd = riv_d[idx];
            let wd = od.min(rd);

            let (r, g, b) = if wd < 0.0 {
                if rd < 0.0 && od >= 0.0 {
                    // Turquoise-blue inland river.
                    (0.18, 0.50, 0.72)
                } else {
                    // Ocean / lake depth shading: brighter coastal shallows, rich deep blue offshore.
                    let shallow = (1.0 - (-od / 14.0).clamp(0.0, 1.0)).powi(2);
                    (0.10 + 0.14 * shallow, 0.28 + 0.24 * shallow, 0.48 + 0.22 * shallow)
                }
            } else {
                dry_n += 1;
                let hx0 = heights[j * n + i.saturating_sub(1)];
                let hx1 = heights[j * n + (i + 1).min(n - 1)];
                let hy0 = heights[j.saturating_sub(1) * n + i];
                let hy1 = heights[(j + 1).min(n - 1) * n + i];
                let gx = (hx1 - hx0) / (2.0 * step);
                let gy = (hy1 - hy0) / (2.0 * step);
                let slope = (gx * gx + gy * gy).sqrt();
                if slope > 0.45 {
                    steep_n += 1;
                }
                // Crisp NW directional hillshade.
                let nx = -gx;
                let ny = 1.0;
                let nz = -gy;
                let nl = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
                let shade = (((nx / nl) * -0.58 + (ny / nl) * 0.68 + (nz / nl) * -0.45) * 0.5 + 0.55).clamp(0.42, 1.18);

                let woods = plan.beyond.woods_at(p, h, slope, 10.0);
                // Base biome coloring: sand -> meadow -> forest -> cliff granite -> alpine snow peak.
                let mut col = if wd < 3.0 && slope < 0.45 {
                    (0.76, 0.71, 0.52)
                } else {
                    let g0 = (0.44 - 0.15 * woods, 0.60 - 0.14 * woods, 0.31 - 0.10 * woods);
                    let alpine = smoothstep(5.5, 9.5, h);
                    (
                        g0.0 + (0.48 - g0.0) * alpine * 0.5,
                        g0.1 + (0.50 - g0.1) * alpine * 0.5,
                        g0.2 + (0.36 - g0.2) * alpine * 0.5,
                    )
                };
                // Exposed granite rock on steep slopes & cliff walls.
                let rock_t = smoothstep(0.35, 0.80, slope);
                col = (
                    col.0 + (0.44 - col.0) * rock_t,
                    col.1 + (0.42 - col.1) * rock_t,
                    col.2 + (0.40 - col.2) * rock_t,
                );
                // Crisp alpine snow caps on the highest mountain summits (> 10.5u).
                let snow_t = smoothstep(10.5, 13.8, h) * (1.0 - smoothstep(0.68, 1.25, slope));
                col = (
                    col.0 + (0.94 - col.0) * snow_t,
                    col.1 + (0.95 - col.1) * snow_t,
                    col.2 + (0.97 - col.2) * snow_t,
                );
                (col.0 * shade, col.1 * shade, col.2 * shade)
            };

            let mut col = (r, g, b);

            // Overlay railway (dark charcoal-steel), county road (warm ochre), and start-square border (gold).
            if line_distance(&plan.rail, p) < step * 0.65 {
                col = (0.16, 0.16, 0.18);
            } else if line_distance(&plan.road, p) < step * 0.65 {
                col = (0.86, 0.72, 0.36);
            }
            let sc = plan.start_corner;
            let in_x = p[0] >= sc[0] && p[0] <= sc[0] + CLASSIC[0];
            let in_y = p[1] >= sc[1] && p[1] <= sc[1] + CLASSIC[1];
            let on_edge = (in_x && ((p[1] - sc[1]).abs() < step * 0.9 || (p[1] - (sc[1] + CLASSIC[1])).abs() < step * 0.9))
                || (in_y && ((p[0] - sc[0]).abs() < step * 0.9 || (p[0] - (sc[0] + CLASSIC[0])).abs() < step * 0.9));
            if on_edge {
                col = (0.98, 0.85, 0.32);
            }

            let o = idx * 4;
            rgba[o] = (col.0.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[o + 1] = (col.1.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[o + 2] = (col.2.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[o + 3] = 255;
        }
    }

    let info = PreviewInfo {
        kind: plan.kind,
        has_sea: plan.summary.has_sea,
        rivers: plan.water.rivers.len(),
        lakes: plan.water.lakes.len(),
        islands: plan.water.islands.len(),
        max_height: max_h,
        steep_share: steep_n as f32 / dry_n.max(1) as f32,
    };
    (rgba, info)
}

/// Preview helper for classic seeds (1 & 9) reading directly from the generated `Map`.
fn preview_from_map(m: &Map, px: usize) -> (Vec<u8>, PreviewInfo) {
    let n = px.max(16);
    let size = m.size();
    let step = size[0] / n as f32;
    let mut rgba = vec![0u8; n * n * 4];
    let mut max_h = 0.0f32;
    let mut steep_n = 0u32;
    let mut dry_n = 0u32;
    let (sc, _) = m.start_square();
    for j in 0..n {
        for i in 0..n {
            let p = [(i as f32 + 0.5) * step, (j as f32 + 0.5) * step];
            let h = m.ground.height(p);
            let (od, rd) = m.water.edge_distances(p);
            let mut col = if h < WATER_LEVEL {
                if rd < 0.0 && od >= 0.0 {
                    (0.18, 0.50, 0.72)
                } else {
                    let shallow = (1.0 - (-od / 14.0).clamp(0.0, 1.0)).powi(2);
                    (0.10 + 0.14 * shallow, 0.28 + 0.24 * shallow, 0.48 + 0.22 * shallow)
                }
            } else {
                dry_n += 1;
                max_h = max_h.max(h);
                let g = m.ground.height.gradient(p);
                let slope = (g[0] * g[0] + g[1] * g[1]).sqrt();
                if slope > 0.45 {
                    steep_n += 1;
                }
                let shade = ((-g[0] * 0.55 + 0.70 - g[1] * 0.45) * 0.5 + 0.55).clamp(0.45, 1.15);
                let w = m.ground.woods.sample(p);
                let base = (0.44 - 0.15 * w, 0.60 - 0.14 * w, 0.31 - 0.10 * w);
                (base.0 * shade, base.1 * shade, base.2 * shade)
            };
            if line_distance(&m.rail, p) < step * 0.65 {
                col = (0.16, 0.16, 0.18);
            } else if line_distance(&m.road, p) < step * 0.65 {
                col = (0.86, 0.72, 0.36);
            }
            let in_x = p[0] >= sc[0] && p[0] <= sc[0] + CLASSIC[0];
            let in_y = p[1] >= sc[1] && p[1] <= sc[1] + CLASSIC[1];
            if (in_x && ((p[1] - sc[1]).abs() < step * 0.9 || (p[1] - (sc[1] + CLASSIC[1])).abs() < step * 0.9))
                || (in_y && ((p[0] - sc[0]).abs() < step * 0.9 || (p[0] - (sc[0] + CLASSIC[0])).abs() < step * 0.9))
            {
                col = (0.98, 0.85, 0.32);
            }
            let o = (j * n + i) * 4;
            rgba[o] = (col.0.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[o + 1] = (col.1.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[o + 2] = (col.2.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[o + 3] = 255;
        }
    }
    let info = PreviewInfo {
        kind: m.summary.kind,
        has_sea: m.summary.has_sea,
        rivers: m.water.rivers.len(),
        lakes: m.water.lakes.len(),
        islands: m.water.islands.len(),
        max_height: max_h,
        steep_share: steep_n as f32 / dry_n.max(1) as f32,
    };
    (rgba, info)
}

/// From `p` along `d` to the edge of a map `size` across.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn all_twelve_archetypes_generate_playable_regions_and_fast_previews() {
        for (idx, &kind) in ValleyKind::ALL.iter().enumerate() {
            let seed = 1000 + idx as u64 * 17;
            let opts = MapGenOptions { kind: Some(kind), ..Default::default() };
            let m = generate_region(seed, opts);
            assert_eq!(m.size(), [REGION, REGION]);
            assert_eq!(m.summary.kind, kind);
            assert!(m.beyond.is_some());
            assert!(!m.wet(*m.road.last().unwrap()), "{kind:?}: road end must be dry");
            assert!(m.ground.height.v.iter().all(|h| h.is_finite()), "{kind:?}: finite heights");
            if matches!(kind, ValleyKind::Island | ValleyKind::Archipelago) {
                assert!(!m.water.islands.is_empty(), "{kind:?} must have island polygons");
                assert!(m.summary.has_sea, "{kind:?} must have sea");
            }
            let (rgba, info) = preview_rgba(seed, opts, 64);
            assert_eq!(rgba.len(), 64 * 64 * 4);
            assert_eq!(info.kind, kind);
        }
    }

    #[test]
    fn seed_hash_distributes_across_inland_coastal_and_island_kinds() {
        let mut kinds = BTreeSet::new();
        let (mut island_pen, mut inland) = (0u32, 0u32);
        for seed in 10u64..130 {
            let k = hash_kind(seed);
            kinds.insert(k as u8);
            match k {
                ValleyKind::Island | ValleyKind::Archipelago | ValleyKind::Peninsula => island_pen += 1,
                ValleyKind::RiverBend | ValleyKind::LakeDistrict | ValleyKind::Highland | ValleyKind::Prairie | ValleyKind::MountainBasin => inland += 1,
                _ => {}
            }
        }
        assert_eq!(kinds.len(), ValleyKind::ALL.len(), "hash should reach all 12 kinds");
        assert!(island_pen >= 20 && inland >= 20, "expected rich mix of islands/peninsulas ({island_pen}) and inland ({inland})");
    }

    #[test]
    fn rivers_form_merging_networks_that_widen_downstream() {
        let opts = MapGenOptions { kind: Some(ValleyKind::RiverBend), terrain: 0.55, water: 0.7, woods: 0.5 };
        let m = generate_region(4242, opts);
        assert!(m.water.rivers.len() >= 2, "expected merging river reaches, got {}", m.water.rivers.len());
        let min_w = m.water.rivers.iter().map(|r| r.width).fold(f32::MAX, f32::min);
        let max_w = m.water.rivers.iter().map(|r| r.width).fold(0.0f32, f32::max);
        assert!(max_w > min_w + 0.35, "rivers should widen downstream after confluences: min={min_w:.2}, max={max_w:.2}");
    }

    #[test]
    fn terrain_slider_ranges_from_flatlands_to_impassable_mountains() {
        let flat = generate_region(777, MapGenOptions { kind: Some(ValleyKind::Prairie), terrain: 0.0, water: 0.5, woods: 0.5 });
        let mtn = generate_region(777, MapGenOptions { kind: Some(ValleyKind::MountainBasin), terrain: 0.9, water: 0.5, woods: 0.5 });

        let max_h = |m: &Map| m.ground.height.v.iter().copied().fold(0.0f32, f32::max);
        let max_slope = |m: &Map| {
            let mut best = 0.0f32;
            for j in (8..504).step_by(4) {
                for i in (8..504).step_by(4) {
                    let p = [i as f32, j as f32];
                    if !m.wet(p) {
                        best = best.max(m.ground.slope(p));
                    }
                }
            }
            best
        };

        assert!(max_h(&flat) < 3.5, "flat prairie should stay low, got {:.2}", max_h(&flat));
        assert!(max_h(&mtn) > 8.0, "mountain basin should have tall peaks, got {:.2}", max_h(&mtn));
        assert!(max_slope(&mtn) > 0.65, "mountains should have impassable steep slopes (>0.65), got {:.2}", max_slope(&mtn));
    }

    #[test]
    fn island_water_spatial_index_matches_exact_distance_and_saves_roundtrip() {
        let m = generate_region(8888, MapGenOptions { kind: Some(ValleyKind::Archipelago), ..Default::default() });
        assert!(m.water.islands.len() >= 3, "archipelago should have multiple islands, got {}", m.water.islands.len());
        let w = &m.water;
        // Verify spatial index matches slow exact distance on island interiors, shores, and open sea!
        for j in (10..500).step_by(19) {
            for i in (10..500).step_by(19) {
                let p = [i as f32 + 0.37, j as f32 + 0.61];
                let fast = w.edge_distances(p);
                let slow = w.edge_distances_slowly(p);
                assert_eq!((fast.0.to_bits(), fast.1.to_bits()), (slow.0.to_bits(), slow.1.to_bits()), "mismatch at {p:?}: {fast:?} vs {slow:?}");
            }
        }
        // Save/decode roundtrip preserves islands & Beyond::regional cleanly!
        let g = crate::game::Game::on(m.clone());
        let bytes = g.encode();
        let g2 = crate::game::Game::decode(&bytes).expect("decode v14 archipelago save");
        assert_eq!(g2.map.water.islands.len(), m.water.islands.len());
        assert_eq!(g2.map.summary.kind, ValleyKind::Archipelago);
        assert_eq!(g2.map.beyond, m.beyond);
    }

    #[test]
    fn county_ways_follow_terrain_bridge_water_and_rivers_carve_natural_beds() {
        // Archipelago: county rail & road must create real elevated bridges over the sound!
        let g_arch = crate::game::Game::new_with(8888, MapGenOptions { kind: Some(ValleyKind::Archipelago), ..Default::default() });
        let bridged_len: f32 = (0..g_arch.net.segs.len()).map(|s| g_arch.net.bridged(&g_arch.map, s)).sum();
        assert!(bridged_len > 20.0, "county rail/road on Archipelago must bridge the straits, got {bridged_len:.1}u");

        // Mountain/Fjord: county rail should follow rolling terrain (not flattened to SHORE) AND rivers carve concave beds!
        let g_fjord = crate::game::Game::new_with(4242, MapGenOptions { kind: Some(ValleyKind::Fjord), terrain: 0.75, ..Default::default() });
        assert!(g_fjord.map.rail.len() >= 4, "terrain-following county rail should curve with multiple waypoints, got {}", g_fjord.map.rail.len());
        let max_rail_h = g_fjord
            .net
            .nodes
            .iter()
            .filter_map(|n| n.ground)
            .fold(0.0f32, f32::max);
        assert!(max_rail_h > SHORE + 0.35, "county ways should climb gentle terrain rather than cutting flat to SHORE: max node h={max_rail_h:.2}");

        // Check a river's cross-section: recessed riverbed (< -0.45u) and terrain sloping upward away from banks!
        let rv = g_fjord.map.water.rivers.iter().max_by(|a, b| a.width.total_cmp(&b.width)).expect("fjord river");
        let mid = rv.line[rv.line.len() / 2];
        let dir = norm(sub(rv.line[rv.line.len() / 2 + 1], rv.line[rv.line.len() / 2 - 1]));
        let nrm = left(dir);
        let bed_h = g_fjord.map.ground.height(mid);
        assert!(bed_h < -0.40, "river should carve a deep concave riverbed (< -0.40u), got {bed_h:.2}");
        let bank_near = g_fjord.map.ground.height(add(mid, mul(nrm, rv.width * 0.5 + 1.5)));
        let bank_far = g_fjord.map.ground.height(add(mid, mul(nrm, rv.width * 0.5 + 12.0)));
        assert!(bank_near > 0.05 && bank_far > bank_near, "terrain must slope upward from the river: bed={bed_h:.2}, near={bank_near:.2}, far={bank_far:.2}");
    }
}
