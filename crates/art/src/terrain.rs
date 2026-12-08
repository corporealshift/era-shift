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

const GRASS: Rgba = with([0.42, 0.58, 0.30, 1.0], mat::GRASS);
const SAND: Rgba = with([0.80, 0.74, 0.55, 1.0], mat::SAND);
const WATER: Rgba = [0.20, 0.42, 0.60, 1.0];
pub(crate) const COBBLE: Rgba = with([0.50, 0.47, 0.43, 1.0], mat::SETTS);
pub(crate) const SETTS: Rgba = with([0.52, 0.36, 0.30, 1.0], mat::SETTS);
pub(crate) const DIRT: Rgba = with([0.56, 0.47, 0.34, 1.0], mat::DIRT);
pub(crate) const RUT: Rgba = with([0.44, 0.36, 0.26, 1.0], mat::DIRT);
pub(crate) const MACADAM: Rgba = with([0.38, 0.37, 0.36, 1.0], mat::MACADAM);
pub(crate) const BOARDWALK: Rgba = with([0.52, 0.42, 0.32, 1.0], mat::PLANKS);
const CLEARED: Rgba = with([0.60, 0.56, 0.40, 1.0], mat::DIRT);

/// What a street is surfaced with: what the player has paved it to
/// (`modern`). Dirt until paved; setts on main streets (trams, shops, the
/// depot) and macadam elsewhere once paved in the rail era; asphalt in the
/// motor age, and on widened roads and raised decks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Dirt,
    Setts,
    Macadam,
    Asphalt,
}

pub fn surface(w: &World, i: usize) -> Surface {
    use era_sim::modern::{ASPHALT, DIRT};
    let t = &w.tiles[i];
    match w.road_surface(i) {
        ASPHALT => return Surface::Asphalt,
        DIRT => return Surface::Dirt,
        _ => {}
    }
    let main = t.streetcar
        || neighbors(i).any(|j| {
            let u = &w.tiles[j];
            matches!(
                u.kind,
                Kind::Depot | Kind::Lot(Zone::Com) | Kind::Service(_) | Kind::Annex(_)
            ) || u.streetcar && u.kind.is_road()
        });
    if main { Surface::Setts } else { Surface::Macadam }
}
pub(crate) const ASPHALT: Rgba = with([0.26, 0.26, 0.28, 1.0], mat::ASPHALT);
pub(crate) const SIDEWALK: Rgba = with([0.70, 0.68, 0.64, 1.0], mat::PAVING);
const BALLAST: Rgba = with([0.46, 0.42, 0.38, 1.0], mat::BALLAST);
const TIE: Rgba = with([0.30, 0.22, 0.16, 1.0], mat::PLANKS);
const STEEL: Rgba = with([0.55, 0.55, 0.58, 1.0], mat::METAL);

/// Unit direction from tile i to neighbour j, as (dx, dz).
fn dir(i: usize, j: usize) -> (f32, f32) {
    let (ix, iy) = ((i % W) as f32, (i / W) as f32);
    let (jx, jy) = ((j % W) as f32, (j / W) as f32);
    (jx - ix, jy - iy)
}

/// A strip from the tile centre to its edge in direction d, half-width w.
fn arm(m: &mut Mesh, cx: f32, cz: f32, d: (f32, f32), w: f32, y: f32, color: Rgba) {
    let (ex, ez) = (cx + d.0 * 0.5, cz + d.1 * 0.5);
    let (x0, x1) = if d.0 != 0.0 {
        (cx.min(ex), cx.max(ex))
    } else {
        (cx - w, cx + w)
    };
    let (z0, z1) = if d.1 != 0.0 {
        (cz.min(ez), cz.max(ez))
    } else {
        (cz - w, cz + w)
    };
    m.flat(x0, z0, x1, z1, y, color);
}

fn rails(m: &mut Mesh, cx: f32, cz: f32, arms: &[(f32, f32)], ties: bool) {
    for &d in arms {
        if ties {
            arm(m, cx, cz, d, 0.17, 0.006, BALLAST);
            for k in 0..4 {
                let s = 0.06 + 0.12 * k as f32;
                let (tx, tz) = (cx + d.0 * s, cz + d.1 * s);
                let (hx, hz) = if d.0 != 0.0 {
                    (0.025, 0.13)
                } else {
                    (0.13, 0.025)
                };
                m.block([tx - hx, 0.006, tz - hz], [tx + hx, 0.018, tz + hz], TIE);
            }
        }
        for g in [-0.065, 0.065] {
            let (ox, oz) = if d.0 != 0.0 { (0.0, g) } else { (g, 0.0) };
            let (ex, ez) = (cx + d.0 * 0.5 + ox, cz + d.1 * 0.5 + oz);
            let (sx, sz) = (cx + ox - d.0 * 0.0, cz + oz);
            let (x0, x1) = if d.0 != 0.0 {
                (sx.min(ex), sx.max(ex))
            } else {
                (sx - 0.009, sx + 0.009)
            };
            let (z0, z1) = if d.1 != 0.0 {
                (sz.min(ez), sz.max(ez))
            } else {
                (sz - 0.009, sz + 0.009)
            };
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
            let (x0, x1) = if d.0 != 0.0 {
                (sx.min(ex), sx.max(ex))
            } else {
                (sx - 0.007, sx + 0.007)
            };
            let (z0, z1) = if d.1 != 0.0 {
                (sz.min(ez), sz.max(ez))
            } else {
                (sz - 0.007, sz + 0.007)
            };
            m.flat(x0, z0, x1, z1, 0.014, [0.2, 0.2, 0.22, 1.0]);
        }
    }
}

fn is_water(w: &World, x: i32, y: i32) -> Option<bool> {
    (x >= 0 && y >= 0 && x < W as i32 && y < H as i32).then(|| {
        let t = &w.tiles[y as usize * W + x as usize];
        t.kind == Kind::Water || t.bridge
    })
}

/// A point of open land whose corner (dx, dz) juts into the water: it is
/// cut back at 45 degrees so the coast isn't a staircase.
pub fn cut_corner(w: &World, i: usize, dx: i32, dz: i32) -> bool {
    if !matches!(w.tiles[i].kind, Kind::Empty | Kind::Verge) {
        return false;
    }
    let (x, y) = ((i % W) as i32, (i / W) as i32);
    is_water(w, x + dx, y) == Some(true)
        && is_water(w, x, y + dz) == Some(true)
        && is_water(w, x + dx, y + dz) == Some(true)
}

/// Tiles the shoreline may pass through: open land and open water.
/// Everything else (roads, lots, levees, bridges) keeps its square edge.
fn soft(t: &era_sim::Tile) -> bool {
    match t.kind {
        Kind::Empty | Kind::Verge => !t.levee,
        Kind::Water => !t.bridge,
        _ => false,
    }
}

fn wet(t: &era_sim::Tile) -> bool {
    t.kind == Kind::Water || t.bridge
}

/// Reach of the blur that smooths the shoreline (tiles).
const SHORE_BLUR: f32 = 1.5;

/// How much water there is around (x, z), 0 land to 1 water: the water
/// tiles blurred, so a straight bank stays on its tile edge while steps
/// and corners round off. Pinned to land wherever a built tile touches.
pub fn shore_field(w: &World, x: f32, z: f32) -> f32 {
    let tile = |tx: i32, tz: i32| &w.tiles[tz.clamp(0, H as i32 - 1) as usize * W + tx.clamp(0, W as i32 - 1) as usize];
    for (ex, ez) in [(-1e-3, -1e-3), (1e-3, -1e-3), (-1e-3, 1e-3), (1e-3, 1e-3)] {
        let t = tile((x + ex).floor() as i32, (z + ez).floor() as i32);
        if !soft(t) && !wet(t) {
            return 0.0;
        }
    }
    let (mut sum, mut wsum) = (0.0, 0.0);
    for tz in (z - SHORE_BLUR).floor() as i32..=(z + SHORE_BLUR).floor() as i32 {
        let kz = (1.0 - ((z - tz as f32 - 0.5).abs() / SHORE_BLUR)).max(0.0);
        for tx in (x - SHORE_BLUR).floor() as i32..=(x + SHORE_BLUR).floor() as i32 {
            let k = kz * (1.0 - ((x - tx as f32 - 0.5).abs() / SHORE_BLUR)).max(0.0);
            if k > 0.0 {
                wsum += k;
                if wet(tile(tx, tz)) {
                    sum += k;
                }
            }
        }
    }
    if wsum > 0.0 { sum / wsum } else { 0.0 }
}

/// Whether the shoreline can run through tile i: it is open land or water
/// with both land and water among the tiles around it.
fn shore_tile(w: &World, i: usize) -> bool {
    if !soft(&w.tiles[i]) {
        return false;
    }
    let (x, y) = ((i % W) as i32, (i / W) as i32);
    let (mut land, mut water) = (false, false);
    for dy in -1..=1 {
        for dx in -1..=1 {
            if let Some(v) = is_water(w, x + dx, y + dy) {
                if v { water = true } else { land = true }
            }
        }
    }
    land && water
}

