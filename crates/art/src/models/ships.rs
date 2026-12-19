//! Maritime models: 7 era-authentic cargo vessels (`Model::Ship(0..=6)`),
//! enlarged 3-era port terminal complexes (`Model::Port(0..=2)`), and heavy
//! timber/concrete/deep-water finger piers (`Model::Jetty(0..=2)`).

use crate::mesh::{darken, mat, mix, with, Mesh, Rgba, V3};

pub const SHIP_KINDS: u8 = 7;

const HULL_BLACK: Rgba = with([0.11, 0.12, 0.14, 1.0], mat::METAL);
const HULL_NAVY: Rgba = with([0.14, 0.20, 0.29, 1.0], mat::METAL);
const HULL_RUST: Rgba = with([0.44, 0.20, 0.16, 1.0], mat::METAL);
const HULL_SLATE: Rgba = with([0.24, 0.28, 0.32, 1.0], mat::METAL);
const BOOT_RED: Rgba = with([0.58, 0.16, 0.13, 1.0], mat::METAL);
const SUPER_WHITE: Rgba = with([0.92, 0.91, 0.86, 1.0], mat::PAINT);
const SUPER_CREAM: Rgba = with([0.88, 0.84, 0.74, 1.0], mat::PAINT);
const DECK_WOOD: Rgba = with([0.56, 0.43, 0.30, 1.0], mat::PLANKS);
const DECK_OXIDE: Rgba = with([0.52, 0.23, 0.19, 1.0], mat::METAL);
const DECK_GREY: Rgba = with([0.38, 0.40, 0.42, 1.0], mat::METAL);
const STEEL: Rgba = with([0.30, 0.33, 0.36, 1.0], mat::METAL);
const STEEL_LIGHT: Rgba = with([0.66, 0.69, 0.72, 1.0], mat::METAL);
const FUNNEL_BUFF: Rgba = with([0.84, 0.64, 0.24, 1.0], mat::METAL);
const FUNNEL_RED: Rgba = with([0.74, 0.20, 0.16, 1.0], mat::METAL);
const CRANE_YELLOW: Rgba = with([0.88, 0.68, 0.18, 1.0], mat::METAL);
const CRANE_BLUE: Rgba = with([0.18, 0.42, 0.68, 1.0], mat::METAL);
const CRANE_ORANGE: Rgba = with([0.84, 0.38, 0.14, 1.0], mat::METAL);
const GLASS: Rgba = with([0.18, 0.30, 0.42, 1.0], mat::GLASS);
const LAMP: Rgba = with([0.96, 0.86, 0.56, 1.0], mat::LAMP);
const BRICK: Rgba = with([0.58, 0.31, 0.22, 1.0], mat::BRICK);
const STONE: Rgba = with([0.62, 0.59, 0.53, 1.0], mat::STONE);
const STONE_DARK: Rgba = with([0.45, 0.43, 0.39, 1.0], mat::STONE);
const CONCRETE: Rgba = with([0.70, 0.69, 0.65, 1.0], mat::CONCRETE);
const CONCRETE_DARK: Rgba = with([0.52, 0.51, 0.48, 1.0], mat::CONCRETE);
const TIMBER: Rgba = with([0.48, 0.36, 0.24, 1.0], mat::PLANKS);
const TIMBER_DARK: Rgba = with([0.32, 0.23, 0.15, 1.0], mat::PLANKS);
const ROOF_SLATE: Rgba = with([0.28, 0.31, 0.36, 1.0], mat::SLATE);
const ROOF_TIN: Rgba = with([0.56, 0.58, 0.60, 1.0], mat::METAL);
const SAFETY_YELLOW: Rgba = with([0.92, 0.78, 0.18, 1.0], mat::ROADMARK);
const TARP: Rgba = with([0.54, 0.50, 0.40, 1.0], mat::PLAIN);

const CONTAINERS: [Rgba; 6] = [
    with([0.74, 0.22, 0.18, 1.0], mat::METAL),
    with([0.16, 0.50, 0.54, 1.0], mat::METAL),
    with([0.20, 0.36, 0.64, 1.0], mat::METAL),
    with([0.84, 0.62, 0.18, 1.0], mat::METAL),
    with([0.24, 0.52, 0.30, 1.0], mat::METAL),
    with([0.82, 0.80, 0.76, 1.0], mat::METAL),
];

#[inline]
fn v(x: f32, y: f32, z: f32) -> V3 {
    [x, y, z]
}

