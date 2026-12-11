//! The landmarks a town may build (`era_world::civic`): the grand station
//! and its train shed, the courthouse with its clock tower, the water tower,
//! the opera house, the museum (with a glass wing once it is back in
//! favour) and the movie palace with its marquee and blade sign.
//!
//! Each is built at its true size, `w` by `d` units with the front at
//! +d/2, and then fitted into the unit square its site's instance is
//! scaled up from, so nothing is stretched.

use super::*;

const SANDSTONE: Rgba = with([0.80, 0.72, 0.58, 1.0], mat::STONE);
const MARBLE: Rgba = with([0.90, 0.89, 0.85, 1.0], mat::STONE);
const COPPER: Rgba = with([0.40, 0.60, 0.52, 1.0], mat::METAL);
const GILT: Rgba = with([0.84, 0.68, 0.30, 1.0], mat::METAL);
const CREAM_TILE: Rgba = with([0.90, 0.84, 0.70, 1.0], mat::TILE);
const STEEL: Rgba = with([0.62, 0.66, 0.70, 1.0], mat::METAL);
const BULBS: Rgba = with([1.0, 0.92, 0.70, 1.0], mat::LAMP);
const MARQUEE: Rgba = with([0.97, 0.96, 0.92, 1.0], mat::BACKLIT);

/// Fit what was built from vertex `from` on, at true size (w by d units),
/// into the unit square the site's instance scales up again.
pub(crate) fn fit(m: &mut Mesh, from: usize, w: f32, d: f32) {
    let ys = site_lift(w, d);
    m.move_smoke(from, |p| [p[0] / w, p[1] / ys, p[2] / d]);
    for p in m.positions[from..].iter_mut() {
        *p = [p[0] / w, p[1] / ys, p[2] / d];
    }
    for n in m.normals[from..].iter_mut() {
        *n = crate::mesh::normalize([n[0] * w, n[1] * ys, n[2] * d]);
    }
}

/// How much taller than one unit a site's instance is drawn (as
/// `freetown::services` scales it).
pub fn site_lift(w: f32, d: f32) -> f32 {
    1.0 + 0.35 * (w.min(d) - 1.0)
}

/// A clock face on a front (+Z) wall at z.
fn clock(m: &mut Mesh, cx: f32, cy: f32, z: f32, r: f32) {
    let back = v(cx, cy, z - 1.0);
    m.quad_out(v(cx - r - 0.008, cy - r - 0.008, z + 0.003), v(cx + r + 0.008, cy - r - 0.008, z + 0.003), v(cx + r + 0.008, cy + r + 0.008, z + 0.003), v(cx - r - 0.008, cy + r + 0.008, z + 0.003), GILT, back);
    let n = 12;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        m.tri_out(v(cx, cy, z + 0.006), v(cx + r * a0.cos(), cy + r * a0.sin(), z + 0.006), v(cx + r * a1.cos(), cy + r * a1.sin(), z + 0.006), [0.96, 0.95, 0.90, 1.0], back);
    }
    m.block(v(cx - 0.003, cy, z + 0.007), v(cx + 0.003, cy + 0.8 * r, z + 0.01), [0.1, 0.1, 0.1, 1.0]);
    m.block(v(cx, cy - 0.003, z + 0.007), v(cx + 0.55 * r, cy + 0.003, z + 0.01), [0.1, 0.1, 0.1, 1.0]);
}

/// The same clock on all four faces of a square tower.
pub(super) fn tower_clocks(m: &mut Mesh, cx: f32, cz: f32, half: f32, cy: f32, r: f32) {
    for turn in 0..4 {
        let from = m.positions.len();
        clock(m, 0.0, cy, half, r);
        let yaw = turn as f32 * std::f32::consts::FRAC_PI_2;
        for p in m.positions[from..].iter_mut() {
            let q = crate::mesh::rot_y(*p, yaw);
            *p = [q[0] + cx, q[1], q[2] + cz];
        }
        for n in m.normals[from..].iter_mut() {
            *n = crate::mesh::rot_y(*n, yaw);
        }
    }
}

