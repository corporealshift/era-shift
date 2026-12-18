//! The rest of the landmarks a town may build (`era_world::civic`): the
//! county fairground, the sanatorium (a hospital from 1950), the drive-in
//! theater, the stadium and the lighthouse. Built at true size with the
//! front at +d/2 and fitted, like those in `civic`.

use super::civic::{arched_window, fit};
use super::*;

const WHITEWASH: Rgba = with([0.93, 0.92, 0.88, 1.0], mat::SIDING);
const BARN_RED: Rgba = with([0.62, 0.20, 0.16, 1.0], mat::SIDING);
const TIN: Rgba = with([0.58, 0.58, 0.56, 1.0], mat::METAL);
const TRACK: Rgba = with([0.62, 0.48, 0.34, 1.0], mat::DIRT);
const CINDERS: Rgba = with([0.62, 0.34, 0.26, 1.0], mat::DIRT);
const RAIL_WHITE: Rgba = [0.95, 0.95, 0.92, 1.0];
const TURF: Rgba = with([0.30, 0.56, 0.26, 1.0], mat::GRASS);
const BENCHES: Rgba = with([0.52, 0.46, 0.38, 1.0], mat::PLANKS);
const GRAVEL: Rgba = with([0.56, 0.54, 0.50, 1.0], mat::BALLAST);
const BLOCKWORK: Rgba = with([0.80, 0.78, 0.72, 1.0], mat::CONCRETE);
const RED_TILE: Rgba = with([0.66, 0.30, 0.22, 1.0], mat::TILE);
const LANTERN: Rgba = with([1.0, 0.93, 0.72, 1.0], mat::LAMP);
const SCREEN: Rgba = with([0.90, 0.92, 0.96, 1.0], mat::BACKLIT);

/// A flat ring (an ellipse w wide) at height y.
fn ring(m: &mut Mesh, cx: f32, cz: f32, rx: f32, rz: f32, w: f32, y: f32, col: Rgba, n: usize) {
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        let at = |a: f32, o: f32| v(cx + (rx - o) * a.cos(), y, cz + (rz - o) * a.sin());
        m.quad_out(at(a0, 0.0), at(a1, 0.0), at(a1, w), at(a0, w), col, v(cx, y - 1.0, cz));
    }
}

/// A low rail round an ellipse, seen from both sides, its top at y + h.
/// (The rail itself stays clear of the band of a model's points that
/// follow the ground down a slope; its posts reach down to it.)
fn rail(m: &mut Mesh, cx: f32, cz: f32, rx: f32, rz: f32, y: f32, h: f32, col: Rgba, n: usize) {
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        let at = |a: f32, y: f32| v(cx + rx * a.cos(), y, cz + rz * a.sin());
        let mid = 0.5 * (a0 + a1);
        for inside in [v(cx, y, cz), v(cx + 2.0 * rx * mid.cos(), y, cz + 2.0 * rz * mid.sin())] {
            m.quad_out(at(a0, y + h - 0.008), at(a1, y + h - 0.008), at(a1, y + h), at(a0, y + h), col, inside);
        }
        m.block(v(at(a0, y)[0] - 0.004, y, at(a0, y)[2] - 0.004), v(at(a0, y)[0] + 0.004, y + h, at(a0, y)[2] + 0.004), col);
    }
}

/// Stepped seats between x0 and x1, from the front edge `zf` (by the
/// field) back to `zb`, rising away from the field; zb < zf for a stand
/// that faces +Z. Returns the height of the top step.
fn tiers(m: &mut Mesh, x0: f32, x1: f32, zf: f32, zb: f32, n: usize, base: f32, rise: f32, seats: Rgba, wall: Rgba) -> f32 {
    let step = (zb - zf) / n as f32;
    m.cuboid(v(x0, 0.0, zf.min(zb)), v(x1, base, zf.max(zb)), wall, seats);
    for k in 1..n {
        let z = zf + step * k as f32;
        let (za, zz) = (z.min(zb), z.max(zb));
        m.cuboid(v(x0, base + rise * (k - 1) as f32, za), v(x1, base + rise * k as f32, zz), wall, seats);
    }
    base + rise * (n - 1) as f32
}

/// A Ferris wheel in the XY plane, turning about (cx, cy) at z = cz.
fn ferris(m: &mut Mesh, cx: f32, cy: f32, cz: f32, r: f32) {
    for sx in [-1.0f32, 1.0] {
        m.beam(v(cx + sx * 0.55 * r, 0.0, cz - 0.04), v(cx, cy, cz - 0.02), 0.008, IRON);
        m.beam(v(cx + sx * 0.55 * r, 0.0, cz + 0.04), v(cx, cy, cz + 0.02), 0.008, IRON);
    }
    let n = 12;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        let (p0, p1) = (v(cx + r * a0.cos(), cy + r * a0.sin(), cz), v(cx + r * a1.cos(), cy + r * a1.sin(), cz));
        m.beam(p0, p1, 0.007, AWNINGS[2]);
        m.beam(v(cx, cy, cz), p0, 0.004, TRIM);
        m.cuboid(v(p0[0] - 0.022, p0[1] - 0.05, cz - 0.026), v(p0[0] + 0.022, p0[1] - 0.012, cz + 0.026), AWNINGS[k % 4], AWNINGS[(k + 1) % 4]);
    }
}

/// A striped tent: a round wall under a cone.
fn tent(m: &mut Mesh, x: f32, z: f32, r: f32, c: usize) {
    m.cylinder(x, z, 0.0, 0.06, r, 10, TRIM, TRIM);
    m.cone(x, z, 0.06, 0.16, r * 1.12, 10, AWNINGS[c % 4]);
    m.block(v(x - 0.003, 0.16, z - 0.003), v(x + 0.003, 0.2, z + 0.003), IRON);
}

