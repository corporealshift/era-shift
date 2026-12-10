//! Power plants (`era_world::power::PLANTS`), each on a site two units
//! square (drawn as a unit square scaled up: x and z by 2, heights by
//! 1.35), its front (+z) on the street: the brick coal station with its
//! chimneys and coal heap, the hydro plant's powerhouse over its
//! penstocks and spillway, the oil station's banded stack and tanks, the
//! nuclear station's cooling tower and dome, the gas turbines' low sheds,
//! and the wind and solar farm. The poles and wires along the streets
//! until the lines go underground, and the wind farm's turning rotors.

use super::*;

pub const PLANT_KINDS: u8 = 6;
/// Rotor angles a wind turbine's blades are drawn at (a third of a turn
/// in that many steps: three blades repeat every third).
pub const ROTOR_STEPS: u8 = 6;

const BRICK_RED: Rgba = with([0.56, 0.27, 0.20, 1.0], mat::BRICK);
const BRICK_DARK: Rgba = with([0.42, 0.22, 0.18, 1.0], mat::BRICK);
const SOOT: Rgba = with([0.22, 0.21, 0.21, 1.0], mat::METAL);
const COAL_HEAP: Rgba = with([0.12, 0.12, 0.13, 1.0], mat::DIRT);
const CONC: Rgba = with([0.70, 0.69, 0.66, 1.0], mat::CONCRETE);
const CONC_DARK: Rgba = with([0.55, 0.54, 0.52, 1.0], mat::CONCRETE);
const STEEL: Rgba = with([0.55, 0.58, 0.60, 1.0], mat::METAL);
const TANK: Rgba = with([0.86, 0.86, 0.84, 1.0], mat::PAINT);
const ROOF_TAR: Rgba = with([0.25, 0.25, 0.26, 1.0], mat::TARROOF);
const GLASS_BLUE: Rgba = with([0.30, 0.42, 0.52, 1.0], mat::GLASS);
const PANEL: Rgba = with([0.07, 0.10, 0.22, 1.0], mat::GLASS);
const WHITE: Rgba = with([0.92, 0.92, 0.90, 1.0], mat::PAINT);
const BAND_RED: Rgba = with([0.78, 0.18, 0.14, 1.0], mat::PAINT);
const FOAM_W: Rgba = with([0.90, 0.94, 0.96, 1.0], mat::FOAM);
const WOOD: Rgba = with([0.42, 0.32, 0.22, 1.0], mat::PLANKS);
const INSULATOR: Rgba = with([0.60, 0.75, 0.80, 1.0], mat::GLASS);
const WIRE: Rgba = with([0.10, 0.10, 0.11, 1.0], mat::METAL);

pub(crate) fn plant(m: &mut Mesh, kind: u8) {
    match kind.min(PLANT_KINDS - 1) {
        0 => coal(m),
        1 => hydro(m),
        2 => oil(m),
        3 => nuclear(m),
        4 => gas(m),
        _ => wind_solar(m),
    }
}

/// Where each plant's stacks (or cooling tower) let out their smoke or
/// steam, in its unit square, and whether it's steam.
pub fn stacks(kind: u8) -> (&'static [[f32; 3]], bool) {
    match kind {
        0 => (&[[-0.32, 0.86, -0.3], [-0.12, 0.86, -0.3]], false),
        2 => (&[[0.3, 0.92, -0.28]], false),
        3 => (&[[-0.24, 0.66, -0.2]], true),
        4 => (&[[-0.1, 0.42, -0.28], [0.12, 0.42, -0.28]], false),
        _ => (&[], false),
    }
}