/// A tall round-headed window on a front wall at z: glass under a fan,
/// with iron mullions.
pub(super) fn arched_window(m: &mut Mesh, cx: f32, w: f32, y0: f32, y1: f32, z: f32) {
    let back = v(cx, 0.5 * (y0 + y1), z - 1.0);
    let r = w / 2.0;
    let spring = y1 - r;
    m.quad_out(v(cx - r, y0, z + 0.004), v(cx + r, y0, z + 0.004), v(cx + r, spring, z + 0.004), v(cx - r, spring, z + 0.004), GLASS, back);
    let n = 8;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::PI, (k + 1) as f32 / n as f32 * std::f32::consts::PI);
        m.tri_out(v(cx, spring, z + 0.004), v(cx + r * a0.cos(), spring + r * a0.sin(), z + 0.004), v(cx + r * a1.cos(), spring + r * a1.sin(), z + 0.004), GLASS, back);
    }
    for k in 1..4 {
        let x = cx - r + w * k as f32 / 4.0;
        m.block(v(x - 0.003, y0, z + 0.004), v(x + 0.003, spring, z + 0.01), IRON);
    }
    for y in [y0 + 0.33 * (spring - y0), y0 + 0.66 * (spring - y0)] {
        m.block(v(cx - r, y - 0.003, z + 0.004), v(cx + r, y + 0.003, z + 0.01), IRON);
    }
    m.block(v(cx - r - 0.01, y0 - 0.01, z), v(cx + r + 0.01, y0, z + 0.016), TRIM);
}

/// Columns in a row along x at z, with a base and an entablature.
pub(super) fn colonnade(m: &mut Mesh, x0: f32, x1: f32, n: usize, z: f32, y0: f32, y1: f32, r: f32, stone: Rgba) {
    for i in 0..n {
        let x = x0 + (x1 - x0) * i as f32 / (n - 1).max(1) as f32;
        m.block(v(x - 1.4 * r, y0, z - 1.4 * r), v(x + 1.4 * r, y0 + 0.012, z + 1.4 * r), stone);
        m.cylinder(x, z, y0 + 0.012, y1 - 0.012, r, 8, stone, stone);
        m.block(v(x - 1.3 * r, y1 - 0.012, z - 1.3 * r), v(x + 1.3 * r, y1, z + 1.3 * r), stone);
    }
}

/// Wide steps up to a front, `n` treads from z0 out to z1.
pub(super) fn steps(m: &mut Mesh, x0: f32, x1: f32, z0: f32, z1: f32, h: f32, n: usize, stone: Rgba) {
    for k in 0..n {
        let t = k as f32 / n as f32;
        let o = 0.02 * (n - k) as f32;
        m.block(v(x0 - o, 0.0, z0), v(x1 + o, h * (1.0 - t), z1 - (z1 - z0) * t), stone);
    }
}