/// The world's fair (3 by 2), built at its true size and fitted to the
/// site (it was built in the unit square and drawn stretched, so the
/// wheel came out twice as wide as tall and the dome a flat oval): the
/// domed exhibition palace with its portico and reflecting pool, an
/// observation tower, a great Ferris wheel, the pavilions, flags along the
/// front and the gate on the street. The site isn't levelled (it stands
/// on the slope under it, on its lawn), so nothing lies flat on the
/// ground: a bump would bury it.
pub(super) fn worlds_fair(m: &mut Mesh) {
    let from = m.positions.len();
    let (w, d) = (3.0, 2.0);
    let white = rgb(0.95, 0.93, 0.88);
    // The exhibition palace at the back on the left, domed.
    let (px0, px1, pz0, pz1, ph) = (-1.36, -0.2, -0.86, -0.12, 0.24);
    m.cuboid(v(px0, 0.0, pz0), v(px1, ph, pz1), white, white);
    m.windows(v(px0, 0.0, pz0), v(px1, ph, pz1), 1, 7, 4, GLASS);
    m.block(v(px0 - 0.02, ph, pz0 - 0.02), v(px1 + 0.02, ph + 0.025, pz1 + 0.02), TRIM);
    let (dx, dz) = (0.5 * (px0 + px1), 0.5 * (pz0 + pz1));
    m.cylinder(dx, dz, ph, ph + 0.1, 0.17, 16, white, white);
    m.sphere(v(dx, ph + 0.1, dz), [0.17, 0.16, 0.17], rgb(0.55, 0.72, 0.66), 16, 5);
    m.cylinder(dx, dz, ph + 0.25, ph + 0.31, 0.03, 8, white, white);
    flagpole(m, dx, dz, ph + 0.5, AWNINGS[0]);
    // Its portico: columns and a pediment on the front.
    let (cx0, cx1) = (dx - 0.26, dx + 0.26);
    for k in 0..6 {
        let x = cx0 + (cx1 - cx0) * k as f32 / 5.0;
        m.cylinder(x, pz1 + 0.07, 0.0, ph - 0.02, 0.016, 6, white, white);
    }
    m.block(v(cx0 - 0.04, ph - 0.03, pz1), v(cx1 + 0.04, ph, pz1 + 0.11), white);
    m.gable(cx0 - 0.04, pz1, cx1 + 0.04, pz1 + 0.11, ph, 0.07, false, white, white);
    // The reflecting pool before it, a raised basin.
    let pool = with([0.30, 0.56, 0.68, 1.0], mat::WATER);
    m.cuboid(v(dx - 0.36, 0.0, 0.04), v(dx + 0.36, 0.07, 0.5), white, white);
    m.block(v(dx - 0.33, 0.07, 0.07), v(dx + 0.33, 0.072, 0.47), pool);
    // The observation tower, on the avenue.
    let (tx, tz) = (0.0, -0.45);
    m.block(v(tx - 0.09, 0.0, tz - 0.09), v(tx + 0.09, 0.05, tz + 0.09), white);
    m.cone(tx, tz, 0.05, 1.0, 0.075, 4, white);
    m.cylinder(tx, tz, 0.62, 0.65, 0.07, 10, TRIM, TRIM);
    flagpole(m, tx, tz, 1.12, AWNINGS[1]);
    // The great wheel at the back on the right.
    ferris(m, 0.92, 0.46, -0.55, 0.38);
    // The pavilions: striped tents, standing as tall as they're wide.
    for (x, z, r, c) in [(0.42, 0.3, 0.1, 0), (0.86, 0.42, 0.09, 3), (1.26, 0.22, 0.1, 1), (0.42, -0.2, 0.08, 2), (1.32, -0.3, 0.07, 0)] {
        m.cylinder(x, z, 0.0, 0.9 * r, r, 12, TRIM, TRIM);
        m.cone(x, z, 0.9 * r, 1.9 * r, r * 1.1, 12, AWNINGS[c % 4]);
        m.block(v(x - 0.004, 1.9 * r, z - 0.004), v(x + 0.004, 1.9 * r + 0.05, z + 0.004), IRON);
    }
    // Flags along the front.
    for (k, x) in [-1.3f32, -0.95, -0.6, 0.6, 0.95, 1.3].into_iter().enumerate() {
        flagpole(m, x, 0.86, 0.3, AWNINGS[k % 4]);
    }
    // The gate on the street.
    for x in [-0.2, 0.2] {
        m.block(v(x - 0.03, 0.0, 0.88), v(x + 0.03, 0.32, 0.94), white);
        m.cone(x, 0.91, 0.32, 0.4, 0.04, 4, AWNINGS[0]);
    }
    m.block(v(-0.18, 0.24, 0.895), v(0.18, 0.3, 0.925), with([0.20, 0.34, 0.56, 1.0], mat::PAINT));
    fit(m, from, w, d);
}

/// The county fairground (3 by 2): a dirt racetrack with its white rail,
/// a roofed grandstand on the home straight, the exhibition hall with its
/// cupola, two livestock barns, the midway's Ferris wheel and tents, and a
/// gate on the street.
pub(super) fn county_fair(m: &mut Mesh) {
    let from = m.positions.len();
    let (w, d) = (3.0, 2.0);
    // The half-mile track takes the left two thirds.
    let (cx, cz, rx, rz) = (-0.5, -0.14, 0.9, 0.7);
    ring(m, cx, cz, rx, rz, 0.12, 0.016, TRACK, 32);
    rail(m, cx, cz, rx - 0.12, rz - 0.12, 0.016, 0.05, RAIL_WHITE, 32);
    rail(m, cx, cz, rx + 0.01, rz + 0.01, 0.016, 0.05, RAIL_WHITE, 32);
    // The grandstand on the home straight, facing the track, roofed.
    let (x0, x1, zf, zb) = (-1.0, -0.05, cz + rz + 0.04, 0.9);
    let green = with([0.26, 0.40, 0.30, 1.0], mat::PAINT);
    let top = tiers(m, x0, x1, zf, zb, 5, 0.05, 0.035, BENCHES, green);
    let roof = top + 0.12;
    for x in [x0 + 0.02, -0.76, -0.52, -0.28, x1 - 0.02] {
        for z in [zf + 0.01, zb - 0.026] {
            m.block(v(x - 0.008, 0.0, z), v(x + 0.008, roof, z + 0.016), WHITEWASH);
        }
    }
    m.block(v(x0 - 0.02, roof - 0.03, zb - 0.02), v(x1 + 0.02, roof, zb), WHITEWASH);
    m.block(v(x0 - 0.03, roof, zf - 0.02), v(x1 + 0.03, roof + 0.015, zb + 0.01), with([0.36, 0.40, 0.38, 1.0], mat::METAL));
    flagpole(m, -0.52, zb - 0.06, roof + 0.2, AWNINGS[0]);
    // The exhibition hall, white with a cupola.
    let (hx0, hx1, hz0, hz1) = (0.45, 1.4, 0.2, 0.74);
    m.cuboid(v(hx0, 0.0, hz0), v(hx1, 0.22, hz1), WHITEWASH, WHITEWASH);
    m.windows(v(hx0, 0.0, hz0), v(hx1, 0.22, hz1), 1, 6, 3, WINDOW);
    m.gable(hx0 - 0.02, hz0 - 0.02, hx1 + 0.02, hz1 + 0.02, 0.22, 0.14, false, SLATE, WHITEWASH);
    door(m, 0.5 * (hx0 + hx1), hz1, 0.1, 0.14, DARK_WOOD);
    let mx = 0.5 * (hx0 + hx1);
    let mz = 0.5 * (hz0 + hz1);
    m.cuboid(v(mx - 0.06, 0.3, mz - 0.06), v(mx + 0.06, 0.42, mz + 0.06), WHITEWASH, WHITEWASH);
    m.hip(mx - 0.08, mz - 0.08, mx + 0.08, mz + 0.08, 0.42, 0.08, SLATE);
    flagpole(m, mx, mz, 0.68, AWNINGS[1]);
    // Livestock barns at the back.
    for (z0, z1) in [(-0.95, -0.7), (-0.6, -0.36)] {
        m.cuboid(v(0.42, 0.0, z0), v(1.45, 0.14, z1), BARN_RED, BARN_RED);
        m.gable(0.4, z0 - 0.02, 1.47, z1 + 0.02, 0.14, 0.09, false, TIN, BARN_RED);
        for x in [0.6, 0.94, 1.28] {
            m.block(v(x - 0.04, 0.0, z1), v(x + 0.04, 0.1, z1 + 0.006), RAIL_WHITE);
        }
    }
    // The midway, between the barns and the hall.
    ferris(m, 1.15, 0.3, -0.12, 0.2);
    tent(m, 0.6, -0.12, 0.07, 0);
    tent(m, 0.8, 0.02, 0.06, 3);
    // The gate on the street.
    for x in [0.06, 0.36] {
        m.block(v(x - 0.02, 0.0, 0.9), v(x + 0.02, 0.24, 0.94), WHITEWASH);
        m.cone(x, 0.92, 0.24, 0.3, 0.03, 4, AWNINGS[0]);
    }
    m.block(v(0.04, 0.18, 0.905), v(0.38, 0.23, 0.935), with([0.20, 0.34, 0.56, 1.0], mat::PAINT));
    fit(m, from, w, d);
}

