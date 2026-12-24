//! What a building site is made of (`Model::Site(k)`): sticks a unit long
//! to be scaled into posts, girders, scaffolding and stacks of materials
//! (`crate::site` puts them together), and the cranes.

use super::*;

/// Sticks: a unit cube standing on y = 0, by what it's made of.
pub const TIMBER: u8 = 0;
pub const GIRDER: u8 = 1;
/// A scaffold pole: a wooden one, or steel tube.
pub const POLE: u8 = 2;
pub const TUBE: u8 = 3;
pub const BOARD: u8 = 4;
pub const BRICKS: u8 = 5;
/// A crane's cable.
pub const CABLE: u8 = 6;
/// The rest are drawn as they are: a section of a tower crane's mast (half
/// a unit high); what turns on top of it, its jib toward +Z; a derrick
/// standing on a steel frame, its boom toward +Z; and a load on a hook,
/// hung from y = 0.
pub const MAST: u8 = 7;
pub const TOP: u8 = 8;
pub const DERRICK: u8 = 9;
pub const LOAD: u8 = 10;
pub const KINDS: u8 = 11;

/// A mast section's height, how far out a tower crane's trolley runs, and
/// where a derrick's boom ends (out, up).
pub const MAST_H: f32 = 0.5;
pub const JIB: (f32, f32) = (0.22, 1.02);
pub const BOOM: (f32, f32) = (0.44, 0.50);

const RAW: Rgba = with([0.76, 0.60, 0.38, 1.0], mat::PLANKS);
const PRIMER: Rgba = with([0.52, 0.22, 0.15, 1.0], mat::PAINT);
const YELLOW: Rgba = with([0.92, 0.70, 0.10, 1.0], mat::PAINT);
const DARK_IRON: Rgba = with([0.18, 0.18, 0.19, 1.0], mat::METAL);

pub(super) fn site(m: &mut Mesh, k: u8) {
    let stick = |m: &mut Mesh, c: Rgba| m.block([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5], c);
    match k {
        TIMBER => stick(m, RAW),
        GIRDER => stick(m, PRIMER),
        POLE => stick(m, with([0.55, 0.42, 0.27, 1.0], mat::BARK)),
        TUBE => stick(m, with([0.62, 0.64, 0.66, 1.0], mat::METAL)),
        BOARD => stick(m, with([0.66, 0.53, 0.34, 1.0], mat::PLANKS)),
        BRICKS => stick(m, with([0.58, 0.27, 0.19, 1.0], mat::BRICK)),
        CABLE => stick(m, with([0.10, 0.10, 0.11, 1.0], mat::METAL)),
        MAST => {
            let r = 0.028;
            for (x, z) in [(-r, -r), (r, -r), (r, r), (-r, r)] {
                m.beam([x, 0.0, z], [x, MAST_H, z], 0.0042, YELLOW);
            }
            for j in 0..5 {
                let (y0, y1) = (j as f32 * 0.1, (j + 1) as f32 * 0.1);
                let s = if j % 2 == 0 { r } else { -r };
                m.beam([-s, y0, -r], [s, y1, -r], 0.0026, YELLOW);
                m.beam([-s, y0, r], [s, y1, r], 0.0026, YELLOW);
                m.beam([-r, y0, s], [-r, y1, -s], 0.0026, YELLOW);
                m.beam([r, y0, s], [r, y1, -s], 0.0026, YELLOW);
            }
        }
        TOP => {
            // The slewing ring and cab, the jib and counter-jib, the head
            // and its ties.
            m.cylinder(0.0, 0.0, 0.0, 0.03, 0.036, 10, DARK_IRON, DARK_IRON);
            m.cuboid([0.032, -0.015, 0.02], [0.085, 0.05, 0.085], with([0.88, 0.88, 0.84, 1.0], mat::PAINT), DARK_IRON);
            m.block([0.036, 0.008, 0.083], [0.081, 0.044, 0.088], CAR_GLASS);
            let (w, y, up) = (0.022, 0.035, 0.05);
            for sx in [-w, w] {
                m.beam([sx, y, -0.36], [sx, y, 1.08], 0.0042, YELLOW);
            }
            m.beam([0.0, y + up, 0.0], [0.0, y + up * 0.8, 1.06], 0.0042, YELLOW);
            for j in 0..12 {
                let (a, b) = (j as f32 * 0.09, j as f32 * 0.09 + 0.045);
                let top = y + up * (1.0 - 0.2 * b);
                for sx in [-w, w] {
                    m.beam([sx, y, a], [0.0, top, b], 0.0022, YELLOW);
                    m.beam([0.0, top, b], [sx, y, a + 0.09], 0.0022, YELLOW);
                }
                m.beam([-w, y, a], [w, y, a], 0.0022, YELLOW);
            }
            m.block([-0.034, y - 0.035, -0.37], [0.034, y + 0.03, -0.27], with([0.55, 0.55, 0.53, 1.0], mat::CONCRETE));
            m.beam([0.0, y, 0.0], [0.0, 0.24, -0.02], 0.007, YELLOW);
            for z in [0.45f32, 0.92] {
                m.beam([0.0, 0.24, -0.02], [0.0, y + up * 0.9, z], 0.002, DARK_IRON);
            }
            m.beam([0.0, 0.24, -0.02], [0.0, y, -0.33], 0.002, DARK_IRON);
        }
        DERRICK => {
            let steel = with([0.34, 0.20, 0.15, 1.0], mat::METAL);
            m.block([-0.05, 0.0, -0.05], [0.05, 0.02, 0.05], RAW);
            m.beam([0.0, 0.0, 0.0], [0.0, 0.56, 0.0], 0.011, steel);
            m.beam([0.0, 0.04, 0.015], [0.0, BOOM.1, BOOM.0], 0.009, steel);
            m.beam([0.0, 0.55, 0.0], [0.0, BOOM.1, BOOM.0], 0.0022, DARK_IRON);
            for (x, z) in [(-0.26, -0.18), (0.26, -0.18), (0.0, -0.32)] {
                m.beam([0.0, 0.55, 0.0], [x, 0.0, z], 0.0022, DARK_IRON);
            }
            m.cylinder_x(-0.025, 0.025, 0.045, -0.05, 0.02, 10, DARK_IRON, steel); // winch
        }
        _ => {
            m.cylinder(0.0, 0.0, -0.022, 0.0, 0.007, 6, DARK_IRON, DARK_IRON);
            for (x, z) in [(-0.05, 0.0), (0.05, 0.0)] {
                m.beam([0.0, -0.02, 0.0], [x, -0.07, z], 0.0016, DARK_IRON);
            }
            m.block([-0.085, -0.082, -0.012], [0.085, -0.066, 0.012], PRIMER);
        }
    }
}
