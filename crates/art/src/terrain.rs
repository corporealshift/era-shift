//! The ground: grass, coast and harbour, lots, roads, rails, parking.
//! Built as one vertex-coloured mesh in world units (tile (x, y) spans
//! x..x+1 and z = y..y+1).

use crate::mesh::*;
use crate::overlay::{self, Overlay};
use era_sim::traffic::neighbors;
use era_sim::*;

pub const WATER_Y: f32 = -0.12;
pub const SEABED_Y: f32 = -0.35;

/// Cheap integer hash for per-tile variation.
pub fn hash(i: usize, salt: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

pub fn hash01(i: usize, salt: u32) -> f32 {
    (hash(i, salt) & 0xFFFF) as f32 / 65535.0
}

const GRASS: Rgba = [0.42, 0.58, 0.30, 1.0];
const SAND: Rgba = [0.80, 0.74, 0.55, 1.0];
const WATER: Rgba = [0.20, 0.42, 0.60, 1.0];
const COBBLE: Rgba = [0.50, 0.47, 0.43, 1.0];
const SETTS: Rgba = [0.52, 0.36, 0.30, 1.0];
const DIRT: Rgba = [0.56, 0.47, 0.34, 1.0];
const RUT: Rgba = [0.44, 0.36, 0.26, 1.0];
const MACADAM: Rgba = [0.38, 0.37, 0.36, 1.0];
const BOARDWALK: Rgba = [0.52, 0.42, 0.32, 1.0];
const CLEARED: Rgba = [0.60, 0.56, 0.40, 1.0];

/// What a street is surfaced with. Rail-era side streets are dirt; main
/// streets (trams, shops, the depot) are laid with brick setts; the motor
/// age paves side streets with macadam over 1915-1922, block by block;
/// widened roads are asphalt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Dirt,
    Setts,
    Macadam,
    Asphalt,
}

pub fn surface(w: &World, i: usize) -> Surface {
    let t = &w.tiles[i];
    if t.wide {
        return Surface::Asphalt;
    }
    let main = t.streetcar
        || neighbors(i).any(|j| {
            let u = &w.tiles[j];
            matches!(u.kind, Kind::Depot | Kind::Lot(Zone::Com) | Kind::Service(_)) || u.streetcar && u.kind.is_road()
        });
    if main {
        return Surface::Setts;
    }
    // Paving spreads street by street: rows pave together.
    let paved = ((w.year_f() - SHIFT_YEAR as f32) / 7.0).clamp(0.0, 1.0);
    let street = (i / W) as u32 * 31 + (i % W) as u32 / 6;
    if paved > 0.0 && hash01(street as usize, 77) < paved { Surface::Macadam } else { Surface::Dirt }
}
const ASPHALT: Rgba = [0.26, 0.26, 0.28, 1.0];
const SIDEWALK: Rgba = [0.70, 0.68, 0.64, 1.0];
const BALLAST: Rgba = [0.46, 0.42, 0.38, 1.0];
const TIE: Rgba = [0.30, 0.22, 0.16, 1.0];
const STEEL: Rgba = [0.55, 0.55, 0.58, 1.0];

/// Unit direction from tile i to neighbour j, as (dx, dz).
fn dir(i: usize, j: usize) -> (f32, f32) {
    let (ix, iy) = ((i % W) as f32, (i / W) as f32);
    let (jx, jy) = ((j % W) as f32, (j / W) as f32);
    (jx - ix, jy - iy)
}

/// A strip from the tile centre to its edge in direction d, half-width w.
fn arm(m: &mut Mesh, cx: f32, cz: f32, d: (f32, f32), w: f32, y: f32, color: Rgba) {
    let (ex, ez) = (cx + d.0 * 0.5, cz + d.1 * 0.5);
    let (x0, x1) = if d.0 != 0.0 { (cx.min(ex), cx.max(ex)) } else { (cx - w, cx + w) };
    let (z0, z1) = if d.1 != 0.0 { (cz.min(ez), cz.max(ez)) } else { (cz - w, cz + w) };
    m.flat(x0, z0, x1, z1, y, color);
}

