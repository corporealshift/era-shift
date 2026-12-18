//! Homes and shops by setting, era and trade (`era_world::looks`): painted
//! Victorian row houses with bays; seventies garden apartments round a
//! pool; corner stores with flats over them; the postwar diner and
//! drive-in; cabins and their boathouses by the water; mansions on the
//! hills; company housing by the mills; and the porches and awnings a
//! street gets when money comes back to it.

use super::*;

/// Looks of each setting's homes and of corner stores.
pub const HOME_LOOKS: u8 = 4;

/// Painted-lady colours for wooden Victorian fronts.
const PAINTED: [Rgba; 6] = [
    with([0.62, 0.70, 0.56, 1.0], mat::SIDING),
    with([0.86, 0.72, 0.38, 1.0], mat::SIDING),
    with([0.80, 0.58, 0.58, 1.0], mat::SIDING),
    with([0.50, 0.60, 0.72, 1.0], mat::SIDING),
    with([0.92, 0.86, 0.70, 1.0], mat::SIDING),
    with([0.66, 0.58, 0.74, 1.0], mat::SIDING),
];
const PAINT_TRIM: [Rgba; 4] = [[0.95, 0.92, 0.84, 1.0], [0.98, 0.98, 0.96, 1.0], [0.48, 0.16, 0.18, 1.0], [0.18, 0.32, 0.24, 1.0]];
const DOORS: [Rgba; 4] = [[0.40, 0.12, 0.14, 1.0], [0.14, 0.24, 0.18, 1.0], [0.30, 0.20, 0.12, 1.0], [0.14, 0.18, 0.32, 1.0]];
const SHINGLE_DARK: Rgba = with([0.26, 0.22, 0.20, 1.0], mat::SHINGLE);
const WATER_BLUE: Rgba = with([0.30, 0.62, 0.78, 1.0], mat::WATER);
const LOG: Rgba = with([0.46, 0.32, 0.20, 1.0], mat::BARK);
const FIELDSTONE: Rgba = with([0.58, 0.56, 0.52, 1.0], mat::STONE);
const CHROME: Rgba = with([0.80, 0.82, 0.84, 1.0], mat::METAL);
const HEDGE: Rgba = with([0.20, 0.38, 0.18, 1.0], mat::FOLIAGE);

/// A pane of glass on a front (+Z) wall at z, with a sill under it (the
/// sill ends the run of glass, so each pane lights on its own at night).
fn pane(m: &mut Mesh, x0: f32, x1: f32, y0: f32, y1: f32, z: f32) {
    let e = 0.004;
    m.quad_out(v(x0, y0, z + e), v(x1, y0, z + e), v(x1, y1, z + e), v(x0, y1, z + e), WINDOW, v(0.5 * (x0 + x1), 0.5 * (y0 + y1), z - 1.0));
    m.block(v(x0 - 0.004, y0 - 0.008, z), v(x1 + 0.004, y0, z + 0.012), TRIM);
}

/// A pane on a side wall (facing +x when `out` > 0, -x otherwise) at x.
fn side_pane(m: &mut Mesh, x: f32, z0: f32, z1: f32, y0: f32, y1: f32, out: f32) {
    let e = 0.004 * out.signum();
    m.quad_out(v(x + e, y0, z0), v(x + e, y0, z1), v(x + e, y1, z1), v(x + e, y1, z0), WINDOW, v(x - out, 0.5 * (y0 + y1), 0.5 * (z0 + z1)));
    let (a, b) = if out > 0.0 { (x, x + 0.012) } else { (x - 0.012, x) };
    m.block(v(a, y0 - 0.008, z0 - 0.004), v(b, y0, z1 + 0.004), TRIM);
}

/// Mirror a mesh across x (a corner store with its corner on the left).
fn mirror_x(m: &mut Mesh, from: usize) {
    m.move_smoke(from, |p| [-p[0], p[1], p[2]]);
    for p in m.positions[from..].iter_mut() {
        p[0] = -p[0];
    }
    for n in m.normals[from..].iter_mut() {
        n[0] = -n[0];
    }
    for t in m.indices.chunks_mut(3) {
        if t.iter().all(|&i| i as usize >= from) {
            t.swap(1, 2);
        }
    }
}

// ------------------------------------------------------------ Victorian rows

/// Painted Victorian row houses: two or three narrow fronts, each with a
/// full-height bay, a stoop and a bracketed cornice or a steep gable.
pub(super) fn victorian(m: &mut Mesh, var: u8, lvl: u8) {
    let n = if var.is_multiple_of(2) { 3 } else { 2 };
    let floors = if lvl == 1 { 2 } else { 3 };
    let fh = 0.125;
    let h = fh * floors as f32;
    let (z0, z1) = (-0.32, 0.22);
    let uw = 0.92 / n as f32;
    let gables = var % 4 == 3;
    for k in 0..n {
        let (a, b) = (-0.46 + uw * k as f32, -0.46 + uw * (k + 1) as f32);
        let wall = PAINTED[(var as usize * 3 + k * 2) % 6];
        let trim = PAINT_TRIM[(var as usize + k) % 4];
        // Tin over the flat roof (no modern roof clutter on these).
        m.cuboid(v(a, 0.0, z0), v(b, h, z1), wall, with([0.30, 0.30, 0.32, 1.0], mat::METAL));
        let bx = a + 0.3 * (b - a);
        let dx = a + 0.74 * (b - a);
        // Stoop: steps up to the door, an iron rail each side.
        m.block(v(dx - 0.04, 0.0, z1), v(dx + 0.04, 0.03, z1 + 0.07), FIELDSTONE);
        m.block(v(dx - 0.04, 0.0, z1 + 0.07), v(dx + 0.04, 0.015, z1 + 0.11), FIELDSTONE);
        door(m, dx, z1, 0.045, 0.1, DOORS[(var as usize + k) % 4]);
        // Bay, full height, with its own cornice.
        bay(m, bx, z1, 0.015, h - 0.012, wall);
        m.block(v(bx - 0.066, h - 0.016, z1 - 0.004), v(bx + 0.066, h - 0.004, z1 + 0.058), trim);
        // Windows over the door.
        for f in 1..floors {
            let y = fh * f as f32 + 0.03;
            pane(m, dx - 0.022, dx + 0.022, y, y + 0.07, z1);
            m.block(v(dx - 0.028, y + 0.072, z1), v(dx + 0.028, y + 0.084, z1 + 0.014), trim); // hood
        }
        // Back windows.
        m.windows(v(a, 0.0, z0), v(b, h, z0 + 0.001), floors, 2, 0, WINDOW);
        if gables {
            m.gable(a - 0.004, z0, b + 0.004, z1 + 0.02, h, 0.14, true, SLATE, wall);
            m.block(v(0.5 * (a + b) - 0.02, h + 0.03, z1 + 0.021), v(0.5 * (a + b) + 0.02, h + 0.07, z1 + 0.026), WINDOW);
            m.block(v(a - 0.004, h - 0.01, z1), v(b + 0.004, h + 0.004, z1 + 0.03), trim);
        } else {
            bracket_cornice(m, a + 0.005, b - 0.005, z1, h, trim);
        }
        // Coloured band between floors.
        m.block(v(a, fh - 0.006, z1), v(b, fh + 0.004, z1 + 0.006), trim);
    }
    // Iron railings along the front with the little gardens behind.
    m.block(v(-0.47, 0.0, 0.43), v(0.47, 0.004, 0.445), FIELDSTONE);
    m.block(v(-0.47, 0.035, 0.437), v(0.47, 0.041, 0.443), IRON);
    for k in 0..=24 {
        let x = -0.47 + 0.94 * k as f32 / 24.0;
        m.block(v(x - 0.002, 0.004, 0.438), v(x + 0.002, 0.04, 0.442), IRON);
    }
    for k in 0..n {
        let x = -0.46 + uw * (k as f32 + 0.3);
        m.lump(v(x, 0.02, 0.36), [0.05, 0.025, 0.04], 300 + (var as u32) * 7 + k as u32, HEDGE);
    }
    chimney(m, -0.3, -0.2, h, h + 0.1, BRICKS[var as usize % 4]);
}