/// A transformer yard: a fenced gravel pad with transformers and a gantry.
fn switchyard(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32) {
    m.block(v(x0, 0.0, z0), v(x1, 0.006, z1), with([0.62, 0.60, 0.56, 1.0], mat::BALLAST));
    let n = (((x1 - x0) / 0.1).floor() as usize).max(1);
    for k in 0..n {
        let x = x0 + (k as f32 + 0.5) * (x1 - x0) / n as f32;
        let z = 0.5 * (z0 + z1);
        m.block(v(x - 0.025, 0.0, z - 0.03), v(x + 0.025, 0.05, z + 0.03), with([0.38, 0.42, 0.40, 1.0], mat::METAL));
        for dz in [-0.015f32, 0.015] {
            m.cylinder(x, z + dz, 0.05, 0.075, 0.006, 5, INSULATOR, INSULATOR);
        }
    }
    // The gantry over it.
    for x in [x0 + 0.01, x1 - 0.01] {
        m.beam(v(x, 0.0, z0 + 0.02), v(x, 0.12, z0 + 0.02), 0.005, STEEL);
        m.beam(v(x, 0.0, z1 - 0.02), v(x, 0.12, z1 - 0.02), 0.005, STEEL);
    }
    m.beam(v(x0 + 0.01, 0.12, z0 + 0.02), v(x1 - 0.01, 0.12, z0 + 0.02), 0.004, STEEL);
    m.beam(v(x0 + 0.01, 0.12, z1 - 0.02), v(x1 - 0.01, 0.12, z1 - 0.02), 0.004, STEEL);
}

/// A round stack from the ground, tapering a little, with a cap.
fn stack(m: &mut Mesh, x: f32, z: f32, h: f32, r: f32, side: Rgba, bands: Option<Rgba>) {
    m.cylinder(x, z, 0.0, 0.08, r * 1.3, 10, side, side);
    m.cylinder(x, z, 0.08, h, r, 10, side, SOOT);
    if let Some(b) = bands {
        let mut y = h - 0.03;
        for k in 0..4 {
            let c = if k % 2 == 0 { b } else { WHITE };
            m.cylinder(x, z, y - 0.05, y, r * 1.02, 10, c, c);
            y -= 0.05;
        }
    }
    m.cylinder(x, z, h - 0.012, h + 0.008, r * 1.15, 10, SOOT, SOOT);
}

/// A surface of revolution about (x, z): (height, radius) from the
/// bottom up.
fn lathe(m: &mut Mesh, x: f32, z: f32, profile: &[(f32, f32)], segs: usize, color: Rgba) {
    let pt = |k: usize, (y, r): (f32, f32)| {
        let a = k as f32 / segs as f32 * std::f32::consts::TAU;
        [x + r * a.cos(), y, z + r * a.sin()]
    };
    for w in profile.windows(2) {
        let inside = [x, 0.5 * (w[0].0 + w[1].0), z];
        for k in 0..segs {
            m.quad_out(pt(k, w[0]), pt(k + 1, w[0]), pt(k + 1, w[1]), pt(k, w[1]), color, inside);
        }
    }
}

/// The coal station (1895): a brick turbine hall with tall arched
/// windows on the street, the boiler house behind it, two chimneys, and
/// the coal heap with its hopper and conveyor.
fn coal(m: &mut Mesh) {
    m.cuboid(v(-0.44, 0.0, 0.02), v(0.2, 0.3, 0.42), BRICK_RED, ROOF_TAR);
    m.gable(-0.46, 0.0, 0.22, 0.44, 0.3, 0.08, false, with([0.30, 0.28, 0.28, 1.0], mat::SLATE), BRICK_RED);
    m.windows(v(-0.44, 0.0, 0.02), v(0.2, 0.3, 0.42), 1, 5, 3, with([0.85, 0.75, 0.45, 1.0], mat::GLASS));
    door(m, -0.12, 0.42, 0.1, 0.16, with([0.25, 0.22, 0.2, 1.0], mat::PAINT));
    // The boiler house, taller, behind.
    m.cuboid(v(-0.44, 0.0, -0.42), v(0.06, 0.4, 0.02), BRICK_DARK, ROOF_TAR);
    m.windows(v(-0.44, 0.0, -0.42), v(0.06, 0.4, 0.02), 2, 4, 3, with([0.55, 0.45, 0.3, 1.0], mat::GLASS));
    for &[x, h, z] in stacks(0).0 {
        stack(m, x, z, h, 0.035, BRICK_DARK, None);
    }
    // The coal heap, its hopper and the conveyor up to the boiler house.
    m.lump(v(0.3, 0.0, -0.22), [0.15, 0.1, 0.18], 7, COAL_HEAP);
    m.lump(v(0.36, 0.0, -0.02), [0.1, 0.07, 0.1], 3, COAL_HEAP);
    m.cuboid(v(0.18, 0.0, 0.18), v(0.3, 0.22, 0.3), SOOT, SOOT);
    m.beam(v(0.24, 0.22, 0.24), v(0.04, 0.36, -0.12), 0.012, SOOT);
    m.beam(v(0.24, 0.0, 0.24), v(0.24, 0.22, 0.24), 0.008, SOOT);
}