/// Where the fairground's gate sign is (centre, at true size before fitting).
pub const FAIR_GATE: (f32, f32, f32) = (0.21, 0.205, 0.94);

/// The sanatorium (2 by 1): three white storeys behind open sleeping
/// porches, a pavilion with a cupola in the middle, under red tile. From
/// 1950 it is the town's hospital: a red cross over the door and a new
/// wing at the back.
pub(super) fn sanatorium(m: &mut Mesh, hospital: bool) {
    let from = m.positions.len();
    let (w, d) = (2.0, 1.0);
    let (x0, x1, z0, z1, h) = (-0.88, 0.88, -0.3, 0.14, 0.42);
    let cream = with([0.92, 0.89, 0.80, 1.0], mat::STUCCO);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), cream, RED_TILE);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 3, 12, 3, WINDOW);
    m.hip(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.16, h, 0.12, RED_TILE);
    // The sleeping porches: a floor and a rail each storey, on posts.
    let zp = z1 + 0.13;
    for f in 0..3 {
        let y = h * f as f32 / 3.0;
        m.block(v(x0, y, z1), v(x1, y + 0.012, zp), WHITEWASH);
        m.block(v(x0, y + 0.012, zp - 0.006), v(x1, y + 0.05, zp), RAIL_WHITE);
    }
    let n = 13;
    for i in 0..n {
        let x = x0 + 0.01 + (x1 - x0 - 0.02) * i as f32 / (n - 1) as f32;
        m.block(v(x - 0.007, 0.0, zp - 0.014), v(x + 0.007, h, zp), WHITEWASH);
    }
    // The pavilion: a storey higher, with a cupola.
    let (px, pz0, pz1, ph) = (0.2, z0 - 0.04, zp + 0.06, h + 0.12);
    m.cuboid(v(-px, 0.0, pz0), v(px, ph, pz1), cream, RED_TILE);
    m.windows(v(-px, 0.0, pz0), v(px, ph, pz1), 4, 3, 2, WINDOW);
    m.hip(-px - 0.02, pz0 - 0.02, px + 0.02, pz1 + 0.02, ph, 0.1, RED_TILE);
    m.cuboid(v(-0.05, ph + 0.06, 0.0), v(0.05, ph + 0.15, 0.1), WHITEWASH, WHITEWASH);
    m.hip(-0.065, -0.015, 0.065, 0.115, ph + 0.15, 0.06, RED_TILE);
    door(m, 0.0, pz1, 0.1, 0.13, DARK_WOOD);
    m.block(v(-0.12, 0.13, pz1), v(0.12, 0.145, pz1 + 0.08), WHITEWASH);
    if hospital {
        // A red cross over the door.
        let red = [0.78, 0.10, 0.10, 1.0];
        let (cy, cz) = (ph - 0.07, pz1 + 0.004);
        m.block(v(-0.012, cy - 0.04, cz), v(0.012, cy + 0.04, cz + 0.006), red);
        m.block(v(-0.04, cy - 0.012, cz), v(0.04, cy + 0.012, cz + 0.006), red);
        // The new wing behind, in brick and ribbon windows.
        let brick = with([0.62, 0.40, 0.30, 1.0], mat::BRICK);
        m.cuboid(v(0.3, 0.0, -0.47), v(0.88, 0.3, z0), brick, TAR);
        m.windows(v(0.3, 0.0, -0.47), v(0.88, 0.3, z0), 3, 8, 3, GLASS);
        m.block(v(0.88, 0.0, -0.45), v(0.98, 0.12, -0.32), CONCRETE);
        m.block(v(0.86, 0.12, -0.47), v(1.0, 0.135, -0.3), TAR);
    }
    fit(m, from, w, d);
}