/// Shared ship hull helper: antifouling boot-top, main hull, pointed tapered bow,
/// and rounded/raked stern. Bow points toward `+Z`.
#[allow(clippy::too_many_arguments)]
fn ship_hull(m: &mut Mesh, hw: f32, half_l: f32, hull_h: f32, bow_len: f32, hull_col: Rgba, deck_col: Rgba) {
    let z_stern = -half_l;
    let z_bow_base = half_l - bow_len;
    let z_bow_tip = half_l + bow_len * 0.22;
    let y_bot = -0.07;
    let y_wl = -0.015;

    // Main parallel hull body.
    m.cuboid(v(-hw, y_bot, z_stern), v(hw, y_wl, z_bow_base), BOOT_RED, BOOT_RED);
    m.cuboid(v(-hw, y_wl, z_stern), v(hw, hull_h, z_bow_base), hull_col, deck_col);

    // Tapered pointed bow.
    for (y0, y1, col) in [(y_bot, y_wl, BOOT_RED), (y_wl, hull_h, hull_col)] {
        m.quad_out(v(-hw, y0, z_bow_base), v(0.0, y0, z_bow_tip), v(0.0, y1, z_bow_tip), v(-hw, y1, z_bow_base), col, v(0.3, 0.0, z_bow_base - 0.2));
        m.quad_out(v(hw, y0, z_bow_base), v(0.0, y0, z_bow_tip), v(0.0, y1, z_bow_tip), v(hw, y1, z_bow_base), col, v(-0.3, 0.0, z_bow_base - 0.2));
    }
    m.tri_out(v(-hw, hull_h, z_bow_base), v(hw, hull_h, z_bow_base), v(0.0, hull_h, z_bow_tip), deck_col, v(0.0, -1.0, z_bow_base));
    m.tri_out(v(-hw, y_bot, z_bow_base), v(hw, y_bot, z_bow_base), v(0.0, y_bot, z_bow_tip), BOOT_RED, v(0.0, 1.0, z_bow_base));
}

/// Build one of the 7 ship classes (`kind`: 0..7). Bow toward `+Z`.
pub fn ship(m: &mut Mesh, kind: u8) {
    match kind % SHIP_KINDS {
        0 => coastal_steamer(m),
        1 => timber_barge(m),
        2 => liberty_freighter(m),
        3 => oil_tanker(m),
        4 => bulk_carrier(m),
        5 => container_ship(m),
        _ => harbor_tug(m),
    }
}

/// 0. Classic 1885–1935 coastal steamer: black hull, cream deckhouse, tall funnel, twin masts & derricks.
fn coastal_steamer(m: &mut Mesh) {
    ship_hull(m, 0.16, 0.64, 0.11, 0.22, HULL_BLACK, DECK_WOOD);
    // Raised forecastle & stern poop.
    m.cuboid(v(-0.15, 0.11, 0.30), v(0.15, 0.15, 0.44), HULL_BLACK, DECK_WOOD);
    m.cuboid(v(-0.15, 0.11, -0.62), v(0.15, 0.15, -0.44), HULL_BLACK, DECK_WOOD);
    // Cargo hatches fore & aft.
    m.block(v(-0.09, 0.11, 0.14), v(0.09, 0.155, 0.28), TARP);
    m.block(v(-0.09, 0.11, -0.40), v(0.09, 0.155, -0.24), TARP);
    // Central white deckhouse & bridge.
    m.cuboid(v(-0.11, 0.11, -0.20), v(0.11, 0.22, 0.12), SUPER_CREAM, SUPER_CREAM);
    m.block(v(-0.115, 0.15, -0.16), v(0.115, 0.19, 0.08), GLASS);
    m.cuboid(v(-0.09, 0.22, 0.01), v(0.09, 0.29, 0.11), SUPER_WHITE, STEEL_LIGHT);
    m.block(v(-0.095, 0.24, 0.03), v(0.095, 0.275, 0.115), GLASS);
    // Lifeboats on davits.
    for side in [-0.115f32, 0.115] {
        m.block(v(side - 0.018, 0.22, -0.14), v(side + 0.018, 0.255, -0.02), SUPER_WHITE);
    }
    // Tall raked buff funnel with black band.
    m.cylinder(0.0, -0.07, 0.22, 0.44, 0.044, 10, FUNNEL_BUFF, FUNNEL_BUFF);
    m.cylinder(0.0, -0.07, 0.39, 0.45, 0.046, 10, HULL_BLACK, HULL_BLACK);
    // Twin cargo masts & derrick booms.
    for &mz in &[0.32f32, -0.44] {
        m.cylinder(0.0, mz, 0.14, 0.50, 0.013, 6, TIMBER, TIMBER);
        let dir = if mz > 0.0 { -1.0 } else { 1.0 };
        m.beam(v(0.0, 0.22, mz), v(0.03, 0.38, mz + dir * 0.18), 0.008, TIMBER_DARK);
    }
}