// ------------------------------------------------------ garden apartments

/// Sixties-seventies garden apartments: two-storey wings in brick and
/// brown siding under a shingled mansard band, open walkways and stairs on
/// the court side, a pool in the court (level 2 on), parking out front.
pub(super) fn garden_apt(m: &mut Mesh, var: u8, lvl: u8) {
    let fh = 0.12;
    // As many as the sim gives it: 3, 4 or 5.
    let floors = lvl as usize + 2;
    let h = fh * floors as f32;
    let lower = BRICKS[(var as usize + 2) % 4];
    let upper = SEVENTIES[var as usize % 4];
    let accent = SEVENTIES[(var as usize + 2) % 4];
    m.pad(-0.48, -0.48, 0.48, 0.3, 0.004, LAWN);
    // The long wing across the back and a short wing down the left.
    let wings = [(-0.46, -0.44, 0.46, -0.16), (-0.46, -0.16, -0.22, 0.26)];
    for (i, &(x0, z0, x1, z1)) in wings.iter().enumerate() {
        m.cuboid(v(x0, 0.0, z0), v(x1, fh, z1), lower, lower);
        m.cuboid(v(x0, fh, z0), v(x1, h, z1), upper, TAR);
        m.block(v(x0 - 0.018, h - 0.045, z0 - 0.018), v(x1 + 0.018, h + 0.004, z1 + 0.018), SHINGLE_DARK);
        m.block(v(x0 - 0.01, h + 0.004, z0 - 0.01), v(x1 + 0.01, h + 0.01, z1 + 0.01), TAR);
        if i == 0 {
            // Bedroom windows along the back.
            m.windows(v(x0, 0.0, z0), v(x1, h, z0 + 0.001), floors, 6, 0, WINDOW);
            // Court side faces +Z: a walkway along each upper floor, doors
            // and windows in pairs, stairs at the ends.
            let units = 5;
            for u in 0..units {
                let x = x0 + (x1 - x0) * (u as f32 + 0.5) / units as f32;
                if x < -0.2 {
                    continue; // behind the side wing
                }
                door(m, x - 0.035, z1, 0.035, 0.085, accent);
                pane(m, x + 0.0, x + 0.06, 0.035, 0.085, z1);
                for f in 1..floors {
                    let y = fh * f as f32;
                    m.block(v(x - 0.052, y + 0.004, z1), v(x - 0.018, y + 0.088, z1 + 0.004), accent);
                    pane(m, x + 0.0, x + 0.06, y + 0.035, y + 0.085, z1);
                }
            }
            for f in 1..floors {
                let y = fh * f as f32;
                m.block(v(-0.22, y - 0.012, z1), v(x1, y, z1 + 0.06), CONCRETE);
                m.block(v(-0.22, y + 0.045, z1 + 0.054), v(x1, y + 0.05, z1 + 0.06), IRON);
                for p in 0..10 {
                    let x = -0.22 + (x1 + 0.22) * p as f32 / 9.0;
                    m.block(v(x - 0.002, y, z1 + 0.054), v(x + 0.002, y + 0.05, z1 + 0.06), IRON);
                }
            }
            // Stairs up at the right end.
            let steps = 6 * (floors - 1);
            for s in 0..steps {
                let t = s as f32 / steps as f32;
                let y = h * (floors - 1) as f32 / floors as f32 * t;
                let z = z1 + 0.06 + 0.16 * (1.0 - t) * (1.0 / (floors - 1) as f32).min(1.0);
                m.block(v(x1 - 0.06, y, z - 0.03), v(x1 - 0.005, y + 0.012, z), CONCRETE);
            }
        } else {
            // The side wing looks out over the court (+x).
            for u in 0..3 {
                let z = z0 + (z1 - z0) * (u as f32 + 0.5) / 3.0;
                for f in 0..floors {
                    let y = fh * f as f32 + 0.035;
                    side_pane(m, x1, z - 0.03, z + 0.03, y, y + 0.05, 1.0);
                }
            }
            for f in 0..floors {
                let y = fh * f as f32 + 0.035;
                pane(m, x0 + 0.04, x0 + 0.1, y, y + 0.05, z1);
                pane(m, x1 - 0.1, x1 - 0.04, y, y + 0.05, z1);
            }
        }
    }
    // The court: a pool with a concrete deck (level 2 on), shrubs.
    if lvl >= 2 {
        m.block(v(-0.08, 0.0, -0.06), v(0.36, 0.008, 0.2), CONCRETE);
        m.block(v(-0.04, 0.0, -0.03), v(0.32, 0.011, 0.17), WATER_BLUE);
        for x in [-0.02, 0.06, 0.14] {
            m.block(v(x, 0.008, 0.185), v(x + 0.05, 0.018, 0.198), [0.95, 0.95, 0.92, 1.0]); // loungers
        }
    } else {
        for (k, x) in [-0.1f32, 0.1, 0.3].into_iter().enumerate() {
            m.lump(v(x, 0.03, 0.05), [0.04, 0.03, 0.04], 77 + k as u32 + var as u32, HEDGE);
        }
    }
    tree(m, var, 0.36, -0.05, 0.55);
    later_lot(m, -0.2, 0.48, 0.3, 4, var);
}

// ------------------------------------------------------ 2000s townhomes

