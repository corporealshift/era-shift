//! Parks, as their era has them (`era_world::modern::tech_name`): the
//! town green, the bandstand and promenade, playgrounds and ball fields,
//! the municipal pool, courts and jogging trails, and the greenway with
//! its skate park and splash pad. Each look has `PARK_VARIANTS` layouts:
//! the first is the one a park is known by; a park laid over several
//! plots has it once and the others round it.

use super::*;

/// Looks, by era, and layouts of each.
pub const PARK_LOOKS: u8 = 6;
pub const PARK_VARIANTS: u8 = 3;

/// What stands in the parks laid out over an area (`Model::ParkPiece`):
/// the centrepieces (the soldiers' monument, the bandstand, the
/// fountain); a playground's swings and slides, and the later steel ones;
/// and ball fields' light masts, bleachers and backstops.
pub const PIECES: u8 = 8;
pub const PIECE_MONUMENT: u8 = 0;
pub const PIECE_BANDSTAND: u8 = 1;
pub const PIECE_FOUNTAIN: u8 = 2;
pub const PIECE_PLAYGROUND: u8 = 3;
pub const PIECE_PLAYGROUND_LATER: u8 = 4;
pub const PIECE_MAST: u8 = 5;
pub const PIECE_BLEACHERS: u8 = 6;
pub const PIECE_BACKSTOP: u8 = 7;

/// One of them, about its middle, standing on the ground (the bleachers
/// face -z, rising toward +z; the backstop curves round behind, toward +z).
pub(crate) fn piece(m: &mut Mesh, k: u8) {
    match k {
        PIECE_MONUMENT => monument(m, 0.0, 0.0),
        PIECE_BANDSTAND => bandstand(m),
        PIECE_PLAYGROUND | PIECE_PLAYGROUND_LATER => playground(m, k == PIECE_PLAYGROUND_LATER),
        PIECE_MAST => {
            m.beam(v(0.0, 0.0, 0.0), v(0.0, 0.48, 0.0), 0.008, FENCE);
            m.block(v(-0.05, 0.46, -0.02), v(0.05, 0.5, 0.0), FENCE);
            m.block(v(-0.045, 0.465, -0.024), v(0.045, 0.495, -0.02), LAMP_GLOW);
        }
        PIECE_BLEACHERS => {
            for r in 0..4 {
                let z = 0.05 * r as f32;
                m.block(v(-0.25, 0.0, z), v(0.25, 0.018 + 0.02 * r as f32, z + 0.05), WOOD);
            }
            m.block(v(-0.25, 0.0, 0.2), v(0.25, 0.1, 0.205), FENCE);
        }
        PIECE_BACKSTOP => {
            let n = 6;
            let pt = |i: usize| {
                let a = std::f32::consts::PI * (0.15 + 0.7 * i as f32 / n as f32);
                (0.22 * a.cos(), 0.22 * a.sin())
            };
            for i in 0..=n {
                let (x, z) = pt(i);
                m.beam(v(x, 0.0, z), v(x, 0.2, z), 0.004, FENCE);
            }
            for i in 0..n {
                let ((x0, z0), (x1, z1)) = (pt(i), pt(i + 1));
                m.beam(v(x0, 0.2, z0), v(x1, 0.2, z1), 0.003, FENCE);
                m.quad_out(v(x0, 0.01, z0), v(x1, 0.01, z1), v(x1, 0.2, z1), v(x0, 0.2, z0), with([0.55, 0.57, 0.6, 1.0], mat::METAL), v(0.0, 0.1, 0.0));
            }
        }
        _ => fountain(m, 0.0, 0.0, 0.3),
    }
}

/// The look for a park's technology level (0..=6).
pub fn park_look(tech: u8) -> u8 {
    [0, 1, 2, 2, 3, 4, 5][tech.min(6) as usize]
}

const GRAVEL: Rgba = with([0.80, 0.74, 0.58, 1.0], mat::PAVING);
const WALK: Rgba = with([0.74, 0.73, 0.70, 1.0], mat::CONCRETE);
const INFIELD: Rgba = with([0.62, 0.44, 0.30, 1.0], mat::DIRT);
const SANDPIT: Rgba = with([0.86, 0.78, 0.58, 1.0], mat::SAND);
const POOL: Rgba = with([0.30, 0.64, 0.80, 1.0], mat::WATER);
const HEDGE: Rgba = with([0.20, 0.38, 0.20, 1.0], mat::FOLIAGE);
const FENCE: Rgba = with([0.58, 0.60, 0.62, 1.0], mat::METAL);
const RED: Rgba = with([0.80, 0.20, 0.15, 1.0], mat::PAINT);
const YELLOW: Rgba = with([0.95, 0.75, 0.15, 1.0], mat::PAINT);
const BLUE: Rgba = with([0.20, 0.42, 0.80, 1.0], mat::PAINT);
const ORANGE: Rgba = with([0.92, 0.48, 0.16, 1.0], mat::PAINT);
const COURT: Rgba = with([0.22, 0.46, 0.40, 1.0], mat::PAINT);
const CLAY: Rgba = with([0.62, 0.32, 0.24, 1.0], mat::PAINT);
const LINE: Rgba = with([0.94, 0.94, 0.90, 1.0], mat::PAINT);
/// The lawn's top: what stands on it stands from here.
const TOP: f32 = 0.012;