/// The drive-in theater (3 by 2): the screen tower stands on the street
/// with its back to it, the theatre's name painted there; behind it rows
/// of humped gravel and speaker posts curve round to face the screen, the
/// projection booth and snack bar in the middle, the ticket booth at the
/// lane in. At night the screen glows. Cars fill the rows while it trades.
pub(super) fn drive_in(m: &mut Mesh, open: bool) {
    let from = m.positions.len();
    let (w, d) = (3.0, 2.0);
    // The lot (solid top at y = 0.015 so post-fit y > 0.0095 avoids terrain-skirt stretching on car tyres).
    m.block(v(-1.48, 0.0, -0.98), v(1.48, 0.015, 0.66), GRAVEL);
    // The screen tower: lit face to the lot, a painted back to the street.
    let (sx, sz, s0, s1) = (0.72, 0.78, 0.1, 0.6);
    // (Unlit and weathered once the shows stop.)
    let screen = if open { SCREEN } else { with([0.58, 0.57, 0.53, 1.0], mat::PAINT) };
    m.quad_out(v(sx, s0, sz - 0.02), v(-sx, s0, sz - 0.02), v(-sx, s1, sz - 0.02), v(sx, s1, sz - 0.02), screen, v(0.0, 0.3, sz + 1.0));
    // The picture on it while the show runs: a Western at sundown, mesas
    // against the sky and a rider on the skyline.
    if open {
    let lit = |c: [f32; 3]| with([c[0], c[1], c[2], 1.0], mat::BACKLIT);
    let zp = sz - 0.024;
    let face = v(0.0, 0.3, sz + 1.0);
    let band = |m: &mut Mesh, y0: f32, y1: f32, c: Rgba| m.quad_out(v(sx - 0.03, y0, zp), v(-sx + 0.03, y0, zp), v(-sx + 0.03, y1, zp), v(sx - 0.03, y1, zp), c, face);
    band(m, 0.36, 0.57, lit([0.95, 0.62, 0.34]));
    band(m, 0.13, 0.36, lit([0.62, 0.36, 0.22]));
    let sun = |k: usize| {
        let a = k as f32 * std::f32::consts::TAU / 10.0;
        v(0.31 + 0.035 * a.cos(), 0.47 + 0.035 * a.sin(), zp - 0.002)
    };
    for k in 0..10 {
        m.tri_out(v(0.31, 0.47, zp - 0.002), sun(k), sun(k + 1), lit([1.0, 0.9, 0.6]), face);
    }
    for (x0, x1, top) in [(-0.62, -0.3, 0.46), (-0.22, 0.05, 0.42), (0.42, 0.66, 0.44)] {
        m.quad_out(v(x1, 0.36, zp - 0.003), v(x0, 0.36, zp - 0.003), v(x0 + 0.03, top, zp - 0.003), v(x1 - 0.03, top, zp - 0.003), lit([0.34, 0.18, 0.14]), face);
    }
    m.quad_out(v(0.16, 0.36, zp - 0.003), v(0.12, 0.36, zp - 0.003), v(0.12, 0.42, zp - 0.003), v(0.16, 0.42, zp - 0.003), lit([0.16, 0.10, 0.08]), face);
    m.quad_out(v(0.18, 0.38, zp - 0.003), v(0.1, 0.38, zp - 0.003), v(0.1, 0.4, zp - 0.003), v(0.18, 0.4, zp - 0.003), lit([0.16, 0.10, 0.08]), face);
    }
    let back = with([0.14, 0.24, 0.40, 1.0], mat::PAINT);
    m.quad_out(v(-sx, s0, sz + 0.06), v(sx, s0, sz + 0.06), v(sx, s1, sz + 0.06), v(-sx, s1, sz + 0.06), back, v(0.0, 0.3, sz - 1.0));
    for x in [-sx, sx] {
        m.block(v(x - 0.01, s0, sz - 0.02), v(x + 0.01, s1, sz + 0.06), back);
    }
    m.block(v(-sx, s1, sz - 0.02), v(sx, s1 + 0.012, sz + 0.06), back);
    m.block(v(-sx, s0 - 0.012, sz - 0.02), v(sx, s0, sz + 0.06), back);
    for x in [-0.6, -0.2, 0.2, 0.6] {
        m.block(v(x - 0.018, 0.0, sz - 0.01), v(x + 0.018, s0, sz + 0.05), DARK_WOOD);
    }
    // Stars painted on the back, round the name.
    for (x, y) in [(-0.6, 0.52), (-0.45, 0.2), (0.5, 0.54), (0.62, 0.22), (-0.2, 0.55), (0.25, 0.16)] {
        m.quad_out(v(x - 0.02, y, sz + 0.062), v(x, y - 0.02, sz + 0.062), v(x + 0.02, y, sz + 0.062), v(x, y + 0.02, sz + 0.062), [0.98, 0.86, 0.40, 1.0], v(x, y, sz - 1.0));
    }
    // Rows curving round the screen, spaced for true-scale 1950s cars with speaker posts.
    let cars = LOT_CAR_PAINT;
    let mut k = 0usize;
    for row in 0..4 {
        let r = 0.56 + 0.36 * row as f32;
        let n = 5 + 3 * row;
        for i in 0..n {
            let a = std::f32::consts::PI * (0.19 + 0.62 * (i as f32 + 0.5) / n as f32);
            let (x, z) = (-r * a.cos(), sz - r * a.sin());
            // Keep clear of site margins and the central projection booth / snack bar.
            if x.abs() > 1.26 || z < -0.82 || z > 0.46 || (x.abs() < 0.36 && z > -0.58 && z < -0.06) {
                continue;
            }
            let yaw = (-x).atan2(sz - z);
            // Speaker post with twin metal speaker housings on top.
            m.block(v(x - 0.005, 0.0, z - 0.005), v(x + 0.005, 0.072, z + 0.005), IRON);
            m.block(v(x - 0.015, 0.066, z - 0.008), v(x + 0.015, 0.082, z + 0.008), TIN);
            k += 1;
            if open && !(k * 7).is_multiple_of(5) {
                let c = motor::parked_car(motor::PARKED_CLASSIC, cars[k % cars.len()]);
                let (ox, oz) = (x + 0.088 * yaw.cos(), z - 0.088 * yaw.sin());
                if ox.abs() < 1.32 && oz > -0.84 && oz < 0.50 {
                    m.append(&c, yaw, v(ox, 0.015, oz));
                }
            }
        }
        // The gravel hump each curved row noses up onto.
        let n = 24;
        for i in 0..n {
            let (a0, a1) = (std::f32::consts::PI * (0.18 + 0.64 * i as f32 / n as f32), std::f32::consts::PI * (0.18 + 0.64 * (i + 1) as f32 / n as f32));
            let at = |a: f32, o: f32, y: f32| v(-(r + o) * a.cos(), y, sz - (r + o) * a.sin());
            let ok = |a: f32| {
                let p = at(a, 0.0, 0.0);
                p[0].abs() <= 1.4 && p[2] >= -0.95 && p[2] <= 0.62
            };
            if ok(a0) && ok(a1) {
                m.quad_out(at(a0, -0.025, 0.018), at(a1, -0.025, 0.018), at(a1, 0.025, 0.018), at(a0, 0.025, 0.018), with([0.62, 0.60, 0.55, 1.0], mat::BALLAST), v(0.0, -1.0, sz));
            }
        }
    }
    // Projection booth and snack bar.
    m.cuboid(v(-0.2, 0.0, -0.42), v(0.2, 0.1, -0.2), BLOCKWORK, TAR);
    m.windows(v(-0.2, 0.0, -0.42), v(0.2, 0.1, -0.2), 1, 4, 2, WINDOW);
    m.block(v(-0.23, 0.1, -0.45), v(0.23, 0.112, -0.17), TAR);
    m.block(v(-0.05, 0.112, -0.3), v(0.05, 0.16, -0.22), BLOCKWORK);
    // The lane in on the right, the ticket booth, a plank fence round.
    m.block(v(1.2, 0.0, 0.62), v(1.42, 0.005, 1.0), LOT);
    m.cuboid(v(1.12, 0.0, 0.5), v(1.2, 0.07, 0.58), RAIL_WHITE, AWNINGS[0]);
    let fence = with([0.46, 0.36, 0.26, 1.0], mat::PLANKS);
    m.block(v(-1.48, 0.0, -0.98), v(-1.46, 0.07, 0.66), fence);
    m.block(v(1.46, 0.0, -0.98), v(1.48, 0.07, 0.62), fence);
    m.block(v(-1.48, 0.0, -0.98), v(1.48, 0.07, -0.96), fence);
    fit(m, from, w, d);
}

/// Where the drive-in's name is painted on the screen's back.
pub const DRIVE_IN_NAME: (f32, f32, f32) = (0.0, 0.37, 0.845);

/// The stadium (3 by 2): a field inside a cinder track, stands on both
/// long sides (the street one behind a brick front with arched gates), a
/// scoreboard at one end and light towers at the corners.
pub(super) fn stadium(m: &mut Mesh) {
    let from = m.positions.len();
    let (w, d) = (3.0, 2.0);
    m.block(v(-1.28, 0.0, -0.62), v(1.28, 0.006, 0.62), CINDERS);
    m.block(v(-1.08, 0.006, -0.44), v(1.08, 0.01, 0.44), TURF);
    for i in 0..11 {
        let x = -0.9 + 0.18 * i as f32;
        m.block(v(x - 0.004, 0.01, -0.42), v(x + 0.004, 0.012, 0.42), RAIL_WHITE);
    }
    for sx in [-1.0f32, 1.0] {
        let x = sx * 1.0;
        m.block(v(x - 0.006, 0.0, -0.06), v(x + 0.006, 0.18, -0.05), [0.92, 0.84, 0.30, 1.0]);
        m.block(v(x - 0.006, 0.0, 0.05), v(x + 0.006, 0.18, 0.06), [0.92, 0.84, 0.30, 1.0]);
        m.block(v(x - 0.006, 0.07, -0.06), v(x + 0.006, 0.08, 0.06), [0.92, 0.84, 0.30, 1.0]);
    }
    let concrete = with([0.70, 0.68, 0.64, 1.0], mat::CONCRETE);
    let brick = with([0.60, 0.34, 0.26, 1.0], mat::BRICK);
    // The home stand on the street, its back the stadium's front.
    let top = tiers(m, -1.2, 1.2, 0.64, 0.96, 7, 0.05, 0.04, concrete, brick);
    m.block(v(-1.24, 0.0, 0.94), v(1.24, top + 0.06, 0.98), brick);
    for i in 0..7 {
        let x = -0.9 + 0.3 * i as f32;
        arched_window(m, x, 0.1, 0.0, 0.16, 0.98);
    }
    m.block(v(-1.26, top + 0.06, 0.93), v(1.26, top + 0.08, 0.99), concrete);
    // A press box roof over the middle of it.
    m.cuboid(v(-0.3, top, 0.84), v(0.3, top + 0.1, 0.94), concrete, TAR);
    m.windows(v(-0.3, top, 0.84), v(0.3, top + 0.1, 0.94), 1, 5, 1, WINDOW);
    // The far stand.
    tiers(m, -1.2, 1.2, -0.64, -0.96, 6, 0.05, 0.04, concrete, concrete);
    // The scoreboard at the east end.
    m.block(v(1.32, 0.0, -0.02), v(1.36, 0.2, 0.02), IRON);
    m.cuboid(v(1.3, 0.2, -0.24), v(1.38, 0.36, 0.24), with([0.14, 0.26, 0.20, 1.0], mat::PAINT), TAR);
    // Light towers at the corners.
    for (x, z) in [(-1.36, -0.86), (1.36, -0.86), (-1.36, 0.6), (1.36, 0.6)] {
        m.block(v(x - 0.012, 0.0, z - 0.012), v(x + 0.012, 0.86, z + 0.012), STEEL_GREY);
        m.cuboid(v(x - 0.08, 0.86, z - 0.02), v(x + 0.08, 0.96, z + 0.02), STEEL_GREY, STEEL_GREY);
        let face = if z > 0.0 { z - 0.021 } else { z + 0.021 };
        for row in 0..2 {
            for col in 0..4 {
                let (lx, ly) = (x - 0.06 + 0.04 * col as f32, 0.88 + 0.045 * row as f32);
                m.block(v(lx - 0.012, ly, face.min(z)), v(lx + 0.012, ly + 0.03, face.max(z)), LANTERN);
            }
        }
    }
    fit(m, from, w, d);
}