/// Townhomes of the 2000s: three tall narrow homes, garages under them,
/// a gable to the street each, siding in muted colours over stone.
pub(super) fn townhomes(m: &mut Mesh, var: u8, lvl: u8) {
    let fh = 0.125;
    let floors = if lvl == 1 { 2 } else { 3 };
    let h = fh * floors as f32;
    let n = if var.is_multiple_of(2) { 3 } else { 4 };
    let (z0, z1) = (-0.34, 0.12);
    let uw = 0.92 / n as f32;
    let siding = [
        with([0.62, 0.58, 0.50, 1.0], mat::SIDING),
        with([0.48, 0.54, 0.56, 1.0], mat::SIDING),
        with([0.82, 0.78, 0.68, 1.0], mat::SIDING),
        with([0.40, 0.44, 0.38, 1.0], mat::SIDING),
    ];
    for k in 0..n {
        let (a, b) = (-0.46 + uw * k as f32, -0.46 + uw * (k + 1) as f32);
        let c = 0.5 * (a + b);
        let wall = siding[(k + var as usize) % 4];
        // Stone veneer on the garage floor, siding above.
        m.cuboid(v(a, 0.0, z0), v(b, fh, z1), FIELDSTONE, FIELDSTONE);
        m.cuboid(v(a, fh, z0), v(b, h, z1), wall, wall);
        // Every other front steps forward a little.
        let dz = if k % 2 == 1 { 0.03 } else { 0.0 };
        if dz > 0.0 {
            m.cuboid(v(a + 0.01, fh, z1), v(b - 0.01, h, z1 + dz), wall, wall);
        }
        m.gable(a - 0.004, z0, b + 0.004, z1 + dz + 0.015, h, 0.11, true, HOUSE_ROOFS[(k + 2) % 4], wall);
        // Garage door and the front door beside it.
        let gw = (b - a) * 0.55;
        m.block(v(a + 0.02, 0.0, z1), v(a + 0.02 + gw, 0.085, z1 + 0.005), [0.92, 0.92, 0.9, 1.0]);
        for r in 1..4 {
            m.block(v(a + 0.02, 0.021 * r as f32, z1 + 0.005), v(a + 0.02 + gw, 0.021 * r as f32 + 0.003, z1 + 0.007), [0.8, 0.8, 0.78, 1.0]);
        }
        door(m, b - 0.045, z1, 0.035, 0.095, DOORS[(k + var as usize) % 4]);
        m.block(v(a + 0.02, 0.0, z1), v(a + 0.02 + gw, 0.004, 0.49), CONCRETE); // drive
        // Upper floors: a wide window, a little balcony on some.
        for f in 1..floors {
            let y = fh * f as f32 + 0.03;
            pane(m, c - 0.05, c + 0.05, y, y + 0.07, z1 + dz);
            if f == 1 && k % 2 == 0 {
                m.block(v(c - 0.06, y - 0.03, z1 + dz), v(c + 0.06, y - 0.022, z1 + dz + 0.04), CONCRETE);
                m.block(v(c - 0.06, y + 0.01, z1 + dz + 0.036), v(c + 0.06, y + 0.014, z1 + dz + 0.04), IRON);
            }
        }
        m.windows(v(a, fh, z0), v(b, h, z0 + 0.001), floors - 1, 2, 0, WINDOW);
    }
    m.pad(-0.48, z1, 0.48, 0.48, 0.004, LAWN);
    tree(m, var, 0.38, 0.4, 0.4);
}

// ------------------------------------------------------------ corner store