pub(crate) fn park(m: &mut Mesh, look: u8, var: u8) {
    m.sheet(-0.48, -0.48, 0.48, 0.48, TOP, 12, 0.04, LAWN);
    match (look.min(PARK_LOOKS - 1), var % PARK_VARIANTS) {
        // The town green: a soldiers' monument, the flag, elms.
        (0, 0) => {
            cross_paths(m, 0.08, GRAVEL);
            monument(m, 0.0, 0.0);
            flagpole(m, 0.2, 0.2, 0.42, with([0.75, 0.16, 0.14, 1.0], mat::PAINT));
            corner_trees(m, 0.33, 1.15);
            put(m, PROP_BENCH, 0.16, 0.0, -std::f32::consts::FRAC_PI_2);
            put(m, PROP_BENCH, -0.16, 0.0, std::f32::consts::FRAC_PI_2);
        }
        (0, 1) => {
            m.pad(-0.48, 0.34, 0.48, 0.42, TOP + 0.004, GRAVEL);
            for (k, (x, z)) in [(-0.3, -0.28), (0.05, -0.34), (0.32, -0.12), (-0.12, 0.02), (0.22, 0.18), (-0.34, 0.16)].into_iter().enumerate() {
                tree_in(m, k as u8 % 3, x, z, 1.0 + 0.1 * (k % 2) as f32);
            }
            put(m, PROP_BENCH, -0.2, 0.31, 0.0);
            put(m, PROP_BENCH, 0.2, 0.31, 0.0);
            put(m, PROP_GAS_LAMP, 0.0, 0.3, 0.0);
        }
        (0, _) => {
            cross_paths(m, 0.08, GRAVEL);
            fountain(m, 0.0, 0.0, 0.12);
            corner_trees(m, 0.32, 1.05);
        }
        // Bandstand and promenade.
        (1, 0) => {
            cross_paths(m, 0.08, GRAVEL);
            bandstand(m);
            for (x, z) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                put(m, PROP_FLOWERS, x, z, 0.0);
            }
            corner_trees(m, 0.34, 1.1);
            put(m, PROP_GAS_LAMP, 0.08, 0.32, 0.0);
            put(m, PROP_GAS_LAMP, -0.08, -0.32, 0.0);
            put(m, PROP_BENCH, -0.16, 0.08, std::f32::consts::FRAC_PI_2);
            put(m, PROP_BENCH, 0.16, -0.08, -std::f32::consts::FRAC_PI_2);
        }
        (1, 1) => {
            // The promenade: a broad walk between rows of trees.
            m.pad(-0.48, -0.08, 0.48, 0.08, TOP + 0.004, GRAVEL);
            for x in [-0.36f32, -0.12, 0.12, 0.36] {
                for z in [-0.22f32, 0.22] {
                    tree_in(m, 0, x, z, 0.95);
                }
            }
            for x in [-0.24f32, 0.0, 0.24] {
                put(m, PROP_GAS_LAMP, x, -0.1, 0.0);
                put(m, PROP_BENCH, x, 0.11, std::f32::consts::PI);
            }
        }
        (1, _) => {
            // A formal garden: hedged beds round a fountain.
            cross_paths(m, 0.08, GRAVEL);
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (x0, x1) = if sx < 0.0 { (-0.4, -0.08) } else { (0.08, 0.4) };
                let (z0, z1) = if sz < 0.0 { (-0.4, -0.08) } else { (0.08, 0.4) };
                hedged_bed(m, x0, z0, x1, z1);
            }
            fountain(m, 0.0, 0.0, 0.07);
        }
        // Playground and ball fields.
        (2, 0) => {
            diamond(m, false);
            tree_in(m, 1, -0.38, -0.38, 1.0);
            tree_in(m, 2, 0.38, -0.38, 1.0);
        }
        (2, 1) => {
            playground(m, false);
            tree_in(m, 0, -0.36, -0.34, 1.05);
            tree_in(m, 2, 0.36, 0.34, 1.0);
            put(m, PROP_BENCH, -0.3, 0.3, 0.0);
        }
        (2, _) => picnic_grove(m),
        // The municipal pool.
        (3, 0) => pool(m),
        (3, 1) => {
            playground(m, true);
            tree_in(m, 1, -0.36, -0.36, 1.0);
            tree_in(m, 0, 0.36, 0.36, 1.05);
            put(m, PROP_BENCH, 0.3, -0.3, std::f32::consts::PI);
        }
        (3, _) => diamond(m, true),
        // Courts and jogging trails.
        (4, 0) => tennis(m),
        (4, 1) => {
            jogging_loop(m);
            basketball(m);
        }
        (4, _) => {
            jogging_loop(m);
            soccer(m);
        }
        // The greenway: skate park, splash pad, meadow and gardens.
        (_, 0) => skate_park(m),
        (_, 1) => splash_pad(m),
        _ => greenway(m),
    }
}

/// A tree, moved in from the edge as far as its crown needs to stay on
/// the park's own ground.
fn tree_in(m: &mut Mesh, var: u8, x: f32, z: f32, s: f32) {
    let r = 0.16 * s;
    let lim = 0.49 - r;
    tree(m, var, x.clamp(-lim, lim), z.clamp(-lim, lim), s);
}

/// A prop from `prop`, standing on the lawn.
fn put(m: &mut Mesh, k: u8, x: f32, z: f32, yaw: f32) {
    let mut p = Mesh::new();
    prop(&mut p, k);
    m.append(&p, yaw, v(x, TOP - 0.002, z));
}