/// The hydro plant (1910): a concrete powerhouse with tall windows on
/// the street; behind it, over the bank, the intake deck with its gates
/// and the penstocks running down to the spillway at the water.
fn hydro(m: &mut Mesh) {
    m.cuboid(v(-0.42, 0.0, 0.04), v(0.42, 0.28, 0.42), CONC, ROOF_TAR);
    m.windows(v(-0.42, 0.0, 0.04), v(0.42, 0.28, 0.42), 1, 6, 3, GLASS_BLUE);
    m.cuboid(v(-0.44, 0.28, 0.02), v(0.44, 0.3, 0.44), CONC_DARK, CONC_DARK);
    door(m, 0.0, 0.42, 0.12, 0.17, with([0.25, 0.3, 0.32, 1.0], mat::METAL));
    // The intake deck and its gate hoists.
    m.cuboid(v(-0.46, 0.0, -0.3), v(0.46, 0.14, 0.04), CONC_DARK, CONC);
    for k in 0..4 {
        let x = -0.33 + 0.22 * k as f32;
        m.cuboid(v(x - 0.04, 0.14, -0.2), v(x + 0.04, 0.24, -0.1), STEEL, ROOF_TAR);
        // A penstock from the deck down to the spillway.
        m.beam(v(x, 0.1, -0.1), v(x, 0.03, -0.42), 0.025, with([0.30, 0.34, 0.33, 1.0], mat::METAL));
    }
    // The spillway apron at the back edge, the water foaming over it.
    m.block(v(-0.48, 0.0, -0.48), v(0.48, 0.05, -0.3), CONC_DARK);
    for k in 0..6 {
        let x = -0.4 + 0.16 * k as f32;
        m.block(v(x - 0.05, 0.05, -0.47), v(x + 0.05, 0.085, -0.4), FOAM_W);
    }
}

/// The oil station (1950): a steel and glass turbine hall, the boiler
/// block behind, a slender banded stack, and white oil tanks.
fn oil(m: &mut Mesh) {
    m.cuboid(v(-0.44, 0.0, 0.06), v(0.16, 0.26, 0.42), with([0.64, 0.62, 0.58, 1.0], mat::CONCRETE), ROOF_TAR);
    m.windows(v(-0.44, 0.0, 0.06), v(0.16, 0.26, 0.42), 2, 7, 4, GLASS_BLUE);
    door(m, -0.14, 0.42, 0.1, 0.12, with([0.3, 0.32, 0.34, 1.0], mat::METAL));
    m.cuboid(v(-0.44, 0.0, -0.4), v(0.16, 0.44, 0.06), with([0.50, 0.50, 0.50, 1.0], mat::METAL), ROOF_TAR);
    m.windows(v(-0.44, 0.0, -0.4), v(0.16, 0.44, 0.06), 3, 5, 4, with([0.4, 0.45, 0.5, 1.0], mat::GLASS));
    for &[x, h, z] in stacks(2).0 {
        stack(m, x, z, h, 0.032, CONC, Some(BAND_RED));
    }
    for (x, z) in [(0.32, 0.02), (0.32, 0.26)] {
        m.cylinder(x, z, 0.0, 0.14, 0.1, 14, TANK, with([0.78, 0.78, 0.76, 1.0], mat::PAINT));
        m.beam(v(x + 0.1, 0.0, z), v(x + 0.06, 0.14, z), 0.004, STEEL);
    }
    switchyard(m, -0.46, -0.48, -0.06, -0.41);
}