/// Sub-cells a shore tile is cut into along each side.
const SHORE_CELLS: usize = 5;

/// A shore tile's land, cut along the smoothed shoreline, with a bank
/// down to the seabed and surf along it. The water sheet goes under the
/// whole tile; the land covers it.
fn shore_mesh(m: &mut Mesh, w: &World, i: usize, land: Rgba, sand: Rgba, bank: Rgba, foam_on: bool) {
    let (x0, z0) = ((i % W) as f32, (i / W) as f32);
    let (tx, tz) = (i % W, i / W);
    let hs = [corner_h(w, tx, tz), corner_h(w, tx + 1, tz), corner_h(w, tx + 1, tz + 1), corner_h(w, tx, tz + 1)];
    let height = |x: f32, z: f32| -> f32 {
        let (u, v) = (x - x0, z - z0);
        (hs[0] * (1.0 - u) + hs[1] * u) * (1.0 - v) + (hs[3] * (1.0 - u) + hs[2] * u) * v
    };
    let n = SHORE_CELLS;
    let step = 1.0 / n as f32;
    let mut f = vec![0.0f32; (n + 1) * (n + 1)];
    for b in 0..=n {
        for a in 0..=n {
            f[b * (n + 1) + a] = shore_field(w, x0 + a as f32 * step, z0 + b as f32 * step);
        }
    }
    let below = [x0 + 0.5, -1.0, z0 + 0.5];
    for b in 0..n {
        for a in 0..n {
            let p = |da: usize, db: usize| -> ([f32; 2], f32) {
                ([x0 + (a + da) as f32 * step, z0 + (b + db) as f32 * step], f[(b + db) * (n + 1) + a + da])
            };
            let (p00, p10, p11, p01) = (p(0, 0), p(1, 0), p(1, 1), p(0, 1));
            // Alternate the diagonal so the cuts don't all lean one way.
            let tris = if (a + b) % 2 == 0 { [[p00, p10, p11], [p00, p11, p01]] } else { [[p00, p10, p01], [p10, p11, p01]] };
            for tri in tris {
                let wetv = tri.iter().filter(|q| q.1 >= 0.5).count();
                let to3 = |q: [f32; 2]| -> V3 { [q[0], height(q[0], q[1]), q[1]] };
                if wetv == 0 {
                    m.tri_out(to3(tri[0].0), to3(tri[1].0), to3(tri[2].0), land, below);
                    continue;
                }
                if wetv == 3 {
                    continue;
                }
                // Clip to the dry side, and note where the shoreline crosses.
                let mut poly: Vec<[f32; 2]> = Vec::new();
                let mut cross: Vec<[f32; 2]> = Vec::new();
                for k in 0..3 {
                    let (a_, b_) = (tri[k], tri[(k + 1) % 3]);
                    if a_.1 < 0.5 {
                        poly.push(a_.0);
                    }
                    if (a_.1 < 0.5) != (b_.1 < 0.5) {
                        let t = (0.5 - a_.1) / (b_.1 - a_.1);
                        let c = [a_.0[0] + (b_.0[0] - a_.0[0]) * t, a_.0[1] + (b_.0[1] - a_.0[1]) * t];
                        poly.push(c);
                        cross.push(c);
                    }
                }
                for k in 1..poly.len().saturating_sub(1) {
                    m.tri_out(to3(poly[0]), to3(poly[k]), to3(poly[k + 1]), sand, below);
                }
                if cross.len() == 2 {
                    let (ca, cb) = (to3(cross[0]), to3(cross[1]));
                    // Toward the water: from the dry corners to the wet ones.
                    let mean = |wet_side: bool| -> [f32; 2] {
                        let qs: Vec<[f32; 2]> = tri.iter().filter(|q| (q.1 >= 0.5) == wet_side).map(|q| q.0).collect();
                        let k = qs.len() as f32;
                        [qs.iter().map(|q| q[0]).sum::<f32>() / k, qs.iter().map(|q| q[1]).sum::<f32>() / k]
                    };
                    let (dry, wetc) = (mean(false), mean(true));
                    let (sx, sz) = (cb[0] - ca[0], cb[2] - ca[2]);
                    let len = (sx * sx + sz * sz).sqrt().max(1e-6);
                    let mut nrm = [-sz / len, sx / len];
                    if nrm[0] * (wetc[0] - dry[0]) + nrm[1] * (wetc[1] - dry[1]) < 0.0 {
                        nrm = [-nrm[0], -nrm[1]];
                    }
                    // The bank faces the water: its inside is on the land.
                    let inside = [(ca[0] + cb[0]) * 0.5 - nrm[0], -0.1, (ca[2] + cb[2]) * 0.5 - nrm[1]];
                    m.quad_out(ca, cb, [cb[0], SEABED_Y, cb[2]], [ca[0], SEABED_Y, ca[2]], bank, inside);
                    if foam_on {
                        foam(m, [ca[0], 0.0, ca[2]], [cb[0], 0.0, cb[2]], nrm);
                    }
                }
            }
        }
    }
}

/// Segments in a quarter circle of road or kerb.
const ARC_SEGS: usize = 8;

/// Point at radius r and angle a (0..pi/2) of a quarter circle centred on
/// p, swinging from direction u to direction v.
fn arc_pt(p: [f32; 2], u: [f32; 2], v: [f32; 2], r: f32, a: f32, y: f32) -> V3 {
    let (c, s) = (a.cos(), a.sin());
    [p[0] + r * (u[0] * c + v[0] * s), y, p[1] + r * (u[1] * c + v[1] * s)]
}

/// A flat quarter ring (r0..r1) at height y.
fn arc_band(m: &mut Mesh, p: [f32; 2], u: [f32; 2], v: [f32; 2], r0: f32, r1: f32, y: f32, col: Rgba) {
    for k in 0..ARC_SEGS {
        let (a0, a1) = (k as f32, (k + 1) as f32);
        let (a0, a1) = (a0 * std::f32::consts::FRAC_PI_2 / ARC_SEGS as f32, a1 * std::f32::consts::FRAC_PI_2 / ARC_SEGS as f32);
        let below = [p[0], y - 1.0, p[1]];
        if r0 <= 0.0 {
            m.tri_out([p[0], y, p[1]], arc_pt(p, u, v, r1, a0, y), arc_pt(p, u, v, r1, a1, y), col, below);
        } else {
            m.quad_out(arc_pt(p, u, v, r0, a0, y), arc_pt(p, u, v, r1, a0, y), arc_pt(p, u, v, r1, a1, y), arc_pt(p, u, v, r0, a1, y), col, below);
        }
    }
}

/// A curved kerb face at radius r from y 0 to h, facing toward the centre
/// p (`inward`) or away from it.
fn arc_kerb(m: &mut Mesh, p: [f32; 2], u: [f32; 2], v: [f32; 2], r: f32, h: f32, col: Rgba, inward: bool) {
    for k in 0..ARC_SEGS {
        let a0 = k as f32 * std::f32::consts::FRAC_PI_2 / ARC_SEGS as f32;
        let a1 = (k + 1) as f32 * std::f32::consts::FRAC_PI_2 / ARC_SEGS as f32;
        let mid = (a0 + a1) * 0.5;
        let inside = arc_pt(p, u, v, if inward { r + 0.5 } else { (r - 0.5).max(0.0) }, mid, h * 0.5);
        m.quad_out(arc_pt(p, u, v, r, a0, 0.0), arc_pt(p, u, v, r, a1, 0.0), arc_pt(p, u, v, r, a1, h), arc_pt(p, u, v, r, a0, h), col, inside);
    }
}

/// A road tile that turns a corner: exactly two road neighbours at right
/// angles, sidewalks on the two outer sides. Returns the two arm
/// directions.
fn bend(w: &World, i: usize) -> Option<((f32, f32), (f32, f32))> {
    let t = &w.tiles[i];
    if t.kind != Kind::Road || t.bridge || t.deck.is_some() || t.streetcar {
        return None;
    }
    let arms: Vec<(f32, f32)> = neighbors(i).filter(|&j| w.tiles[j].kind.is_road()).map(|j| dir(i, j)).collect();
    if arms.len() != 2 || arms[0].0 * arms[1].0 + arms[0].1 * arms[1].1 != 0.0 {
        return None;
    }
    // Both outer sides must be on the map and off the road.
    let (x, y) = ((i % W) as i32, (i / W) as i32);
    for d in &arms {
        let (ox, oy) = (x - d.0 as i32, y - d.1 as i32);
        if ox < 0 || oy < 0 || ox >= W as i32 || oy >= H as i32 {
            return None;
        }
        let u = &w.tiles[oy as usize * W + ox as usize];
        if u.kind.is_road() || u.kind == Kind::Verge {
            return None;
        }
    }
    Some((arms[0], arms[1]))
}