/// The grand station (3 by 2): a stone head house on the street with a
/// clock tower and a cab canopy, and behind it an arched train shed of iron
/// and glass over the platforms, open to the railway at the back.
pub(super) fn grand_station(m: &mut Mesh) {
    let from = m.positions.len();
    let (w, d) = (3.0, 2.0);
    let zf = 0.86;
    // Head house and its centre pavilion.
    m.cuboid(v(-1.1, 0.0, 0.28), v(1.1, 0.40, zf), SANDSTONE, SLATE);
    m.windows(v(-1.1, 0.0, 0.28), v(-0.42, 0.40, zf), 2, 5, 3, WINDOW);
    m.windows(v(0.42, 0.0, 0.28), v(1.1, 0.40, zf), 2, 5, 3, WINDOW);
    m.hip(-1.12, 0.26, 1.12, zf + 0.02, 0.40, 0.12, SLATE);
    m.cuboid(v(-0.40, 0.0, 0.24), v(0.40, 0.58, zf + 0.06), SANDSTONE, SANDSTONE);
    m.block(v(-0.42, 0.56, 0.22), v(0.42, 0.62, zf + 0.08), SANDSTONE);
    arched_window(m, 0.0, 0.46, 0.14, 0.52, zf + 0.06);
    for x in [-0.33, 0.33] {
        m.block(v(x - 0.035, 0.0, zf + 0.06), v(x + 0.035, 0.56, zf + 0.09), SANDSTONE);
    }
    door(m, -0.12, zf + 0.06, 0.08, 0.12, DARK_WOOD);
    door(m, 0.12, zf + 0.06, 0.08, 0.12, DARK_WOOD);
    // The clock tower at the east end.
    let (tx, tz, th) = (0.9, 0.56, 1.05);
    m.cuboid(v(tx - 0.13, 0.0, tz - 0.13), v(tx + 0.13, th, tz + 0.13), SANDSTONE, SANDSTONE);
    m.windows(v(tx - 0.13, 0.42, tz - 0.13), v(tx + 0.13, 0.78, tz + 0.13), 2, 1, 1, WINDOW);
    tower_clocks(m, tx, tz, 0.13, 0.92, 0.075);
    m.block(v(tx - 0.15, th, tz - 0.15), v(tx + 0.15, th + 0.03, tz + 0.15), SANDSTONE);
    m.hip(tx - 0.15, tz - 0.15, tx + 0.15, tz + 0.15, th + 0.03, 0.2, COPPER);
    flagpole(m, tx, tz, th + 0.36, [0.70, 0.12, 0.14, 1.0]);
    // A glass and iron canopy over the cab rank.
    m.block(v(-0.75, 0.17, zf + 0.06), v(0.75, 0.185, zf + 0.13), with([0.36, 0.40, 0.44, 1.0], mat::GLASS));
    for x in [-0.72, -0.36, 0.36, 0.72] {
        m.block(v(x - 0.008, 0.0, zf + 0.112), v(x + 0.008, 0.17, zf + 0.128), IRON);
    }
    // The train shed: an arch of glass between iron ribs.
    let (sx, z0, z1, spring, rise) = (1.3, -0.98, 0.26, 0.2, 0.32);
    let n = 12;
    let arch = |k: usize| {
        let a = std::f32::consts::PI * k as f32 / n as f32;
        (-sx * a.cos(), spring + rise * a.sin())
    };
    for k in 0..n {
        let ((xa, ya), (xb, yb)) = (arch(k), arch(k + 1));
        let col = if k == 0 || k == n - 1 { with([0.30, 0.32, 0.34, 1.0], mat::METAL) } else { with([0.42, 0.52, 0.58, 1.0], mat::GLASS) };
        m.quad_out(v(xa, ya, z1), v(xb, yb, z1), v(xb, yb, z0), v(xa, ya, z0), col, v(0.0, 0.0, 0.5 * (z0 + z1)));
    }
    let ribs = 7;
    for r in 0..=ribs {
        let z = z0 + (z1 - z0) * r as f32 / ribs as f32;
        for k in 0..n {
            let ((xa, ya), (xb, yb)) = (arch(k), arch(k + 1));
            m.beam(v(xa, ya + 0.004, z), v(xb, yb + 0.004, z), 0.008, IRON);
        }
        for x in [-sx, sx] {
            m.block(v(x - 0.012, 0.0, z - 0.012), v(x + 0.012, spring, z + 0.012), IRON);
        }
    }
    // The end screen over the tracks, glazed, and the platforms under it.
    for k in 0..n {
        let ((xa, ya), (xb, yb)) = (arch(k), arch(k + 1));
        m.tri_out(v(0.0, spring, z0), v(xa, ya, z0), v(xb, yb, z0), with([0.40, 0.48, 0.54, 1.0], mat::GLASS), v(0.0, spring, z0 + 1.0));
    }
    for x in [-0.8, 0.0, 0.8] {
        m.block(v(x - 0.16, 0.0, z0 + 0.02), v(x + 0.16, 0.035, z1), CONCRETE);
    }
    fit(m, from, w, d);
}