const STEEL_GREY: Rgba = with([0.56, 0.58, 0.60, 1.0], mat::METAL);

/// Where the stadium's name runs along its front.
pub const STADIUM_NAME: (f32, f32, f32) = (0.0, 0.3, 0.985);

/// A tapering round tower from r0 at y0 to r1 at y1.
fn frustum(m: &mut Mesh, cx: f32, cz: f32, y0: f32, y1: f32, r0: f32, r1: f32, n: usize, col: Rgba) {
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        let at = |a: f32, r: f32, y: f32| v(cx + r * a.cos(), y, cz + r * a.sin());
        m.quad_out(at(a0, r0, y0), at(a1, r0, y0), at(a1, r1, y1), at(a0, r1, y1), col, v(cx, 0.5 * (y0 + y1), cz));
    }
}

/// The lighthouse (1 by 1), on the shore with its back to the water: a
/// white tower banded red, its gallery and lantern (lit at night), and
/// the keeper's house by the street.
pub(super) fn lighthouse(m: &mut Mesh) {
    let (cx, cz) = (-0.12, -0.2);
    let red = with([0.74, 0.14, 0.12, 1.0], mat::PAINT);
    let white = with([0.95, 0.95, 0.92, 1.0], mat::STUCCO);
    m.cylinder(cx, cz, 0.0, 0.04, 0.16, 12, STONE, STONE);
    let bands = [(0.04, 0.26, white), (0.26, 0.38, red), (0.38, 0.58, white), (0.58, 0.68, red)];
    for (y0, y1, c) in bands {
        let r = |y: f32| 0.12 - 0.05 * (y - 0.04) / 0.64;
        frustum(m, cx, cz, y0, y1, r(y0), r(y1), 14, c);
    }
    m.cylinder(cx, cz, 0.68, 0.7, 0.12, 14, IRON, IRON);
    for k in 0..12 {
        let a = k as f32 / 12.0 * std::f32::consts::TAU;
        let (x, z) = (cx + 0.115 * a.cos(), cz + 0.115 * a.sin());
        m.block(v(x - 0.003, 0.7, z - 0.003), v(x + 0.003, 0.74, z + 0.003), IRON);
    }
    m.cylinder(cx, cz, 0.7, 0.8, 0.06, 12, LANTERN, LANTERN);
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let (x, z) = (cx + 0.061 * a.cos(), cz + 0.061 * a.sin());
        m.block(v(x - 0.004, 0.7, z - 0.004), v(x + 0.004, 0.8, z + 0.004), IRON);
    }
    m.cone(cx, cz, 0.8, 0.88, 0.075, 12, red);
    m.block(v(cx - 0.004, 0.88, cz - 0.004), v(cx + 0.004, 0.93, cz + 0.004), IRON);
    // Door and two small windows up the tower.
    door(m, cx, cz + 0.115, 0.05, 0.09, DARK_WOOD);
    for y in [0.32, 0.5] {
        let r = 0.12 - 0.05 * (y - 0.04) / 0.64;
        m.block(v(cx - 0.014, y, cz + r - 0.004), v(cx + 0.014, y + 0.04, cz + r + 0.002), WINDOW);
    }
    // The keeper's house.
    let (hx0, hx1, hz0, hz1) = (0.1, 0.42, -0.02, 0.3);
    m.cuboid(v(hx0, 0.0, hz0), v(hx1, 0.16, hz1), white, red);
    m.windows(v(hx0, 0.0, hz0), v(hx1, 0.16, hz1), 1, 3, 2, WINDOW);
    m.gable(hx0 - 0.02, hz0 - 0.02, hx1 + 0.02, hz1 + 0.02, 0.16, 0.1, false, red, white);
    door(m, 0.26, hz1, 0.05, 0.1, DARK_WOOD);
    m.block(v(0.36, 0.16, 0.08), v(0.4, 0.3, 0.12), white);
    // A covered way to the tower; rocks on the water side.
    m.cuboid(v(-0.02, 0.0, -0.1), v(hx0, 0.1, 0.04), white, red);
    for (x, z, s) in [(-0.38, -0.38, 1u32), (-0.1, -0.4, 2), (0.2, -0.39, 3), (0.4, -0.33, 4)] {
        m.lump(v(x, 0.02, z), [0.09, 0.05, 0.06], s, with([0.46, 0.44, 0.42, 1.0], mat::ROCK));
    }
}

/// Where the marker's sign board's face is (x, y of its middle, z).
pub const MARKER_SIGN: (f32, f32, f32) = (0.0, 0.17, 0.32);

