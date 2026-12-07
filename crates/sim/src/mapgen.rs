//! Seeded map generation: every new game gets its own valley. A railway
//! crosses the map east to west with a road leading in from the edge; around
//! them, a coastline on the north or south edge, a meandering river, the odd
//! lake, rolling hills and forests. The demo keeps the classic hand-made map
//! (`World::new`), which its balance and tests are tuned to.

use super::*;

/// Smooth value noise in 0..1 at (x, y) for `seed`, `scale` tiles per cell.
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

/// What kind of valley a seed produced (for the welcome message).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapSummary {
    pub coast_north: bool,
    pub river: bool,
    pub lakes: u8,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() * (hi - lo + 1) as f32) as i32
    }
}

/// Lay out a fresh valley on `w` (which should be a blank `World`).
/// Returns a short description. Every map has a railway across it, a road in
/// from the west edge, and plenty of dry, fairly flat land near both.
pub fn generate(w: &mut World, seed: u64) -> MapSummary {
    let mut attempt = 0u64;
    loop {
        let s = seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(attempt);
        let summary = lay_out(w, s);
        if playable(w) || attempt > 20 {
            w.refresh_network();
            return summary;
        }
        attempt += 1;
    }
}

fn lay_out(w: &mut World, seed: u64) -> MapSummary {
    let mut r = Rng(seed | 1);
    for _ in 0..4 {
        r.next();
    }
    for t in w.tiles.iter_mut() {
        *t = Tile::new(Kind::Empty);
    }
    // Laid out in the middle valley (see `OX`, `OY`); noise is sampled in
    // valley coordinates so a seed's valley looks as it did on the old
    // 64x64 map.
    let (ox, oy) = (OX as f32, OY as f32);
    let rail_y = r.range(24, 38) as usize + OY;
    let coast_north = r.next() < 0.5;
    // Coast: a ragged shore 4-9 tiles deep along the north or south edge.
    let depth = r.range(4, 9) as f32;
    for x in 0..W {
        let d = depth + 4.0 * (fbm(seed ^ 0xC0A5, x as f32 - ox, 0.0, 14.0) - 0.5) * 2.0;
        let d = d.clamp(2.0, 11.0).round() as usize;
        // The valley's shore, and the open sea beyond it.
        let sea: Vec<usize> = if coast_north { (0..OY + d).collect() } else { (OY + VH - d..H).collect() };
        for y in sea {
            w.tiles[idx(x, y)].kind = Kind::Water;
        }
    }
    // A river winding east-west between the railway and the far edge from the
    // sea, at least five tiles from the line.
    let river = r.next() < 0.8;
    let far_side_lo = if coast_north { rail_y + 6 } else { OY + 12 };
    let far_side_hi = if coast_north { OY + VH - 10 } else { rail_y.saturating_sub(6) };
    // Or between the railway and the sea when that side is roomier.
    let (lo, hi) = if far_side_hi > far_side_lo + 4 { (far_side_lo, far_side_hi) } else { (OY + 14, rail_y.saturating_sub(6)) };
    if river && hi > lo {
        let mid = (lo + hi) as f32 / 2.0;
        let amp = (hi - lo) as f32 / 2.0 - 1.0;
        let width = if r.next() < 0.5 { 1 } else { 2 };
        for x in 0..W {
            let wob = (fbm(seed ^ 0x51DE, x as f32 - ox, 3.0, 18.0) - 0.5) * 2.4;
            let y = (mid + amp * wob.clamp(-1.0, 1.0)).round() as i32;
            // Fill to the previous column's y as well, so the river stays joined.
            for k in 0..width {
                let yy = (y + k).clamp(0, H as i32 - 1) as usize;
                w.tiles[idx(x, yy)].kind = Kind::Water;
                w.tiles[idx(x, yy)].river = true;
            }
            if x > 0 {
                let prev = (0..H).filter(|&yy| w.tiles[idx(x - 1, yy)].kind == Kind::Water && (yy as i32 - y).abs() < 8).collect::<Vec<_>>();
                if let Some(&py) = prev.iter().min_by_key(|&&yy| (yy as i32 - y).abs()) {
                    let (a, b) = if (py as i32) < y { (py as i32, y) } else { (y, py as i32) };
                    for yy in a..=b {
                        w.tiles[idx(x, yy as usize)].kind = Kind::Water;
                        w.tiles[idx(x, yy as usize)].river = true;
                    }
                }
            }
        }
    }
    // A lake or two on noise lows, away from the railway.
    let mut lakes = 0;
    for _ in 0..r.range(0, 2) {
        let (cx, cy) = (r.range(8, VW as i32 - 9) + OX as i32, r.range(8, VH as i32 - 9) + OY as i32);
        if (cy - rail_y as i32).abs() < 7 {
            continue;
        }
        let rad = 2.0 + r.next() * 2.5;
        for y in (cy - 5).max(0)..(cy + 6).min(H as i32) {
            for x in (cx - 5).max(0)..(cx + 6).min(W as i32) {
                let d = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32).sqrt();
                let edge = rad + 1.2 * (fbm(seed ^ 0x1A4E, x as f32 - ox, y as f32 - oy, 3.0) - 0.5);
                if d < edge {
                    w.tiles[idx(x as usize, y as usize)].kind = Kind::Water;
                }
            }
        }
        lakes += 1;
    }
    // Railway east-west. Where it meets water (rare), the water gives way.
    for x in 0..W {
        w.tiles[idx(x, rail_y)].kind = Kind::Rail;
        for dy in [-1i32, 1] {
            let y = (rail_y as i32 + dy) as usize;
            if w.tiles[idx(x, y)].kind == Kind::Water {
                w.tiles[idx(x, y)].kind = Kind::Empty;
            }
        }
    }
    // A road in from the west edge, three rows off the railway on the side
    // with more room, clearing water as it goes.
    let road_y = if coast_north { rail_y + 3 } else { rail_y - 3 };
    let road_y = if w.tiles[idx(0, road_y)].kind == Kind::Water { if coast_north { rail_y - 3 } else { rail_y + 3 } } else { road_y };
    for x in 0..OX + 14 {
        w.tiles[idx(x, road_y)].kind = Kind::Road;
    }
    // Hills and forests on the land.
    let hill_amp = 1.8 + 2.2 * r.next();
    let forest_cut = 0.5 + 0.12 * r.next();
    for i in 0..N {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let t = &mut w.tiles[i];
        if t.kind != Kind::Empty {
            continue;
        }
        // Keep the valley floor near the railway and the road flat.
        let flat = ((y - rail_y as f32).abs() - 3.0).max(0.0) / 8.0;
        let h = fbm(seed ^ 0x4111, x - ox, y - oy, 16.0);
        t.elev = (((h - 0.42) * 2.4).max(0.0) * hill_amp * flat.min(1.0)).min(4.0);
        let f = fbm(seed ^ 0xF0E5, x - ox, y - oy, 9.0) + 0.15 * t.elev;
        t.forest = ((f - forest_cut) * 4.0).clamp(0.0, 1.0);
    }
    // No hills or woods right at the water's edge or the edges of the road.
    let snapshot: Vec<Kind> = w.tiles.iter().map(|t| t.kind).collect();
    for i in 0..N {
        let near_water = traffic::neighbors(i).any(|j| snapshot[j] == Kind::Water);
        let near_road = traffic::neighbors(i).any(|j| snapshot[j].is_road());
        if near_water {
            w.tiles[i].elev = 0.0;
        }
        if near_road {
            w.tiles[i].forest *= 0.3;
        }
    }
    // Flood specks of land left standing in the water.
    for _ in 0..2 {
        for i in 0..N {
            if w.tiles[i].kind == Kind::Empty && traffic::neighbors(i).filter(|&j| w.tiles[j].kind == Kind::Water).count() >= 3 {
                w.tiles[i].kind = Kind::Water;
                w.tiles[i].elev = 0.0;
                w.tiles[i].forest = 0.0;
            }
        }
    }
    // Taper toward the map edges, then limit slopes so no hillside is a cliff.
    for i in 0..N {
        let (x, y) = (i % W, i / W);
        let edge = x.min(y).min(W - 1 - x).min(H - 1 - y) as f32;
        w.tiles[i].elev *= (edge / 6.0).min(1.0);
    }
    for _ in 0..6 {
        for i in 0..N {
            let lowest = traffic::neighbors(i).map(|j| if w.tiles[j].kind == Kind::Empty { w.tiles[j].elev } else { 0.0 }).fold(f32::MAX, f32::min);
            if w.tiles[i].elev > lowest + 0.7 {
                w.tiles[i].elev = lowest + 0.7;
            }
        }
    }
    MapSummary { coast_north, river, lakes }
}