fn cross_paths(m: &mut Mesh, w: f32, c: Rgba) {
    let h = 0.5 * w;
    m.pad(-h, -0.48, h, 0.48, TOP + 0.004, c);
    m.pad(-0.48, -h, 0.48, h, TOP + 0.004, c);
}

fn corner_trees(m: &mut Mesh, d: f32, s: f32) {
    for (k, (x, z)) in [(-d, -d), (d, -d), (-d, d), (d, d)].into_iter().enumerate() {
        tree_in(m, k as u8, x, z, s);
    }
}

/// A soldiers' monument: an obelisk on a stepped plinth.
fn monument(m: &mut Mesh, x: f32, z: f32) {
    m.block(v(x - 0.06, TOP, z - 0.06), v(x + 0.06, TOP + 0.02, z + 0.06), STONE);
    m.block(v(x - 0.04, TOP + 0.02, z - 0.04), v(x + 0.04, TOP + 0.045, z + 0.04), STONE);
    m.block(v(x - 0.02, TOP + 0.045, z - 0.02), v(x + 0.02, 0.22, z + 0.02), STONE);
    m.cone(x, z, 0.22, 0.26, 0.028, 4, STONE);
}

fn fountain(m: &mut Mesh, x: f32, z: f32, r: f32) {
    m.cylinder(x, z, TOP, TOP + 0.03, r, 12, STONE, STONE);
    m.cylinder(x, z, TOP + 0.03, TOP + 0.031, r - 0.012, 12, POOL, POOL);
    m.cylinder(x, z, TOP + 0.03, TOP + 0.08, 0.015, 6, STONE, STONE);
    m.cylinder(x, z, TOP + 0.08, TOP + 0.09, 0.4 * r, 10, STONE, POOL);
}

/// The octagonal bandstand of the 1900s.
fn bandstand(m: &mut Mesh) {
    m.cylinder(0.0, 0.0, 0.0, 0.04, 0.13, 8, STONE, STONE);
    for k in 0..8 {
        let a = std::f32::consts::TAU * k as f32 / 8.0;
        let (x, z) = (0.11 * a.cos(), 0.11 * a.sin());
        m.block(v(x - 0.006, 0.04, z - 0.006), v(x + 0.006, 0.15, z + 0.006), TRIM);
    }
    m.cone(0.0, 0.0, 0.15, 0.25, 0.15, 8, RAIL_GREEN);
}

