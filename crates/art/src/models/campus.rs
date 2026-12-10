//! The college (2 by 2) as its campus grows, one era's buildings at each
//! refit (`era_world::modern::tech_name`): the domed hall it was endowed
//! with; then a quadrangle of collegiate-gothic halls and a library with a
//! clock tower; dormitories for the postwar boom; a concrete research
//! tower; a glass computer centre; and a tech incubator, with solar panels
//! on the dormitory roofs.
//!
//! Built at true size, 2 by 2 units with the front at +1, then fitted into
//! the unit square like the landmarks (`civic::fit`).

use super::civic::{arched_window, colonnade, fit, tower_clocks};
use super::*;

const MARBLE: Rgba = with([0.90, 0.88, 0.83, 1.0], mat::STONE);
const BUFF: Rgba = with([0.76, 0.68, 0.54, 1.0], mat::STONE);
const DOME: Rgba = with([0.42, 0.58, 0.52, 1.0], mat::METAL);
const RIBBED: Rgba = with([0.50, 0.49, 0.46, 1.0], mat::CONCRETE);
// Tinted curtain walling and solar panels: dark by night but for the
// windows in them (glass would light up whole).
const CURTAIN: Rgba = with([0.20, 0.32, 0.38, 1.0], mat::METAL);
const LOBBY: Rgba = with([0.52, 0.64, 0.72, 1.0], mat::GLASS);
const CEDAR: Rgba = with([0.62, 0.44, 0.28, 1.0], mat::PLANKS);
const PANEL: Rgba = with([0.10, 0.14, 0.26, 1.0], mat::METAL);

/// Where each building stands (x0, z0, x1, z1), and the stage (the
/// college's technology) that puts it up.
const OLD_MAIN: [f32; 4] = [-0.44, 0.2, 0.44, 0.86];
const HALL_W: [f32; 4] = [-0.96, -0.45, -0.62, 0.36];
const HALL_E: [f32; 4] = [0.62, -0.45, 0.96, 0.36];
const LIBRARY: [f32; 4] = [-0.44, -0.96, 0.44, -0.54];
const DORM_W: [f32; 4] = [-0.97, -0.97, -0.58, -0.53];
const DORM_E: [f32; 4] = [0.58, -0.97, 0.97, -0.53];
const LABS: [f32; 4] = [-0.97, 0.5, -0.6, 0.96];
const COMPUTING: [f32; 4] = [0.66, 0.6, 0.97, 0.96];
const INCUBATOR: [f32; 4] = [0.5, 0.4, 0.97, 0.55];

/// The campus at stage `stage` (its technology, 1 to 6).
pub(super) fn college(m: &mut Mesh, stage: u8) {
    let from = m.positions.len();
    let mut stands: Vec<[f32; 4]> = vec![OLD_MAIN];
    old_main(m);
    flagpole(m, -0.3, 0.93, 0.5, [0.20, 0.30, 0.70, 1.0]);
    if stage >= 2 {
        hall(m, HALL_W, HALL_W[2]);
        hall(m, HALL_E, HALL_E[0]);
        library(m);
        stands.extend([HALL_W, HALL_E, LIBRARY]);
    }
    if stage >= 3 {
        dorm(m, DORM_W, stage >= 6);
        dorm(m, DORM_E, stage >= 6);
        stands.extend([DORM_W, DORM_E]);
    }
    if stage >= 4 {
        labs(m);
        stands.push(LABS);
    }
    if stage >= 5 {
        computing(m);
        stands.push(COMPUTING);
    }
    if stage >= 6 {
        incubator(m);
        stands.push(INCUBATOR);
    }
    // Trees on the lawns and in the quad, wherever nothing stands.
    let trees = [
        (-0.72, 0.72, 0u8), (0.74, 0.7, 1), (-0.8, 0.42, 2), (0.8, 0.44, 0), (-0.4, 0.08, 1), (0.4, 0.1, 2), (-0.4, -0.42, 0), (0.42, -0.4, 1),
        (-0.76, -0.76, 2), (0.76, -0.74, 0), (-0.8, -0.18, 1), (0.8, -0.16, 2), (-0.3, -0.8, 0), (0.3, -0.78, 1), (-0.54, 0.8, 1),
    ];
    for (x, z, t) in trees {
        if stands.iter().all(|b| x < b[0] - 0.07 || x > b[2] + 0.07 || z < b[1] - 0.07 || z > b[3] + 0.07) {
            tree(m, t, x, z, 1.0);
        }
    }
    fit(m, from, 2.0, 2.0);
}