fn rails(m: &mut Mesh, cx: f32, cz: f32, arms: &[(f32, f32)], ties: bool) {
    for &d in arms {
        if ties {
            arm(m, cx, cz, d, 0.17, 0.006, BALLAST);
            for k in 0..4 {
                let s = 0.06 + 0.12 * k as f32;
                let (tx, tz) = (cx + d.0 * s, cz + d.1 * s);
                let (hx, hz) = if d.0 != 0.0 { (0.025, 0.13) } else { (0.13, 0.025) };
                m.block([tx - hx, 0.006, tz - hz], [tx + hx, 0.018, tz + hz], TIE);
            }
        }
        for g in [-0.065, 0.065] {
            let (ox, oz) = if d.0 != 0.0 { (0.0, g) } else { (g, 0.0) };
            let (ex, ez) = (cx + d.0 * 0.5 + ox, cz + d.1 * 0.5 + oz);
            let (sx, sz) = (cx + ox - d.0 * 0.0, cz + oz);
            let (x0, x1) = if d.0 != 0.0 { (sx.min(ex), sx.max(ex)) } else { (sx - 0.009, sx + 0.009) };
            let (z0, z1) = if d.1 != 0.0 { (sz.min(ez), sz.max(ez)) } else { (sz - 0.009, sz + 0.009) };
            m.block([x0, 0.018, z0], [x1, 0.03, z1], STEEL);
        }
    }
    if arms.len() != 2 || (arms[0].0 + arms[1].0).abs() + (arms[0].1 + arms[1].1).abs() > 0.1 {
        // Junction or bend: a ballast pad and short rail stubs keep it tidy.
        if ties {
            m.flat(cx - 0.17, cz - 0.17, cx + 0.17, cz + 0.17, 0.0065, BALLAST);
        }
    }
}

fn streetcar_rails(m: &mut Mesh, cx: f32, cz: f32, arms: &[(f32, f32)]) {
    for &d in arms {
        for g in [-0.06, 0.06] {
            let (ox, oz) = if d.0 != 0.0 { (0.0, g) } else { (g, 0.0) };
            let (ex, ez) = (cx + d.0 * 0.5 + ox, cz + d.1 * 0.5 + oz);
            let (sx, sz) = (cx + ox, cz + oz);
            let (x0, x1) = if d.0 != 0.0 { (sx.min(ex), sx.max(ex)) } else { (sx - 0.007, sx + 0.007) };
            let (z0, z1) = if d.1 != 0.0 { (sz.min(ez), sz.max(ez)) } else { (sz - 0.007, sz + 0.007) };
            m.flat(x0, z0, x1, z1, 0.014, [0.2, 0.2, 0.22, 1.0]);
        }
    }
}

pub fn grass_color(i: usize) -> Rgba {
    let n = hash01(i, 1);
    mix(GRASS, [0.50, 0.62, 0.32, 1.0], n * 0.6)
}