fn hedged_bed(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32) {
    let t = 0.018;
    m.block(v(x0, TOP, z0), v(x1, TOP + 0.025, z0 + t), HEDGE);
    m.block(v(x0, TOP, z1 - t), v(x1, TOP + 0.025, z1), HEDGE);
    m.block(v(x0, TOP, z0 + t), v(x0 + t, TOP + 0.025, z1 - t), HEDGE);
    m.block(v(x1 - t, TOP, z0 + t), v(x1, TOP + 0.025, z1 - t), HEDGE);
    let (cx, cz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
    for (dx, dz) in [(-0.06, -0.06), (0.06, -0.06), (-0.06, 0.06), (0.06, 0.06), (0.0, 0.0)] {
        put(m, PROP_FLOWERS, cx + dx, cz + dz, dx * 7.0);
    }
}

/// A ball diamond, its infield toward the front; lit at night later on.
fn diamond(m: &mut Mesh, lights: bool) {
    let y = TOP + 0.002;
    let (home, first, second, third) = ([0.0, y, 0.38], [0.24, y, 0.14], [0.0, y, -0.1], [-0.24, y, 0.14]);
    m.quad_out(home, first, second, third, INFIELD, [0.0, 0.0, 0.14]);
    // The grass inside the base paths.
    let inner = |p: V3| [0.62 * p[0], y + 0.001, 0.14 + 0.62 * (p[2] - 0.14)];
    m.quad_out(inner(home), inner(first), inner(second), inner(third), LAWN, [0.0, 0.0, 0.14]);
    m.cylinder(0.0, 0.14, y, y + 0.008, 0.03, 8, INFIELD, INFIELD);
    for p in [first, second, third] {
        m.block(v(p[0] - 0.012, y, p[2] - 0.012), v(p[0] + 0.012, y + 0.006, p[2] + 0.012), LINE);
    }
    m.block(v(-0.01, y, 0.37), v(0.01, y + 0.004, 0.39), LINE);
    // The backstop.
    for (x0, z0, x1, z1) in [(-0.1, 0.45, 0.1, 0.45), (-0.1, 0.45, -0.16, 0.39), (0.1, 0.45, 0.16, 0.39)] {
        for (x, z) in [(x0, z0), (x1, z1)] {
            m.beam(v(x, 0.0, z), v(x, 0.12, z), 0.004, FENCE);
        }
        m.beam(v(x0, 0.12, z0), v(x1, 0.12, z1), 0.003, FENCE);
        m.quad_out(v(x0, 0.01, z0), v(x1, 0.01, z1), v(x1, 0.12, z1), v(x0, 0.12, z0), with([0.55, 0.57, 0.6, 1.0], mat::METAL), v(0.0, 0.06, 0.2));
    }
    // Bleachers along the third-base line.
    for r in 0..3 {
        let x = -0.44 + 0.03 * r as f32;
        m.block(v(-0.46, 0.0, 0.0), v(x + 0.03, 0.025 + 0.022 * r as f32, 0.28), WOOD);
    }
    if lights {
        for (x, z) in [(-0.44, -0.4), (0.44, -0.4), (0.44, 0.44)] {
            m.beam(v(x, 0.0, z), v(x, 0.42, z), 0.007, FENCE);
            m.cuboid(v(x - 0.04, 0.42, z - 0.012), v(x + 0.04, 0.46, z + 0.012), LAMP_GLOW, FENCE);
        }
    }
}

/// Swings, a slide, a sandbox, a seesaw and a roundabout; later a
/// climbing frame of steel pipe and a tire swing.
fn playground(m: &mut Mesh, later: bool) {
    // The swings.
    let (z, h) = (-0.16, 0.13);
    for x in [-0.12f32, 0.12] {
        m.beam(v(x, 0.0, z - 0.05), v(x, h, z), 0.005, if later { BLUE } else { IRON });
        m.beam(v(x, 0.0, z + 0.05), v(x, h, z), 0.005, if later { BLUE } else { IRON });
    }
    m.beam(v(-0.12, h, z), v(0.12, h, z), 0.005, if later { BLUE } else { IRON });
    for x in [-0.06f32, 0.0, 0.06] {
        m.beam(v(x, h, z), v(x, 0.04, z), 0.0015, FENCE);
        m.block(v(x - 0.014, 0.036, z - 0.008), v(x + 0.014, 0.042, z + 0.008), if later { RED } else { WOOD });
    }
    // The slide: a ladder up the back, the chute down to the front.
    let (sx, top) = (0.24, 0.11);
    for dz in [-0.02f32, 0.02] {
        m.beam(v(sx + 0.03, 0.0, -0.2 + dz), v(sx + 0.0, top, -0.16 + dz), 0.004, FENCE);
    }
    m.quad_out(v(sx - 0.02, top, -0.15), v(sx + 0.02, top, -0.15), v(sx + 0.02, 0.02, 0.06), v(sx - 0.02, 0.02, 0.06), if later { YELLOW } else { FENCE }, v(sx, 0.0, -0.15));
    m.block(v(sx - 0.025, top - 0.006, -0.19), v(sx + 0.025, top, -0.14), FENCE);
    if later {
        // A climbing frame of pipe, and a tire on a rope.
        let (cx, cz, s) = (-0.2, 0.16, 0.06);
        for i in 0..3 {
            for j in 0..3 {
                let (x, z) = (cx + (i as f32 - 1.0) * s, cz + (j as f32 - 1.0) * s);
                m.beam(v(x, 0.0, z), v(x, 0.12, z), 0.003, RED);
            }
            for y in [0.06f32, 0.12] {
                let d = (i as f32 - 1.0) * s;
                m.beam(v(cx - s, y, cz + d), v(cx + s, y, cz + d), 0.003, RED);
                m.beam(v(cx + d, y, cz - s), v(cx + d, y, cz + s), 0.003, RED);
            }
        }
        m.beam(v(0.1, 0.0, 0.2), v(0.1, 0.14, 0.2), 0.005, BLUE);
        m.beam(v(0.1, 0.14, 0.2), v(0.18, 0.14, 0.2), 0.004, BLUE);
        m.beam(v(0.18, 0.14, 0.2), v(0.18, 0.05, 0.2), 0.0015, FENCE);
        m.cylinder(0.18, 0.2, 0.035, 0.05, 0.025, 8, WHEEL, WHEEL);
    } else {
        // A sandbox, a seesaw and a roundabout.
        m.block(v(-0.3, 0.0, 0.06), v(-0.08, 0.025, 0.28), WOOD);
        m.block(v(-0.28, 0.0, 0.08), v(-0.1, 0.027, 0.26), SANDPIT);
        m.block(v(0.13, 0.0, 0.18), v(0.15, 0.03, 0.2), IRON);
        m.beam(v(0.04, 0.02, 0.19), v(0.24, 0.04, 0.19), 0.006, WOOD);
        m.cylinder(0.08, 0.36, TOP, 0.028, 0.06, 10, RED, RED);
        m.beam(v(0.08, 0.028, 0.36), v(0.08, 0.06, 0.36), 0.004, IRON);
    }
}

/// A picnic shelter and tables under the trees.
fn picnic_grove(m: &mut Mesh) {
    let (x0, z0, x1, z1) = (-0.13, -0.12, 0.13, 0.08);
    for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
        m.beam(v(x, 0.0, z), v(x, 0.11, z), 0.006, DARK_WOOD);
    }
    m.hip(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, 0.11, 0.09, with([0.30, 0.36, 0.30, 1.0], mat::SHINGLE));
    for (x, z) in [(-0.05, -0.02), (0.07, -0.02), (-0.3, 0.32), (0.26, 0.3)] {
        picnic_table(m, x, z);
    }
    m.block(v(0.3, 0.0, -0.3), v(0.34, 0.05, -0.26), IRON);
    for (k, (x, z)) in [(-0.38, -0.36), (0.38, -0.34), (-0.4, 0.06), (0.4, 0.1), (0.0, 0.4)].into_iter().enumerate() {
        tree_in(m, k as u8 % 4, x, z, 1.1);
    }
}