/// The hall the college was endowed with: marble, a portico of six
/// columns under a pediment, and a green dome on a drum.
fn old_main(m: &mut Mesh) {
    let (x0, z0, x1, z1, h) = (-0.42, 0.2, 0.42, 0.56, 0.4);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), MARBLE, rgb(0.6, 0.6, 0.58));
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 3, 7, 3, WINDOW);
    m.block(v(x0 - 0.012, h - 0.026, z0 - 0.012), v(x1 + 0.012, h, z1 + 0.012), MARBLE);
    door(m, 0.0, z1, 0.08, 0.15, DARK_WOOD);
    // The portico, up three steps.
    let (pz0, pz1) = (z1, z1 + 0.2);
    m.block(v(-0.3, 0.0, pz0), v(0.3, 0.045, pz1), MARBLE);
    for k in 0..3 {
        let o = 0.025 * (k + 1) as f32;
        m.block(v(-0.3, 0.0, pz1), v(0.3, 0.045 - 0.015 * k as f32, pz1 + o), MARBLE);
    }
    colonnade(m, -0.26, 0.26, 6, pz1 - 0.03, 0.045, 0.34, 0.022, MARBLE);
    m.block(v(-0.3, 0.34, pz0), v(0.3, 0.38, pz1), MARBLE);
    m.gable(-0.3, pz0, 0.3, pz1, 0.38, 0.09, true, rgb(0.55, 0.55, 0.55), MARBLE);
    // The drum and dome.
    let dz = 0.36;
    m.cylinder(0.0, dz, h, h + 0.1, 0.13, 14, MARBLE, MARBLE);
    for k in 0..7 {
        let a = k as f32 / 7.0 * std::f32::consts::TAU;
        m.block(v(0.132 * a.cos() - 0.008, h + 0.02, dz + 0.132 * a.sin() - 0.008), v(0.132 * a.cos() + 0.008, h + 0.09, dz + 0.132 * a.sin() + 0.008), TRIM);
    }
    m.sphere(v(0.0, h + 0.1, dz), [0.13, 0.12, 0.13], DOME, 14, 7);
    m.cylinder(0.0, dz, h + 0.21, h + 0.26, 0.03, 8, MARBLE, MARBLE);
    m.cone(0.0, dz, h + 0.26, h + 0.3, 0.035, 8, DOME);
}

/// A collegiate-gothic hall along a side of the quad: buff stone under a
/// steep slate roof, buttresses along the quad, and a battlemented
/// entrance tower facing it.
fn hall(m: &mut Mesh, b: [f32; 4], quad_x: f32) {
    let [x0, z0, x1, z1] = b;
    let h = 0.3;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), BUFF, SLATE);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 3, 2, 7, WINDOW);
    m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.15, true, SLATE, BUFF);
    let out = if quad_x > 0.0 { -1.0 } else { 1.0 };
    for i in 0..=7 {
        let z = z0 + 0.02 + (z1 - z0 - 0.04) * i as f32 / 7.0;
        let (a, c) = if out > 0.0 { (quad_x, quad_x + 0.022) } else { (quad_x - 0.022, quad_x) };
        m.block(v(a, 0.0, z - 0.01), v(c, 0.22, z + 0.01), BUFF);
    }
    // The entrance tower, half out into the quad.
    let (tz, half, th) = (0.5 * (z0 + z1), 0.065, 0.42);
    let tx = quad_x + out * 0.03;
    m.cuboid(v(tx - half, 0.0, tz - half), v(tx + half, th, tz + half), BUFF, BUFF);
    m.windows(v(tx - half, 0.12, tz - half), v(tx + half, th - 0.04, tz + half), 2, 1, 1, WINDOW);
    for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        let (cx, cz) = (tx + dx * (half - 0.012), tz + dz * (half - 0.012));
        m.block(v(cx - 0.012, th, cz - 0.012), v(cx + 0.012, th + 0.03, cz + 0.012), BUFF);
    }
}

/// The library across the back of the quad: tall arched reading-room
/// windows, and the clock tower with its spire in the middle.
fn library(m: &mut Mesh) {
    let (x0, z0, x1, z1, h) = (LIBRARY[0], LIBRARY[1], LIBRARY[2], -0.66, 0.3);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), BUFF, SLATE);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 0, 2, WINDOW);
    m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.13, false, SLATE, BUFF);
    for i in 0..6 {
        let x = -0.36 + 0.144 * i as f32;
        if x.abs() > 0.1 {
            arched_window(m, x, 0.06, 0.05, 0.25, z1);
        }
    }
    let (tz, half, th) = (-0.62, 0.075, 0.66);
    m.cuboid(v(-half, 0.0, tz - half), v(half, th, tz + half), BUFF, BUFF);
    tower_clocks(m, 0.0, tz, half, th - 0.08, 0.045);
    door(m, 0.0, tz + half, 0.05, 0.11, DARK_WOOD);
    for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (cx, cz) = (dx * (half - 0.012), tz + dz * (half - 0.012));
        m.block(v(cx - 0.014, th, cz - 0.014), v(cx + 0.014, th + 0.05, cz + 0.014), BUFF);
        m.cone(cx, cz, th + 0.05, th + 0.09, 0.016, 4, SLATE);
    }
    m.cone(0.0, tz, th, th + 0.2, 0.06, 8, SLATE);
}