/// A corner store with flats over it: brick, the corner cut back for a
/// door under an iron column, shop windows down both streets under
/// awnings; era 0 rail (bracketed cornice), 1 the twenties (parapet and
/// tile). `right`: the cross street is on the +x side (else mirrored).
pub(super) fn corner_store(m: &mut Mesh, era: u8, var: u8, lvl: u8, right: bool) {
    let from = m.positions.len();
    let floors = 1 + lvl.min(2) as usize;
    let fh = 0.13;
    let h = fh * floors as f32;
    let (x0, z0, x1, z1) = (-0.46, -0.34, 0.42, 0.4);
    let wall = if era == 0 { BRICKS[var as usize % 4] } else { [with([0.80, 0.66, 0.46, 1.0], mat::BRICK), BRICKS[2], with([0.72, 0.56, 0.42, 1.0], mat::BRICK), BRICKS[0]][var as usize % 4] };
    let trim = if era == 0 { [0.86, 0.82, 0.72, 1.0] } else { STONE };
    let awning = AWNINGS[var as usize % 4];
    let cut = 0.09;
    // Ground floor with its corner cut back; the floors above over it.
    m.cuboid(v(x0, 0.0, z0), v(x1 - cut, fh, z1), wall, wall);
    m.cuboid(v(x1 - cut, 0.0, z0), v(x1, fh, z1 - cut), wall, wall);
    m.cuboid(v(x0, fh, z0), v(x1, h, z1), wall, TAR);
    // The corner door on the diagonal, the column at the corner.
    let (c0, c1) = (v(x1 - cut, 0.0, z1), v(x1, 0.0, z1 - cut));
    m.quad_out(c0, c1, v(x1, fh, z1 - cut), v(x1 - cut, fh, z1), wall, v(x1 - cut, 0.05, z1 - cut));
    let mid = [x1 - cut * 0.5 + 0.004, z1 - cut * 0.5 + 0.004];
    let dw = 0.028;
    let (ux, uz) = (std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
    m.quad_out(
        v(mid[0] - dw * ux, 0.0, mid[1] - dw * uz),
        v(mid[0] + dw * ux, 0.0, mid[1] + dw * uz),
        v(mid[0] + dw * ux, 0.1, mid[1] + dw * uz),
        v(mid[0] - dw * ux, 0.1, mid[1] - dw * uz),
        GLASS,
        v(x1 - cut, 0.05, z1 - cut),
    );
    m.cylinder(x1 - 0.012, z1 - 0.012, 0.0, fh, 0.011, 8, IRON, IRON);
    m.block(v(x1 - cut - 0.02, 0.0, z1 - cut - 0.02), v(x1, 0.008, z1), STONE);
    // Shop windows down the front and the side, with a stall riser.
    let front = [(x0 + 0.06, x1 - cut - 0.03)];
    for &(a, b) in &front {
        let mut x = a;
        while x + 0.12 <= b {
            m.block(v(x, 0.0, z1), v(x + 0.11, 0.025, z1 + 0.01), DARK_WOOD);
            pane(m, x + 0.005, x + 0.105, 0.03, 0.105, z1);
            x += 0.125;
        }
    }
    let mut z = z1 - cut - 0.03;
    while z - 0.12 >= z0 + 0.08 {
        m.block(v(x1, 0.0, z - 0.11), v(x1 + 0.01, 0.025, z), DARK_WOOD);
        side_pane(m, x1, z - 0.105, z - 0.005, 0.03, 0.105, 1.0);
        z -= 0.125;
    }
    // A side door to the flats upstairs, at the back of the front.
    door(m, x0 + 0.035, z1, 0.04, 0.1, DOORS[var as usize % 4]);
    // Awnings down both streets.
    let ay = fh * 0.86;
    m.quad_out(v(x0 + 0.05, ay, z1), v(x1 - cut, ay, z1), v(x1 - cut, ay - 0.035, z1 + 0.07), v(x0 + 0.05, ay - 0.035, z1 + 0.07), awning, v(0.0, ay + 1.0, z1 - 0.2));
    m.quad_out(v(x1, ay, z1 - cut), v(x1, ay, z0 + 0.08), v(x1 + 0.07, ay - 0.035, z0 + 0.08), v(x1 + 0.07, ay - 0.035, z1 - cut), awning, v(x1 - 0.2, ay + 1.0, 0.0));
    // A sign band over the shop floor.
    m.block(v(x0, fh - 0.002, z1), v(x1, fh + 0.022, z1 + 0.012), trim);
    m.block(v(x1, fh - 0.002, z0), v(x1 + 0.012, fh + 0.022, z1), trim);
    // Flats: windows on both streets, and a bay at the corner on the top
    // floor (level 3).
    for f in 1..floors {
        let y = fh * f as f32 + 0.035;
        for k in 0..6 {
            let x = x0 + 0.06 + 0.14 * k as f32;
            pane(m, x, x + 0.05, y, y + 0.07, z1);
        }
        for k in 0..4 {
            let zz = z1 - 0.06 - 0.17 * k as f32;
            side_pane(m, x1, zz - 0.05, zz, y, y + 0.07, 1.0);
        }
    }
    if lvl == 3 {
        let y0 = fh * 2.0;
        m.cylinder(x1 - 0.01, z1 - 0.01, y0, h + 0.03, 0.06, 8, wall, wall);
        m.cone(x1 - 0.01, z1 - 0.01, h + 0.03, h + 0.12, 0.068, 8, SLATE);
    }
    if era == 0 {
        bracket_cornice(m, x0, x1, z1, h, trim);
    } else {
        m.block(v(x0, h, z1 - 0.02), v(x1, h + 0.04, z1 + 0.004), wall);
        m.block(v(x0, h + 0.04, z1 - 0.024), v(x1, h + 0.048, z1 + 0.008), STONE);
        m.block(v(x1 - 0.02, h, z0), v(x1 + 0.004, h + 0.04, z1), wall);
    }
    chimney(m, x0 + 0.08, z0 + 0.1, h, h + 0.08, wall);
    if !right {
        mirror_x(m, from);
    }
}

// ---------------------------------------------------------- diner, drive-in

/// A stainless-steel diner: a long railroad-car body with a band of
/// windows, rounded ends, a neon-trimmed roof and a gravel lot.
pub(super) fn diner(m: &mut Mesh, var: u8) {
    let band = [[0.75, 0.15, 0.15, 1.0], [0.15, 0.45, 0.55, 1.0], [0.85, 0.65, 0.15, 1.0], [0.20, 0.50, 0.30, 1.0]][var as usize % 4];
    let (x0, x1, z0, z1) = (-0.34, 0.3, -0.12, 0.1);
    let (yb, yt) = (0.03, 0.15);
    m.block(v(x0 - 0.02, 0.0, z0 - 0.01), v(x1 + 0.02, yb, z1 + 0.01), [0.55, 0.52, 0.48, 1.0]);
    m.cuboid(v(x0, yb, z0), v(x1, yt, z1), CHROME, CHROME);
    // Rounded ends.
    for (x, r) in [(x0, 0.11), (x1, 0.11)] {
        m.cylinder(x, 0.5 * (z0 + z1), yb, yt, r * 0.99, 10, CHROME, CHROME);
    }
    // Barrel roof.
    m.cylinder_x(x0, x1, yt - 0.03, 0.5 * (z0 + z1), 0.115, 10, [0.62, 0.62, 0.64, 1.0], [0.62, 0.62, 0.64, 1.0]);
    // The coloured band and the window strip on the front.
    m.block(v(x0, yb + 0.012, z1), v(x1, yb + 0.03, z1 + 0.004), band);
    let n = 7;
    for k in 0..n {
        let a = x0 + 0.02 + (x1 - x0 - 0.04) * k as f32 / n as f32;
        let b = a + (x1 - x0 - 0.04) / n as f32 - 0.012;
        pane(m, a, b, yb + 0.04, yt - 0.02, z1);
    }
    m.block(v(x0, yt - 0.014, z1), v(x1, yt - 0.004, z1 + 0.006), with([band[0], band[1], band[2], 1.0], mat::NEON));
    // Vestibule and door.
    m.cuboid(v(-0.04, 0.0, z1), v(0.06, yt - 0.01, z1 + 0.06), CHROME, CHROME);
    door(m, 0.01, z1 + 0.06, 0.05, 0.1, GLASS);
    // Lot and a couple of true-scale classic cars.
    m.own_parking = true;
    m.pad(-0.48, 0.18, 0.48, 0.48, 0.004, with([0.62, 0.58, 0.50, 1.0], mat::DIRT));
    let p0 = LOT_CAR_PAINT[(var as usize * 5 + 3) % LOT_CAR_PAINT.len()];
    let p1 = LOT_CAR_PAINT[((var as usize + 1) * 5 + 3) % LOT_CAR_PAINT.len()];
    m.append(&motor::parked_car(motor::PARKED_CLASSIC, p0), std::f32::consts::PI, v(-0.30, 0.010, 0.34));
    m.append(&motor::parked_car(motor::PARKED_CLASSIC, p1), std::f32::consts::PI, v(0.28, 0.010, 0.34));
    m.pad(-0.48, -0.48, 0.48, -0.2, 0.004, LAWN);
}

/// A drive-in burger stand: a small glass-fronted kitchen under a big
/// cantilevered canopy, carhop stalls under covered bays each side.
pub(super) fn drive_in(m: &mut Mesh, var: u8) {
    let roof = [[0.92, 0.30, 0.22, 1.0], [0.95, 0.75, 0.20, 1.0], [0.25, 0.60, 0.65, 1.0], [0.95, 0.55, 0.65, 1.0]][var as usize % 4];
    m.pad(-0.48, -0.48, 0.48, 0.48, 0.004, LOT);
    // The stand.
    let (x0, x1, z0, z1) = (-0.12, 0.12, -0.3, -0.08);
    m.cuboid(v(x0, 0.0, z0), v(x1, 0.11, z1), [0.96, 0.95, 0.92, 1.0], [0.96, 0.95, 0.92, 1.0]);
    pane(m, x0 + 0.02, x1 - 0.02, 0.035, 0.1, z1);
    // A swooping canopy (two tilted planes) over the stand.
    m.quad_out(v(-0.22, 0.17, -0.34), v(0.22, 0.17, -0.34), v(0.22, 0.13, 0.02), v(-0.22, 0.13, 0.02), roof, v(0.0, 0.0, -0.15));
    m.quad_out(v(-0.22, 0.13, 0.02), v(0.22, 0.13, 0.02), v(0.22, 0.155, 0.08), v(-0.22, 0.155, 0.08), roof, v(0.0, 0.0, 0.0));
    m.block(v(-0.005, 0.11, -0.1), v(0.005, 0.32, -0.09), CHROME);
    m.block(v(-0.06, 0.24, -0.1), v(0.06, 0.3, -0.088), with([roof[0], roof[1], roof[2], 1.0], mat::NEON));
    // Covered carhop stalls down each side, true-scale 1950s cars nosed in.
    m.own_parking = true;
    for side in [-1.0f32, 1.0] {
        let (a, b) = if side < 0.0 { (-0.48, -0.19) } else { (0.19, 0.48) };
        let (sa, sb) = if side < 0.0 { (a + 0.06, b) } else { (a, b - 0.06) };
        m.block(v(sa, 0.145, -0.36), v(sb, 0.155, 0.38), [0.95, 0.95, 0.92, 1.0]);
        m.block(v(sa - 0.003, 0.136, 0.38), v(sb + 0.003, 0.157, 0.386), roof);
        for z in [-0.36f32, 0.37] {
            m.block(v(0.5 * (sa + sb) - 0.007, 0.0, z), v(0.5 * (sa + sb) + 0.007, 0.145, z + 0.014), CHROME);
        }
        for k in 0..3 {
            let z = -0.32 + 0.24 * k as f32;
            m.block(v(a + 0.01, 0.004, z - 0.0025), v(b - 0.01, 0.0075, z + 0.0025), TRIM);
            if !(k + var as usize).is_multiple_of(3) {
                let paint = LOT_CAR_PAINT[((k + var as usize) * 5 + 3) % LOT_CAR_PAINT.len()];
                let yaw = if side < 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
                m.append(&motor::parked_car(motor::PARKED_CLASSIC, paint), yaw, v(0.5 * (a + b), 0.010, z + 0.12));
            }
            m.block(v(if side < 0.0 { b - 0.02 } else { a + 0.01 }, 0.0, z + 0.105), v(if side < 0.0 { b - 0.01 } else { a + 0.02 }, 0.075, z + 0.135), [0.85, 0.2, 0.15, 1.0]); // menu board
        }
    }
}

// -------------------------------------------------------- by the water

/// A home by the water: 0 a log cabin with a fieldstone chimney (before
/// the war), 1 an A-frame (postwar), 2 a lake house of glass and cedar
/// (1980 on). Level 2 on adds a deck.
pub(super) fn cabin(m: &mut Mesh, era: u8, var: u8, lvl: u8) {
    match era {
        0 => {
            let (x0, z0, x1, z1) = (-0.24, -0.16, 0.16, 0.12);
            let h = 0.12;
            // Logs, course by course, their ends crossed at the corners.
            for c in 0..6 {
                let y = h * c as f32 / 6.0;
                let r = h / 12.0;
                m.cylinder_x(x0 - 0.02, x1 + 0.02, y + r, z1 - r, r, 6, LOG, LOG);
                m.cylinder_x(x0 - 0.02, x1 + 0.02, y + r, z0 + r, r, 6, LOG, LOG);
            }
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), LOG, LOG);
            m.gable(x0 - 0.04, z0 - 0.04, x1 + 0.04, z1 + 0.04, h, 0.12, false, HOUSE_ROOFS[(var as usize + 3) % 4], LOG);
            door(m, -0.04, z1 + 0.012, 0.045, 0.09, DARK_WOOD);
            pane(m, 0.04, 0.1, 0.04, 0.09, z1 + 0.012);
            pane(m, -0.18, -0.12, 0.04, 0.09, z1 + 0.012);
            // Fieldstone chimney up the end wall.
            m.cuboid(v(x1, 0.0, -0.06), v(x1 + 0.05, h + 0.14, 0.02), FIELDSTONE, FIELDSTONE);
            // Porch with a bench.
            m.block(v(x0, 0.0, z1), v(x1, 0.02, z1 + 0.08), WOOD);
            m.block(v(x0 - 0.02, 0.1, z1), v(x1 + 0.02, 0.11, z1 + 0.1), HOUSE_ROOFS[(var as usize + 3) % 4]);
            for x in [x0 + 0.01, x1 - 0.02] {
                m.block(v(x, 0.02, z1 + 0.07), v(x + 0.012, 0.1, z1 + 0.082), LOG);
            }
            // Woodpile and a canoe on trestles.
            for k in 0..3 {
                m.cylinder_x(-0.44, -0.3, 0.012 + 0.022 * k as f32, -0.3, 0.012, 5, LOG, [0.75, 0.6, 0.4, 1.0]);
            }
            for x in [0.25f32, 0.4] {
                m.block(v(x, 0.0, -0.37), v(x + 0.01, 0.03, -0.31), WOOD);
            }
            m.block(v(0.22, 0.03, -0.36), v(0.44, 0.05, -0.32), [0.62, 0.22, 0.14, 1.0]);
        }
        1 => {
            // An A-frame: the roof down to the ground, glass in the gable.
            let (x0, z0, x1, z1) = (-0.2, -0.22, 0.2, 0.14);
            let hh = 0.34;
            let roof = HOUSE_ROOFS[(var as usize + 1) % 4];
            m.quad_out(v(x0, 0.0, z0), v(0.0, hh, z0), v(0.0, hh, z1), v(x0, 0.0, z1), roof, v(0.0, 0.1, 0.0));
            m.quad_out(v(x1, 0.0, z0), v(0.0, hh, z0), v(0.0, hh, z1), v(x1, 0.0, z1), roof, v(0.0, 0.1, 0.0));
            m.tri_out(v(x0 + 0.01, 0.0, z0), v(x1 - 0.01, 0.0, z0), v(0.0, hh - 0.02, z0), WOOD, v(0.0, 0.1, 0.0));
            m.tri_out(v(x0 + 0.01, 0.0, z1), v(x1 - 0.01, 0.0, z1), v(0.0, hh - 0.02, z1), WOOD, v(0.0, 0.1, 0.0));
            // The glass gable: panes up the triangle.
            for (k, (a, b, y0, y1)) in [(-0.13f32, -0.005, 0.02, 0.1), (0.005, 0.13, 0.02, 0.1), (-0.08, -0.005, 0.11, 0.18), (0.005, 0.08, 0.11, 0.18), (-0.035, 0.035, 0.19, 0.25)].into_iter().enumerate() {
                if k == 0 {
                    door(m, 0.5 * (a + b), z1 + 0.002, b - a - 0.01, y1 - y0 + 0.02, GLASS);
                } else {
                    pane(m, a, b, y0, y1, z1 + 0.002);
                }
            }
            if lvl >= 2 {
                m.block(v(-0.26, 0.04, z1), v(0.26, 0.055, z1 + 0.14), WOOD);
                for x in [-0.25f32, 0.24] {
                    m.block(v(x, 0.0, z1 + 0.12), v(x + 0.015, 0.04, z1 + 0.135), WOOD);
                }
            }
            chimney(m, 0.1, -0.1, 0.1, hh + 0.04, FIELDSTONE);
        }
        _ => {
            // Cedar and glass under shed roofs, a deck round two sides.
            let cedar = with([0.62, 0.42, 0.28, 1.0], mat::PLANKS);
            m.cuboid(v(-0.3, 0.0, -0.2), v(0.06, 0.24, 0.1), cedar, cedar);
            m.cuboid(v(0.06, 0.0, -0.14), v(0.28, 0.15, 0.12), cedar, cedar);
            m.quad_out(v(-0.32, 0.24, -0.22), v(0.08, 0.24, -0.22), v(0.08, 0.3, 0.12), v(-0.32, 0.3, 0.12), TAR, v(-0.1, 0.0, 0.0));
            m.quad_out(v(0.04, 0.15, -0.16), v(0.3, 0.15, -0.16), v(0.3, 0.19, 0.14), v(0.04, 0.19, 0.14), TAR, v(0.15, 0.0, 0.0));
            pane(m, -0.28, 0.04, 0.02, 0.22, 0.1);
            door(m, 0.17, 0.12, 0.06, 0.11, GLASS);
            m.block(v(-0.34, 0.03, 0.1), v(0.32, 0.045, 0.24), WOOD);
            m.block(v(-0.34, 0.08, 0.235), v(0.32, 0.085, 0.24), IRON);
            later_car(m, 0.38, 0.35, true, var);
        }
    }
    m.pad(-0.06, 0.2, 0.0, 0.48, 0.004, with([0.6, 0.55, 0.45, 1.0], mat::DIRT)); // path
    tree(m, var.wrapping_add(3), -0.36, -0.36, 0.7);
    tree(m, var.wrapping_add(5), 0.35, -0.36, 0.65);
}