/// The courthouse (2 by 1): two storeys of brick with stone trim, a stone
/// centre with a portico and a pediment, and a clock tower with a cupola.
pub(super) fn courthouse(m: &mut Mesh) {
    let from = m.positions.len();
    let brick = BRICKS[1];
    let (z0, z1) = (-0.30, 0.20);
    m.cuboid(v(-0.78, 0.0, z0), v(0.78, 0.34, z1), brick, SLATE);
    m.windows(v(-0.78, 0.0, z0), v(-0.24, 0.34, z1), 2, 3, 3, WINDOW);
    m.windows(v(0.24, 0.0, z0), v(0.78, 0.34, z1), 2, 3, 3, WINDOW);
    for y in [0.16, 0.335] {
        m.block(v(-0.79, y, z1), v(0.79, y + 0.014, z1 + 0.008), STONE);
    }
    m.hip(-0.8, z0 - 0.02, 0.8, z1 + 0.02, 0.34, 0.13, SLATE);
    // The stone centre and its portico.
    m.cuboid(v(-0.24, 0.0, z0 - 0.02), v(0.24, 0.40, z1 + 0.06), STONE, STONE);
    m.windows(v(-0.24, 0.18, z0 - 0.02), v(0.24, 0.40, z1 + 0.06), 1, 3, 0, WINDOW);
    door(m, 0.0, z1 + 0.06, 0.08, 0.12, DARK_WOOD);
    colonnade(m, -0.18, 0.18, 4, z1 + 0.16, 0.035, 0.30, 0.018, STONE);
    m.block(v(-0.22, 0.30, z1 + 0.06), v(0.22, 0.34, z1 + 0.2), STONE);
    m.gable(-0.22, z1 + 0.06, 0.22, z1 + 0.2, 0.34, 0.07, true, SLATE, STONE);
    steps(m, -0.2, 0.2, z1 + 0.06, 0.46, 0.035, 3, STONE);
    // The clock tower and cupola.
    let (tz, th) = (-0.06, 0.62);
    m.cuboid(v(-0.09, 0.4, tz - 0.09), v(0.09, th, tz + 0.09), brick, STONE);
    tower_clocks(m, 0.0, tz, 0.09, 0.53, 0.05);
    m.block(v(-0.1, th, tz - 0.1), v(0.1, th + 0.02, tz + 0.1), STONE);
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU;
        m.block(v(0.055 * a.cos() - 0.006, th + 0.02, tz + 0.055 * a.sin() - 0.006), v(0.055 * a.cos() + 0.006, th + 0.1, tz + 0.055 * a.sin() + 0.006), TRIM);
    }
    m.cylinder(0.0, tz, th + 0.1, th + 0.12, 0.07, 10, TRIM, TRIM);
    m.cone(0.0, tz, th + 0.12, th + 0.24, 0.07, 10, COPPER);
    m.block(v(-0.004, th + 0.24, tz - 0.004), v(0.004, th + 0.3, tz + 0.004), GILT);
    flagpole(m, -0.6, 0.38, 0.5, [0.18, 0.24, 0.52, 1.0]);
    // Hedges along the front.
    for (a, b) in [(-0.78, -0.3), (0.3, 0.78)] {
        m.block(v(a, 0.0, 0.3), v(b, 0.04, 0.36), with([0.20, 0.38, 0.18, 1.0], mat::FOLIAGE));
    }
    fit(m, from, 2.0, 1.0);
}