fn picnic_table(m: &mut Mesh, x: f32, z: f32) {
    m.block(v(x - 0.05, 0.035, z - 0.022), v(x + 0.05, 0.042, z + 0.022), WOOD);
    for dz in [-0.04f32, 0.04] {
        m.block(v(x - 0.05, 0.02, z + dz - 0.009), v(x + 0.05, 0.025, z + dz + 0.009), WOOD);
    }
    for dx in [-0.035f32, 0.035] {
        m.block(v(x + dx - 0.004, 0.0, z - 0.04), v(x + dx + 0.004, 0.035, z + 0.04), WOOD);
    }
}

/// The municipal pool: the water in a concrete deck, a diving board and
/// a lifeguard's chair, the bathhouse behind, a fence round.
fn pool(m: &mut Mesh) {
    let (x0, z0, x1, z1) = (-0.3, -0.16, 0.3, 0.26);
    let (dx0, dz0, dx1, dz1) = (-0.42, -0.3, 0.42, 0.4);
    let d = 0.02;
    m.block(v(dx0, 0.0, dz0), v(dx1, d, z0), WALK);
    m.block(v(dx0, 0.0, z1), v(dx1, d, dz1), WALK);
    m.block(v(dx0, 0.0, z0), v(x0, d, z1), WALK);
    m.block(v(x1, 0.0, z0), v(dx1, d, z1), WALK);
    m.block(v(x0, 0.0, z0), v(x1, d - 0.004, z1), POOL);
    for k in 1..5 {
        let x = x0 + (x1 - x0) * k as f32 / 5.0;
        m.block(v(x - 0.003, d - 0.004, z0 + 0.02), v(x + 0.003, d - 0.003, z1 - 0.02), BLUE);
    }
    // The diving board, over the deep end.
    m.block(v(-0.03, d, z0 - 0.06), v(0.03, d + 0.02, z0 - 0.02), WALK);
    m.block(v(-0.015, d + 0.02, z0 - 0.06), v(0.015, d + 0.025, z0 + 0.06), LINE);
    // The lifeguard's chair.
    let (lx, lz) = (x1 + 0.05, 0.04);
    for (a, b) in [(-0.02f32, -0.02f32), (0.02, -0.02), (-0.02, 0.02), (0.02, 0.02)] {
        m.beam(v(lx + a, d, lz + b), v(lx + 0.4 * a, 0.1, lz + 0.4 * b), 0.003, LINE);
    }
    m.block(v(lx - 0.015, 0.1, lz - 0.015), v(lx + 0.015, 0.108, lz + 0.015), RED);
    // Umbrellas and loungers along the near side.
    for (k, x) in [-0.24f32, 0.0, 0.24].into_iter().enumerate() {
        m.beam(v(x, d, 0.33), v(x, 0.1, 0.33), 0.003, LINE);
        m.cone(x, 0.33, 0.085, 0.11, 0.06, 8, [RED, YELLOW, BLUE][k]);
        m.block(v(x + 0.04, d, 0.3), v(x + 0.07, d + 0.012, 0.37), LINE);
    }
    // The bathhouse behind.
    let wall = with([0.80, 0.70, 0.52, 1.0], mat::STUCCO);
    m.cuboid(v(-0.34, 0.0, -0.47), v(0.34, 0.11, -0.32), wall, TAR);
    m.block(v(-0.34, 0.11, -0.47), v(0.34, 0.12, -0.32), with([0.36, 0.30, 0.24, 1.0], mat::PAINT));
    m.windows(v(-0.34, 0.0, -0.47), v(0.34, 0.11, -0.32), 1, 5, 1, WINDOW);
    m.block(v(-0.03, 0.0, -0.322), v(0.03, 0.07, -0.316), BLUE);
    // The fence: posts and a top rail round the deck.
    let rail = |m: &mut Mesh, a: V3, b: V3| {
        m.beam(a, b, 0.003, FENCE);
        m.beam(v(a[0], 0.0, a[2]), a, 0.003, FENCE);
    };
    let h = 0.07;
    rail(m, v(dx0 - 0.02, h, dz0), v(dx0 - 0.02, h, dz1 + 0.02));
    rail(m, v(dx0 - 0.02, h, dz1 + 0.02), v(dx1 + 0.02, h, dz1 + 0.02));
    rail(m, v(dx1 + 0.02, h, dz1 + 0.02), v(dx1 + 0.02, h, dz0));
    tree_in(m, 2, -0.45, 0.45, 0.9);
    tree_in(m, 0, 0.45, -0.42, 0.9);
}

/// A jogging loop round the edge, with stations to stretch at.
fn jogging_loop(m: &mut Mesh) {
    let (a, b, w) = (0.36, 0.43, with([0.66, 0.42, 0.34, 1.0], mat::DIRT));
    m.pad(-b, -b, b, -a, TOP + 0.004, w);
    m.pad(-b, a, b, b, TOP + 0.004, w);
    m.pad(-b, -a, -a, a, TOP + 0.004, w);
    m.pad(a, -a, b, a, TOP + 0.004, w);
    for (x, z) in [(-0.46f32, -0.1f32), (0.46, 0.12)] {
        m.beam(v(x, 0.0, z - 0.03), v(x, 0.07, z - 0.03), 0.003, FENCE);
        m.beam(v(x, 0.0, z + 0.03), v(x, 0.07, z + 0.03), 0.003, FENCE);
        m.beam(v(x, 0.07, z - 0.03), v(x, 0.07, z + 0.03), 0.003, FENCE);
    }
}