/// A historic district's marker (1 by 1): a brick-paved corner with a
/// cast-iron sign on two posts facing the street (the town's name and
/// HISTORIC DISTRICT in gilt), gas lamps either side, and behind them
/// benches round a little stone fountain under two trees.
pub(super) fn historic_marker(m: &mut Mesh) {
    let from = m.positions.len();
    let paving = with([0.62, 0.34, 0.26, 1.0], mat::BRICK);
    let iron = with([0.10, 0.16, 0.12, 1.0], mat::METAL);
    let board = with([0.12, 0.26, 0.18, 1.0], mat::PAINT);
    let stone = with([0.70, 0.67, 0.60, 1.0], mat::STONE);
    m.block(v(-0.46, 0.0, -0.46), v(0.46, 0.01, 0.46), paving);
    m.block(v(-0.46, 0.0, 0.42), v(0.46, 0.016, 0.46), stone); // a granite kerb along the street
    // The sign.
    let (_, sy, sz) = MARKER_SIGN;
    for x in [-0.21f32, 0.21] {
        m.cylinder(x, sz - 0.01, 0.0, 0.25, 0.009, 8, iron, iron);
        m.sphere(v(x, 0.255, sz - 0.01), [0.014, 0.014, 0.014], iron, 8, 4);
    }
    m.block(v(-0.2, sy - 0.055, sz - 0.016), v(0.2, sy + 0.055, sz - 0.004), board);
    m.block(v(-0.205, sy + 0.055, sz - 0.018), v(0.205, sy + 0.064, sz - 0.002), iron);
    m.block(v(-0.205, sy - 0.064, sz - 0.018), v(0.205, sy - 0.055, sz - 0.002), iron);
    // Gas lamps.
    for x in [-0.38f32, 0.38] {
        let z = 0.3;
        m.cylinder(x, z, 0.0, 0.03, 0.022, 8, iron, iron);
        m.cylinder(x, z, 0.03, 0.27, 0.008, 6, iron, iron);
        m.block(v(x - 0.022, 0.27, z - 0.022), v(x + 0.022, 0.32, z + 0.022), LANTERN);
        m.cone(x, z, 0.32, 0.35, 0.03, 6, iron);
    }
    // The fountain and benches round it.
    let fz = -0.12;
    m.cylinder(0.0, fz, 0.0, 0.05, 0.13, 14, stone, stone);
    m.cylinder(0.0, fz, 0.05, 0.052, 0.115, 14, with([0.22, 0.38, 0.46, 1.0], mat::WATER), with([0.22, 0.38, 0.46, 1.0], mat::WATER));
    m.cylinder(0.0, fz, 0.05, 0.13, 0.016, 8, stone, stone);
    m.cylinder(0.0, fz, 0.13, 0.15, 0.04, 10, stone, stone);
    for (x, z, along_x) in [(0.0, 0.12, true), (0.0, -0.36, true), (-0.28, fz, false), (0.28, fz, false)] {
        let (hx, hz) = if along_x { (0.1, 0.022) } else { (0.022, 0.1) };
        m.block(v(x - hx, 0.03, z - hz), v(x + hx, 0.04, z + hz), BENCHES);
        for (dx, dz) in [(-0.8, -0.8), (0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)] {
            m.block(v(x + dx * hx - 0.005, 0.0, z + dz * hz - 0.005), v(x + dx * hx + 0.005, 0.03, z + dz * hz + 0.005), iron);
        }
    }
    tree(m, 0, -0.32, -0.34, 1.0);
    tree(m, 2, 0.33, -0.33, 1.0);
    fit(m, from, 1.0, 1.0);
}