/// The water tower (1 by 1): a tank on four braced steel legs, a riser,
/// a catwalk and a ladder; the town's name goes on the tank.
pub const TOWER_TANK: (f32, f32, f32) = (0.17, 0.56, 0.74);
pub(super) fn water_tower(m: &mut Mesh) {
    let (r, y0, y1) = TOWER_TANK;
    let paint = with([0.86, 0.88, 0.88, 1.0], mat::PAINT);
    let legs = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for &(sx, sz) in &legs {
        m.beam(v(0.2 * sx, 0.0, 0.2 * sz), v(0.12 * sx, y0, 0.12 * sz), 0.014, STEEL);
        m.block(v(0.2 * sx - 0.03, 0.0, 0.2 * sz - 0.03), v(0.2 * sx + 0.03, 0.03, 0.2 * sz + 0.03), CONCRETE);
    }
    // Cross bracing on each side, in two tiers.
    for k in 0..4 {
        let (a, b) = (legs[k], legs[(k + 1) % 4]);
        let at = |l: (f32, f32), y: f32| {
            let s = 0.2 - 0.08 * y / y0;
            v(s * l.0, y, s * l.1)
        };
        for (ya, yb) in [(0.02, 0.27), (0.27, 0.52)] {
            m.beam(at(a, ya), at(b, yb), 0.005, STEEL);
            m.beam(at(b, ya), at(a, yb), 0.005, STEEL);
            m.beam(at(a, yb), at(b, yb), 0.006, STEEL);
        }
    }
    m.cylinder(0.0, 0.0, 0.0, y0, 0.03, 8, STEEL, STEEL);
    // The tank, its catwalk and roof.
    m.cylinder(0.0, 0.0, y0, y1, r, 20, paint, paint);
    m.cylinder(0.0, 0.0, y0 - 0.01, y0, r + 0.04, 20, STEEL, STEEL);
    for k in 0..16 {
        let a = k as f32 / 16.0 * std::f32::consts::TAU;
        let (x, z) = ((r + 0.035) * a.cos(), (r + 0.035) * a.sin());
        m.block(v(x - 0.003, y0, z - 0.003), v(x + 0.003, y0 + 0.04, z + 0.003), STEEL);
    }
    m.cylinder(0.0, 0.0, y0 + 0.038, y0 + 0.044, r + 0.036, 20, STEEL, STEEL);
    m.cone(0.0, 0.0, y1, y1 + 0.08, r + 0.01, 20, paint);
    m.sphere(v(0.0, y1 + 0.09, 0.0), [0.018; 3], STEEL, 6, 4);
    // A ladder up one leg.
    m.beam(v(0.2, 0.0, 0.23), v(0.12, y0, 0.15), 0.004, STEEL);
    m.beam(v(0.24, 0.0, 0.19), v(0.16, y0, 0.11), 0.004, STEEL);
}