/// Two tennis courts behind a fence.
fn tennis(m: &mut Mesh) {
    m.sheet(-0.46, -0.42, 0.46, 0.42, TOP + 0.004, 8, 0.02, CLAY);
    let y = TOP + 0.004;
    for (x0, x1) in [(-0.42f32, -0.04f32), (0.04, 0.42)] {
        m.sheet(x0, -0.38, x1, 0.38, y + 0.003, 6, 0.004, COURT);
        let y = y + 0.001;
        let l = |m: &mut Mesh, a: [f32; 2], b: [f32; 2]| m.pad(a[0], a[1], b[0], b[1], y + 0.003, LINE);
        let t = 0.004;
        l(m, [x0, -0.38], [x1, -0.38 + t]);
        l(m, [x0, 0.38 - t], [x1, 0.38]);
        l(m, [x0, -0.38], [x0 + t, 0.38]);
        l(m, [x1 - t, -0.38], [x1, 0.38]);
        l(m, [x0 + 0.04, -0.38], [x0 + 0.04 + t, 0.38]);
        l(m, [x1 - 0.04 - t, -0.38], [x1 - 0.04, 0.38]);
        for z in [-0.2f32, 0.2] {
            l(m, [x0 + 0.04, z - 0.5 * t], [x1 - 0.04, z + 0.5 * t]);
        }
        let cx = 0.5 * (x0 + x1);
        l(m, [cx - 0.5 * t, -0.2], [cx + 0.5 * t, 0.2]);
        // The net.
        m.block(v(x0 - 0.01, y, -0.002), v(x1 + 0.01, y + 0.03, 0.002), with([0.12, 0.12, 0.13, 1.0], mat::PAINT));
        m.block(v(x0 - 0.01, y + 0.028, -0.003), v(x1 + 0.01, y + 0.032, 0.003), LINE);
    }
    for (x, z) in [(-0.46f32, -0.42f32), (0.46, -0.42), (-0.46, 0.42), (0.46, 0.42), (0.0, -0.42), (0.0, 0.42)] {
        m.beam(v(x, 0.0, z), v(x, 0.1, z), 0.004, FENCE);
    }
    m.beam(v(-0.46, 0.1, -0.42), v(0.46, 0.1, -0.42), 0.003, FENCE);
    m.beam(v(-0.46, 0.1, 0.42), v(0.46, 0.1, 0.42), 0.003, FENCE);
    m.beam(v(-0.46, 0.1, -0.42), v(-0.46, 0.1, 0.42), 0.003, FENCE);
    m.beam(v(0.46, 0.1, -0.42), v(0.46, 0.1, 0.42), 0.003, FENCE);
}

/// A basketball court inside the loop.
fn basketball(m: &mut Mesh) {
    let y = TOP;
    m.sheet(-0.26, -0.18, 0.26, 0.18, y + 0.004, 4, 0.006, LOT);
    let y = y + 0.004;
    let l = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32| m.pad(x0, z0, x1, z1, y + 0.0015, LINE);
    l(m, -0.25, -0.17, 0.25, -0.166);
    l(m, -0.25, 0.166, 0.25, 0.17);
    l(m, -0.25, -0.17, -0.246, 0.17);
    l(m, 0.246, -0.17, 0.25, 0.17);
    l(m, -0.002, -0.17, 0.002, 0.17);
    for s in [-1.0f32, 1.0] {
        let x = 0.25 * s;
        m.block(v(x.min(x - 0.08 * s), y, -0.04), v(x.max(x - 0.08 * s), y + 0.0012, 0.04), ORANGE);
        m.beam(v(x + 0.02 * s, 0.0, 0.0), v(x + 0.02 * s, 0.11, 0.0), 0.004, FENCE);
        m.block(v(x.min(x + 0.012 * s), 0.09, -0.03), v(x.max(x + 0.012 * s), 0.12, 0.03), LINE);
        m.cylinder(x - 0.015 * s, 0.0, 0.095, 0.098, 0.012, 8, ORANGE, ORANGE);
    }
    tree_in(m, 0, -0.2, 0.28, 0.85);
    tree_in(m, 1, 0.22, -0.28, 0.85);
}

/// A soccer pitch inside the loop.
fn soccer(m: &mut Mesh) {
    let y = TOP + 0.001;
    let l = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32| m.pad(x0, z0, x1, z1, y + 0.0025, LINE);
    l(m, -0.3, -0.28, 0.3, -0.276);
    l(m, -0.3, 0.276, 0.3, 0.28);
    l(m, -0.3, -0.28, -0.296, 0.28);
    l(m, 0.296, -0.28, 0.3, 0.28);
    l(m, -0.002, -0.28, 0.002, 0.28);
    for s in [-1.0f32, 1.0] {
        let x = 0.3 * s;
        l(m, x.min(x - 0.07 * s), -0.12, x.max(x - 0.07 * s), -0.116);
        l(m, x.min(x - 0.07 * s), 0.116, x.max(x - 0.07 * s), 0.12);
        l(m, (x - 0.07 * s) - 0.002, -0.12, (x - 0.07 * s) + 0.002, 0.12);
        for z in [-0.05f32, 0.05] {
            m.beam(v(x, 0.0, z), v(x, 0.045, z), 0.003, LINE);
        }
        m.beam(v(x, 0.045, -0.05), v(x, 0.045, 0.05), 0.003, LINE);
    }
    m.cylinder(0.0, 0.0, y, y + 0.002, 0.06, 16, LINE, LINE);
    m.cylinder(0.0, 0.0, y, y + 0.0025, 0.055, 16, LAWN, LAWN);
}