/// 1. Working timber cargo coaster / schooner packet (1885–1925): stacked lumber/coal cargo & stern wheelhouse.
fn timber_barge(m: &mut Mesh) {
    ship_hull(m, 0.18, 0.56, 0.095, 0.16, TIMBER_DARK, DECK_WOOD);
    // Low bulwarks around cargo deck.
    for side in [-0.17f32, 0.17] {
        m.block(v(side - 0.012, 0.095, -0.32), v(side + 0.012, 0.13, 0.36), TIMBER);
    }
    // Stacked timber & bulk cargo mounds filling the hold.
    m.block(v(-0.13, 0.095, -0.24), v(0.13, 0.19, 0.02), TIMBER);
    m.block(v(-0.11, 0.19, -0.20), v(0.11, 0.245, -0.02), darken(TIMBER, 0.88));
    m.block(v(-0.13, 0.095, 0.06), v(0.13, 0.185, 0.32), mix(TIMBER, FUNNEL_BUFF, 0.25));
    // Aft wheelhouse & small boiler funnel.
    m.cuboid(v(-0.11, 0.095, -0.52), v(0.11, 0.23, -0.34), SUPER_CREAM, ROOF_SLATE);
    m.block(v(-0.08, 0.16, -0.345), v(0.08, 0.21, -0.33), GLASS);
    m.cylinder(0.0, -0.47, 0.22, 0.36, 0.028, 8, HULL_BLACK, HULL_BLACK);
    // Forward mast & cargo derrick.
    m.cylinder(0.0, 0.36, 0.095, 0.46, 0.014, 6, TIMBER, TIMBER);
    m.beam(v(0.0, 0.20, 0.36), v(0.0, 0.34, 0.12), 0.009, TIMBER_DARK);
}

/// 2. Breakbulk Liberty Freighter (1925–1975): grey/navy ocean cargo ship with midships bridge & kingpost derricks.
fn liberty_freighter(m: &mut Mesh) {
    ship_hull(m, 0.19, 0.82, 0.13, 0.26, HULL_SLATE, DECK_OXIDE);
    // Raised forecastle & stern poop.
    m.cuboid(v(-0.18, 0.13, 0.44), v(0.18, 0.18, 0.60), HULL_SLATE, DECK_GREY);
    m.cuboid(v(-0.18, 0.13, -0.80), v(0.18, 0.175, -0.60), HULL_SLATE, DECK_GREY);
    // Midships tiered white bridge superstructure.
    m.cuboid(v(-0.14, 0.13, -0.22), v(0.14, 0.26, 0.10), SUPER_WHITE, SUPER_WHITE);
    m.cuboid(v(-0.11, 0.26, -0.14), v(0.11, 0.34, 0.08), SUPER_WHITE, DECK_GREY);
    m.cuboid(v(-0.14, 0.34, 0.01), v(0.14, 0.40, 0.08), SUPER_WHITE, SUPER_WHITE); // bridge wings
    m.block(v(-0.13, 0.355, 0.075), v(0.13, 0.39, 0.088), GLASS);
    // Funnel & lifeboats.
    m.cylinder(0.0, -0.11, 0.33, 0.52, 0.048, 10, FUNNEL_BUFF, HULL_BLACK);
    m.cylinder(0.0, -0.11, 0.47, 0.53, 0.050, 10, FUNNEL_RED, FUNNEL_RED);
    for side in [-0.14f32, 0.14] {
        m.block(v(side - 0.02, 0.26, -0.18), v(side + 0.02, 0.30, -0.04), SUPER_CREAM);
    }
    // Cargo hatches & twin kingpost derrick gantries.
    for &hz in &[0.32f32, 0.18, -0.34, -0.50] {
        m.block(v(-0.11, 0.13, hz - 0.055), v(0.11, 0.18, hz + 0.055), TARP);
    }
    for &kz in &[0.25f32, -0.42] {
        for side in [-0.09f32, 0.09] {
            m.cylinder(side, kz, 0.13, 0.44, 0.012, 6, STEEL_LIGHT, STEEL_LIGHT);
        }
        m.beam(v(-0.09, 0.42, kz), v(0.09, 0.42, kz), 0.012, STEEL_LIGHT);
        m.beam(v(-0.09, 0.24, kz), v(-0.05, 0.38, kz + 0.14), 0.008, STEEL);
        m.beam(v(0.09, 0.24, kz), v(0.05, 0.38, kz - 0.14), 0.008, STEEL);
    }
}