/// The opera house (2 by 2): an arcaded stone front with paired columns,
/// a domed centre and corner pavilions, the hall behind and the tall fly
/// tower over the stage at the back.
pub(super) fn opera_house(m: &mut Mesh) {
    let from = m.positions.len();
    let (w, d) = (2.0, 2.0);
    let zf = 0.78;
    // The hall and the fly tower.
    m.cuboid(v(-0.68, 0.0, -0.55), v(0.68, 0.5, 0.45), SANDSTONE, SLATE);
    m.windows(v(-0.68, 0.22, -0.55), v(0.68, 0.48, 0.45), 1, 0, 6, WINDOW);
    m.hip(-0.7, -0.57, 0.7, 0.47, 0.5, 0.14, SLATE);
    m.cuboid(v(-0.48, 0.0, -0.92), v(0.48, 0.82, -0.4), with([0.70, 0.62, 0.50, 1.0], mat::STONE), TAR);
    // The front: an arcade below, paired columns and tall windows above.
    m.cuboid(v(-0.82, 0.0, 0.42), v(0.82, 0.58, zf), SANDSTONE, SANDSTONE);
    for i in 0..5 {
        let x = -0.48 + 0.24 * i as f32;
        arched_window(m, x, 0.14, 0.03, 0.24, zf);
        if i % 2 == 0 {
            door(m, x, zf, 0.08, 0.13, DARK_WOOD);
        }
        arched_window(m, x, 0.11, 0.32, 0.5, zf);
    }
    for i in 0..6 {
        let x = -0.6 + 0.24 * i as f32;
        for dx in [-0.022, 0.022] {
            m.cylinder(x + dx, zf + 0.02, 0.28, 0.52, 0.012, 6, MARBLE, MARBLE);
        }
    }
    m.block(v(-0.84, 0.27, zf), v(0.84, 0.29, zf + 0.04), SANDSTONE);
    m.block(v(-0.84, 0.52, zf - 0.02), v(0.84, 0.58, zf + 0.04), SANDSTONE);
    for i in 0..17 {
        let x = -0.8 + 0.1 * i as f32;
        m.block(v(x - 0.01, 0.58, zf - 0.01), v(x + 0.01, 0.62, zf + 0.03), MARBLE);
    }
    m.block(v(-0.82, 0.62, zf - 0.02), v(0.82, 0.635, zf + 0.04), MARBLE);
    // Corner pavilions with their own mansards.
    for x in [-0.72, 0.72] {
        m.cuboid(v(x - 0.14, 0.0, 0.4), v(x + 0.14, 0.66, zf + 0.04), SANDSTONE, SANDSTONE);
        m.windows(v(x - 0.14, 0.0, 0.4), v(x + 0.14, 0.66, zf + 0.04), 3, 1, 0, WINDOW);
        m.hip(x - 0.15, 0.39, x + 0.15, zf + 0.05, 0.66, 0.12, COPPER);
    }
    // The dome over the foyer, and a gilt lyre on top.
    m.cylinder(0.0, 0.58, 0.58, 0.7, 0.2, 16, SANDSTONE, SANDSTONE);
    m.cylinder(0.0, 0.58, 0.7, 0.715, 0.215, 16, SANDSTONE, SANDSTONE);
    m.sphere(v(0.0, 0.715, 0.58), [0.19, 0.17, 0.19], COPPER, 16, 10);
    m.cylinder(0.0, 0.58, 0.87, 0.92, 0.035, 8, MARBLE, COPPER);
    m.block(v(-0.015, 0.92, 0.57), v(0.015, 0.98, 0.59), GILT);
    steps(m, -0.5, 0.5, zf, 0.97, 0.03, 3, SANDSTONE);
    for x in [-0.56, 0.56] {
        m.block(v(x - 0.006, 0.0, 0.9), v(x + 0.006, 0.16, 0.912), IRON);
        m.sphere(v(x, 0.17, 0.906), [0.016; 3], LAMP_GLOW, 6, 4);
    }
    fit(m, from, w, d);
}