/// A dormitory: four storeys of red brick under a flat roof (with rows of
/// solar panels on it in the last era).
fn dorm(m: &mut Mesh, b: [f32; 4], solar: bool) {
    let [x0, z0, x1, z1] = b;
    let h = 0.44;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), BRICKS[2], TAR);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 4, 4, 4, WINDOW);
    for y in [0.11, 0.22, 0.33] {
        m.block(v(x0 - 0.004, y - 0.006, z0 - 0.004), v(x1 + 0.004, y, z1 + 0.004), STONE);
    }
    m.block(v(x0 - 0.006, h, z0 - 0.006), v(x1 + 0.006, h + 0.02, z1 + 0.006), STONE);
    if solar {
        let mid = 0.5 * (x0 + x1);
        for i in 0..3 {
            let zf = z1 - 0.05 - 0.13 * i as f32;
            let zb = zf - 0.08;
            m.quad_out(v(x0 + 0.04, h + 0.03, zf), v(x1 - 0.04, h + 0.03, zf), v(x1 - 0.04, h + 0.07, zb), v(x0 + 0.04, h + 0.07, zb), PANEL, v(mid, h - 0.3, zb - 0.1));
        }
    }
}

/// The research tower: eight storeys of ribbed concrete raised on stilts
/// over a glazed ground floor, plant on the roof.
fn labs(m: &mut Mesh) {
    let [x0, z0, x1, z1] = LABS;
    let (base, h) = (0.1, 0.76);
    m.cuboid(v(x0 + 0.04, 0.0, z0 + 0.04), v(x1 - 0.04, base, z1 - 0.04), LOBBY, RIBBED);
    for (x, z) in [(x0 + 0.02, z0 + 0.02), (x1 - 0.02, z0 + 0.02), (x0 + 0.02, z1 - 0.02), (x1 - 0.02, z1 - 0.02)] {
        m.block(v(x - 0.018, 0.0, z - 0.018), v(x + 0.018, base, z + 0.018), RIBBED);
    }
    m.cuboid(v(x0, base, z0), v(x1, h, z1), RIBBED, CONCRETE);
    m.windows(v(x0, base, z0), v(x1, h - 0.05, z1), 6, 4, 5, WINDOW);
    for i in 0..=8 {
        let x = x0 + (x1 - x0) * i as f32 / 8.0;
        m.block(v(x - 0.006, base, z1), v(x + 0.006, h, z1 + 0.024), RIBBED);
        m.block(v(x - 0.006, base, z0 - 0.024), v(x + 0.006, h, z0), RIBBED);
    }
    for i in 0..=10 {
        let z = z0 + (z1 - z0) * i as f32 / 10.0;
        m.block(v(x1, base, z - 0.006), v(x1 + 0.024, h, z + 0.006), RIBBED);
        m.block(v(x0 - 0.024, base, z - 0.006), v(x0, h, z + 0.006), RIBBED);
    }
    // A deep concrete band caps the fins.
    m.cuboid(v(x0 - 0.03, h - 0.05, z0 - 0.03), v(x1 + 0.03, h, z1 + 0.03), RIBBED, TAR);
    m.cuboid(v(x0 + 0.08, h, z0 + 0.1), v(x1 - 0.08, h + 0.07, z1 - 0.14), RIBBED, TAR);
}

/// The computer centre: three floors of tinted glass between white bands,
/// a dish on the roof.
fn computing(m: &mut Mesh) {
    let [x0, z0, x1, z1] = COMPUTING;
    let h = 0.36;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), CURTAIN, TAR);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 3, 5, 5, WINDOW);
    for y in [0.0, 0.12, 0.24, 0.345] {
        m.block(v(x0 - 0.005, y, z0 - 0.005), v(x1 + 0.005, y + 0.018, z1 + 0.005), TRIM);
    }
    let (dx, dz) = (x0 + 0.1, z0 + 0.12);
    m.cylinder(dx, dz, h, h + 0.05, 0.008, 6, TRIM, TRIM);
    m.sphere(v(dx, h + 0.065, dz), [0.055, 0.014, 0.055], TRIM, 12, 4);
}

/// The tech incubator: a cedar-clad shed with a sawtooth roof, solar
/// panels on its slopes and glass in its steps, and a glass link to the
/// computer centre.
fn incubator(m: &mut Mesh) {
    let [x0, z0, x1, z1] = INCUBATOR;
    let (h, rise) = (0.16, 0.06);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), CEDAR, TAR);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 1, 4, 2, WINDOW);
    let n = 3;
    let mid_z = 0.5 * (z0 + z1);
    for i in 0..n {
        let xa = x0 + (x1 - x0) * i as f32 / n as f32;
        let xb = x0 + (x1 - x0) * (i + 1) as f32 / n as f32;
        m.quad_out(v(xa, h, z0), v(xa, h, z1), v(xb, h + rise, z1), v(xb, h + rise, z0), PANEL, v(xb, h - 0.3, mid_z));
        m.quad_out(v(xb, h, z0), v(xb, h, z1), v(xb, h + rise, z1), v(xb, h + rise, z0), GLASS, v(xb - 1.0, h, mid_z));
        for z in [z0, z1] {
            let away = if z == z0 { z + 1.0 } else { z - 1.0 };
            m.tri_out(v(xa, h, z), v(xb, h, z), v(xb, h + rise, z), CEDAR, v(xb - 0.05, h + 0.02, away));
        }
    }
    m.block(v(0.76, 0.0, z1), v(0.88, 0.12, COMPUTING[1]), GLASS);
}