/// A start is playable when there's room for a town: lots of dry, gentle
/// land within reach of the road's end.
fn playable(w: &World) -> bool {
    let Some(end) = (0..N).filter(|&i| w.tiles[i].kind == Kind::Road).max_by_key(|&i| i % W) else {
        return false;
    };
    let (ex, ey) = ((end % W) as i32, (end / W) as i32);
    let mut good = 0;
    for i in 0..N {
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        if (x - ex).abs() + (y - ey).abs() <= 14 && w.tiles[i].kind == Kind::Empty && w.tiles[i].elev < 0.6 {
            good += 1;
        }
    }
    let water = w.tiles.iter().filter(|t| t.kind == Kind::Water).count();
    good >= 220 && water < N / 2
}

/// A showcase for raised roads on a generated map: a road along the valley,
/// three river crossings built in different eras (timber trestle, iron
/// truss, concrete), an overpass over the railway, and homes on the hills.
/// Returns the crossings built as (column, deck style).
pub fn bridge_showcase(w: &mut World) -> Vec<(usize, u8)> {
    let rail_y = (0..H).find(|&y| w.tiles[idx(5, y)].kind == Kind::Rail).unwrap_or(26);
    let road_y = (0..H).find(|&y| w.tiles[idx(0, y)].kind == Kind::Road).unwrap_or(rail_y + 3);
    let sea_north = w.tiles[idx(0, 0)].kind == Kind::Water;
    let line = |x0: usize, y0: usize, x1: usize, y1: usize| drag_cells(Tool::Road, (x0, y0), (x1, y1));
    w.money = 1e6;
    let start = w.month;
    // The country road runs the length of the valley.
    w.apply(Tool::Road, &line(0, road_y, W - 1, road_y));
    let mut built = Vec::new();
    for (k, &x) in [OX + 14, OX + 30, OX + 46].iter().enumerate() {
        // The river crossing this column, away from the sea.
        let water: Vec<usize> = (2..H - 2)
            .filter(|&y| w.tiles[idx(x, y)].kind == Kind::Water)
            .filter(|&y| if sea_north { y > rail_y } else { y < rail_y })
            .collect();
        let (Some(&a), Some(&b)) = (water.first(), water.last()) else { continue };
        if b - a > 8 {
            continue; // a lake, not a river
        }
        let (from, to) = if a < road_y { (a.saturating_sub(4), b + 4) } else { (a - 4, (b + 4).min(H - 3)) };
        w.month = [0, (1905 - START_YEAR) as u32 * 12, (1920 - START_YEAR) as u32 * 12][k];
        w.apply(Tool::ElevatedRoad, &line(x, from, x, to));
        // Join it to the valley road on the ground.
        let near = if (from as i32 - road_y as i32).abs() < (to as i32 - road_y as i32).abs() { from } else { to };
        w.apply(Tool::Road, &line(x, near, x, road_y));
        built.push((x, w.deck_style_now()));
        // Homes along the hillside road beyond the bridge.
        let far = if near == from { to } else { from };
        let (y0, y1) = if far < road_y { (far.saturating_sub(4), far) } else { (far, (far + 4).min(H - 2)) };
        w.apply(Tool::Road, &line(x, y0, x, y1));
        w.apply(Tool::Zone(Zone::Res), &line(x + 1, y0, x + 1, y1));
        w.apply(Tool::Zone(Zone::Res), &line(x - 1, y0, x - 1, y1));
    }
    // A levee along the river bank near the middle crossing.
    let bank: Vec<usize> = (OX + 24..=OX + 36)
        .filter_map(|x| (1..H - 1).find(|&y| w.tiles[idx(x, y)].river && w.tiles[idx(x, y + 1)].kind == Kind::Empty).map(|y| idx(x, y + 1)))
        .collect();
    w.apply(Tool::Levee, &bank);
    // An overpass over the railway, and a depot with mills by the line.
    w.month = (1920 - START_YEAR) as u32 * 12;
    let ox = OX + 22;
    w.apply(Tool::ElevatedRoad, &line(ox, rail_y - 4, ox, rail_y + 4));
    w.month = start;
    let side = if road_y > rail_y { 1i32 } else { -1 };
    let dy = (rail_y as i32 + side) as usize;
    w.apply(Tool::Depot, &[idx(OX + 36, dy)]);
    w.apply(Tool::Road, &line(OX + 36, dy, OX + 36, road_y));
    w.apply(Tool::Zone(Zone::Ind), &line(OX + 37, dy, OX + 44, dy));
    w.apply(Tool::Zone(Zone::Res), &line(OX + 30, (road_y as i32 + side) as usize, OX + 44, (road_y as i32 + side) as usize));
    w.money = 20_000.0;
    built
}