/// The museum (2 by 1): a marble temple front up wide steps, top-lit
/// galleries either side; once it is back in favour (`wing`), a glass
/// and steel wing at the west end and banners for the show.
pub(super) fn museum(m: &mut Mesh, wing: bool) {
    let from = m.positions.len();
    let (z0, z1) = (-0.38, 0.18);
    let x0 = if wing { -0.5 } else { -0.82 };
    m.cuboid(v(x0, 0.0, z0), v(0.82, 0.3, z1), MARBLE, with([0.62, 0.62, 0.60, 1.0], mat::CONCRETE));
    m.block(v(x0 - 0.01, 0.25, z1), v(0.83, 0.28, z1 + 0.012), MARBLE);
    for x in [x0 + 0.12, 0.7] {
        for k in 0..3 {
            let xx = x + if x > 0.0 { -0.12 * k as f32 } else { 0.12 * k as f32 };
            m.quad_out(v(xx - 0.035, 0.08, z1 + 0.004), v(xx + 0.035, 0.08, z1 + 0.004), v(xx + 0.035, 0.2, z1 + 0.004), v(xx - 0.035, 0.2, z1 + 0.004), with([0.80, 0.79, 0.75, 1.0], mat::STONE), v(xx, 0.14, 0.0));
        }
    }
    // Skylights along the galleries.
    for (a, b) in [(x0 + 0.06, -0.4), (0.4, 0.76)] {
        m.block(v(a, 0.3, -0.24), v(b, 0.33, 0.04), with([0.40, 0.50, 0.56, 1.0], mat::GLASS));
    }
    // The temple front.
    // The cella, a portico of six columns before it, steps up to them.
    let zc = 0.2;
    m.cuboid(v(-0.38, 0.0, z1 - 0.04), v(0.38, 0.34, zc), MARBLE, MARBLE);
    door(m, 0.0, zc, 0.1, 0.16, DARK_WOOD);
    steps(m, -0.38, 0.38, zc, 0.47, 0.035, 4, MARBLE);
    colonnade(m, -0.33, 0.33, 6, 0.31, 0.035, 0.3, 0.02, MARBLE);
    m.block(v(-0.37, 0.3, zc), v(0.37, 0.34, 0.345), MARBLE);
    m.gable(-0.37, zc, 0.37, 0.345, 0.34, 0.09, true, with([0.66, 0.66, 0.64, 1.0], mat::SLATE), MARBLE);
    if wing {
        // A faceted glass wing, leaning out over its entrance.
        let glass = with([0.46, 0.60, 0.68, 1.0], mat::GLASS);
        let (a, b, zb, zf, h) = (-0.96, -0.52, -0.44, 0.22, 0.4);
        let top = |x: f32, z: f32| v(x + 0.06 * (z - zb), h - 0.08 * (x - a), z);
        let inside = v(0.5 * (a + b), 0.15, 0.5 * (zb + zf));
        m.quad_out(v(a, 0.0, zf), v(b, 0.0, zf), top(b, zf), top(a, zf), glass, inside);
        m.quad_out(v(b, 0.0, zb), v(a, 0.0, zb), top(a, zb), top(b, zb), glass, inside);
        m.quad_out(v(a, 0.0, zb), v(a, 0.0, zf), top(a, zf), top(a, zb), glass, inside);
        m.quad_out(v(b, 0.0, zf), v(b, 0.0, zb), top(b, zb), top(b, zf), glass, inside);
        m.quad_out(top(a, zf), top(b, zf), top(b, zb), top(a, zb), STEEL, inside);
        for k in 0..5 {
            let x = a + (b - a) * k as f32 / 4.0;
            m.beam(v(x, 0.0, zf + 0.004), top(x, zf + 0.004), 0.005, STEEL);
        }
        for y in [0.13, 0.26] {
            m.beam(v(a, y, zf + 0.004), v(b, y, zf + 0.004), 0.004, STEEL);
        }
        // Show banners between the columns.
        for (k, x) in [-0.264, 0.0, 0.264].into_iter().enumerate() {
            let c = [[0.78, 0.16, 0.14, 1.0], [0.16, 0.36, 0.62, 1.0], [0.86, 0.62, 0.12, 1.0]][k];
            m.block(v(x - 0.028, 0.12, 0.25), v(x + 0.028, 0.28, 0.256), c);
        }
    }
    fit(m, from, 2.0, 1.0);
}