const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];

/// Ground height at grid corner (x, z): the lowest of the four tiles that
/// meet there, so developed land, roads and water stay flat and hills only
/// rise on open country.
pub fn corner_h(w: &World, x: usize, z: usize) -> f32 {
    // The average of the tiles meeting there; flat at the water's edge and
    // the map's edge.
    let (mut sum, mut n) = (0.0, 0.0);
    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (tx, tz) = (x as i32 - dx, z as i32 - dz);
        if tx < 0 || tz < 0 || tx >= W as i32 || tz >= H as i32 {
            return 0.0;
        }
        let t = &w.tiles[tz as usize * W + tx as usize];
        if t.kind == Kind::Water || t.bridge {
            return 0.0;
        }
        sum += t.elev;
        n += 1.0;
    }
    sum / n
}

/// Highest and lowest corner of a tile (building pads and foundations).
pub fn tile_corners(w: &World, i: usize) -> (f32, f32) {
    let (x, z) = (i % W, i / W);
    let hs = [
        corner_h(w, x, z),
        corner_h(w, x + 1, z),
        corner_h(w, x, z + 1),
        corner_h(w, x + 1, z + 1),
    ];
    (
        hs.iter().copied().fold(f32::MIN, f32::max),
        hs.iter().copied().fold(f32::MAX, f32::min),
    )
}

/// The tile next to `i` in direction (dx, dz), if on the map.
fn step(i: usize, dx: i32, dz: i32) -> Option<usize> {
    let (nx, nz) = ((i % W) as i32 + dx, (i / W) as i32 + dz);
    (nx >= 0 && nz >= 0 && nx < W as i32 && nz < H as i32).then(|| nz as usize * W + nx as usize)
}

/// Height of deck tile i's edge toward (dx, dz) before any ramp is evened
/// out: halfway to a neighbouring deck, the ground where it lands on a road,
/// its own height where no road goes on.
fn plain_edge(w: &World, i: usize, dx: i32, dz: i32) -> f32 {
    let d = w.tiles[i].deck.unwrap_or(0.0);
    let Some(j) = step(i, dx, dz) else { return d };
    let u = &w.tiles[j];
    if !u.kind.is_road() {
        return d;
    }
    match u.deck {
        Some(dj) => 0.5 * (d + dj),
        None => {
            let (cx, cz) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
            ground_y(w, cx + 0.5 * dx as f32, cz + 0.5 * dz as f32)
        }
    }
}

/// Whether deck tile i's edge toward (dx, dz) comes down onto a road on
/// the ground.
fn lands(w: &World, i: usize, dx: i32, dz: i32) -> bool {
    step(i, dx, dz).is_some_and(|j| w.tiles[j].kind.is_road() && w.tiles[j].deck.is_none())
}

/// Height of deck tile i's edge toward (dx, dz). The deck between a ramp
/// tile (one that lands on the ground) and the next climbs at one even
/// grade over both tiles, so the ramp doesn't rear up in its first tile and
/// level off at once.
fn deck_edge(w: &World, i: usize, dx: i32, dz: i32) -> f32 {
    let Some(j) = step(i, dx, dz).filter(|&j| w.tiles[j].kind.is_road() && w.tiles[j].deck.is_some()) else {
        return plain_edge(w, i, dx, dz);
    };
    let (li, lj) = (lands(w, i, -dx, -dz), lands(w, j, dx, dz));
    match (li, lj) {
        (true, false) => 0.5 * (plain_edge(w, i, -dx, -dz) + plain_edge(w, j, dx, dz)),
        (false, true) => 0.5 * (plain_edge(w, j, dx, dz) + plain_edge(w, i, -dx, -dz)),
        _ => plain_edge(w, i, dx, dz),
    }
}

/// Height of the deck along one axis of tile i at u in -1..1 (edge to
/// edge): a smooth curve through the edge heights, sloped at each edge as
/// the edges either side of it are, so the deck rounds over the top of a
/// ramp and eases onto the road at its foot instead of bending.
fn deck_along(w: &World, i: usize, dx: i32, dz: i32, u: f32) -> f32 {
    let (h0, h1) = (deck_edge(w, i, -dx, -dz), deck_edge(w, i, dx, dz));
    // The edges one tile further out each way (flat where the deck stops).
    let beyond = |sx: i32, sz: i32, near: f32| -> f32 {
        match step(i, sx, sz).filter(|&j| w.tiles[j].kind.is_road() && w.tiles[j].deck.is_some()) {
            Some(j) => deck_edge(w, j, sx, sz),
            None => near,
        }
    };
    let (hm, hp) = (beyond(-dx, -dz, h0), beyond(dx, dz, h1));
    let (m0, m1) = (0.5 * (h1 - hm), 0.5 * (hp - h0));
    let t = 0.5 * (u.clamp(-1.0, 1.0) + 1.0);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * h0 + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * h1 + (t3 - t2) * m1
}

/// Height of a raised road's surface at (x, z) on deck tile i: level with
/// its neighbours' decks at shared edges, meeting the ground where a ramp
/// lands, flat toward sides with no road.
pub fn deck_y(w: &World, i: usize, x: f32, z: f32) -> f32 {
    let d = w.tiles[i].deck.unwrap_or(0.0);
    let (cx, cz) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
    let (u, v) = ((x - cx) * 2.0, (z - cz) * 2.0);
    deck_along(w, i, 1, 0, u) + deck_along(w, i, 0, 1, v) - d
}

/// Height of a raised railway's track at (x, z) on tile i, as `deck_y` for
/// roads: level with the next viaduct tile, down to the ground where the
/// track comes off it.
pub fn rail_y(w: &World, i: usize, x: f32, z: f32) -> f32 {
    let d = w.tiles[i].rail_deck.unwrap_or(0.0);
    let (cx, cz) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
    let edge = |dx: i32, dz: i32| -> f32 {
        let (nx, nz) = ((i % W) as i32 + dx, (i / W) as i32 + dz);
        if nx < 0 || nz < 0 || nx >= W as i32 || nz >= H as i32 {
            return d;
        }
        let u = &w.tiles[nz as usize * W + nx as usize];
        if !u.kind.is_rail() {
            return d;
        }
        match u.rail_deck {
            Some(dj) => 0.5 * (d + dj),
            None => ground_y(w, cx + 0.5 * dx as f32, cz + 0.5 * dz as f32),
        }
    };
    let (u, v) = ((x - cx) * 2.0, (z - cz) * 2.0);
    let hx = if u >= 0.0 { edge(1, 0) } else { edge(-1, 0) };
    let hz = if v >= 0.0 { edge(0, 1) } else { edge(0, -1) };
    d + (hx - d) * u.abs().min(1.0) + (hz - d) * v.abs().min(1.0)
}

/// Height a train runs at: on its viaduct where there is one, else on the
/// ground (never on a road deck over the line).
pub fn rail_surface_y(w: &World, x: f32, z: f32) -> f32 {
    let (tx, tz) = (x.clamp(0.0, W as f32 - 0.001) as usize, z.clamp(0.0, H as f32 - 0.001) as usize);
    let i = tz * W + tx;
    if w.tiles[i].rail_deck.is_some() { rail_y(w, i, x, z) } else { ground_y(w, x, z) }
}