/// The nuclear station (1970): the cooling tower, the containment dome,
/// the turbine hall on the street.
fn nuclear(m: &mut Mesh) {
    let (cx, cz) = (stacks(3).0[0][0], stacks(3).0[0][2]);
    let tower = [(0.0, 0.25), (0.12, 0.2), (0.3, 0.155), (0.45, 0.14), (0.56, 0.15), (0.66, 0.17)];
    lathe(m, cx, cz, &tower, 20, with([0.78, 0.77, 0.74, 1.0], mat::CONCRETE));
    // Its inner face, seen over the rim.
    let inner: Vec<(f32, f32)> = tower.iter().rev().map(|&(y, r)| (y, r - 0.01)).collect();
    lathe(m, cx, cz, &inner, 20, CONC_DARK);
    // The dome.
    let (dx, dz) = (0.24, -0.18);
    m.cylinder(dx, dz, 0.0, 0.2, 0.15, 16, with([0.82, 0.82, 0.80, 1.0], mat::CONCRETE), CONC);
    m.sphere(v(dx, 0.2, dz), [0.15, 0.13, 0.15], with([0.84, 0.84, 0.82, 1.0], mat::CONCRETE), 16, 6);
    // The turbine hall and offices on the street.
    m.cuboid(v(-0.44, 0.0, 0.12), v(0.44, 0.2, 0.44), with([0.66, 0.68, 0.70, 1.0], mat::METAL), ROOF_TAR);
    m.windows(v(-0.44, 0.0, 0.12), v(0.44, 0.2, 0.44), 2, 10, 4, GLASS_BLUE);
    door(m, 0.0, 0.44, 0.12, 0.1, with([0.3, 0.32, 0.34, 1.0], mat::METAL));
    switchyard(m, 0.04, -0.48, 0.46, 0.02);
}

/// The gas turbine plant (1985): low metal-clad sheds, the heat recovery
/// boilers and their two short stacks, the switchyard.
fn gas(m: &mut Mesh) {
    let clad = with([0.74, 0.78, 0.80, 1.0], mat::METAL);
    m.cuboid(v(-0.44, 0.0, 0.12), v(0.3, 0.16, 0.42), clad, with([0.6, 0.64, 0.66, 1.0], mat::METAL));
    m.windows(v(-0.44, 0.0, 0.12), v(0.3, 0.16, 0.42), 1, 6, 2, GLASS_BLUE);
    door(m, -0.05, 0.42, 0.1, 0.1, with([0.2, 0.36, 0.55, 1.0], mat::PAINT));
    for &[x, h, z] in stacks(4).0 {
        m.cuboid(v(x - 0.08, 0.0, z - 0.02), v(x + 0.08, 0.24, z + 0.22), with([0.62, 0.66, 0.68, 1.0], mat::METAL), ROOF_TAR);
        stack(m, x, z, h, 0.03, STEEL, None);
    }
    switchyard(m, 0.16, -0.46, 0.46, 0.02);
}

/// The wind and solar farm (2000): two turbines' towers (their rotors
/// are drawn apart, turning) and rows of panels.
fn wind_solar(m: &mut Mesh) {
    for &(x, z) in &TURBINES {
        m.cylinder(x, z, 0.0, 0.02, 0.05, 10, CONC, CONC);
        lathe(m, x, z, &[(0.0, 0.022), (TURBINE_HUB, 0.011)], 10, WHITE);
        // The nacelle, facing the street.
        m.cuboid(v(x - 0.018, TURBINE_HUB - 0.016, z - 0.05), v(x + 0.018, TURBINE_HUB + 0.016, z + 0.03), WHITE, WHITE);
    }
    // Rows of panels on legs, tilted up to face the street, with a light
    // frame along each row's edges.
    let frame = with([0.70, 0.72, 0.74, 1.0], mat::METAL);
    for row in 0..4 {
        let z = 0.1 + 0.095 * row as f32;
        let (x0, x1) = (-0.46, 0.1);
        let (zf, zb, yf, yb) = (z + 0.03, z - 0.03, 0.02, 0.062);
        let mid = 0.5 * (x0 + x1);
        m.quad_out(v(x0, yf, zf), v(x1, yf, zf), v(x1, yb, zb), v(x0, yb, zb), PANEL, v(mid, -0.3, zb - 0.1));
        m.quad_out(v(x0, yf - 0.004, zf), v(x1, yf - 0.004, zf), v(x1, yb - 0.004, zb), v(x0, yb - 0.004, zb), STEEL, v(mid, 0.5, zf + 0.2));
        m.beam(v(x0, yf + 0.001, zf), v(x1, yf + 0.001, zf), 0.0025, frame);
        m.beam(v(x0, yb + 0.001, zb), v(x1, yb + 0.001, zb), 0.0025, frame);
        let n = 5;
        for k in 0..=n {
            let x = x0 + 0.01 + (x1 - x0 - 0.02) * k as f32 / n as f32;
            m.block(v(x - 0.003, 0.0, zf - 0.008), v(x + 0.003, yf, zf - 0.002), STEEL);
            m.block(v(x - 0.003, 0.0, zb + 0.002), v(x + 0.003, yb - 0.004, zb + 0.008), STEEL);
        }
    }
    m.cuboid(v(0.2, 0.0, 0.3), v(0.32, 0.08, 0.42), with([0.80, 0.82, 0.80, 1.0], mat::METAL), ROOF_TAR);
}