/// A wedge: a slope rising from `lo` toward `hi` along x, its top `h` at
/// the high end.
fn ramp(m: &mut Mesh, x_lo: f32, x_hi: f32, z0: f32, z1: f32, y: f32, h: f32, c: Rgba) {
    let inside = v(x_hi - 0.25 * (x_hi - x_lo), y + 0.25 * h, 0.5 * (z0 + z1));
    m.quad_out(v(x_lo, y, z0), v(x_hi, y + h, z0), v(x_hi, y + h, z1), v(x_lo, y, z1), c, inside);
    m.quad_out(v(x_hi, y, z0), v(x_hi, y + h, z0), v(x_hi, y + h, z1), v(x_hi, y, z1), c, inside);
    m.tri_out(v(x_lo, y, z0), v(x_hi, y, z0), v(x_hi, y + h, z0), c, inside);
    m.tri_out(v(x_lo, y, z1), v(x_hi, y, z1), v(x_hi, y + h, z1), c, inside);
}

/// A quarter pipe at the x = `xe` end, curving up toward it from the
/// inside (`s` 1 for the +x end, -1 for the -x end).
fn quarter_pipe(m: &mut Mesh, xe: f32, s: f32, z0: f32, z1: f32, y: f32, r: f32, c: Rgba) {
    let n = 5;
    let pt = |i: usize| {
        let t = i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
        (xe - s * (r - r * t.sin()), y + r - r * t.cos())
    };
    for i in 0..n {
        let ((xa, ya), (xb, yb)) = (pt(i), pt(i + 1));
        m.quad_out(v(xa, ya, z0), v(xb, yb, z0), v(xb, yb, z1), v(xa, ya, z1), c, v(xe + s * 0.05, y, 0.5 * (z0 + z1)));
        m.tri_out(v(xe, y, z0), v(xa, ya, z0), v(xb, yb, z0), c, v(xe, y + 0.3 * r, z0 + 0.01));
        m.tri_out(v(xe, y, z1), v(xa, ya, z1), v(xb, yb, z1), c, v(xe, y + 0.3 * r, z1 - 0.01));
    }
    // The deck along the top, with its coping.
    let (a, b) = if s > 0.0 { (xe, xe + 0.04) } else { (xe - 0.04, xe) };
    m.cuboid(v(a, y, z0), v(b, y + r, z1), c, c);
    m.beam(v(xe, y + r, z0), v(xe, y + r, z1), 0.003, FENCE);
}

/// The skate park: a concrete pad with quarter pipes, a fun box and a
/// rail, and a shade sail by the benches.
fn skate_park(m: &mut Mesh) {
    let c = with([0.70, 0.70, 0.68, 1.0], mat::CONCRETE);
    let y = TOP;
    m.sheet(-0.44, -0.36, 0.44, 0.3, y + 0.004, 8, 0.02, c);
    let y = y + 0.004;
    quarter_pipe(m, 0.38, 1.0, -0.3, 0.24, y, 0.08, c);
    quarter_pipe(m, -0.38, -1.0, -0.3, 0.24, y, 0.08, c);
    // The fun box: a table with a ramp up either side.
    m.block(v(-0.07, y, -0.1), v(0.07, y + 0.03, 0.06), c);
    ramp(m, -0.15, -0.07, -0.1, 0.06, y, 0.03, c);
    ramp(m, 0.15, 0.07, -0.1, 0.06, y, 0.03, c);
    m.beam(v(-0.16, y + 0.022, 0.16), v(0.16, y + 0.022, 0.16), 0.003, FENCE);
    for x in [-0.14f32, 0.14] {
        m.beam(v(x, y, 0.16), v(x, y + 0.022, 0.16), 0.003, FENCE);
    }
    // Paint on the pipes.
    m.block(v(0.42, y + 0.02, -0.12), v(0.423, y + 0.06, 0.02), ORANGE);
    m.block(v(-0.423, y + 0.02, 0.0), v(-0.42, y + 0.06, 0.14), BLUE);
    // The shade sail over the benches at the front.
    sail(m, [-0.3, 0.32], [0.3, 0.34], [0.0, 0.46], YELLOW);
    put(m, PROP_BENCH, -0.14, 0.4, 0.0);
    put(m, PROP_BENCH, 0.14, 0.4, 0.0);
}

/// A triangular shade sail on three poles.
fn sail(m: &mut Mesh, a: [f32; 2], b: [f32; 2], c: [f32; 2], col: Rgba) {
    let hs = [0.15, 0.13, 0.17];
    for (p, h) in [a, b, c].into_iter().zip(hs) {
        m.beam(v(p[0], 0.0, p[1]), v(p[0], h, p[1]), 0.003, FENCE);
    }
    let (pa, pb, pc) = (v(a[0], hs[0], a[1]), v(b[0], hs[1], b[1]), v(c[0], hs[2], c[1]));
    let mid = v((a[0] + b[0] + c[0]) / 3.0, 0.0, (a[1] + b[1] + c[1]) / 3.0);
    m.tri_out(pa, pb, pc, col, mid);
    m.tri_out(pa, pb, pc, col, v(mid[0], 1.0, mid[2]));
}