/// A railway viaduct: masonry piers and arches in the rail era, concrete
/// later, under a ballasted deck with parapets.
fn rail_viaduct(m: &mut Mesh, w: &World, i: usize, tint: &dyn Fn(Rgba) -> Rgba) {
    let t = &w.tiles[i];
    let Some(_) = t.rail_deck else { return };
    let (x0, z0) = ((i % W) as f32, (i / W) as f32);
    let (cx, cz) = (x0 + 0.5, z0 + 0.5);
    let base = if t.bridge { SEABED_Y } else { ground_y(w, cx, cz) };
    let along_x = neighbors(i).filter(|&j| w.tiles[j].kind.is_rail()).any(|j| dir(i, j).1 == 0.0);
    let at = |s: f32, o: f32, dy: f32| -> V3 {
        let (x, z) = if along_x { (cx + s, cz + o) } else { (cx + o, cz + s) };
        [x, rail_y(w, i, x, z) + dy, z]
    };
    let stone = tint(match t.deck_style {
        DeckStyle::TIMBER => with([0.60, 0.50, 0.42, 1.0], mat::STONE),
        DeckStyle::IRON => with([0.56, 0.52, 0.47, 1.0], mat::STONE),
        _ => with([0.72, 0.70, 0.66, 1.0], mat::CONCRETE),
    });
    let shade = darken(stone, 0.8);
    // The deck: a slab with parapet walls, in four pieces so it follows a ramp.
    for k in 0..4 {
        let (s0, s1) = (-0.5 + 0.25 * k as f32, -0.25 + 0.25 * k as f32);
        let (a, b, c, d) = (at(s0, -0.22, -0.06), at(s1, -0.22, -0.06), at(s1, 0.22, -0.06), at(s0, 0.22, -0.06));
        m.quad_out(a, b, c, d, shade, add(scale(add(a, c), 0.5), [0.0, 1.0, 0.0]));
        for o in [-0.22f32, 0.22] {
            let (p, q) = (at(s0, o, -0.06), at(s1, o, -0.06));
            let (pt, qt) = (at(s0, o, 0.07), at(s1, o, 0.07));
            m.quad_out(p, q, qt, pt, stone, at(0.5 * (s0 + s1), 0.0, 0.0));
            let (pi, qi) = (at(s0, o * 0.9, 0.0), at(s1, o * 0.9, 0.0));
            let (pit, qit) = (at(s0, o * 0.9, 0.07), at(s1, o * 0.9, 0.07));
            m.quad_out(pi, qi, qit, pit, stone, at(0.5 * (s0 + s1), o * 2.0, 0.03));
        }
    }
    // A pier under the middle (arches read as the gaps between piers).
    let top = at(0.0, 0.0, -0.06)[1];
    if top > base + 0.04 {
        let (a, b) = (at(-0.09, -0.2, 0.0), at(0.09, 0.2, 0.0));
        m.cuboid([a[0].min(b[0]), base, a[2].min(b[2])], [a[0].max(b[0]), top, a[2].max(b[2])], stone, stone);
        // The springing of the arches: a corbel each way along the line.
        for s in [-0.18f32, 0.18] {
            let (a, b) = (at(s - 0.09, -0.2, 0.0), at(s + 0.09, 0.2, 0.0));
            let y0 = (top - 0.12).max(base);
            m.cuboid([a[0].min(b[0]), y0, a[2].min(b[2])], [a[0].max(b[0]), top, a[2].max(b[2])], shade, shade);
        }
    }
}

/// Height a vehicle, lamp or person stands at: a raised deck where there is
/// one, else the ground.
/// A strip of surf along a bank from `a` to `b`, reaching `inward` (a unit
/// direction) into the water, just above the animated sea.
fn foam(m: &mut Mesh, a: V3, b: V3, inward: [f32; 2]) {
    const REACH: f32 = 0.16;
    let y = WATER_Y + 0.02;
    let o = [inward[0] * REACH, inward[1] * REACH];
    let at_bank = with([1.0, 1.0, 1.0, 1.0], mat::FOAM);
    let out = with([0.0, 0.0, 0.0, 1.0], mat::FOAM);
    let base = m.positions.len() as u32;
    for (p, c) in [
        ([a[0], y, a[2]], at_bank),
        ([b[0], y, b[2]], at_bank),
        ([b[0] + o[0], y, b[2] + o[1]], out),
        ([a[0] + o[0], y, a[2] + o[1]], out),
    ] {
        m.positions.push(p);
        m.normals.push([0.0, 1.0, 0.0]);
        m.colors.push(c);
    }
    m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

pub fn surface_y(w: &World, x: f32, z: f32) -> f32 {
    let (tx, tz) = (
        x.clamp(0.0, W as f32 - 0.001) as usize,
        z.clamp(0.0, H as f32 - 0.001) as usize,
    );
    let i = tz * W + tx;
    if w.tiles[i].deck.is_some() && w.tiles[i].kind.is_road() {
        deck_y(w, i, x, z)
    } else {
        ground_y(w, x, z)
    }
}

/// A square-section beam from a to b (for trusses and bracing).
fn beam(m: &mut Mesh, a: V3, b: V3, r: f32, color: Rgba) {
    let d = normalize(sub(b, a));
    let up = if d[1].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let s1 = scale(normalize(cross(d, up)), r);
    let s2 = scale(normalize(cross(d, s1)), r);
    let c = scale(add(a, b), 0.5);
    let corners = [
        add(s1, s2),
        sub(s1, s2),
        scale(add(s1, s2), -1.0),
        sub(s2, s1),
    ];
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        m.quad_out(add(a, p), add(a, q), add(b, q), add(b, p), color, c);
    }
}