/// A boathouse at the water's edge, its doors toward +Z (the water), its
/// back on the bank: 0 a plank shed with a rowboat, 1 on with a slip and
/// a motor launch.
pub(super) fn boathouse(m: &mut Mesh, era: u8) {
    let wall = if era == 0 { with([0.48, 0.36, 0.26, 1.0], mat::PLANKS) } else { with([0.86, 0.84, 0.80, 1.0], mat::SIDING) };
    let (x0, z0, x1, z1) = (-0.1, -0.12, 0.1, 0.14);
    for (x, z) in [(x0, z1), (x1, z1), (x0, 0.0), (x1, 0.0)] {
        m.block(v(x - 0.008, -0.12, z - 0.008), v(x + 0.008, 0.02, z + 0.008), DARK_WOOD); // piles
    }
    m.block(v(x0, 0.01, z0), v(x1, 0.02, z1), WOOD);
    m.cuboid(v(x0, 0.02, z0), v(x0 + 0.012, 0.12, z1), wall, wall);
    m.cuboid(v(x1 - 0.012, 0.02, z0), v(x1, 0.12, z1), wall, wall);
    m.cuboid(v(x0, 0.02, z0), v(x1, 0.12, z0 + 0.012), wall, wall);
    m.gable(x0 - 0.015, z0 - 0.01, x1 + 0.015, z1 + 0.015, 0.12, 0.07, true, HOUSE_ROOFS[2], wall);
    m.block(v(x0 + 0.012, 0.09, z1 - 0.006), v(x1 - 0.012, 0.12, z1), wall);
    // The boat inside, nosed out.
    let hull = if era == 0 { [0.70, 0.22, 0.16, 1.0] } else { [0.95, 0.95, 0.93, 1.0] };
    m.block(v(-0.035, -0.005, -0.04), v(0.035, 0.02, 0.17), hull);
    m.block(v(-0.03, 0.02, 0.05), v(0.03, 0.022, 0.15), WOOD);
    if era > 0 {
        m.block(v(-0.025, 0.02, 0.0), v(0.025, 0.05, 0.03), GLASS);
    }
}

