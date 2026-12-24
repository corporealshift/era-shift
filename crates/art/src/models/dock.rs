//! What works on the piers of a port (`Model::Dock(k)`): cranes in their
//! parts (what stands, what turns, the jib), a container crane and its
//! trolley, the cargo they lift, and the barrows and trucks that carry it
//! to the sheds. `crate::dock` sets them to work.

use super::*;

/// A crane's portal, the house that turns on it, and its jib (drawn from
/// its heel out to 1 along +Z and up to 1, to be scaled), by era: steam,
/// electric, and today's.
pub const PORTAL: u8 = 0;
pub const HOUSE: u8 = 3;
pub const JIB: u8 = 6;
/// The container crane, astride a pier, its boom out over the ship (+Z);
/// the trolley hung under the boom; the spreader that grips a container.
pub const GANTRY: u8 = 9;
pub const TROLLEY: u8 = 10;
pub const SPREADER: u8 = 11;
pub const HOOK: u8 = 12;
/// An open hatch, to lay over a closed one; the arm that oil comes ashore
/// by, its riser.
pub const HOLD: u8 = 13;
pub const RISER: u8 = 14;
/// Cargo, hung from its hook at y = 0 (`load_height`): a tray of crates,
/// a net of sacks, barrels, a pallet; a grab, shut on its load and open;
/// a container (pale, to be tinted).
pub const CRATES: u8 = 15;
pub const SACKS: u8 = 16;
pub const BARRELS: u8 = 17;
pub const PALLET: u8 = 18;
pub const GRAB: u8 = 19;
pub const GRAB_OPEN: u8 = 20;
pub const BOX: u8 = 21;
/// What carries it (heading +Z): a hand cart, an electric truck, a
/// forklift, a container truck and a tipper; and a tipper's load.
pub const BARROW: u8 = 22;
pub const TRUCK: u8 = 23;
pub const FORKLIFT: u8 = 24;
pub const HAULER: u8 = 25;
pub const TIPPER: u8 = 26;
pub const HEAP: u8 = 27;
pub const KINDS: u8 = 28;

/// How high each portal's top is, and the heel of the jib over it.
pub const PORTAL_H: [f32; 3] = [0.13, 0.26, 0.30];
pub const HEEL: (f32, f32) = (0.05, 0.05);
/// The container crane's boom: its height, and how far it reaches out.
pub const BOOM: (f32, f32) = (0.80, 0.74);

/// How far under its hook a load's foot hangs.
pub fn load_height(k: u8) -> f32 {
    match k {
        CRATES => 0.115,
        SACKS => 0.095,
        BARRELS => 0.105,
        PALLET => 0.110,
        BOX => 0.112,
        _ => 0.10,
    }
}

const RUST_RED: Rgba = with([0.42, 0.16, 0.12, 1.0], mat::METAL);
const BLACK: Rgba = with([0.13, 0.13, 0.14, 1.0], mat::METAL);
const ORANGE: Rgba = with([0.84, 0.38, 0.14, 1.0], mat::METAL);
const BLUE_CRANE: Rgba = with([0.18, 0.42, 0.68, 1.0], mat::METAL);
const YELLOW: Rgba = with([0.92, 0.70, 0.10, 1.0], mat::PAINT);
const PALE: Rgba = with([0.90, 0.90, 0.86, 1.0], mat::PAINT);
const RAW: Rgba = with([0.70, 0.54, 0.34, 1.0], mat::PLANKS);
const SACKING: Rgba = with([0.70, 0.60, 0.42, 1.0], mat::PLAIN);
const CASK: Rgba = with([0.40, 0.25, 0.14, 1.0], mat::PLANKS);
const ROPE: Rgba = with([0.50, 0.42, 0.28, 1.0], mat::PLAIN);
const COAL: Rgba = with([0.14, 0.13, 0.13, 1.0], mat::BALLAST);

fn paint(era: usize) -> Rgba {
    [RUST_RED, ORANGE, BLUE_CRANE][era]
}