/// 3. Oil / Chemical Tanker (1920+): long low-freeboard hull, aft white tower, oxide deck with silver pipelines & catwalk.
fn oil_tanker(m: &mut Mesh) {
    ship_hull(m, 0.21, 0.94, 0.115, 0.26, HULL_BLACK, DECK_OXIDE);
    // Raised forecastle bow.
    m.cuboid(v(-0.19, 0.115, 0.56), v(0.19, 0.17, 0.72), HULL_BLACK, DECK_GREY);
    // Distinctive tall white AFT accommodation & bridge tower.
    m.cuboid(v(-0.16, 0.115, -0.90), v(0.16, 0.26, -0.56), SUPER_WHITE, SUPER_WHITE);
    m.cuboid(v(-0.13, 0.26, -0.84), v(0.13, 0.37, -0.60), SUPER_WHITE, SUPER_WHITE);
    m.cuboid(v(-0.18, 0.37, -0.74), v(0.18, 0.43, -0.62), SUPER_WHITE, DECK_GREY); // wide bridge wings
    m.block(v(-0.17, 0.385, -0.625), v(0.17, 0.42, -0.61), GLASS);
    // Aft raked funnel + radar mast.
    m.cylinder(0.0, -0.80, 0.36, 0.56, 0.048, 10, FUNNEL_RED, HULL_BLACK);
    m.cylinder(0.0, -0.80, 0.52, 0.57, 0.050, 10, HULL_BLACK, HULL_BLACK);
    m.cylinder(0.0, -0.68, 0.43, 0.58, 0.010, 6, STEEL_LIGHT, STEEL_LIGHT);

    // Long central raised flying catwalk & twin longitudinal silver oil pipelines along the tank deck!
    m.block(v(-0.025, 0.15, -0.56), v(0.025, 0.165, 0.56), STEEL_LIGHT);
    for &px in &[-0.085f32, -0.055, 0.055, 0.085] {
        m.beam(v(px, 0.135, -0.54), v(px, 0.135, 0.54), 0.012, STEEL_LIGHT);
    }
    // Tank hatch domes & midships transverse cargo loading manifold + hose derrick.
    for i in 0..6 {
        let z = -0.44 + i as f32 * 0.18;
        for side in [-0.14f32, 0.14] {
            m.cylinder(side, z, 0.115, 0.155, 0.028, 8, SUPER_WHITE, STEEL_LIGHT);
        }
    }
    // Midships transverse loading manifold & yellow hose crane.
    m.block(v(-0.19, 0.12, -0.05), v(0.19, 0.175, 0.05), STEEL);
    m.cylinder(0.0, 0.0, 0.15, 0.34, 0.016, 6, CRANE_YELLOW, CRANE_YELLOW);
    m.beam(v(0.0, 0.31, 0.0), v(0.16, 0.36, 0.06), 0.011, CRANE_YELLOW);
}