// ------------------------------------------------------------ on the hills

/// A mansion on a hill: 0 Queen Anne with a corner tower and a wrapping
/// porch (before 1915); 1 Colonial Revival in brick with a columned
/// portico and wings (1915-44); 2 a modern house cantilevered off the
/// slope in glass and stone (postwar on).
pub(super) fn mansion(m: &mut Mesh, era: u8, var: u8, lvl: u8) {
    m.pad(-0.48, -0.48, 0.48, 0.48, 0.004, LAWN);
    let fh = 0.14;
    match era {
        0 => {
            let wall = PAINTED[(var as usize * 2 + 1) % 6];
            let trim = PAINT_TRIM[var as usize % 4];
            let roof = if var % 2 == 0 { SLATE } else { HOUSE_ROOFS[var as usize % 4] };
            let floors = if lvl == 1 { 2.0 } else { 2.5 };
            let h = fh * floors;
            let (x0, z0, x1, z1) = (-0.26, -0.24, 0.16, 0.1);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 3, 2, WINDOW);
            m.hip(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, h, 0.16, roof);
            // A front gable over a bay.
            m.cuboid(v(-0.2, 0.0, z1), v(-0.06, h, z1 + 0.06), wall, wall);
            m.gable(-0.215, z1 - 0.04, -0.045, z1 + 0.075, h, 0.14, true, roof, wall);
            for f in 0..2 {
                pane(m, -0.17, -0.09, 0.04 + fh * f as f32, 0.11 + fh * f as f32, z1 + 0.06);
            }
            // The corner tower.
            let (tx, tz) = (x1, z1);
            m.cylinder(tx, tz, 0.0, h + 0.08, 0.07, 10, wall, wall);
            m.cone(tx, tz, h + 0.08, h + 0.24, 0.085, 10, roof);
            for f in 0..2 {
                pane(m, tx - 0.025, tx + 0.025, 0.05 + fh * f as f32, 0.11 + fh * f as f32, tz + 0.068);
            }
            // The wrapping porch.
            m.block(v(x0 - 0.02, 0.0, z1), v(x1 + 0.08, 0.03, z1 + 0.12), WOOD);
            m.block(v(x0 - 0.03, 0.13, z1), v(x1 + 0.09, 0.14, z1 + 0.13), trim);
            for k in 0..6 {
                let x = x0 + (x1 + 0.06 - x0) * k as f32 / 5.0;
                m.block(v(x - 0.006, 0.03, z1 + 0.105), v(x + 0.006, 0.13, z1 + 0.117), trim);
            }
            door(m, -0.02, z1, 0.05, 0.12, DOORS[var as usize % 4]);
            chimney(m, x0 + 0.05, -0.1, h, h + 0.22, BRICKS[1]);
        }
        1 => {
            let wall = BRICKS[(var as usize + 1) % 4];
            let floors = 2.0;
            let h = fh * floors;
            let (x0, z0, x1, z1) = (-0.2, -0.24, 0.2, 0.08);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 5, 2, WINDOW);
            m.hip(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.12, SLATE);
            for (a, b) in [(-0.42, x0), (x1, 0.42)] {
                if lvl == 1 && a > 0.0 {
                    continue;
                }
                m.cuboid(v(a, 0.0, z0 + 0.06), v(b, fh * 1.2, z1 - 0.04), wall, wall);
                m.windows(v(a, 0.0, z0 + 0.06), v(b, fh * 1.2, z1 - 0.04), 1, 2, 1, WINDOW);
                m.hip(a - 0.01, z0 + 0.05, b + 0.01, z1 - 0.03, fh * 1.2, 0.06, SLATE);
            }
            // Portico: four columns, a pediment.
            m.block(v(-0.1, 0.0, z1), v(0.1, 0.025, z1 + 0.11), STONE);
            for k in 0..4 {
                let x = -0.085 + 0.057 * k as f32;
                m.cylinder(x, z1 + 0.09, 0.025, h - 0.02, 0.01, 8, TRIM, TRIM);
            }
            m.block(v(-0.105, h - 0.02, z1), v(0.105, h, z1 + 0.115), TRIM);
            m.gable(-0.105, z1 - 0.01, 0.105, z1 + 0.115, h, 0.06, true, SLATE, TRIM);
            door(m, 0.0, z1, 0.05, 0.12, DOORS[(var as usize + 1) % 4]);
            for x in [x0 + 0.04, x1 - 0.04] {
                chimney(m, x, -0.08, h, h + 0.16, wall);
            }
        }
        _ => {
            // Stone base set into the hill, a long glass box cantilevered
            // over it, flat roofs (varied stucco/cedar/stone accents).
            let box_wall = [
                with([0.95, 0.94, 0.90, 1.0], mat::STUCCO),
                with([0.78, 0.74, 0.66, 1.0], mat::STUCCO),
                with([0.62, 0.46, 0.32, 1.0], mat::PLANKS),
                with([0.36, 0.38, 0.42, 1.0], mat::STUCCO),
            ][var as usize % 4];
            m.cuboid(v(-0.3, 0.0, -0.3), v(0.1, 0.13, 0.0), FIELDSTONE, FIELDSTONE);
            m.cuboid(v(-0.4, 0.13, -0.22), v(0.32, 0.26, 0.14), box_wall, box_wall);
            pane(m, -0.38, 0.3, 0.15, 0.245, 0.14);
            m.block(v(-0.42, 0.26, -0.24), v(0.34, 0.275, 0.16), TAR);
            m.cuboid(v(0.12, 0.0, -0.1), v(0.42, 0.13, 0.1), FIELDSTONE, FIELDSTONE);
            door(m, 0.2, 0.1, 0.12, 0.1, [0.85, 0.85, 0.83, 1.0]);
            m.pad(0.12, 0.1, 0.42, 0.48, 0.004, CONCRETE);
            if lvl >= 2 {
                m.block(v(-0.4, 0.0, 0.2), v(-0.06, 0.009, 0.4), CONCRETE);
                m.block(v(-0.37, 0.0, 0.23), v(-0.09, 0.012, 0.37), WATER_BLUE);
            }
            later_car(m, 0.28, 0.32, true, var);
        }
    }
    // Clipped hedges along the front and a gravel sweep (the old ones).
    if era < 2 {
        m.cuboid(v(-0.47, 0.0, 0.42), v(-0.08, 0.05, 0.46), HEDGE, HEDGE);
        m.cuboid(v(0.08, 0.0, 0.42), v(0.47, 0.05, 0.46), HEDGE, HEDGE);
        m.pad(-0.06, 0.25, 0.06, 0.48, 0.004, with([0.72, 0.68, 0.6, 1.0], mat::DIRT));
    }
    tree(m, var, -0.35, -0.36, 0.75);
    tree(m, var.wrapping_add(2), 0.35, -0.35, 0.7);
    tree(m, var.wrapping_add(4), 0.36, 0.32, 0.6);
}