fn sling(m: &mut Mesh, x: f32, z: f32, y: f32) {
    for (sx, sz) in [(-x, -z), (x, -z), (x, z), (-x, z)] {
        m.beam(v(0.0, 0.0, 0.0), v(sx, y, sz), 0.0014, ROPE);
    }
}

pub(super) fn dock(m: &mut Mesh, k: u8) {
    match k {
        PORTAL..=2 => {
            let e = (k - PORTAL) as usize;
            let (c, h) = (paint(e), PORTAL_H[e]);
            let (x, z, r) = if e == 0 { (0.095, 0.08, 0.010) } else { (0.125, 0.10, 0.010) };
            let (tx, tz) = (0.06, 0.06);
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                m.beam(v(sx * x, 0.018, sz * z), v(sx * tx, h - 0.02, sz * tz), r, c);
                m.block(v(sx * x - 0.012, 0.0, sz * z - 0.022), v(sx * x + 0.012, 0.022, sz * z + 0.022), BLACK);
            }
            for s in [-1.0f32, 1.0] {
                m.beam(v(s * x, 0.03, -z), v(s * x, 0.03, z), 0.006, c);
                if e > 0 {
                    m.beam(v(s * x, 0.04, -z), v(s * tx, h - 0.03, tz), 0.004, c);
                    m.beam(v(s * x, 0.04, z), v(s * tx, h - 0.03, -tz), 0.004, c);
                }
            }
            m.block(v(-0.075, h - 0.024, -0.075), v(0.075, h - 0.006, 0.075), c);
            m.cylinder(0.0, 0.0, h - 0.006, h, 0.06, 12, BLACK, BLACK);
        }
        HOUSE..=5 => {
            let e = (k - HOUSE) as usize;
            let c = paint(e);
            m.cylinder(0.0, 0.0, 0.0, 0.012, 0.055, 12, BLACK, BLACK);
            if e == 0 {
                // The driver's hut, and the boiler behind it.
                m.block(v(-0.055, 0.012, -0.13), v(0.055, 0.022, 0.06), BLACK);
                m.cuboid(v(-0.048, 0.022, -0.045), v(0.048, 0.105, 0.05), RAW, RAW);
                m.block(v(-0.056, 0.105, -0.055), v(0.056, 0.113, 0.058), with([0.34, 0.36, 0.38, 1.0], mat::METAL));
                for x in [-0.049f32, 0.049] {
                    m.block(v(x - 0.001, 0.058, -0.02), v(x + 0.001, 0.092, 0.03), CAR_GLASS);
                }
                m.cylinder(0.0, -0.088, 0.022, 0.115, 0.036, 10, BLACK, BLACK);
                m.cylinder(0.0, -0.088, 0.115, 0.175, 0.011, 8, BLACK, BLACK);
                m.beam(v(0.0, 0.10, 0.03), v(0.0, 0.17, 0.0), 0.004, c);
            } else {
                m.cuboid(v(-0.055, 0.012, -0.13), v(0.055, 0.105, 0.03), c, darken(c, 0.85));
                m.block(v(-0.058, 0.020, -0.16), v(0.058, 0.075, -0.13), with([0.50, 0.50, 0.48, 1.0], mat::CONCRETE));
                // The cab at the front corner.
                m.cuboid(v(0.058, 0.020, -0.01), v(0.098, 0.085, 0.07), PALE, darken(PALE, 0.8));
                m.block(v(0.061, 0.042, 0.069), v(0.095, 0.078, 0.073), CAR_GLASS);
                m.block(v(0.097, 0.042, 0.005), v(0.100, 0.078, 0.062), CAR_GLASS);
                // The head frame the jib's ties go over.
                for x in [-0.03f32, 0.03] {
                    m.beam(v(x, 0.10, 0.02), v(0.0, 0.24, -0.05), 0.005, c);
                    m.beam(v(x, 0.10, -0.12), v(0.0, 0.24, -0.05), 0.004, c);
                }
            }
        }
        JIB..=8 => {
            let e = (k - JIB) as usize;
            let c = paint(e);
            // Two chords drawing together, laced; or a steam crane's
            // plain one.
            let w = |t: f32| 0.030 * (1.0 - 0.75 * t);
            let deep = |t: f32| 0.05 * (std::f32::consts::PI * t.clamp(0.02, 0.98)).sin();
            const N: usize = 8;
            for j in 0..N {
                let (a, b) = (j as f32 / N as f32, (j + 1) as f32 / N as f32);
                for s in [-1.0f32, 1.0] {
                    m.beam(v(s * w(a), a, a), v(s * w(b), b, b), 0.0045, c);
                    if e > 0 {
                        m.beam(v(s * w(a), a - deep(a), a + deep(a)), v(s * w(b), b - deep(b), b + deep(b)), 0.0035, c);
                        m.beam(v(s * w(a), a, a), v(s * w(b), b - deep(b), b + deep(b)), 0.0025, c);
                    }
                }
                let (p, q) = if j % 2 == 0 { (-1.0, 1.0) } else { (1.0, -1.0) };
                m.beam(v(p * w(a), a, a), v(q * w(b), b, b), 0.0025, c);
            }
            m.cylinder_x(-0.008, 0.008, 1.0, 1.0, 0.012, 8, BLACK, BLACK);
        }
        GANTRY => {
            let c = BLUE_CRANE;
            let (h, out) = BOOM;
            let (x, z, r) = (0.235, 0.13, 0.013);
            for sx in [-x, x] {
                for sz in [-z, z] {
                    m.beam(v(sx, 0.02, sz), v(sx, h + 0.02, sz), r, c);
                    m.block(v(sx - 0.018, 0.0, sz - 0.04), v(sx + 0.018, 0.028, sz + 0.04), BLACK);
                }
                m.beam(v(sx, 0.05, -z), v(sx, 0.05, z), 0.010, c);
                m.beam(v(sx, 0.30, -z), v(sx, h - 0.06, z), 0.007, c);
                m.beam(v(sx, 0.30, z), v(sx, h - 0.06, -z), 0.007, c);
            }
            for sz in [-z, z] {
                m.beam(v(-x, h + 0.02, sz), v(x, h + 0.02, sz), r, c);
                m.beam(v(-x, 0.32, sz), v(x, 0.32, sz), 0.010, c);
            }
            // The boom the trolley runs under, its mast and stays.
            for sx in [-0.05f32, 0.05] {
                m.beam(v(sx, h, -0.56), v(sx, h, out), 0.012, c);
                m.beam(v(sx, h + 0.02, z), v(sx, h + 0.25, z - 0.02), 0.009, c);
                m.beam(v(sx, h + 0.25, z - 0.02), v(sx, h + 0.01, out - 0.04), 0.004, STAY);
                m.beam(v(sx, h + 0.25, z - 0.02), v(sx, h + 0.01, 0.42), 0.004, STAY);
                m.beam(v(sx, h + 0.25, z - 0.02), v(sx, h + 0.01, -0.5), 0.004, STAY);
            }
            for j in 0..9 {
                let z = -0.55 + (out + 0.54) * j as f32 / 8.0;
                m.beam(v(-0.05, h, z), v(0.05, h, z), 0.006, c);
            }
            m.beam(v(-0.05, h + 0.25, z - 0.02), v(0.05, h + 0.25, z - 0.02), 0.008, c);
            // The machinery house.
            m.cuboid(v(-0.06, h + 0.014, -0.32), v(0.06, h + 0.10, -0.12), PALE, darken(PALE, 0.8));
        }
        TROLLEY => {
            m.block(v(-0.045, -0.022, -0.05), v(0.045, -0.012, 0.05), BLACK);
            m.cuboid(v(0.022, -0.075, -0.045), v(0.062, -0.022, 0.01), PALE, PALE);
            m.block(v(0.024, -0.066, 0.009), v(0.060, -0.036, 0.013), CAR_GLASS);
        }
        SPREADER => {
            for x in [-0.052f32, 0.052] {
                m.block(v(x - 0.005, -0.034, -0.145), v(x + 0.005, -0.024, 0.145), YELLOW);
            }
            for z in [-0.14f32, 0.0, 0.14] {
                m.block(v(-0.057, -0.034, z - 0.006), v(0.057, -0.024, z + 0.006), YELLOW);
            }
            for (x, z) in [(-0.05, -0.08), (0.05, -0.08), (0.05, 0.08), (-0.05, 0.08)] {
                m.beam(v(x * 0.4, 0.0, z * 0.4), v(x, -0.026, z), 0.0016, BLACK);
            }
            m.block(v(-0.022, -0.012, -0.034), v(0.022, 0.0, 0.034), BLACK);
        }
        HOOK => {
            m.cylinder(0.0, 0.0, -0.012, 0.012, 0.008, 8, BLACK, BLACK);
            m.beam(v(0.0, -0.012, 0.0), v(0.004, -0.024, 0.0), 0.0022, BLACK);
        }
        HOLD => {
            let dark = with([0.05, 0.05, 0.055, 1.0], mat::PLAIN);
            m.block(v(-0.10, 0.0, -0.065), v(0.10, 0.004, 0.065), dark);
            for s in [-1.0f32, 1.0] {
                m.block(v(s * 0.10 - 0.005, 0.0, -0.07), v(s * 0.10 + 0.005, 0.014, 0.07), BLACK);
                m.block(v(-0.105, 0.0, s * 0.065 - 0.005), v(0.105, 0.014, s * 0.065 + 0.005), BLACK);
            }
        }
        RISER => {
            let pipe = with([0.70, 0.72, 0.74, 1.0], mat::METAL);
            m.cylinder(0.0, 0.0, 0.0, 0.34, 0.016, 8, pipe, pipe);
            m.block(v(-0.035, 0.0, -0.035), v(0.035, 0.03, 0.035), BLACK);
            m.cylinder(0.0, 0.0, 0.30, 0.36, 0.024, 8, YELLOW, YELLOW);
            // A stair and rail to its valves.
            m.block(v(-0.05, 0.12, -0.05), v(0.05, 0.126, 0.05), BLACK);
            for (x, z) in [(-0.048, -0.048), (0.048, -0.048), (0.048, 0.048), (-0.048, 0.048)] {
                m.beam(v(x, 0.0, z), v(x, 0.17, z), 0.003, BLACK);
            }
        }
        CRATES => {
            sling(m, 0.042, 0.034, -0.05);
            m.block(v(-0.046, -0.115, -0.038), v(0.046, -0.109, 0.038), RAW);
            m.cuboid(v(-0.042, -0.109, -0.034), v(-0.002, -0.072, 0.004), RAW, darken(RAW, 1.1));
            m.cuboid(v(0.002, -0.109, -0.030), v(0.040, -0.066, 0.032), darken(RAW, 0.85), RAW);
            m.cuboid(v(-0.038, -0.109, 0.008), v(-0.006, -0.082, 0.034), darken(RAW, 0.92), RAW);
            m.cuboid(v(-0.036, -0.072, -0.028), v(-0.008, -0.050, 0.0), darken(RAW, 0.95), RAW);
        }
        SACKS => {
            sling(m, 0.036, 0.030, -0.052);
            for (j, (x, y, z)) in [(-0.02, -0.095, -0.015), (0.02, -0.095, -0.015), (-0.02, -0.095, 0.015), (0.02, -0.095, 0.015), (0.0, -0.079, -0.012), (0.0, -0.079, 0.014), (0.004, -0.064, 0.0)].into_iter().enumerate() {
                let c = darken(SACKING, 0.9 + 0.05 * (j % 4) as f32);
                ball(m, v(x, y + 0.010, z), [0.024, 0.011, 0.017], c);
            }
        }
        BARRELS => {
            sling(m, 0.034, 0.030, -0.05);
            m.block(v(-0.042, -0.105, -0.036), v(0.042, -0.100, 0.036), RAW);
            for (x, z) in [(-0.02, -0.017), (0.02, -0.017), (-0.02, 0.018), (0.02, 0.018)] {
                m.cylinder(x, z, -0.100, -0.058, 0.0165, 8, CASK, darken(CASK, 1.2));
                m.cylinder(x, z, -0.088, -0.083, 0.0175, 8, BLACK, BLACK);
                m.cylinder(x, z, -0.074, -0.069, 0.0175, 8, BLACK, BLACK);
            }
        }
        PALLET => {
            sling(m, 0.040, 0.036, -0.045);
            for x in [-0.034f32, 0.0, 0.034] {
                m.block(v(x - 0.005, -0.110, -0.038), v(x + 0.005, -0.103, 0.038), darken(RAW, 0.8));
            }
            m.block(v(-0.042, -0.103, -0.038), v(0.042, -0.099, 0.038), RAW);
            let carton = with([0.66, 0.52, 0.36, 1.0], mat::PLAIN);
            for (j, (x, z)) in [(-0.02, -0.018), (0.02, -0.018), (-0.02, 0.018), (0.02, 0.018)].into_iter().enumerate() {
                for l in 0..2 {
                    let y = -0.099 + 0.024 * l as f32;
                    m.block(v(x - 0.0185, y, z - 0.0165), v(x + 0.0185, y + 0.023, z + 0.0165), darken(carton, 0.88 + 0.06 * ((j + l) % 3) as f32));
                }
            }
        }
        GRAB | GRAB_OPEN => {
            let shut = k == GRAB;
            m.block(v(-0.03, -0.030, -0.014), v(0.03, -0.012, 0.014), YELLOW);
            m.beam(v(0.0, 0.0, 0.0), v(0.0, -0.02, 0.0), 0.003, BLACK);
            for s in [-1.0f32, 1.0] {
                // Each jaw: a scoop hinged at the head.
                let (tx, bx, by) = if shut { (0.045, 0.002, -0.10) } else { (0.070, 0.050, -0.092) };
                let (a, b) = (v(s * tx, -0.055, 0.0), v(s * bx, by, 0.0));
                m.beam(v(s * 0.026, -0.024, -0.026), v(s * tx, -0.055, -0.026), 0.003, YELLOW);
                m.beam(v(s * 0.026, -0.024, 0.026), v(s * tx, -0.055, 0.026), 0.003, YELLOW);
                let pts = [[a[0], a[1]], [b[0], b[1]], [s * if shut { 0.0 } else { 0.034 }, -0.052]];
                for z in [-0.032f32, 0.032] {
                    m.tri_out(v(pts[0][0], pts[0][1], z), v(pts[1][0], pts[1][1], z), v(pts[2][0], pts[2][1], z), BLACK, v(s * 0.03, -0.06, 0.0));
                }
                m.quad_out(v(a[0], a[1], -0.032), v(a[0], a[1], 0.032), v(b[0], b[1], 0.032), v(b[0], b[1], -0.032), BLACK, v(0.0, -0.05, 0.0));
            }
            if shut {
                ball(m, v(0.0, -0.055, 0.0), [0.040, 0.012, 0.030], COAL);
            }
        }
        BOX => {
            // (Its colour's the tint.)
            let c = with([0.96, 0.96, 0.96, 1.0], mat::METAL);
            m.cuboid(v(-0.0625, -0.112, -0.148), v(0.0625, -0.030, 0.148), c, darken(c, 0.9));
            for j in 0..9 {
                let z = -0.128 + 0.032 * j as f32;
                for s in [-1.0f32, 1.0] {
                    m.block(v(s * 0.0635 - 0.0015, -0.106, z - 0.006), v(s * 0.0635 + 0.0015, -0.036, z + 0.006), darken(c, 0.82));
                }
            }
            m.block(v(-0.0008, -0.108, -0.1505), v(0.0008, -0.034, -0.1480), darken(c, 0.4));
        }
        BARROW => {
            // A two-wheeled hand cart, its shafts back to who pushes it.
            m.block(v(-0.045, 0.028, -0.036), v(0.045, 0.034, 0.044), RAW);
            for x in [-0.036f32, 0.036] {
                m.beam(v(x, 0.032, -0.03), v(x * 0.45, 0.052, -0.085), 0.0028, darken(RAW, 0.8));
            }
            wheels(m, 0.044, &[0.006], 0.020);
        }
        TRUCK => {
            // Driven standing, at the back.
            let green = with([0.24, 0.36, 0.28, 1.0], mat::PAINT);
            m.block(v(-0.045, 0.022, -0.10), v(0.045, 0.036, 0.06), green);
            m.block(v(-0.044, 0.036, -0.068), v(0.044, 0.086, -0.058), green);
            m.block(v(-0.046, 0.036, -0.055), v(0.046, 0.040, 0.06), RAW);
            m.beam(v(0.02, 0.084, -0.066), v(0.02, 0.098, -0.082), 0.003, BLACK);
            wheels(m, 0.038, &[-0.075, 0.035], 0.016);
        }
        FORKLIFT => {
            m.block(v(-0.034, 0.018, -0.105), v(0.034, 0.050, -0.012), YELLOW);
            m.block(v(-0.034, 0.018, -0.120), v(0.034, 0.064, -0.100), BLACK);
            for (x, z) in [(-0.031, -0.100), (0.031, -0.100), (-0.031, -0.018), (0.031, -0.018)] {
                m.beam(v(x, 0.045, z), v(x, 0.135, z), 0.0028, BLACK);
            }
            m.block(v(-0.036, 0.133, -0.105), v(0.036, 0.138, -0.012), BLACK);
            for x in [-0.018f32, 0.018] {
                m.beam(v(x, 0.018, 0.0), v(x, 0.150, 0.0), 0.004, BLACK);
                m.block(v(x - 0.005, 0.030, 0.0), v(x + 0.005, 0.034, 0.085), BLACK);
            }
            wheels(m, 0.034, &[-0.090, -0.024], 0.018);
        }
        HAULER | TIPPER => {
            let paint = if k == HAULER { with([0.88, 0.88, 0.86, 1.0], mat::PAINT) } else { with([0.86, 0.52, 0.12, 1.0], mat::PAINT) };
            // The cab in front; its chassis or its body behind (the middle
            // of the load is over z = 0).
            m.cuboid(v(-0.05, 0.022, 0.158), v(0.05, 0.112, 0.235), paint, paint);
            m.block(v(-0.045, 0.066, 0.234), v(0.045, 0.102, 0.238), CAR_GLASS);
            for x in [-0.0505f32, 0.0505] {
                m.block(v(x - 0.001, 0.066, 0.172), v(x + 0.001, 0.100, 0.222), CAR_GLASS);
            }
            for x in [-0.03f32, 0.03] {
                m.block(v(x - 0.006, 0.026, -0.15), v(x + 0.006, 0.040, 0.16), BLACK);
            }
            if k == TIPPER {
                m.block(v(-0.058, 0.040, -0.12), v(0.058, 0.046, 0.145), paint);
                for s in [-1.0f32, 1.0] {
                    m.block(v(s * 0.057 - 0.003, 0.046, -0.12), v(s * 0.057 + 0.003, 0.092, 0.145), paint);
                    m.block(v(-0.058, 0.046, if s < 0.0 { -0.12 } else { 0.139 }), v(0.058, 0.092, if s < 0.0 { -0.114 } else { 0.145 }), paint);
                }
            }
            wheels(m, 0.045, &[-0.115, -0.075, 0.195], 0.020);
        }
        _ => {
            ball(m, v(0.0, 0.066, 0.012), [0.054, 0.034, 0.122], COAL);
        }
    }
}

const STAY: Rgba = with([0.66, 0.69, 0.72, 1.0], mat::METAL);