/// 4. Bulk Carrier (1950+): wide rust-red hull, aft tower, 4 raised corrugated cargo hatches & 3 pedestal deck cranes.
fn bulk_carrier(m: &mut Mesh) {
    ship_hull(m, 0.22, 0.90, 0.135, 0.25, HULL_RUST, DECK_GREY);
    // Raised forecastle.
    m.cuboid(v(-0.20, 0.135, 0.54), v(0.20, 0.185, 0.68), HULL_RUST, DECK_GREY);
    // Tall aft bridge & accommodation tower.
    m.cuboid(v(-0.16, 0.135, -0.86), v(0.16, 0.29, -0.56), SUPER_CREAM, SUPER_CREAM);
    m.cuboid(v(-0.13, 0.29, -0.82), v(0.13, 0.39, -0.60), SUPER_WHITE, SUPER_WHITE);
    m.cuboid(v(-0.19, 0.39, -0.72), v(0.19, 0.45, -0.62), SUPER_WHITE, DECK_GREY);
    m.block(v(-0.18, 0.405, -0.625), v(0.18, 0.44, -0.61), GLASS);
    m.cylinder(0.0, -0.78, 0.38, 0.56, 0.048, 10, FUNNEL_BUFF, HULL_BLACK);
    m.cylinder(0.0, -0.78, 0.51, 0.57, 0.050, 10, HULL_NAVY, HULL_NAVY);

    // Four huge raised steel bulk cargo hatch coamings.
    for &hz in &[-0.38f32, -0.10, 0.18, 0.42] {
        m.block(v(-0.15, 0.135, hz - 0.09), v(0.15, 0.205, hz + 0.09), darken(HULL_RUST, 0.85));
        m.block(v(-0.135, 0.205, hz - 0.075), v(0.135, 0.222, hz + 0.075), STEEL_LIGHT);
    }
    // Three tall pedestal deck cranes stationed between the hatches.
    for (idx, &cz) in [-0.24f32, 0.04, 0.30].iter().enumerate() {
        m.cylinder(0.0, cz, 0.135, 0.35, 0.026, 8, CRANE_YELLOW, CRANE_YELLOW);
        m.block(v(-0.032, 0.32, cz - 0.035), v(0.032, 0.38, cz + 0.035), CRANE_YELLOW);
        let swing = if idx % 2 == 0 { 0.12 } else { -0.12 };
        m.beam(v(0.0, 0.36, cz), v(swing, 0.50, cz + 0.18), 0.013, CRANE_YELLOW);
    }
}

/// 5. Modern Container Ship (1965+): deep navy hull, tall white aft tower, dense multi-tiered colorful container stacks!
fn container_ship(m: &mut Mesh) {
    ship_hull(m, 0.23, 0.98, 0.145, 0.26, HULL_NAVY, DECK_GREY);
    // Raised forecastle breakwater.
    m.cuboid(v(-0.21, 0.145, 0.62), v(0.21, 0.21, 0.76), HULL_NAVY, DECK_GREY);
    // Tall slim modern aft bridge superstructure.
    m.cuboid(v(-0.18, 0.145, -0.82), v(0.18, 0.42, -0.60), SUPER_WHITE, SUPER_WHITE);
    m.cuboid(v(-0.22, 0.42, -0.74), v(0.22, 0.48, -0.62), SUPER_WHITE, DECK_GREY);
    m.block(v(-0.21, 0.435, -0.625), v(0.21, 0.47, -0.61), GLASS);
    m.cylinder(0.0, -0.77, 0.42, 0.60, 0.046, 10, CRANE_ORANGE, HULL_BLACK);

    // Dense 40ft container stacks across 5 longitudinal bays × 4 columns × 3-4 tiers high!
    let bays: [f32; 5] = [-0.46, -0.22, 0.02, 0.26, 0.48];
    let cols: [f32; 4] = [-0.15, -0.05, 0.05, 0.15];
    for (bi, &bz) in bays.iter().enumerate() {
        for (ci, &cx) in cols.iter().enumerate() {
            let tiers = if bi == 4 { 2 } else if (bi + ci) % 3 == 0 { 4 } else { 3 };
            for ti in 0..tiers {
                let y0 = 0.145 + ti as f32 * 0.062;
                let col = CONTAINERS[(bi * 5 + ci * 3 + ti * 2) % CONTAINERS.len()];
                m.block(v(cx - 0.045, y0, bz - 0.105), v(cx + 0.045, y0 + 0.058, bz + 0.105), col);
            }
        }
    }
    // Also a short aft container bay behind the bridge tower.
    for (ci, &cx) in cols.iter().enumerate() {
        let col = CONTAINERS[(ci + 2) % CONTAINERS.len()];
        m.block(v(cx - 0.045, 0.145, -0.95), v(cx + 0.045, 0.25, -0.84), col);
    }
}