// -------------------------------------------------------- mill housing

/// Company housing by the mills, all alike: 0 a clapboard double house,
/// two doors under one side-on gable (level 2 on: two storeys); 1 a plain
/// brick row of four. Two company paints by variant.
pub(super) fn mill_house(m: &mut Mesh, kind: u8, var: u8, lvl: u8) {
    let company = [with([0.66, 0.38, 0.28, 1.0], mat::SIDING), with([0.62, 0.62, 0.58, 1.0], mat::SIDING)][var as usize % 2];
    let fh = 0.12;
    if kind == 0 {
        let floors = if lvl == 1 { 1 } else { 2 };
        let h = fh * floors as f32 + 0.02;
        let (x0, z0, x1, z1) = (-0.3, -0.16, 0.3, 0.12);
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), company, company);
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 4, 1, WINDOW);
        m.gable(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, h, 0.11, false, HOUSE_ROOFS[2], company);
        for (k, x) in [-0.12f32, 0.12].into_iter().enumerate() {
            door(m, x, z1, 0.045, 0.1, DARK_WOOD);
            m.block(v(x - 0.07, 0.0, z1), v(x + 0.07, 0.02, z1 + 0.07), WOOD);
            m.block(v(x - 0.075, 0.12, z1), v(x + 0.075, 0.13, z1 + 0.08), HOUSE_ROOFS[2]);
            m.block(v(x - 0.07 + 0.005, 0.02, z1 + 0.06), v(x - 0.06, 0.12, z1 + 0.07), WOOD);
            let _ = k;
        }
        chimney(m, 0.0, -0.02, h, h + 0.12, BRICKS[1]);
        // Shared yard: privies, a line of washing.
        let pw = with([0.52, 0.42, 0.30, 1.0], mat::PLANKS);
        for x in [-0.3f32, 0.24] {
            m.cuboid(v(x, 0.0, -0.44), v(x + 0.06, 0.08, -0.38), pw, pw);
        }
        m.block(v(-0.2, 0.065, -0.33), v(0.2, 0.068, -0.327), [0.85, 0.85, 0.82, 1.0]);
    } else {
        let floors = if lvl == 3 { 3 } else { 2 };
        let h = fh * floors as f32;
        let wall = BRICKS[(var as usize + 3) % 4];
        let (x0, z0, x1, z1) = (-0.46, -0.26, 0.46, 0.2);
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 8, 1, WINDOW);
        m.gable(x0, z0 - 0.02, x1, z1 + 0.02, h, 0.1, false, SLATE, wall);
        for k in 0..4 {
            let x = x0 + 0.92 * (k as f32 + 0.5) / 4.0;
            door(m, x - 0.06, z1, 0.04, 0.09, DARK_WOOD);
            chimney(m, x, -0.03, h + 0.03, h + 0.1, wall);
        }
    }
    for x in [-0.2f32, 0.2] {
        m.pad(x - 0.025, 0.2, x + 0.025, 0.48, 0.004, with([0.55, 0.50, 0.42, 1.0], mat::DIRT));
    }
}

// ------------------------------------------------- spruced up: add-ons

/// A new front porch for a house (stood at its door, +Z out from the
/// wall): 0 turned posts and a railing under a shed roof, 1 a stoop
/// canopy on brackets (postwar on). About a door's width times four.
pub(super) fn porch(m: &mut Mesh, kind: u8) {
    let paint = [0.97, 0.97, 0.95, 1.0];
    if kind == 0 {
        m.block(v(-0.09, 0.0, 0.0), v(0.09, 0.022, 0.085), WOOD);
        m.block(v(-0.04, 0.0, 0.085), v(0.04, 0.011, 0.11), WOOD);
        for x in [-0.085f32, 0.075] {
            m.block(v(x, 0.022, 0.072), v(x + 0.01, 0.12, 0.082), paint);
        }
        m.block(v(-0.09, 0.05, 0.075), v(-0.04, 0.056, 0.08), paint);
        m.block(v(0.04, 0.05, 0.075), v(0.09, 0.056, 0.08), paint);
        m.quad_out(v(-0.1, 0.13, 0.0), v(0.1, 0.13, 0.0), v(0.1, 0.115, 0.095), v(-0.1, 0.115, 0.095), HOUSE_ROOFS[1], v(0.0, 0.0, 0.05));
        // Flower boxes either side of the steps.
        for x in [-0.07f32, 0.05] {
            m.lump(v(x + 0.01, 0.03, 0.1), [0.02, 0.015, 0.012], 400 + (x * 100.0) as u32, with([0.75, 0.30, 0.45, 1.0], mat::FOLIAGE));
        }
    } else {
        m.block(v(-0.06, 0.0, 0.0), v(0.06, 0.018, 0.06), CONCRETE);
        m.block(v(-0.06, 0.112, 0.0), v(0.06, 0.12, 0.06), paint);
        for x in [-0.058f32, 0.052] {
            m.block(v(x, 0.018, 0.052), v(x + 0.006, 0.112, 0.058), IRON);
        }
        for x in [-0.09f32, 0.07] {
            m.lump(v(x + 0.01, 0.025, 0.04), [0.025, 0.02, 0.02], 410 + (x * 100.0) as u32, HEDGE);
        }
    }
}

/// A new striped awning over a shop front, 1 unit wide (scaled to the
/// front): its origin on the ground at the wall, hung at shop-window head
/// height out toward +Z, with planters either end; colour by k.
pub(super) fn awning(m: &mut Mesh, k: u8) {
    let base = AWNINGS[k as usize % 4];
    let n = 10;
    let (y0, y1) = (0.118, 0.078);
    for s in 0..n {
        let (a, b) = (-0.5 + s as f32 / n as f32, -0.5 + (s + 1) as f32 / n as f32);
        let c = if s % 2 == 0 { base } else { [0.96, 0.95, 0.92, 1.0] };
        m.quad_out(v(a, y0, 0.0), v(b, y0, 0.0), v(b, y1, 0.08), v(a, y1, 0.08), c, v(0.5 * (a + b), y0 + 1.0, -0.2));
        m.quad_out(v(a, y1, 0.08), v(b, y1, 0.08), v(b, y1 - 0.015, 0.08), v(a, y1 - 0.015, 0.08), c, v(0.5 * (a + b), 0.0, -0.2));
    }
    for x in [-0.45f32, 0.4] {
        m.cuboid(v(x, 0.0, 0.03), v(x + 0.05, 0.03, 0.07), CONCRETE, with([0.30, 0.22, 0.16, 1.0], mat::DIRT));
        m.lump(v(x + 0.025, 0.045, 0.05), [0.03, 0.025, 0.02], 500 + (x * 50.0) as u32, HEDGE);
    }
}

// ------------------------------------------------------------ garages

/// A house that can have a garage out back, its drive down one side
/// (`Model::Driven`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Home {
    Cottage(u8, u8),
    Detached(u8, u8),
    Suburban(u8, u8),
    House(u8, u8, u8),
    Cabin(u8, u8, u8),
    Mansion(u8, u8, u8),
    MillHouse(u8, u8),
}