/// The movie palace (1 by 2): a cream terracotta front with a vertical
/// blade sign and a marquee ringed with bulbs over the doors, the long
/// auditorium behind. `lit` with its lights on (closed, they're out).
pub const PALACE_BLADE: (f32, f32, f32) = (0.9, 0.24, 0.74);
pub const PALACE_MARQUEE: (f32, f32, f32) = (0.92, 0.135, 0.2);
pub(super) fn movie_palace(m: &mut Mesh, lit: bool) {
    let from = m.positions.len();
    let (w, d) = (1.0, 2.0);
    let zf = 0.84;
    m.cuboid(v(-0.42, 0.0, -0.96), v(0.42, 0.42, 0.56), BRICKS[2], TAR);
    for z in [-0.6, -0.2, 0.2] {
        for x in [-0.42, 0.42] {
            m.block(v(x - 0.02, 0.0, z - 0.03), v(x + 0.02, 0.42, z + 0.03), BRICKS[3]);
        }
    }
    // The front: pilasters, a great window, a stepped crest.
    m.cuboid(v(-0.46, 0.0, 0.54), v(0.46, 0.56, zf), CREAM_TILE, CREAM_TILE);
    for x in [-0.4, -0.2, 0.2, 0.4] {
        m.block(v(x - 0.025, 0.0, zf), v(x + 0.025, 0.58, zf + 0.02), CREAM_TILE);
    }
    arched_window(m, -0.3, 0.12, 0.26, 0.5, zf);
    arched_window(m, 0.3, 0.12, 0.26, 0.5, zf);
    for (a, b, y) in [(-0.46, 0.46, 0.56), (-0.3, 0.3, 0.6), (-0.14, 0.14, 0.64)] {
        m.block(v(a, y, zf - 0.04), v(b, y + 0.04, zf + 0.01), CREAM_TILE);
    }
    m.block(v(-0.05, 0.68, zf - 0.03), v(0.05, 0.71, zf), GILT);
    // Doors and the ticket booth.
    for x in [-0.27, -0.15, 0.15, 0.27] {
        door(m, x, zf, 0.09, 0.11, [0.62, 0.20, 0.16, 1.0]);
    }
    m.cuboid(v(-0.06, 0.0, zf), v(0.06, 0.11, zf + 0.08), GLASS, GILT);
    // The marquee, its letter boards and bulbs.
    let (mz, my0, my1) = PALACE_MARQUEE;
    let (glow, board) = if lit { (BULBS, MARQUEE) } else { ([0.30, 0.28, 0.24, 1.0], [0.62, 0.60, 0.56, 1.0]) };
    m.cuboid(v(-0.44, my0, zf), v(0.44, my1, mz + 0.06), [0.72, 0.16, 0.14, 1.0], [0.55, 0.12, 0.1, 1.0]);
    m.quad_out(v(-0.42, my0 + 0.012, mz + 0.062), v(0.42, my0 + 0.012, mz + 0.062), v(0.42, my1 - 0.012, mz + 0.062), v(-0.42, my1 - 0.012, mz + 0.062), board, v(0.0, 0.5 * (my0 + my1), zf));
    for x in [-0.44, 0.44] {
        m.quad_out(v(x, my0 + 0.012, zf + 0.01), v(x, my0 + 0.012, mz + 0.05), v(x, my1 - 0.012, mz + 0.05), v(x, my1 - 0.012, zf + 0.01), board, v(0.0, 0.5 * (my0 + my1), 0.5 * (zf + mz)));
    }
    for k in 0..15 {
        let x = -0.42 + 0.06 * k as f32;
        m.block(v(x - 0.008, my0 - 0.012, mz + 0.03), v(x + 0.008, my0, mz + 0.05), glow);
        m.block(v(x - 0.008, my1, mz + 0.03), v(x + 0.008, my1 + 0.012, mz + 0.05), glow);
    }
    // The blade sign, standing out from the front over the marquee.
    let (bz, by0, by1) = PALACE_BLADE;
    m.cuboid(v(-0.03, by0, zf + 0.01), v(0.03, by1, bz + 0.04), [0.72, 0.16, 0.14, 1.0], GILT);
    // Neon tubes round its edge (dark when it's closed).
    let tube = if lit { with([1.0, 0.62, 0.22, 1.0], mat::NEON) } else { [0.30, 0.28, 0.24, 1.0] };
    for (y0, y1) in [(by0 - 0.008, by0), (by1, by1 + 0.008)] {
        m.block(v(-0.035, y0, zf + 0.01), v(0.035, y1, bz + 0.045), tube);
    }
    m.block(v(-0.034, by0, bz + 0.036), v(0.034, by1, bz + 0.046), tube);
    fit(m, from, w, d);
}