/// 6. Working Harbor Tugboat (1895+): compact red-and-black tug with rubber fenders, wheelhouse & tall stack.
fn harbor_tug(m: &mut Mesh) {
    ship_hull(m, 0.12, 0.26, 0.085, 0.10, HULL_BLACK, DECK_OXIDE);
    // Heavy dark rubber fender belt wrapping the hull.
    m.block(v(-0.132, 0.045, -0.24), v(0.132, 0.075, 0.18), HULL_BLACK);
    // Red deckhouse & cream wheelhouse.
    m.cuboid(v(-0.085, 0.085, -0.10), v(0.085, 0.165, 0.11), FUNNEL_RED, DECK_GREY);
    m.cuboid(v(-0.07, 0.165, 0.00), v(0.07, 0.235, 0.10), SUPER_CREAM, ROOF_SLATE);
    m.block(v(-0.074, 0.18, 0.02), v(0.074, 0.22, 0.104), GLASS);
    // Prominent tugboat smokestack & mast.
    m.cylinder(0.0, -0.04, 0.16, 0.30, 0.028, 8, FUNNEL_BUFF, HULL_BLACK);
    m.cylinder(0.0, -0.04, 0.27, 0.31, 0.030, 8, HULL_BLACK, HULL_BLACK);
    m.cylinder(0.0, 0.05, 0.235, 0.34, 0.008, 6, STEEL_LIGHT, STEEL_LIGHT);
    // Aft towing bitt.
    m.block(v(-0.025, 0.085, -0.18), v(0.025, 0.135, -0.14), STEEL);
}