/// A city parking garage (2 by 2, five tall decks, 400 cars). Built 1918 to the
/// war (`open` false) it's a brick loft building with big steel windows,
/// arched/linteled entry bays and classic cars at the apron; later (`open`)
/// bare concrete decks with guard rails, sloped internal ramps, warm soffit
/// lights, painted stalls, true-scale cars on every deck and roof, an entry
/// booth with striped gates, and a glass stair tower topped by a framed blue P.
pub(super) fn parking_garage(m: &mut Mesh, open: bool) {
    let from = m.positions.len();
    let (w, d) = (2.0, 2.0);
    let (hx, zb, zf) = (0.92, -0.92, 0.84);
    const DECKS: usize = 5;
    const H: f32 = 0.175;
    let top = DECKS as f32 * H;
    let dark = with([0.10, 0.10, 0.11, 1.0], mat::PAINT);
    let blue = with([0.12, 0.34, 0.72, 1.0], mat::PAINT);
    let blue_lit = with([0.16, 0.44, 0.88, 1.0], mat::BACKLIT);
    let white = with([0.96, 0.96, 0.94, 1.0], mat::PAINT);
    let white_lit = with([0.98, 0.98, 0.96, 1.0], mat::BACKLIT);
    let stripe = with([0.92, 0.92, 0.88, 1.0], mat::PAINT);
    let yellow = with([0.92, 0.76, 0.16, 1.0], mat::PAINT);
    let stop_col = with([0.82, 0.81, 0.77, 1.0], mat::CONCRETE);
    // Solid threshold pavement apron (top at 0.016 so post-fit y > 0.0095 keeps street-level cars flush without wheel stilts).
    m.block(v(-0.98, 0.0, -0.98), v(0.98, 0.016, 0.98), with([0.60, 0.59, 0.56, 1.0], mat::PAVING));
    m.block(v(-0.46, 0.014, zf), v(0.46, 0.018, 0.99), LOT);
    let car = |m: &mut Mesh, k: usize, style: u8, x: f32, y: f32, z: f32, yaw: f32| {
        let paint = LOT_CAR_PAINT[(k * 7 + 3) % LOT_CAR_PAINT.len()];
        m.append(&motor::parked_car(style, paint), yaw, v(x, y, z));
    };
    let quarter = std::f32::consts::FRAC_PI_2;
    let pi = std::f32::consts::PI;
    if open {
        let c = with([0.75, 0.74, 0.70, 1.0], mat::CONCRETE);
        let c_cap = with([0.83, 0.82, 0.78, 1.0], mat::CONCRETE);
        let shade = with([0.24, 0.25, 0.27, 1.0], mat::CONCRETE);
        let ramp_col = with([0.52, 0.52, 0.50, 1.0], mat::CONCRETE);
        // Painted entry/exit lane center line on the street apron.
        m.block(v(-0.008, 0.018, zf + 0.02), v(0.008, 0.020, 0.98), yellow);
        for k in 0..=DECKS {
            let y = k as f32 * H;
            m.cuboid(v(-hx, (y - 0.018).max(0.0), zb), v(hx, y + 0.008, zf), c, LOT);
            // Warm fluorescent soffit light strips near the outer fascia of each deck so decks glow warmly at night.
            if k >= 1 {
                let ly = y - 0.024;
                for x in [-0.62f32, -0.22, 0.18, 0.50] {
                    m.block(v(x - 0.075, ly, zf - 0.10), v(x + 0.075, y - 0.016, zf - 0.05), LANTERN);
                    m.block(v(x - 0.075, ly, zb + 0.05), v(x + 0.075, y - 0.016, zb + 0.10), LANTERN);
                }
                for z in [-0.36f32, 0.06, 0.42] {
                    m.block(v(-hx + 0.05, ly, z - 0.07), v(-hx + 0.10, y - 0.016, z + 0.07), LANTERN);
                    m.block(v(hx - 0.10, ly, z - 0.07), v(hx - 0.05, y - 0.016, z + 0.07), LANTERN);
                }
                // Perimeter spandrel parapets + coping + steel safety rail above.
                for (a, b) in [
                    ((-hx, zf - 0.024), (hx, zf)),
                    ((-hx, zb), (hx, zb + 0.024)),
                    ((-hx, zb), (-hx + 0.024, zf)),
                    ((hx - 0.024, zb), (hx, zf)),
                ] {
                    m.block(v(a.0, y, a.1), v(b.0, y + 0.048, b.1), c);
                    m.block(v(a.0 - 0.003, y + 0.048, a.1 - 0.003), v(b.0 + 0.003, y + 0.056, b.1 + 0.003), c_cap);
                }
                // Guard cable / safety rail along all 4 sides above the parapet.
                let ry = y + 0.076;
                m.block(v(-hx + 0.01, ry, zf - 0.016), v(0.64, ry + 0.007, zf - 0.008), IRON);
                m.block(v(-hx + 0.01, ry, zb + 0.008), v(hx - 0.01, ry + 0.007, zb + 0.016), IRON);
                m.block(v(-hx + 0.008, ry, zb + 0.01), v(-hx + 0.016, ry + 0.007, zf - 0.01), IRON);
                m.block(v(hx - 0.016, ry, zb + 0.01), v(hx - 0.008, ry + 0.007, 0.56), IRON);
            }
        }
        // Structural perimeter columns.
        for i in 0..6 {
            let x = -hx + 0.03 + (2.0 * hx - 0.06) * i as f32 / 5.0;
            for z in [zb + 0.03, zf - 0.03] {
                m.block(v(x - 0.020, 0.0, z - 0.020), v(x + 0.020, top + 0.056, z + 0.020), c);
            }
        }
        for i in 1..5 {
            let z = zb + 0.03 + (zf - zb - 0.06) * i as f32 / 5.0;
            for x in [-hx + 0.03, hx - 0.03] {
                m.block(v(x - 0.020, 0.0, z - 0.020), v(x + 0.020, top + 0.056, z + 0.020), c);
            }
        }
        // Recessed shadowed core + visible sloped concrete ramps rising between decks.
        m.block(v(-0.28, 0.0, -0.34), v(0.24, top - 0.018, 0.24), shade);
        for k in 0..DECKS {
            let y0 = k as f32 * H + 0.008;
            let y1 = (k + 1) as f32 * H + 0.008;
            let (za, zb_r) = if k % 2 == 0 { (-0.34f32, 0.24f32) } else { (0.24f32, -0.34f32) };
            // Sloped concrete ramp slab on the west bay (-0.54..-0.28)
            m.quad_out(v(-0.54, y0, za), v(-0.28, y0, za), v(-0.28, y1, zb_r), v(-0.54, y1, zb_r), ramp_col, v(-0.41, y0 - 0.5, 0.0));
            m.quad_out(v(-0.54, y0 - 0.018, za), v(-0.54, y1 - 0.018, zb_r), v(-0.28, y1 - 0.018, zb_r), v(-0.28, y0 - 0.018, za), c, v(-0.41, y1 + 0.5, 0.0));
            // Sloped concrete ramp slab on the east bay (0.24..0.48) going the opposite way
            m.quad_out(v(0.24, y0, zb_r), v(0.48, y0, zb_r), v(0.48, y1, za), v(0.24, y1, za), ramp_col, v(0.36, y0 - 0.5, 0.0));
        }
        // True-scale parked cars around every open deck (1..DECKS), well clear of parapets & stair tower.
        for k in 1..DECKS {
            let y = k as f32 * H + 0.008;
            // Front bays (7 stalls, stopping well before stair tower at x = 0.62)
            for i in 0..7 {
                let x = -0.68 + 0.19 * i as f32;
                m.block(v(x - 0.095, y, zf - 0.30), v(x - 0.091, y + 0.002, zf - 0.04), stripe);
                if (i * 5 + k * 3) % 4 != 0 {
                    let yaw = if (i + k) % 3 == 0 { pi } else { 0.0 };
                    car(m, i + k * 13, ((i + k * 2) % 4) as u8, x, y, zf - 0.17, yaw);
                }
            }
            // Back bays (8 stalls)
            for i in 0..8 {
                let x = -0.68 + 0.19 * i as f32;
                m.block(v(x - 0.095, y, zb + 0.04), v(x - 0.091, y + 0.002, zb + 0.30), stripe);
                if (i * 3 + k * 5) % 4 != 0 {
                    let yaw = if (i + k) % 2 == 0 { pi } else { 0.0 };
                    car(m, i + k * 13 + 5, ((i * 3 + k) % 4) as u8, x, y, zb + 0.17, yaw);
                }
            }
            // Left & right flank bays (clear of front & back rows and stair tower)
            for i in 0..5 {
                let z = -0.40 + 0.195 * i as f32;
                if (i * 3 + k * 5) % 4 != 0 {
                    let yaw = if (i + k) % 2 == 0 { -quarter } else { quarter };
                    car(m, i + k * 11 + 7, ((i + k) % 4) as u8, -hx + 0.17, y, z, yaw);
                }
                if i < 4 && (i * 5 + k * 2) % 4 != 0 {
                    let yaw = if (i + k) % 2 == 0 { quarter } else { -quarter };
                    car(m, i + k * 11 + 2, ((i * 2 + k + 1) % 4) as u8, hx - 0.17, y, z, yaw);
                }
            }
        }
        // Roof deck: ramp emergence parapet + dark sloped asphalt ramp cover, painted stalls, wheel stops, cars & light poles.
        let ry = top + 0.008;
        // Concrete ramp opening curb & sheltered concrete canopy hood so it reads cleanly in summer & snow
        m.block(v(-0.56, ry, -0.34), v(-0.26, ry + 0.072, -0.31), c);
        m.block(v(-0.56, ry, -0.34), v(-0.53, ry + 0.072, 0.24), c);
        m.block(v(-0.29, ry, -0.34), v(-0.26, ry + 0.072, 0.24), c);
        m.quad_out(v(-0.53, ry + 0.003, 0.22), v(-0.29, ry + 0.003, 0.22), v(-0.29, ry - 0.065, -0.30), v(-0.53, ry - 0.065, -0.30), LOT, v(-0.41, ry - 0.5, 0.0));
        m.block(v(-0.56, ry + 0.072, -0.34), v(-0.26, ry + 0.095, -0.10), c_cap);
        // Back roof row (8 bays at z = -0.74)
        for i in 0..8 {
            let x = -0.68 + 0.19 * i as f32;
            m.block(v(x - 0.095, ry, zb + 0.04), v(x - 0.091, ry + 0.003, zb + 0.31), stripe);
            m.block(v(x - 0.048, ry, zb + 0.055), v(x + 0.048, ry + 0.014, zb + 0.075), stop_col);
            if (i * 7 + 1) % 4 != 0 {
                let yaw = if i % 3 == 0 { 0.0 } else { pi };
                car(m, i + 101, (i % 4) as u8, x, ry, zb + 0.18, yaw);
            }
        }
        m.block(v(0.745, ry, zb + 0.04), v(0.749, ry + 0.003, zb + 0.31), stripe);
        // Center-right roof row (5 bays at z = -0.06, clear of ramp opening)
        for i in 0..5 {
            let x = -0.08 + 0.19 * i as f32;
            m.block(v(x - 0.095, ry, -0.20), v(x - 0.091, ry + 0.003, 0.08), stripe);
            m.block(v(x - 0.048, ry, -0.18), v(x + 0.048, ry + 0.014, -0.16), stop_col);
            if (i * 5 + 2) % 3 != 0 {
                let yaw = if i % 2 == 0 { 0.0 } else { pi };
                car(m, i + 119, ((i + 1) % 4) as u8, x, ry, -0.06, yaw);
            }
        }
        m.block(v(0.775, ry, -0.20), v(0.779, ry + 0.003, 0.08), stripe);
        // Front roof row (6 bays at z = 0.66, stopping cleanly before stair tower)
        for i in 0..6 {
            let x = -0.68 + 0.19 * i as f32;
            m.block(v(x - 0.095, ry, zf - 0.31), v(x - 0.091, ry + 0.003, zf - 0.04), stripe);
            m.block(v(x - 0.048, ry, zf - 0.075), v(x + 0.048, ry + 0.014, zf - 0.055), stop_col);
            if (i * 7 + 3) % 4 != 0 {
                let yaw = if i % 3 == 1 { pi } else { 0.0 };
                car(m, i + 137, ((i + 2) % 4) as u8, x, ry, zf - 0.18, yaw);
            }
        }
        m.block(v(0.365, ry, zf - 0.31), v(0.369, ry + 0.003, zf - 0.04), stripe);
        // Rooftop twin-head lamp standards (glow warmly at night).
        for (lx, lz) in [(-0.84f32, -0.36f32), (0.84, -0.36), (-0.84, 0.36)] {
            m.block(v(lx - 0.008, ry, lz - 0.008), v(lx + 0.008, ry + 0.24, lz + 0.008), IRON);
            m.block(v(lx - 0.042, ry + 0.235, lz - 0.010), v(lx + 0.042, ry + 0.248, lz + 0.010), IRON);
            for sx in [-0.030f32, 0.030] {
                m.block(v(lx + sx - 0.012, ry + 0.228, lz - 0.008), v(lx + sx + 0.012, ry + 0.236, lz + 0.008), LANTERN);
            }
        }
        // Ground-floor entrance & exit portal with attendant booth and striped barrier gates.
        m.quad_out(v(-0.44, 0.008, zf + 0.002), v(0.44, 0.008, zf + 0.002), v(0.44, H - 0.020, zf + 0.002), v(-0.44, H - 0.020, zf + 0.002), dark, v(0.0, 0.1, 0.0));
        // Central concrete island + pay booth
        m.cuboid(v(-0.062, 0.008, zf - 0.04), v(0.062, 0.068, zf + 0.055), c, c);
        m.cuboid(v(-0.056, 0.068, zf - 0.034), v(0.056, 0.128, zf + 0.048), WINDOW, c_cap);
        m.block(v(-0.072, 0.128, zf - 0.044), v(0.072, 0.140, zf + 0.062), blue);
        // Yellow protective bollards & red/white striped barrier arms (entry arm lowered, exit raised)
        for bx in [-0.43f32, -0.075, 0.075, 0.43] {
            m.cylinder(bx, zf + 0.035, 0.008, 0.058, 0.011, 6, yellow, yellow);
        }
        let red_arm = with([0.82, 0.16, 0.14, 1.0], mat::PAINT);
        for seg in 0..4 {
            let xa = -0.39 + 0.076 * seg as f32;
            let col = if seg % 2 == 0 { red_arm } else { white };
            m.block(v(xa, 0.046, zf + 0.028), v(xa + 0.074, 0.056, zf + 0.036), col);
        }
        m.beam(v(0.09, 0.050, zf + 0.032), v(0.32, 0.132, zf + 0.032), 0.006, red_arm);
        // Glass stair & elevator tower at the front-right corner.
        let (x0, x1, t) = (0.64, 0.95, top + 0.18);
        m.cuboid(v(x0, 0.0, 0.56), v(x1, t, 0.90), c, c_cap);
        m.windows(v(x0, 0.0, 0.56), v(x1, t, 0.90), DECKS, 2, 4, WINDOW);
        m.block(v(x0 - 0.010, t, 0.55), v(x1 + 0.010, t + 0.018, 0.91), c_cap);
        // Framed illuminated blue P sign above the stair tower.
        m.block(v(0.58, t + 0.018, 0.70), v(0.98, t + 0.30, 0.78), blue);
        for (z, side) in [(0.781f32, 1.0f32), (0.699, -1.0)] {
            m.quad_out(
                v(0.59, t + 0.032, z),
                v(0.97, t + 0.032, z),
                v(0.97, t + 0.288, z),
                v(0.59, t + 0.288, z),
                blue_lit,
                v(0.78, t + 0.15, 0.74 - side * 0.1),
            );
        }
        m.block(v(0.57, t + 0.018, 0.695), v(0.99, t + 0.032, 0.785), white);
        m.block(v(0.57, t + 0.288, 0.695), v(0.99, t + 0.302, 0.785), white);
        for (z, side) in [(0.784f32, 1.0f32), (0.696, -1.0)] {
            for (a, b, y0, y1) in [
                (-0.08f32, -0.042f32, 0.055f32, 0.265f32),
                (-0.042, 0.072, 0.228, 0.265),
                (-0.042, 0.072, 0.136, 0.172),
                (0.048, 0.086, 0.150, 0.250),
            ] {
                let (a, b) = (0.78 + side * a, 0.78 + side * b);
                m.quad_out(v(a, t + y0, z), v(b, t + y0, z), v(b, t + y1, z), v(a, t + y1, z), white_lit, v(0.78, t + 0.15, 0.74));
            }
        }
    } else {
        let brick = darken(BRICKS[1], 0.95);
        let stone = with([0.80, 0.76, 0.66, 1.0], mat::STONE);
        m.cuboid(v(-hx, 0.0, zb), v(hx, top, zf), brick, TAR);
        m.windows(v(-hx, H, zb), v(hx, top, zf), DECKS - 1, 9, 9, WINDOW);
        // Stone belt course, dentil cornice, stepped front parapet, and brick pilasters.
        m.block(v(-hx - 0.014, H - 0.012, zb - 0.014), v(hx + 0.014, H + 0.014, zf + 0.014), stone);
        m.block(v(-hx - 0.028, top, zb - 0.028), v(hx + 0.028, top + 0.032, zf + 0.028), stone);
        m.cuboid(v(-hx, top + 0.032, zf - 0.045), v(hx, top + 0.076, zf), brick, stone);
        m.cuboid(v(-0.36, top + 0.076, zf - 0.045), v(0.36, top + 0.158, zf), brick, stone);
        m.block(v(-0.38, top + 0.158, zf - 0.052), v(0.38, top + 0.174, zf + 0.008), stone);
        for x in [-0.90f32, -0.46, 0.46, 0.90] {
            m.block(v(x - 0.032, 0.0, zf), v(x + 0.032, top, zf + 0.020), brick);
        }
        // Two generous framed vehicle portals with stone lintels & warm entry sconces.
        for x in [-0.23f32, 0.23] {
            m.block(v(x - 0.185, 0.0, zf - 0.004), v(x + 0.185, H - 0.012, zf + 0.014), stone);
            m.quad_out(v(x - 0.165, 0.008, zf + 0.016), v(x + 0.165, 0.008, zf + 0.016), v(x + 0.165, H - 0.028, zf + 0.016), v(x - 0.165, H - 0.028, zf + 0.016), dark, v(0.0, 0.1, 0.0));
        }
        for lx in [-0.43f32, 0.0, 0.43] {
            m.block(v(lx - 0.012, 0.115, zf + 0.016), v(lx + 0.012, 0.145, zf + 0.036), LANTERN);
        }
        // Two true-scale classic 1930s cars sitting cleanly on the solid 0.016 apron (no wheel stilts on slopes!).
        car(m, 4, motor::PARKED_CLASSIC, -0.23, 0.016, zf - 0.01, 0.0);
        car(m, 9, motor::PARKED_CLASSIC, 0.62, 0.016, zf + 0.085, quarter);
        // Vintage painted GARAGE signboard over the portals.
        m.block(v(-0.44, H + 0.018, zf), v(0.44, H + 0.082, zf + 0.032), with([0.12, 0.20, 0.16, 1.0], mat::PAINT));
        for k in 0..6 {
            let x = -0.31 + 0.124 * k as f32;
            m.block(v(x - 0.036, H + 0.030, zf + 0.032), v(x + 0.036, H + 0.068, zf + 0.037), with([0.90, 0.76, 0.36, 1.0], mat::PAINT));
        }
        // Car-lift headhouse and pitched glass roof monitor skylight.
        m.cuboid(v(0.30, top, -0.60), v(0.66, top + 0.17, -0.24), brick, TAR);
        m.block(v(0.28, top + 0.17, -0.62), v(0.68, top + 0.188, -0.22), stone);
        m.cuboid(v(-0.68, top, -0.52), v(0.08, top + 0.06, -0.28), stone, TAR);
        m.gable(-0.68, -0.52, 0.08, -0.28, top + 0.06, 0.06, false, WINDOW, stone);
    }
    fit(m, from, w, d);
}