/// The splash pad: bright rings and jets on a round pad, meadow round.
fn splash_pad(m: &mut Mesh) {
    let pad = with([0.80, 0.78, 0.74, 1.0], mat::CONCRETE);
    m.cylinder(0.0, 0.0, TOP, TOP + 0.004, 0.24, 20, pad, pad);
    let y = TOP + 0.004;
    for (k, (x, z, r)) in [(0.0, 0.0, 0.07), (0.13, 0.08, 0.04), (-0.12, 0.1, 0.035), (0.02, -0.15, 0.045), (-0.14, -0.08, 0.03)].into_iter().enumerate() {
        let col = [BLUE, YELLOW, ORANGE, RED, BLUE][k];
        m.cylinder(x, z, y, y + 0.002, r, 12, col, col);
    }
    let spray = with([0.80, 0.90, 0.96, 0.9], mat::FOAM);
    for (k, (x, z)) in [(0.13, 0.08), (-0.12, 0.1), (0.02, -0.15)].into_iter().enumerate() {
        let col = [ORANGE, BLUE, YELLOW][k];
        m.beam(v(x, y, z), v(x, y + 0.07, z), 0.006, col);
        m.cone(x, z, y + 0.07, y + 0.09, 0.03, 8, col);
        m.sphere(v(x, y + 0.04, z), [0.035, 0.04, 0.035], spray, 8, 4);
    }
    m.sphere(v(0.0, y + 0.03, 0.0), [0.05, 0.035, 0.05], spray, 8, 4);
    sail(m, [-0.42, -0.4], [-0.1, -0.44], [-0.36, -0.12], BLUE);
    put(m, PROP_BENCH, 0.3, -0.3, std::f32::consts::FRAC_PI_4 * 3.0);
    for (x, z) in [(0.38, 0.3), (-0.38, 0.32), (0.4, -0.05), (0.3, 0.42), (-0.2, 0.4)] {
        put(m, PROP_BUSH, x, z, x * 9.0);
    }
    tree_in(m, 1, 0.36, -0.38, 0.95);
}

/// The greenway: a winding walk through meadow, raised garden beds, a
/// bike rack and a sign.
fn greenway(m: &mut Mesh) {
    // The walk, in short straight runs that wander across.
    let pts = [(-0.45f32, 0.12f32), (-0.26, 0.2), (-0.06, 0.08), (0.14, -0.06), (0.32, -0.02), (0.45, -0.12)];
    for w in pts.windows(2) {
        let ((xa, za), (xb, zb)) = (w[0], w[1]);
        let (dx, dz) = (xb - xa, zb - za);
        let l = (dx * dx + dz * dz).sqrt();
        let (nx, nz) = (-dz / l * 0.035, dx / l * 0.035);
        let y = TOP + 0.003;
        m.quad_out(v(xa + nx, y, za + nz), v(xb + nx, y, zb + nz), v(xb - nx, y, zb - nz), v(xa - nx, y, za - nz), WALK, v(xa, 0.0, za));
        m.cylinder(xb, zb, TOP, y, 0.035, 8, WALK, WALK);
    }
    // Meadow on the far side of the walk.
    let grass = with([0.62, 0.62, 0.30, 1.0], mat::FOLIAGE);
    for k in 0..14 {
        let x = -0.42 + 0.06 * k as f32 + 0.02 * ((k * 7) % 3) as f32;
        let z = -0.3 - 0.1 * ((k * 5) % 3) as f32 * 0.5;
        m.cone(x, z, TOP, TOP + 0.05 + 0.01 * (k % 3) as f32, 0.03, 5, grass);
    }
    put(m, PROP_FLOWERS, -0.3, -0.12, 0.0);
    put(m, PROP_FLOWERS, 0.1, -0.22, 1.0);
    // Raised beds by the near side.
    for (k, x) in [-0.3f32, -0.12, 0.06].into_iter().enumerate() {
        let z = 0.36;
        m.block(v(x - 0.07, 0.0, z - 0.06), v(x + 0.07, 0.03, z + 0.06), WOOD);
        m.block(v(x - 0.06, 0.0, z - 0.05), v(x + 0.06, 0.032, z + 0.05), with([0.30, 0.22, 0.16, 1.0], mat::DIRT));
        for r in 0..3 {
            let zz = z - 0.03 + 0.03 * r as f32;
            m.block(v(x - 0.05, 0.032, zz - 0.008), v(x + 0.05, 0.045 + 0.005 * ((k + r) % 2) as f32, zz + 0.008), with([0.30, 0.55, 0.25, 1.0], mat::FOLIAGE));
        }
    }
    // A bike rack and the sign.
    for k in 0..3 {
        let x = 0.24 + 0.04 * k as f32;
        m.beam(v(x, 0.0, 0.3), v(x, 0.04, 0.3), 0.003, FENCE);
        m.beam(v(x, 0.04, 0.3), v(x, 0.04, 0.34), 0.003, FENCE);
        m.beam(v(x, 0.04, 0.34), v(x, 0.0, 0.34), 0.003, FENCE);
    }
    m.beam(v(-0.42, 0.0, 0.22), v(-0.42, 0.07, 0.22), 0.004, DARK_WOOD);
    m.block(v(-0.46, 0.05, 0.215), v(-0.38, 0.1, 0.225), with([0.24, 0.36, 0.26, 1.0], mat::PAINT));
    tree_in(m, 0, 0.38, 0.12, 1.0);
    tree_in(m, 2, -0.08, -0.4, 1.05);
    tree_in(m, 1, 0.4, -0.36, 0.95);
}