/// Enlarged, detailed 3-era Port Terminal complex (`Model::Port(0..=2)`).
/// Normalized `[-0.5, 0.5] × [-0.5, 0.5]` footprint; scaled `[w, 1.0, d]` (`3×2`)
/// by `service_instances`. Back (`-Z`) faces street; front (`+Z`) faces quay & water!
pub fn port(m: &mut Mesh, era: u8) {
    // Broad stone/concrete wharf apron covering the whole site.
    let apron = if era == 0 { STONE } else { CONCRETE };
    m.block(v(-0.49, 0.0, -0.49), v(0.49, 0.045, 0.49), apron);
    // Quay coping edge facing water (+Z).
    m.block(v(-0.49, 0.045, 0.44), v(0.49, 0.065, 0.49), STONE_DARK);

    match era {
        0 => {
            // Era 0 (<1920): Grand 2-story Victorian red-brick transit warehouse + central clock/harbor-master pavilion.
            m.cuboid(v(-0.46, 0.045, -0.44), v(0.46, 0.44, 0.04), BRICK, BRICK);
            // Pitched slate roof + raised clerestory monitor.
            m.block(v(-0.47, 0.44, -0.46), v(0.47, 0.49, 0.06), ROOF_SLATE);
            m.block(v(-0.45, 0.49, -0.34), v(0.45, 0.56, -0.06), darken(ROOF_SLATE, 0.88));
            m.block(v(-0.34, 0.56, -0.26), v(0.34, 0.62, -0.14), GLASS);
            // Central harbor-master gable pavilion rising taller.
            m.cuboid(v(-0.14, 0.045, -0.46), v(0.14, 0.64, 0.08), darken(BRICK, 1.06), STONE);
            m.block(v(-0.15, 0.64, -0.47), v(0.15, 0.70, 0.09), ROOF_SLATE);
            m.block(v(-0.03, 0.52, 0.075), v(0.03, 0.59, 0.09), LAMP); // harbor clock face
            // Arched loading bays & upper warehouse windows on both faces.
            for &bx in &[-0.36f32, -0.22, 0.22, 0.36] {
                m.block(v(bx - 0.045, 0.045, 0.035), v(bx + 0.045, 0.24, 0.05), TIMBER_DARK);
                m.block(v(bx - 0.045, 0.045, -0.45), v(bx + 0.045, 0.24, -0.435), TIMBER_DARK);
                m.block(v(bx - 0.035, 0.29, 0.035), v(bx + 0.035, 0.39, 0.05), LAMP);
            }
            // Twin steam-era quay jib cranes on the apron.
            for &cx in &[-0.30f32, 0.32] {
                m.block(v(cx - 0.035, 0.045, 0.20), v(cx + 0.035, 0.34, 0.34), STEEL);
                m.beam(v(cx, 0.32, 0.27), v(cx, 0.64, 0.68), 0.016, STEEL);
                m.beam(v(cx, 0.63, 0.67), v(cx, 0.24, 0.67), 0.006, STEEL_LIGHT);
            }
            // Stacked timber crates & barrels along the quay.
            m.block(v(-0.12, 0.045, 0.16), v(0.04, 0.16, 0.32), TIMBER);
            m.block(v(-0.08, 0.16, 0.18), v(0.02, 0.24, 0.28), TIMBER_DARK);
            m.block(v(0.08, 0.045, 0.20), v(0.20, 0.14, 0.34), mix(TIMBER, BRICK, 0.3));
        }
        1 => {
            // Era 1 (1920–1964): Wide reinforced-concrete & brick cargo terminal + Art Deco port office tower + tall lattice cranes.
            m.cuboid(v(-0.47, 0.045, -0.44), v(0.47, 0.46, 0.04), CONCRETE, CONCRETE_DARK);
            // Sawtooth industrial roof bays.
            for &bx in &[-0.34f32, -0.11, 0.11, 0.34] {
                m.block(v(bx - 0.10, 0.46, -0.40), v(bx + 0.10, 0.56, 0.02), ROOF_TIN);
                m.block(v(bx - 0.09, 0.48, 0.015), v(bx + 0.09, 0.55, 0.03), GLASS);
                m.block(v(bx - 0.055, 0.045, 0.035), v(bx + 0.055, 0.26, 0.05), STEEL);
                m.block(v(bx - 0.055, 0.045, -0.45), v(bx + 0.055, 0.26, -0.435), STEEL);
            }
            // Tall harbor-authority office tower at the left end.
            m.cuboid(v(-0.46, 0.045, -0.46), v(-0.26, 0.74, 0.06), CONCRETE, CONCRETE_DARK);
            m.block(v(-0.44, 0.52, 0.055), v(-0.28, 0.68, 0.07), LAMP);
            m.block(v(-0.44, 0.52, -0.47), v(-0.28, 0.68, -0.455), GLASS);
            // Twin orange/steel portal lattice dock cranes.
            for &cx in &[-0.14f32, 0.30] {
                for (dx, dz) in [(-0.04, 0.16), (0.04, 0.16), (-0.04, 0.38), (0.04, 0.38)] {
                    m.beam(v(cx + dx, 0.045, dz), v(cx + dx * 0.6, 0.38, 0.27 + (dz - 0.27) * 0.6), 0.012, CRANE_ORANGE);
                }
                m.block(v(cx - 0.04, 0.36, 0.20), v(cx + 0.04, 0.48, 0.34), CRANE_ORANGE);
                m.beam(v(cx, 0.46, 0.28), v(cx, 0.78, 0.72), 0.016, CRANE_ORANGE);
                m.beam(v(cx, 0.77, 0.71), v(cx, 0.30, 0.71), 0.006, STEEL_LIGHT);
            }
            m.block(v(-0.40, 0.045, 0.16), v(-0.24, 0.16, 0.34), TIMBER);
            m.block(v(0.02, 0.045, 0.18), v(0.18, 0.18, 0.36), CONTAINERS[1]);
        }
        _ => {
            // Era 2 (1965+): Modern container port hall, glazed control tower, twin towering blue container gantry cranes & stacks.
            m.cuboid(v(-0.47, 0.045, -0.44), v(0.24, 0.42, -0.04), CONCRETE, ROOF_SLATE);
            m.block(v(-0.48, 0.42, -0.45), v(0.25, 0.455, -0.03), STEEL);
            m.block(v(-0.45, 0.28, -0.045), v(0.22, 0.38, -0.03), GLASS);
            m.block(v(-0.45, 0.28, -0.45), v(0.22, 0.38, -0.435), GLASS);
            for &bx in &[-0.36f32, -0.18, 0.0, 0.14] {
                m.block(v(bx - 0.048, 0.045, -0.45), v(bx + 0.048, 0.22, -0.435), STEEL);
                m.block(v(bx - 0.048, 0.045, -0.045), v(bx + 0.048, 0.22, -0.03), STEEL);
            }
            // Glazed port-authority operations tower at right end.
            m.cuboid(v(0.26, 0.045, -0.44), v(0.46, 0.76, -0.02), CONCRETE, ROOF_SLATE);
            m.block(v(0.25, 0.76, -0.45), v(0.47, 0.79, -0.01), STEEL);
            m.block(v(0.27, 0.56, -0.025), v(0.45, 0.72, -0.01), LAMP);
            m.block(v(0.27, 0.56, -0.45), v(0.45, 0.72, -0.435), GLASS);
            m.block(v(0.27, 0.32, -0.025), v(0.45, 0.48, -0.01), GLASS);
            m.block(v(0.27, 0.32, -0.45), v(0.45, 0.48, -0.435), GLASS);
            // Container stacks across the marshaling yard.
            for (i, &cx) in [-0.38f32, -0.22, -0.06, 0.10].iter().enumerate() {
                m.block(v(cx - 0.065, 0.045, 0.02), v(cx + 0.065, 0.15, 0.16), CONTAINERS[i % CONTAINERS.len()]);
                m.block(v(cx - 0.065, 0.15, 0.02), v(cx + 0.065, 0.255, 0.16), CONTAINERS[(i + 2) % CONTAINERS.len()]);
            }
            // Twin monumental blue ship-to-shore container gantry cranes spanning the quay!
            for &cx in &[-0.26f32, 0.26] {
                for (dx, dz) in [(-0.045, 0.22), (0.045, 0.22), (-0.045, 0.42), (0.045, 0.42)] {
                    m.beam(v(cx + dx, 0.045, dz), v(cx + dx, 0.78, dz), 0.014, CRANE_BLUE);
                }
                // Cross-bracing & horizontal boom extending over the water (+Z to 0.76).
                m.beam(v(cx - 0.045, 0.56, 0.22), v(cx + 0.045, 0.56, 0.22), 0.014, CRANE_BLUE);
                m.beam(v(cx - 0.045, 0.56, 0.42), v(cx + 0.045, 0.56, 0.42), 0.014, CRANE_BLUE);
                m.beam(v(cx - 0.045, 0.58, 0.05), v(cx - 0.045, 0.58, 0.76), 0.016, CRANE_BLUE);
                m.beam(v(cx + 0.045, 0.58, 0.05), v(cx + 0.045, 0.58, 0.76), 0.016, CRANE_BLUE);
                // Forestay cables from apex to boom tip.
                m.beam(v(cx - 0.045, 0.78, 0.32), v(cx - 0.045, 0.58, 0.75), 0.007, STEEL_LIGHT);
                m.beam(v(cx + 0.045, 0.78, 0.32), v(cx + 0.045, 0.58, 0.75), 0.007, STEEL_LIGHT);
                m.block(v(cx - 0.04, 0.50, 0.48), v(cx + 0.04, 0.57, 0.58), SUPER_WHITE); // trolley cab
            }
        }
    }
}