/// Piers, bents, trusses, slab and railings under and beside a raised deck.
fn deck_structure(m: &mut Mesh, w: &World, i: usize, tint: &dyn Fn(Rgba) -> Rgba) {
    let t = &w.tiles[i];
    let Some(_) = t.deck else { return };
    let (x0, z0) = ((i % W) as f32, (i / W) as f32);
    let (cx, cz) = (x0 + 0.5, z0 + 0.5);
    let over_water = t.bridge;
    let base = if over_water {
        SEABED_Y
    } else {
        ground_y(w, cx, cz)
    };
    // A ramp tile next to a road on the ground is an approach: an embankment
    // between retaining walls, not a span on piers (so no piers below it).
    let along_x = neighbors(i)
        .filter(|&j| w.tiles[j].kind.is_road())
        .any(|j| dir(i, j).1 == 0.0);
    // (Only a road the deck runs onto counts, not one passing underneath.)
    let approach = !over_water && neighbors(i).any(|j| w.tiles[j].kind.is_road() && w.tiles[j].deck.is_none() && !w.tiles[j].bridge && (dir(i, j).1 == 0.0) == along_x);
    let base = if approach { f32::MAX / 4.0 } else { base };
    // Point on the deck centreline at offset s along the road, o across it.
    let at = |s: f32, o: f32, dy: f32| -> V3 {
        let (x, z) = if along_x {
            (cx + s, cz + o)
        } else {
            (cx + o, cz + s)
        };
        [x, deck_y(w, i, x, z) + dy, z]
    };
    let hc = deck_y(w, i, cx, cz);
    // How far the deck stands above the ground at s along it, 0..1: rails
    // shrink to nothing where a ramp lands on the road.
    let rise = |s: f32| -> f32 {
        if over_water {
            return 1.0;
        }
        let p = at(s, 0.0, 0.0);
        ((p[1] - ground_y(w, p[0], p[2])) / 0.3).clamp(0.0, 1.0)
    };
    let (timber, iron, concrete) = (
        tint(with([0.40, 0.29, 0.19, 1.0], mat::PLANKS)),
        tint([0.30, 0.20, 0.17, 1.0]),
        tint(with([0.72, 0.70, 0.66, 1.0], mat::CONCRETE)),
    );
    // Slab: the underside of the deck, and its edges.
    let slab = match t.deck_style {
        DeckStyle::TIMBER => darken(timber, 0.85),
        DeckStyle::IRON => darken(iron, 0.9),
        _ => concrete,
    };
    for k in 0..4 {
        let (s0, s1) = (-0.5 + 0.25 * k as f32, -0.25 + 0.25 * k as f32);
        let (a, b, c, d) = (
            at(s0, -0.46, -0.07),
            at(s1, -0.46, -0.07),
            at(s1, 0.46, -0.07),
            at(s0, 0.46, -0.07),
        );
        m.quad_out(
            a,
            b,
            c,
            d,
            slab,
            add(scale(add(a, c), 0.5), [0.0, 1.0, 0.0]),
        );
        for o in [-0.46f32, 0.46] {
            let (p, q) = (at(s0, o, -0.07), at(s1, o, -0.07));
            let (pt, qt) = (at(s0, o, 0.0), at(s1, o, 0.0));
            m.quad_out(p, q, qt, pt, slab, at(0.5 * (s0 + s1), 0.0, -0.03));
        }
    }
    if over_water {
        m.flat(x0, z0, x0 + 1.0, z0 + 1.0, WATER_Y, tint(WATER));
    }
    if approach {
        let wall = match t.deck_style {
            DeckStyle::CONCRETE => concrete,
            _ => tint(with([0.60, 0.56, 0.50, 1.0], mat::STONE)),
        };
        for k in 0..4 {
            let (s0, s1) = (-0.5 + 0.25 * k as f32, -0.25 + 0.25 * k as f32);
            for o in [-0.46f32, 0.46] {
                let (p, q) = (at(s0, o, -0.07), at(s1, o, -0.07));
                let g = |v: V3| [v[0], ground_y(w, v[0], v[2]) - 0.02, v[2]];
                m.quad_out(g(p), g(q), q, p, wall, at(0.5 * (s0 + s1), 0.0, -0.1));
            }
        }
    }
    match t.deck_style {
        DeckStyle::TIMBER => {
            // Trestle bents: posts, a cap, X-bracing every so often.
            for s in [-0.25f32, 0.25] {
                let top = at(s, 0.0, -0.07)[1];
                if top - base < 0.05 {
                    continue;
                }
                for o in [-0.32f32, -0.1, 0.1, 0.32] {
                    let p = at(s, o, 0.0);
                    let spread = if o.abs() > 0.3 {
                        o.signum() * 0.06 * (top - base)
                    } else {
                        0.0
                    };
                    beam(
                        m,
                        [
                            p[0] + if along_x { 0.0 } else { spread },
                            base,
                            p[2] + if along_x { spread } else { 0.0 },
                        ],
                        [p[0], top, p[2]],
                        0.018,
                        timber,
                    );
                }
                let (l, r) = (at(s, -0.38, -0.07), at(s, 0.38, -0.07));
                beam(m, l, r, 0.02, timber);
                let mut y = base;
                while y + 0.2 < top {
                    let (a, b) = (at(s, -0.32, 0.0), at(s, 0.32, 0.0));
                    beam(
                        m,
                        [a[0], y, a[2]],
                        [b[0], (y + 0.3).min(top), b[2]],
                        0.01,
                        timber,
                    );
                    beam(
                        m,
                        [b[0], y, b[2]],
                        [a[0], (y + 0.3).min(top), a[2]],
                        0.01,
                        timber,
                    );
                    y += 0.3;
                }
            }
            // Plain timber guard rails.
            for o in [-0.45f32, 0.45] {
                beam(m, at(-0.5, o, 0.08 * rise(-0.5)), at(0.5, o, 0.08 * rise(0.5)), 0.01, timber);
                for s in [-0.4f32, 0.0, 0.4] {
                    if rise(s) > 0.2 {
                        beam(m, at(s, o, 0.0), at(s, o, 0.08 * rise(s)), 0.008, timber);
                    }
                }
            }
        }
        DeckStyle::IRON => {
            // A masonry pier under the middle, a Pratt truss along each side.
            let top = hc - 0.07;
            if top > base + 0.02 {
                let stone = tint(with([0.62, 0.58, 0.52, 1.0], mat::STONE));
                let (a, b) = (at(-0.07, -0.4, 0.0), at(0.07, 0.4, 0.0));
                m.cuboid(
                    [a[0].min(b[0]), base, a[2].min(b[2])],
                    [a[0].max(b[0]), top, a[2].max(b[2])],
                    stone,
                    stone,
                );
            }
            // Full-height panels where the deck stands high; where it comes
            // down to the road the truss ends in an inclined end post onto
            // the bottom chord, as a real one does at its bearing.
            let full = |s: f32| rise(s) > 0.8;
            const TH: f32 = 0.24;
            for o in [-0.45f32, 0.45] {
                beam(m, at(-0.5, o, 0.0), at(0.5, o, 0.0), 0.012, iron);
                for k in 0..=4 {
                    let s = -0.5 + 0.25 * k as f32;
                    if full(s) {
                        beam(m, at(s, o, 0.0), at(s, o, TH), 0.009, iron);
                    }
                    if k == 4 {
                        continue;
                    }
                    let s2 = s + 0.25;
                    match (full(s), full(s2)) {
                        (true, true) => {
                            beam(m, at(s, o, TH), at(s2, o, TH), 0.014, iron);
                            let (lo, hi) = if s < 0.0 { (at(s2, o, 0.0), at(s, o, TH)) } else { (at(s, o, 0.0), at(s2, o, TH)) };
                            beam(m, lo, hi, 0.007, iron);
                        }
                        (true, false) => beam(m, at(s, o, TH), at(s2, o, 0.0), 0.014, iron),
                        (false, true) => beam(m, at(s, o, 0.0), at(s2, o, TH), 0.014, iron),
                        _ => {}
                    }
                }
            }
            // Portal braces overhead.
            if rise(0.0) > 0.95 {
                beam(m, at(0.0, -0.45, 0.24), at(0.0, 0.45, 0.24), 0.01, iron);
            }
        }
        _ => {
            // Reinforced concrete: a round column with a hammerhead cap, and
            // solid parapets with lamp standards.
            let top = hc - 0.07;
            if top > base + 0.02 {
                m.cylinder(cx, cz, base, top - 0.05, 0.09, 12, concrete, concrete);
                let (a, b) = (at(-0.1, -0.42, -0.12), at(0.1, 0.42, -0.07));
                m.cuboid(
                    [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
                    [a[0].max(b[0]), top, a[2].max(b[2])],
                    concrete,
                    concrete,
                );
            }
            for o in [-0.46f32, 0.46] {
                for k in 0..4 {
                    let (s0, s1) = (-0.5 + 0.25 * k as f32, -0.25 + 0.25 * k as f32);
                    let (p, q) = (at(s0, o, 0.0), at(s1, o, 0.0));
                    let (h0, h1) = (0.07 * rise(s0).max(0.15), 0.07 * rise(s1).max(0.15));
                    let (pt, qt) = (at(s0, o, h0), at(s1, o, h1));
                    m.quad_out(p, q, qt, pt, concrete, at(0.5 * (s0 + s1), 0.0, 0.03));
                    m.quad_out(
                        pt,
                        qt,
                        at(s1, o * 0.95, h1),
                        at(s0, o * 0.95, h0),
                        concrete,
                        at(0.5 * (s0 + s1), o, -0.5),
                    );
                }
            }
        }
    }
    // An expressway: a concrete median barrier, lane dashes on both
    // carriageways, and a green sign where cars get on and off.
    if t.freeway > 0 {
        let barrier = tint(with([0.80, 0.79, 0.75, 1.0], mat::CONCRETE));
        beam(m, at(-0.5, 0.0, 0.025), at(0.5, 0.0, 0.025), 0.02, barrier);
        let paint = tint([0.92, 0.92, 0.88, 1.0]);
        for o in [-0.23f32, 0.23] {
            for s in [-0.32f32, 0.18] {
                beam(m, at(s, o, 0.004), at(s + 0.14, o, 0.004), 0.006, paint);
            }
        }
        if t.freeway == era_sim::traffic::FW_RAMP {
            let green = tint([0.10, 0.42, 0.26, 1.0]);
            for o in [-0.44f32, 0.44] {
                beam(m, at(0.0, o, 0.0), at(0.0, o, 0.3), 0.01, iron);
            }
            beam(m, at(0.0, -0.44, 0.3), at(0.0, 0.44, 0.3), 0.012, iron);
            let (a, b) = (at(0.02, -0.3, 0.24), at(0.02, 0.3, 0.36));
            m.block([a[0].min(b[0]) - 0.005, a[1], a[2].min(b[2]) - 0.005], [a[0].max(b[0]) + 0.005, b[1], a[2].max(b[2]) + 0.005], green);
        }
    }
}

/// Ground height under any point (bilinear across its tile).
pub fn ground_y(w: &World, x: f32, z: f32) -> f32 {
    let (x, z) = (
        x.clamp(0.0, W as f32 - 0.001),
        z.clamp(0.0, H as f32 - 0.001),
    );
    let (tx, tz) = (x.floor() as usize, z.floor() as usize);
    let (u, v) = (x - tx as f32, z - tz as f32);
    let h00 = corner_h(w, tx, tz);
    let h10 = corner_h(w, tx + 1, tz);
    let h01 = corner_h(w, tx, tz + 1);
    let h11 = corner_h(w, tx + 1, tz + 1);
    (h00 * (1.0 - u) + h10 * u) * (1.0 - v) + (h01 * (1.0 - u) + h11 * u) * v
}

pub fn grass_color(i: usize) -> Rgba {
    let n = hash01(i, 1);
    // A touch of per-tile variety; the surface shader does the rest.
    mix(GRASS, [0.50, 0.62, 0.32, 1.0], n * 0.15)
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
        let base = if near_water(i) {
            mix(grass_color(i), SAND, 0.75)
        } else {
            grass_color(i)
        };
        let v0 = m.positions.len();
        let i0 = m.indices.len();
        let mut road_range: Option<(usize, usize)> = None;
        let mut rail_range: Option<(usize, usize)> = None;
        if t.deck.is_some() && !t.bridge {
            // Ground under a viaduct or overpass, worn and in its shade.
            m.flat(
                x0,
                z0,
                x1,
                z1,
                0.0,
                tint(darken(mix(base, [0.45, 0.42, 0.34, 1.0], 0.3), 0.85)),
            );
        }
        match t.kind {
            Kind::Water => {
                let shade = 0.92 + 0.08 * hash01(i, 2);
                // Sewage clouds the water below an outfall.
                let foul = if w.bodies.1.is_empty() { 0.0 } else { (w.sewage_at(i) / sewers::SEWAGE_FOUL).min(1.0) };
                m.flat(x0, z0, x1, z1, WATER_Y, tint(darken(WATER, shade)));
                // Sewage clouds the water below an outfall: a scum on the
                // surface, thinning downstream.
                if foul > 0.06 {
                    let murk = mix([0.30, 0.42, 0.44, 1.0], [0.40, 0.34, 0.18, 1.0], foul.sqrt());
                    m.flat(x0, z0, x1, z1, WATER_Y + 0.03, tint(murk));
                }
                if shore_tile(w, i) {
                    let land = tint(base);
                    shore_mesh(&mut m, w, i, land, tint(mix(base, SAND, 0.5)), tint([0.55, 0.48, 0.36, 1.0]), ov == Overlay::None);
                }
            }
            Kind::Empty | Kind::Verge if shore_tile(w, i) => {
                let col = tint(if t.kind == Kind::Verge { mix(base, [0.55, 0.65, 0.40, 1.0], 0.4) } else { base });
                // The water sheet under the tile; the land covers most of it.
                m.flat(x0, z0, x1, z1, WATER_Y, tint(darken(WATER, 0.92 + 0.08 * hash01(i, 2))));
                shore_mesh(&mut m, w, i, col, tint(mix(base, SAND, 0.5)), tint([0.55, 0.48, 0.36, 1.0]), ov == Overlay::None);
            }
            Kind::Empty | Kind::Verge => {
                let col = tint(if t.kind == Kind::Verge {
                    mix(base, [0.55, 0.65, 0.40, 1.0], 0.4)
                } else {
                    base
                });
                let cuts: Vec<(i32, i32)> = CORNERS
                    .iter()
                    .copied()
                    .filter(|&(dx, dz)| cut_corner(w, i, dx, dz))
                    .collect();
                let (tx, tz) = (i % W, i / W);
                let hs = [
                    corner_h(w, tx, tz),
                    corner_h(w, tx + 1, tz),
                    corner_h(w, tx + 1, tz + 1),
                    corner_h(w, tx, tz + 1),
                ];
                if cuts.is_empty() && hs.iter().any(|&h| h > 0.0) {
                    // Hillside: split into four triangles round a raised centre,
                    // greener on the slopes, rocky toward the tops.
                    let hc = 0.25 * hs.iter().sum::<f32>();
                    let hill = |h: f32| -> Rgba {
                        let c = mix(col, tint([0.42, 0.54, 0.30, 1.0]), (h * 0.35).min(0.6));
                        mix(
                            c,
                            tint([0.55, 0.52, 0.45, 1.0]),
                            ((h - 1.5) * 0.8).clamp(0.0, 0.7),
                        )
                    };
                    let p = [
                        [x0, hs[0], z0],
                        [x1, hs[1], z0],
                        [x1, hs[2], z1],
                        [x0, hs[3], z1],
                    ];
                    let centre = [cx, hc, cz];
                    for k in 0..4 {
                        let (a, b) = (p[k], p[(k + 1) % 4]);
                        let col = hill((a[1] + b[1] + hc) / 3.0 + 0.15 * hash01(i, 70 + k as u32));
                        m.tri_out(a, b, centre, col, [cx, hc - 5.0, cz]);
                    }
                } else if cuts.is_empty() {
                    m.flat(x0, z0, x1, z1, 0.0, col);
                } else {
                    // Fan from the centre around the outline, corners cut where needed.
                    let mut ring: Vec<V3> = Vec::new();
                    for (dx, dz) in CORNERS {
                        let corner = [cx + dx as f32 * 0.5, 0.0, cz + dz as f32 * 0.5];
                        if cuts.contains(&(dx, dz)) {
                            // Entering along one edge, leaving along the other (clockwise order).
                            let a = [cx + dx as f32 * 0.5, 0.0, cz];
                            let b = [cx, 0.0, cz + dz as f32 * 0.5];
                            let (first, second) = if (dx == dz) == (dx < 0) {
                                (a, b)
                            } else {
                                (b, a)
                            };
                            let _ = corner;
                            ring.push(first);
                            ring.push(second);
                            // Beach sloping down from the cut into the water.
                            let out = [dx as f32 * 0.12, 0.0, dz as f32 * 0.12];
                            let (fa, fb) = (add(first, out), add(second, out));
                            let sand = tint(mix(base, SAND, 0.4));
                            m.quad_out(
                                first,
                                second,
                                [fb[0], SEABED_Y, fb[2]],
                                [fa[0], SEABED_Y, fa[2]],
                                sand,
                                [cx, -1.0, cz],
                            );
                            // Surf where the beach slope meets the water.
                            if ov == Overlay::None {
                                let wl = -(WATER_Y + 0.015) / -SEABED_Y;
                                let k = std::f32::consts::FRAC_1_SQRT_2;
                                let (wa, wb) = (add(first, scale(out, wl)), add(second, scale(out, wl)));
                                foam(&mut m, wa, wb, [dx as f32 * k, dz as f32 * k]);
                            }
                        } else {
                            ring.push(corner);
                        }
                    }
                    let c = [cx, 0.0, cz];
                    ring.sort_by(|p, q| {
                        (p[2] - cz)
                            .atan2(p[0] - cx)
                            .total_cmp(&(q[2] - cz).atan2(q[0] - cx))
                    });
                    for k in 0..ring.len() {
                        let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                        m.tri_out(c, p, q, col, [cx, -1.0, cz]);
                    }
                }
            }
            Kind::Lot(_) if crate::scene::odd_parcel(w, i).is_some() => {
                // Drawn on its lot's outline (`roadmesh::lots`).
                m.flat(x0, z0, x1, z1, 0.0, tint(base));
            }
            Kind::Lot(z) => {
                m.flat(x0, z0, x1, z1, 0.0, tint(base));
                if !w.built(i) && t.burn == 0 {
                    // An empty lot: meadow, a trodden patch, the surveyor's
                    // line in the zone's colour and a stake at each corner.
                    let zc = match z {
                        Zone::Res => [0.45, 0.78, 0.35, 1.0],
                        Zone::Ind => [0.90, 0.72, 0.25, 1.0],
                        Zone::Com => [0.40, 0.62, 0.95, 1.0],
                        Zone::Farm => [0.86, 0.66, 0.28, 1.0],
                    };
                    let (a, b) = (0.12 + 0.1 * hash01(i, 11), 0.12 + 0.1 * hash01(i, 12));
                    m.flat(x0 + a, z0 + b, x0 + a + 0.45, z0 + b + 0.4, 0.001, tint(mix(base, CLEARED, 0.35)));
                    let (e, y) = (0.06, 0.003);
                    let zc = mix(base, zc, 0.55);
                    for (ax, az, bx, bz) in [(x0 + e, z0 + e, x1 - e, z0 + e + 0.012), (x0 + e, z1 - e - 0.012, x1 - e, z1 - e), (x0 + e, z0 + e, x0 + e + 0.012, z1 - e), (x1 - e - 0.012, z0 + e, x1 - e, z1 - e)] {
                        m.flat(ax, az, bx, bz, y, tint(zc));
                    }
                    for (sx, sz) in [(x0 + e, z0 + e), (x1 - e, z0 + e), (x0 + e, z1 - e), (x1 - e, z1 - e)] {
                        m.cuboid([sx - 0.007, 0.0, sz - 0.007], [sx + 0.007, 0.045, sz + 0.007], tint(with([0.62, 0.50, 0.34, 1.0], mat::PLANKS)), tint(zc));
                    }
                } else {
                    let pad = match (z, w.building_at(i)) {
                        (_, None) => with([0.14, 0.12, 0.10, 1.0], mat::DIRT),
                        (Zone::Res, _) => mix(base, [0.36, 0.60, 0.28, 1.0], 0.4),
                        (Zone::Ind, _) => with([0.52, 0.48, 0.42, 1.0], mat::MACADAM),
                        (Zone::Com, _) => with([0.66, 0.64, 0.60, 1.0], mat::PAVING),
                        (Zone::Farm, _) => {
                            use era_sim::farms::{Crop, crop_of};
                            match crop_of(i) {
                                Crop::Wheat => with([0.50, 0.42, 0.28, 1.0], mat::CROP_GRAIN),
                                Crop::Corn => with([0.46, 0.38, 0.26, 1.0], mat::CROP_ROW),
                                Crop::Pasture => mix(base, [0.30, 0.55, 0.22, 1.0], 0.35),
                                Crop::Orchard => mix(base, [0.42, 0.62, 0.30, 1.0], 0.3),
                                Crop::Farmstead => mix(base, with([0.52, 0.44, 0.32, 1.0], mat::DIRT), 0.5),
                            }
                        }
                    };
                    // Fields run right to the fence line; other lots keep a margin.
                    let e = if z == Zone::Farm { 0.015 } else { 0.04 };
                    m.flat(x0 + e, z0 + e, x1 - e, z1 - e, 0.002, tint(pad));
                }
            }
            Kind::Parking => {
                m.flat(x0, z0, x1, z1, 0.004, tint(with([0.36, 0.36, 0.38, 1.0], mat::ASPHALT)));
                for k in 0..5 {
                    let x = x0 + 0.1 + 0.2 * k as f32;
                    m.flat(
                        x - 0.006,
                        z0 + 0.08,
                        x + 0.006,
                        z0 + 0.38,
                        0.006,
                        [0.9, 0.9, 0.88, 1.0],
                    );
                    m.flat(
                        x - 0.006,
                        z1 - 0.38,
                        x + 0.006,
                        z1 - 0.08,
                        0.006,
                        [0.9, 0.9, 0.88, 1.0],
                    );
                }
            }
            Kind::Service(_) | Kind::Annex(_) => {
                m.flat(x0, z0, x1, z1, 0.0, tint(base));
                // One pad across a whole footprint: no margin where it
                // runs on into the next tile of the same building.
                let a = w.anchor(i);
                let (x, z) = (i % W, i / W);
                let same = |dx: i32, dz: i32| {
                    let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                    nx >= 0 && nz >= 0 && (nx as usize) < W && (nz as usize) < H && {
                        let j = idx(nx as usize, nz as usize);
                        matches!(w.tiles[j].kind, Kind::Service(_) | Kind::Annex(_)) && w.anchor(j) == a
                    }
                };
                let e = |s: bool| if s { 0.0 } else { 0.03 };
                m.flat(
                    x0 + e(same(-1, 0)),
                    z0 + e(same(0, -1)),
                    x1 - e(same(1, 0)),
                    z1 - e(same(0, 1)),
                    0.002,
                    tint([0.66, 0.64, 0.60, 1.0]),
                );
            }
            Kind::Road | Kind::Crossing | Kind::Depot | Kind::Rail => {
                let road_like = t.kind.is_road() && t.kind != Kind::Depot;
                if t.bridge && t.deck.is_none() && t.kind != Kind::Rail {
                    // Water below, piers, a deck with sides; railings where the deck meets water.
                    let era2 = w.era2();
                    let (struct_col, rail_col) = if era2 {
                        ([0.62, 0.60, 0.56, 1.0], [0.70, 0.68, 0.64, 1.0])
                    } else {
                        ([0.36, 0.26, 0.18, 1.0], [0.30, 0.22, 0.15, 1.0])
                    };
                    m.flat(x0, z0, x1, z1, WATER_Y, tint(WATER));
                    let horizontal = neighbors(i)
                        .filter(|&j| w.tiles[j].kind.is_road())
                        .any(|j| dir(i, j).1 == 0.0);
                    for k in [-0.3f32, 0.3] {
                        let (px, pz) = if horizontal {
                            (cx, cz + k)
                        } else {
                            (cx + k, cz)
                        };
                        m.cylinder(
                            px,
                            pz,
                            SEABED_Y,
                            -0.05,
                            0.05,
                            8,
                            tint(struct_col),
                            tint(struct_col),
                        );
                    }
                    m.cuboid(
                        [x0, -0.06, z0],
                        [x1, 0.0, z1],
                        tint(darken(struct_col, 0.85)),
                        tint(struct_col),
                    );
                    for j in neighbors(i) {
                        let u = &w.tiles[j];
                        if u.kind.is_road() {
                            continue;
                        }
                        let (dx, dz) = dir(i, j);
                        let (rx0, rz0, rx1, rz1) = match (dx as i32, dz as i32) {
                            (1, _) => (x1 - 0.03, z0, x1, z1),
                            (-1, _) => (x0, z0, x0 + 0.03, z1),
                            (_, 1) => (x0, z1 - 0.03, x1, z1),
                            _ => (x0, z0, x1, z0 + 0.03),
                        };
                        m.block([rx0, 0.0, rz0], [rx1, 0.07, rz1], tint(rail_col));
                    }
                }
                if t.kind == Kind::Rail && t.bridge {
                    // A railway bridge: water below the viaduct.
                    m.flat(x0, z0, x1, z1, WATER_Y, tint(WATER));
                } else if t.kind == Kind::Rail || t.kind == Kind::Depot {
                    m.flat(
                        x0,
                        z0,
                        x1,
                        z1,
                        0.0,
                        tint(if t.kind == Kind::Depot {
                            [0.62, 0.60, 0.56, 1.0]
                        } else {
                            base
                        }),
                    );
                }
                let rv0 = m.positions.len();
                // Ground roads the graph draws (see `roadmesh`): bare
                // ground under them here.
                let graph = road_like && w.road_cover.get(i).copied().unwrap_or(false) && era_sim::roads::graph_tile(t);
                if graph && !t.bridge {
                    m.flat(x0, z0, x1, z1, 0.0, tint(base));
                }
                if road_like && !graph {
                    let kind = surface(w, i);
                    let col = match kind {
                        Surface::Dirt if t.bridge => [0.46, 0.36, 0.26, 1.0], // timber deck
                        Surface::Dirt => mix(DIRT, [0.50, 0.44, 0.30, 1.0], hash01(i, 5) * 0.6),
                        Surface::Setts => SETTS,
                        Surface::Macadam => mix(MACADAM, COBBLE, hash01(i, 5) * 0.3),
                        Surface::Asphalt => ASPHALT,
                    };
                    let traffic = ov == Overlay::Traffic;
                    let col = if traffic {
                        overlay::heat(overlay::value(w, i, ov).unwrap_or(1.0))
                    } else {
                        tint(col)
                    };
                    let sw = if t.wide { 0.06 } else { 0.1 };
                    let walk = if kind == Surface::Dirt { BOARDWALK } else { SIDEWALK };
                    let kh = if kind == Surface::Dirt { 0.01 } else { 0.016 };
                    let turn = if traffic { None } else { bend(w, i) };
                    if let Some((d1, d2)) = turn {
                        // A rounded bend: the road a quarter circle about the
                        // inner corner, the outer sidewalk curving round it,
                        // open ground left in the outer corner.
                        let p = [cx + 0.5 * (d1.0 + d2.0), cz + 0.5 * (d1.1 + d2.1)];
                        let (u, v) = ([-d1.0, -d1.1], [-d2.0, -d2.1]);
                        m.flat(x0, z0, x1, z1, 0.0, tint(base));
                        arc_band(&mut m, p, u, v, 0.0, 1.0 - sw, 0.004, col);
                        arc_band(&mut m, p, u, v, 1.0 - sw, 1.0, kh, tint(walk));
                        arc_kerb(&mut m, p, u, v, 1.0 - sw, kh, tint(walk), true);
                        arc_kerb(&mut m, p, u, v, 1.0, kh, tint(walk), false);
                        if kind == Surface::Dirt && !t.bridge {
                            for r in [0.38, 0.62] {
                                arc_band(&mut m, p, u, v, r - 0.025, r + 0.025, 0.0055, tint(RUT));
                            }
                        }
                        if t.wide {
                            // Dashed centre line round the bend.
                            for k in [1usize, 4, 7] {
                                let (a0, a1) = (k as f32 * 0.157, (k as f32 + 1.6) * 0.157);
                                let y = 0.007;
                                let (q0, q1, q2, q3) = (arc_pt(p, u, v, 0.49, a0, y), arc_pt(p, u, v, 0.51, a0, y), arc_pt(p, u, v, 0.51, a1, y), arc_pt(p, u, v, 0.49, a1, y));
                                m.quad_out(q0, q1, q2, q3, [0.95, 0.85, 0.35, 1.0], [p[0], -1.0, p[1]]);
                            }
                        }
                    } else {
                        m.flat(x0, z0, x1, z1, 0.004, col);
                    }
                    // Kerbs rounded where two sidewalks meet at an inside
                    // corner (a junction or the inside of a bend).
                    if !traffic && !t.bridge && t.deck.is_none() {
                        let (tx, ty) = ((i % W) as i32, (i / W) as i32);
                        let road_at = |dx: i32, dy: i32| -> Option<bool> {
                            let (nx, ny) = (tx + dx, ty + dy);
                            (nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32).then(|| {
                                let u = &w.tiles[ny as usize * W + nx as usize];
                                u.kind.is_road() || u.kind == Kind::Verge
                            })
                        };
                        for (sx, sz) in CORNERS {
                            if road_at(sx, 0) == Some(true) && road_at(0, sz) == Some(true) && road_at(sx, sz) == Some(false) {
                                let p = [cx + 0.5 * sx as f32, cz + 0.5 * sz as f32];
                                let (u, v) = ([-(sx as f32), 0.0], [0.0, -(sz as f32)]);
                                arc_band(&mut m, p, u, v, 0.0, sw, kh, tint(walk));
                                arc_kerb(&mut m, p, u, v, sw, kh, tint(walk), true);
                            }
                        }
                    }
                    // A manhole cover over the sewer.
                    if t.sewer {
                        let iron = tint([0.20, 0.20, 0.21, 1.0]);
                        m.flat(cx + 0.14, cz + 0.14, cx + 0.26, cz + 0.26, 0.0068, iron);
                    }
                    // Along the street: wheel ruts in the dirt, courses of setts.
                    let horizontal = {
                        let mut h = neighbors(i)
                            .filter(|&j| w.tiles[j].kind.is_road())
                            .map(|j| dir(i, j).1 == 0.0);
                        let first = h.next();
                        first.unwrap_or(true)
                    };
                    let straight = neighbors(i).filter(|&j| w.tiles[j].kind.is_road()).count() <= 2;
                    if !traffic && straight && turn.is_none() && kind == Surface::Dirt && !t.bridge {
                        for g in [-0.12, 0.12] {
                            if horizontal {
                                m.flat(x0, cz + g - 0.025, x1, cz + g + 0.025, 0.0055, tint(RUT));
                            } else {
                                m.flat(cx + g - 0.025, z0, cx + g + 0.025, z1, 0.0055, tint(RUT));
                            }
                        }
                    }
                    if !traffic && turn.is_none() && kind == Surface::Setts {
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
                    // plank boardwalks on dirt streets, stone kerbs elsewhere
                    // (a bend has its own, round the curve).
                    for j in neighbors(i).filter(|_| turn.is_none()) {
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
                        m.block(
                            [sx0, 0.0, sz0],
                            [sx1, if kind == Surface::Dirt { 0.01 } else { 0.016 }, sz1],
                            tint(walk),
                        );
                    }
                    if t.wide && turn.is_none() {
                        // Dashed centre line along the street
                        let horizontal = neighbors(i)
                            .filter(|&j| w.tiles[j].kind.is_road())
                            .any(|j| dir(i, j).1 == 0.0);
                        for k in 0..2 {
                            let s = 0.12 + 0.5 * k as f32;
                            if horizontal {
                                m.flat(
                                    x0 + s,
                                    cz - 0.01,
                                    x0 + s + 0.25,
                                    cz + 0.01,
                                    0.007,
                                    [0.95, 0.85, 0.35, 1.0],
                                );
                            } else {
                                m.flat(
                                    cx - 0.01,
                                    z0 + s,
                                    cx + 0.01,
                                    z0 + s + 0.25,
                                    0.007,
                                    [0.95, 0.85, 0.35, 1.0],
                                );
                            }
                        }
                    }
                    if t.streetcar {
                        let arms: Vec<(f32, f32)> = neighbors(i)
                            .filter(|&j| w.tiles[j].streetcar)
                            .map(|j| dir(i, j))
                            .collect();
                        streetcar_rails(&mut m, cx, cz, &arms);
                    }
                }
                road_range = Some((rv0, m.positions.len()));
                if t.kind.is_rail() {
                    let arms: Vec<(f32, f32)> = neighbors(i)
                        .filter(|&j| w.tiles[j].kind.is_rail())
                        .map(|j| dir(i, j))
                        .collect();
                    let rv = m.positions.len();
                    rails(&mut m, cx, cz, &arms, t.kind == Kind::Rail || t.rail_deck.is_some());
                    rail_range = Some((rv, m.positions.len()));
                }
            }
        }
        // A levee: a grassy bank with a path along its crown, joined to
        // the levee tiles beside it.
        if t.levee {
            let lv0 = m.positions.len();
            let li0 = m.indices.len();
            let hgt = 0.16;
            let r = 0.16;
            let grass = tint(darken(mix(base, [0.40, 0.55, 0.28, 1.0], 0.5), 0.95));
            let path = tint(with([0.55, 0.48, 0.36, 1.0], mat::DIRT));
            let arms: Vec<(f32, f32)> = neighbors(i).filter(|&j| w.tiles[j].levee).map(|j| dir(i, j)).collect();
            let crown = |ax: f32, az: f32| -> (f32, f32, f32, f32) {
                // Crown rectangle from the centre out along (ax, az).
                if ax != 0.0 {
                    let (a, b) = if ax > 0.0 { (cx, x1) } else { (x0, cx) };
                    (a, cz - r, b, cz + r)
                } else {
                    let (a, b) = if az > 0.0 { (cz, z1) } else { (z0, cz) };
                    (cx - r, a, cx + r, b)
                }
            };
            let mut crowns = vec![(cx - r, cz - r, cx + r, cz + r)];
            for &(ax, az) in &arms {
                crowns.push(crown(ax, az));
            }
            for &(a, b, c, d) in &crowns {
                m.flat(a, b, c, d, hgt, grass);
                // Slopes down each side of the crown to the ground.
                let k = 0.22;
                m.quad_out([a, hgt, b], [c, hgt, b], [c + 0.0, 0.0, b - k], [a, 0.0, b - k], grass, [0.5 * (a + c), -1.0, 0.5 * (b + d)]);
                m.quad_out([a, hgt, d], [c, hgt, d], [c, 0.0, d + k], [a, 0.0, d + k], grass, [0.5 * (a + c), -1.0, 0.5 * (b + d)]);
                m.quad_out([a, hgt, b], [a, hgt, d], [a - k, 0.0, d], [a - k, 0.0, b], grass, [0.5 * (a + c), -1.0, 0.5 * (b + d)]);
                m.quad_out([c, hgt, b], [c, hgt, d], [c + k, 0.0, d], [c + k, 0.0, b], grass, [0.5 * (a + c), -1.0, 0.5 * (b + d)]);
                let p = 0.05;
                m.flat(a.max(cx - p).min(c), b.max(cz - p).min(d), c.min(cx + p).max(a), d.min(cz + p).max(b), hgt + 0.002, path);
                let _ = p;
            }
            for v in lv0..m.positions.len() {
                let p = m.positions[v];
                m.positions[v][1] += ground_y(w, p[0].clamp(x0 - 0.3, x1 + 0.3), p[2].clamp(z0 - 0.3, z1 + 0.3));
            }
            m.renormal(li0);
        }
        // Lay this tile's geometry over the hills: roads, rails, lots and
        // pads follow the ground; a raised road rides its deck instead.
        let draped = !matches!(t.kind, Kind::Water | Kind::Empty) && !(t.bridge && t.deck.is_none() && t.rail_deck.is_none());
        if draped {
            for v in v0..m.positions.len() {
                let p = m.positions[v];
                let on_deck = t.deck.is_some() && road_range.is_some_and(|(a, b)| v >= a && v < b);
                let on_viaduct = t.rail_deck.is_some() && rail_range.is_some_and(|(a, b)| v >= a && v < b);
                let water_below = t.bridge && t.deck.is_none() && !on_viaduct;
                m.positions[v][1] += if on_viaduct {
                    rail_y(w, i, p[0], p[2])
                } else if on_deck {
                    deck_y(w, i, p[0], p[2])
                } else if water_below {
                    0.0
                } else {
                    ground_y(w, p[0], p[2])
                };
            }
            m.renormal(i0);
        }
        deck_structure(&mut m, w, i, &tint);
        rail_viaduct(&mut m, w, i, &tint);
        // Floodwater lying over low ground.
        if t.flooded > 0 && t.kind != Kind::Water {
            let fv0 = m.positions.len();
            m.flat(x0, z0, x1, z1, 0.045, tint(with([0.58, 0.47, 0.30, 1.0], mat::FLOOD)));
            for v in fv0..m.positions.len() {
                let p = m.positions[v];
                m.positions[v][1] += ground_y(w, p[0], p[2]).max(0.0);
            }
        }
    }
    crate::roadmesh::lots(&mut m, w, ov);
    crate::roadmesh::roads(&mut m, w, ov);
    // Seabed under the water so the coast has depth
    m.flat(
        0.0,
        0.0,
        W as f32,
        H as f32,
        SEABED_Y,
        [0.18, 0.25, 0.28, 1.0],
    );
    m
}

/// Land and sea around the playable map, so the camera never sees past the
/// edge of the world: fields beyond the land edges, the sea carried on past
/// whichever edge (north or south) the coast lies along.
pub fn surroundings(world: &World) -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (W as f32, H as f32);
    let far = 260.0;
    let field = darken(GRASS, 0.93);
    let sea = darken(WATER, 0.95);
    // How deep the sea reaches in from each edge, at the map's sides.
    let depth = |y_of: &dyn Fn(usize) -> usize| -> f32 {
        let mut d = 0;
        for k in 0..H / 2 {
            if [0, W - 1]
                .iter()
                .all(|&x| world.tiles[idx(x, y_of(k))].kind == Kind::Water)
            {
                d = k + 1;
            } else {
                break;
            }
        }
        d as f32
    };
    let south = depth(&|k| H - 1 - k);
    let north = depth(&|k| k);
    let (n_land, s_land) = (north, h - south);
    // North beyond the edge.
    m.flat(
        -far,
        -far,
        w + far,
        0.0,
        if north > 0.0 { WATER_Y } else { -0.01 },
        if north > 0.0 { sea } else { field },
    );
    // South beyond the edge.
    m.flat(
        -far,
        h,
        w + far,
        h + far,
        if south > 0.0 { WATER_Y } else { -0.01 },
        if south > 0.0 { sea } else { field },
    );
    // East and west: sea alongside the coastal strips, fields alongside the land.
    for (a, b) in [(-far, 0.0), (w, w + far)] {
        if north > 0.0 {
            m.flat(a, 0.0, b, n_land, WATER_Y, sea);
        }
        m.flat(a, n_land, b, s_land, -0.01, field);
        if south > 0.0 {
            m.flat(a, s_land, b, h, WATER_Y, sea);
        }
    }
    m
}