/// Where the wind farm's turbines stand, and their hub height.
pub const TURBINES: [(f32, f32); 2] = [(0.3, -0.24), (-0.22, -0.3)];
pub const TURBINE_HUB: f32 = 0.82;

/// A turbine's three blades about its hub, at step `k` of
/// `ROTOR_STEPS` (the hub at the origin, the blades turning in the
/// x-y plane).
pub(crate) fn rotor(m: &mut Mesh, k: u8) {
    m.sphere(v(0.0, 0.0, 0.02), [0.016, 0.016, 0.02], WHITE, 8, 4);
    let a0 = k as f32 / ROTOR_STEPS as f32 * std::f32::consts::TAU / 3.0;
    for b in 0..3 {
        let a = a0 + b as f32 * std::f32::consts::TAU / 3.0;
        let (s, c) = a.sin_cos();
        let tip = v(0.3 * c, 0.3 * s, 0.03);
        let root = v(0.0, 0.0, 0.03);
        let side = v(-0.018 * s, 0.018 * c, 0.0);
        m.quad_out(add(root, side), sub(root, side), sub(tip, scale(side, 0.3)), add(tip, scale(side, 0.3)), WHITE, v(0.0, 0.0, 0.0));
        m.quad_out(sub(root, side), add(root, side), add(tip, scale(side, 0.3)), sub(tip, scale(side, 0.3)), WHITE, v(0.0, 0.0, 0.06));
    }
}

/// A wooden power pole, its crossarm across the street (x), insulators
/// on top.
pub(crate) fn pole(m: &mut Mesh) {
    m.block(v(-0.008, 0.0, -0.008), v(0.008, 0.36, 0.008), WOOD);
    m.block(v(-0.065, 0.32, -0.006), v(0.065, 0.334, 0.006), WOOD);
    m.beam(v(-0.04, 0.29, 0.0), v(-0.008, 0.325, 0.0), 0.003, WOOD);
    m.beam(v(0.04, 0.29, 0.0), v(0.008, 0.325, 0.0), 0.003, WOOD);
    for x in WIRES {
        m.block(v(x - 0.004, 0.334, -0.004), v(x + 0.004, 0.346, 0.004), INSULATOR);
    }
}

/// Where the wires leave a pole: across it, and how high.
pub const WIRES: [f32; 3] = [-0.055, 0.0, 0.055];
pub const WIRE_Y: f32 = 0.344;

/// The wires between two poles: a unit length along z, sagging in the
/// middle (stretched to the span by its instance).
pub(crate) fn wires(m: &mut Mesh) {
    const N: usize = 6;
    const SAG: f32 = 0.02;
    for x in WIRES {
        let y = |i: usize| {
            let t = i as f32 / N as f32 - 0.5;
            WIRE_Y - SAG * (1.0 - 4.0 * t * t)
        };
        for i in 0..N {
            let (z0, z1) = (i as f32 / N as f32 - 0.5, (i + 1) as f32 / N as f32 - 0.5);
            // A flat ribbon each way: seen from the side and from above.
            let r = 0.0018;
            m.quad_out(v(x, y(i) - r, z0), v(x, y(i + 1) - r, z1), v(x, y(i + 1) + r, z1), v(x, y(i) + r, z0), WIRE, v(x + 1.0, y(i), z0));
            m.quad_out(v(x, y(i) - r, z0), v(x, y(i) + r, z0), v(x, y(i + 1) + r, z1), v(x, y(i + 1) - r, z1), WIRE, v(x - 1.0, y(i), z0));
            m.quad_out(v(x - r, y(i), z0), v(x + r, y(i), z0), v(x + r, y(i + 1), z1), v(x - r, y(i + 1), z1), WIRE, v(x, y(i) - 1.0, z0));
            m.quad_out(v(x + r, y(i), z0), v(x - r, y(i), z0), v(x - r, y(i + 1), z1), v(x + r, y(i + 1), z1), WIRE, v(x, y(i) + 1.0, z0));
        }
    }
}