impl Home {
    /// The house drawn as `m`, if it's one.
    pub fn of(m: Model) -> Option<Home> {
        Some(match m {
            Model::Cottage(v, l) => Home::Cottage(v, l),
            Model::Detached(v, l) => Home::Detached(v, l),
            Model::Suburban(v, l) => Home::Suburban(v, l),
            Model::House(s, v, l) => Home::House(s, v, l),
            Model::Cabin(e, v, l) => Home::Cabin(e, v, l),
            Model::Mansion(e, v, l) => Home::Mansion(e, v, l),
            Model::MillHouse(0, v, l) => Home::MillHouse(v, l),
            _ => return None,
        })
    }

    pub fn model(self) -> Model {
        match self {
            Home::Cottage(v, l) => Model::Cottage(v, l),
            Home::Detached(v, l) => Model::Detached(v, l),
            Home::Suburban(v, l) => Model::Suburban(v, l),
            Home::House(s, v, l) => Model::House(s, v, l),
            Home::Cabin(e, v, l) => Model::Cabin(e, v, l),
            Home::Mansion(e, v, l) => Model::Mansion(e, v, l),
            Home::MillHouse(v, l) => Model::MillHouse(0, v, l),
        }
    }
}

/// The least and the most a drive runs down beside a house out from the
/// middle of its plot (in the house's model, which spans its unit).
pub const DRIVE_X: [f32; 2] = [0.30, 0.42];

/// Half a drive's width: cinder (the motor age), then concrete.
pub const DRIVE_HALF: [f32; 2] = [0.06, 0.07];

/// Half a back garage's width: one car, then two (postwar on).
pub const GARAGE_HALF: [f32; 2] = [0.09, 0.16];

/// How far either side of a drive's middle the ground is kept clear.
const DRIVE_CLEAR: f32 = 0.085;

/// The ground kept clear for a drive down a house's model at `x` (out
/// from its middle, + or -), [x0, x1, z0, z1].
pub fn drive_strip(x: f32) -> [f32; 4] {
    [x - DRIVE_CLEAR, x + DRIVE_CLEAR, -0.6, 0.6]
}

/// Where house `h`'s drive to a garage out back runs down beside it, out
/// from the middle of its model (+ or -): down the side where the least
/// of its yard has to go to keep it clear, far enough out to keep off the
/// house (`DRIVE_X`). None for a house with its own garage, carport or
/// drive (`Mesh::own_parking`), and one with no room down either side.
pub fn drive_x(h: Home) -> Option<f32> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static AT: OnceLock<Mutex<HashMap<Home, Option<f32>>>> = OnceLock::new();
    let at = AT.get_or_init(Default::default);
    if let Some(&x) = at.lock().unwrap().get(&h) {
        return x;
    }
    let x = match (drive_down(h, 1.0), drive_down(h, -1.0)) {
        _ if h.model().build().own_parking => None,
        (Some(a), Some(b)) => Some(if b.1 < a.1 { b.0 } else { a.0 }),
        (a, b) => a.or(b).map(|d| d.0),
    };
    at.lock().unwrap().insert(h, x);
    x
}

/// A drive down side `side` (+1: +x) of house `h`: where it runs, and how
/// much of the yard has to go to keep it clear (the volume of what's left
/// out or cut back); None if the house leaves no room that side.
pub fn drive_down(h: Home, side: f32) -> Option<(f32, f32)> {
    // How far out the house itself comes that side.
    let half = if side > 0.0 { [0.0, 0.6, -0.6, 0.6] } else { [-0.6, 0.0, -0.6, 0.6] };
    let edge = h.model().build_clear(Some(half)).cleared.iter().filter(|c| is_house(c)).map(|&(lo, hi, _)| if side > 0.0 { hi[0] } else { -lo[0] }).fold(0.0, f32::max);
    let x = (edge + DRIVE_CLEAR).max(DRIVE_X[0]);
    if x > DRIVE_X[1] {
        return None;
    }
    let m = h.model().build_clear(Some(drive_strip(side * x)));
    if m.cleared.iter().any(is_house) {
        return None;
    }
    Some((side * x, m.cleared.iter().map(|&(lo, hi, _)| (hi[0] - lo[0]) * (hi[2] - lo[2]) * (hi[1] - lo[1]).max(0.005)).sum()))
}

/// Whether something left out to keep a drive clear (see
/// `Mesh::cleared`) is part of the house: a box or roof, big and tall
/// (not a shed or a privy).
pub(super) fn is_house(&(lo, hi, solid): &(V3, V3, bool)) -> bool {
    solid && hi[1] > 0.1 && hi[1] - lo[1] > 0.06 && (hi[0] - lo[0]) * (hi[2] - lo[2]) > 0.012
}

/// A drive (0 cinder, 1 concrete), one long along Z (stretched to its
/// length), its middle at the origin.
pub(super) fn drive(m: &mut Mesh, era: u8) {
    let dw = DRIVE_HALF[era as usize];
    m.pad(-dw, -0.5, dw, 0.5, 0.009, if era == 0 { CINDER } else { CONCRETE });
}

/// The cinder of a motor-age drive.
const CINDER: Rgba = [0.46, 0.44, 0.42, 1.0];

/// How far a back garage's apron runs out in front of its doors (its
/// drive, a `Model::Drive`, runs on from there to the street).
pub const GARAGE_APRON: f32 = 0.12;

/// A garage at the back of a deep plot, its doors toward the street and an
/// apron in front of them (`GARAGE_APRON`): 0 a frame garage for one car
/// under a gable, with hinged doors and cinders (the motor age); 1 a
/// two-car garage under a low roof with an up-and-over door and concrete
/// (postwar on).
pub(super) fn back_garage(m: &mut Mesh, era: u8) {
    let (z0, z1, h) = (-0.13, 0.13, 0.1);
    let hw = GARAGE_HALF[era as usize];
    let (wall, roof, pitch) = if era == 0 { (with([0.78, 0.72, 0.60, 1.0], mat::SIDING), HOUSE_ROOFS[1], 0.06) } else { (with([0.90, 0.89, 0.85, 1.0], mat::SIDING), HOUSE_ROOFS[3], 0.035) };
    m.block(v(-hw, 0.0, z1), v(hw, 0.004, z1 + GARAGE_APRON), if era == 0 { CINDER } else { CONCRETE });
    m.cuboid(v(-hw, 0.0, z0), v(hw, h, z1), wall, wall);
    m.gable(-hw - 0.012, z0 - 0.01, hw + 0.012, z1 + 0.014, h, pitch, true, roof, wall);
    if era == 0 {
        // Two doors on strap hinges, a little window in the side.
        for (a, b) in [(-0.072, -0.003), (0.003, 0.072)] {
            m.block(v(a, 0.0, z1), v(b, 0.082, z1 + 0.004), DOORS[2]);
            for y in [0.018, 0.064] {
                m.block(v(a + 0.006, y, z1 + 0.004), v(b - 0.006, y + 0.005, z1 + 0.006), IRON);
            }
        }
        side_pane(m, hw, -0.06, 0.02, 0.045, 0.08, 1.0);
    } else {
        m.block(v(-0.135, 0.0, z1), v(0.135, 0.084, z1 + 0.005), [0.94, 0.94, 0.92, 1.0]);
        for r in 1..4 {
            m.block(v(-0.135, 0.021 * r as f32, z1 + 0.005), v(0.135, 0.021 * r as f32 + 0.003, z1 + 0.007), [0.80, 0.80, 0.78, 1.0]);
        }
    }
}