/// Build the ground mesh for the whole map.
pub fn terrain(w: &World, ov: Overlay) -> Mesh {
    let mut m = Mesh::new();
    let near_water = |i: usize| neighbors(i).any(|j| w.tiles[j].kind == Kind::Water);
    for i in 0..N {
        let t = &w.tiles[i];
        let (x0, z0) = ((i % W) as f32, (i / W) as f32);
        let (x1, z1) = (x0 + 1.0, z0 + 1.0);
        let (cx, cz) = (x0 + 0.5, z0 + 0.5);
        let ov_val = overlay::value(w, i, ov);
        let tint = |c: Rgba| -> Rgba {
            match (ov, ov_val) {
                (Overlay::None, _) => c,
                (Overlay::Traffic, _) => darken(c, 0.55),
                (_, Some(v)) => mix(c, overlay::heat(v), 0.8),
                (_, None) => darken(c, 0.55),
            }
        };
        let base = if near_water(i) { mix(grass_color(i), SAND, 0.75) } else { grass_color(i) };
        match t.kind {
            Kind::Water => {
                let shade = 0.92 + 0.08 * hash01(i, 2);
                m.flat(x0, z0, x1, z1, WATER_Y, tint(darken(WATER, shade)));
                // Banks where the land drops into the water
                for j in neighbors(i) {
                    if w.tiles[j].kind == Kind::Water {
                        continue;
                    }
                    let (dx, dz) = dir(i, j);
                    let (ex, ez) = (cx + dx * 0.5, cz + dz * 0.5);
                    let (a, b) = if dx != 0.0 { ([ex, 0.0, z0], [ex, 0.0, z1]) } else { ([x0, 0.0, ez], [x1, 0.0, ez]) };
                    let bank = [0.55, 0.48, 0.36, 1.0];
                    m.quad_out(a, b, [b[0], SEABED_Y, b[2]], [a[0], SEABED_Y, a[2]], bank, [ex + dx, -0.1, ez + dz]);
                }
            }
            Kind::Empty => m.flat(x0, z0, x1, z1, 0.0, tint(base)),
            Kind::Verge => m.flat(x0, z0, x1, z1, 0.0, tint(mix(base, [0.55, 0.65, 0.40, 1.0], 0.4))),
            Kind::Lot(z) => {
                let pad = match (z, &t.building) {
                    (_, None) if t.burn > 0 => [0.12, 0.10, 0.09, 1.0],
                    (Zone::Res, Some(_)) => mix(base, [0.36, 0.60, 0.28, 1.0], 0.4),
                    (Zone::Res, None) => mix(base, CLEARED, 0.55),
                    (Zone::Ind, Some(_)) => [0.52, 0.48, 0.42, 1.0],
                    (Zone::Com, Some(_)) => [0.66, 0.64, 0.60, 1.0],
                    (Zone::Ind, None) => mix(base, [0.75, 0.65, 0.35, 1.0], 0.35),
                    (Zone::Com, None) => mix(base, [0.45, 0.60, 0.85, 1.0], 0.35),
                };
                m.flat(x0, z0, x1, z1, 0.0, tint(base));
                m.flat(x0 + 0.04, z0 + 0.04, x1 - 0.04, z1 - 0.04, 0.002, tint(pad));
            }
            Kind::Parking => {
                m.flat(x0, z0, x1, z1, 0.004, tint([0.36, 0.36, 0.38, 1.0]));
                for k in 0..5 {
                    let x = x0 + 0.1 + 0.2 * k as f32;
                    m.flat(x - 0.006, z0 + 0.08, x + 0.006, z0 + 0.38, 0.006, [0.9, 0.9, 0.88, 1.0]);
                    m.flat(x - 0.006, z1 - 0.38, x + 0.006, z1 - 0.08, 0.006, [0.9, 0.9, 0.88, 1.0]);
                }
            }
            Kind::Service(_) => {
                m.flat(x0, z0, x1, z1, 0.0, tint(base));
                m.flat(x0 + 0.03, z0 + 0.03, x1 - 0.03, z1 - 0.03, 0.002, tint([0.66, 0.64, 0.60, 1.0]));
            }
            Kind::Road | Kind::Crossing | Kind::Depot | Kind::Rail => {
                let road_like = t.kind.is_road() && t.kind != Kind::Depot;
                if t.kind == Kind::Rail || t.kind == Kind::Depot {
                    m.flat(x0, z0, x1, z1, 0.0, tint(if t.kind == Kind::Depot { [0.62, 0.60, 0.56, 1.0] } else { base }));
                }
                if road_like {
                    let kind = surface(w, i);
                    let col = match kind {
                        Surface::Dirt => mix(DIRT, [0.50, 0.44, 0.30, 1.0], hash01(i, 5) * 0.6),
                        Surface::Setts => SETTS,
                        Surface::Macadam => mix(MACADAM, COBBLE, hash01(i, 5) * 0.3),
                        Surface::Asphalt => ASPHALT,
                    };
                    let traffic = ov == Overlay::Traffic;
                    let col = if traffic { overlay::heat(overlay::value(w, i, ov).unwrap_or(1.0)) } else { tint(col) };
                    m.flat(x0, z0, x1, z1, 0.004, col);
                    // Along the street: wheel ruts in the dirt, courses of setts.
                    let horizontal = {
                        let mut h = neighbors(i).filter(|&j| w.tiles[j].kind.is_road()).map(|j| dir(i, j).1 == 0.0);
                        let first = h.next();
                        first.unwrap_or(true)
                    };
                    let straight = neighbors(i).filter(|&j| w.tiles[j].kind.is_road()).count() <= 2;
                    if !traffic && straight && kind == Surface::Dirt {
                        for g in [-0.12, 0.12] {
                            if horizontal {
                                m.flat(x0, cz + g - 0.025, x1, cz + g + 0.025, 0.0055, tint(RUT));
                            } else {
                                m.flat(cx + g - 0.025, z0, cx + g + 0.025, z1, 0.0055, tint(RUT));
                            }
                        }
                    }
                    if !traffic && kind == Surface::Setts {
                        for k in 0..6 {
                            let s = 0.08 + 0.17 * k as f32;
                            let c2 = tint(darken(SETTS, 0.82));
                            if horizontal {
                                m.flat(x0 + s, z0 + 0.1, x0 + s + 0.012, z1 - 0.1, 0.0055, c2);
                            } else {
                                m.flat(x0 + 0.1, z0 + s, x1 - 0.1, z0 + s + 0.012, 0.0055, c2);
                            }
                        }
                    }
                    // Sidewalks along edges that don't continue as road:
                    // plank boardwalks on dirt streets, stone kerbs elsewhere.
                    let sw = if t.wide { 0.06 } else { 0.1 };
                    let walk = if kind == Surface::Dirt { BOARDWALK } else { SIDEWALK };
                    for j in neighbors(i) {
                        if w.tiles[j].kind.is_road() || w.tiles[j].kind == Kind::Verge {
                            continue;
                        }
                        let (dx, dz) = dir(i, j);
                        let (a0, a1) = (0.0, 1.0);
                        let (sx0, sz0, sx1, sz1) = match (dx as i32, dz as i32) {
                            (1, _) => (x1 - sw, z0 + a0, x1, z0 + a1),
                            (-1, _) => (x0, z0 + a0, x0 + sw, z0 + a1),
                            (_, 1) => (x0 + a0, z1 - sw, x0 + a1, z1),
                            _ => (x0 + a0, z0, x0 + a1, z0 + sw),
                        };
                        m.block([sx0, 0.0, sz0], [sx1, if kind == Surface::Dirt { 0.01 } else { 0.016 }, sz1], tint(walk));
                    }
                    if t.wide {
                        // Dashed centre line along the street
                        let horizontal = neighbors(i).filter(|&j| w.tiles[j].kind.is_road()).any(|j| dir(i, j).1 == 0.0);
                        for k in 0..2 {
                            let s = 0.12 + 0.5 * k as f32;
                            if horizontal {
                                m.flat(x0 + s, cz - 0.01, x0 + s + 0.25, cz + 0.01, 0.007, [0.95, 0.85, 0.35, 1.0]);
                            } else {
                                m.flat(cx - 0.01, z0 + s, cx + 0.01, z0 + s + 0.25, 0.007, [0.95, 0.85, 0.35, 1.0]);
                            }
                        }
                    }
                    if t.streetcar {
                        let arms: Vec<(f32, f32)> = neighbors(i).filter(|&j| w.tiles[j].streetcar).map(|j| dir(i, j)).collect();
                        streetcar_rails(&mut m, cx, cz, &arms);
                    }
                }
                if t.kind.is_rail() {
                    let arms: Vec<(f32, f32)> = neighbors(i).filter(|&j| w.tiles[j].kind.is_rail()).map(|j| dir(i, j)).collect();
                    rails(&mut m, cx, cz, &arms, t.kind == Kind::Rail);
                }
            }
        }
    }
    // Seabed under the water so the coast has depth
    m.flat(0.0, 0.0, W as f32, H as f32, SEABED_Y, [0.18, 0.25, 0.28, 1.0]);
    m
}

/// Land and sea around the playable map, so the camera never sees past the
/// edge of the world: fields to the north, east and west, the sea to the south.
pub fn surroundings() -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (W as f32, H as f32);
    let far = 260.0;
    let coast = 57.0;
    let field = darken(GRASS, 0.93);
    let sea = darken(WATER, 0.95);
    m.flat(-far, -far, w + far, 0.0, -0.01, field);
    m.flat(-far, 0.0, 0.0, coast, -0.01, field);
    m.flat(w, 0.0, w + far, coast, -0.01, field);
    m.flat(-far, coast, 0.0, h, WATER_Y, sea);
    m.flat(w, coast, w + far, h, WATER_Y, sea);
    m.flat(-far, h, w + far, h + far, WATER_Y, sea);
    m
}