/// Heavy era-styled finger pier (`Model::Jetty(0..=2)`), `z ∈ [0.0, 1.0]`,
/// scaled along Z to reach far out into deep water!
pub fn jetty(m: &mut Mesh, era: u8) {
    let (hw, deck_col, pile_col) = match era {
        0 => (0.21f32, TIMBER, TIMBER_DARK),
        1 => (0.25f32, CONCRETE, CONCRETE_DARK),
        _ => (0.28f32, CONCRETE, STEEL),
    };
    // Thick pier deck slab.
    m.block(v(-hw, 0.01, 0.0), v(hw, 0.06, 1.0), deck_col);
    // Side curb / bumper timbers along both edges.
    for side in [-hw, hw] {
        let (x0, x1) = if side < 0.0 { (side, side + 0.03) } else { (side - 0.03, side) };
        m.block(v(x0, 0.06, 0.0), v(x1, 0.085, 1.0), if era == 2 { SAFETY_YELLOW } else { pile_col });
    }
    // Heavy piling bents with cross-bracing reaching down into deep water (-1.0).
    for &z in &[0.08f32, 0.32, 0.56, 0.80, 0.96] {
        for &x in &[-hw + 0.035, 0.0, hw - 0.035] {
            if era == 0 {
                m.block(v(x - 0.022, -1.0, z - 0.022), v(x + 0.022, 0.01, z + 0.022), pile_col);
            } else {
                m.cylinder(x, z, -1.0, 0.01, 0.028, 8, pile_col, pile_col);
            }
        }
        // Horizontal cap beam & diagonal brace under the deck.
        m.beam(v(-hw + 0.02, -0.02, z), v(hw - 0.02, -0.02, z), 0.018, pile_col);
        m.beam(v(-hw + 0.04, -0.35, z), v(hw - 0.04, -0.02, z), 0.010, pile_col);
    }
    // Dockside crane rails / cargo track along concrete & modern piers.
    if era >= 1 {
        for &rx in &[-hw * 0.62, hw * 0.62] {
            m.block(v(rx - 0.008, 0.06, 0.02), v(rx + 0.008, 0.072, 0.96), STEEL_LIGHT);
        }
    }
    // Mooring bollards & pier lamp posts.
    for &z in &[0.22f32, 0.58, 0.92] {
        for &x in &[-hw + 0.055, hw - 0.055] {
            m.cylinder(x, z, 0.06, 0.125, 0.016, 6, STEEL, STEEL);
        }
    }
    // Pierhead lamp standard & mooring cleat at the far tip.
    m.cylinder(0.0, 0.94, 0.06, 0.30, 0.010, 6, STEEL, STEEL);
    m.block(v(-0.022, 0.29, 0.92), v(0.022, 0.33, 0.96), LAMP);
}
