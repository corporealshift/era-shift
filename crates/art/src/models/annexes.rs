//! 3D models for demand-driven facility expansion annexes (`era_world::annex`,
//! issue #13):
//! - `rail_platform`: covered passenger island/side platform with canopy, footbridge, benches & lamps (`2×1`).
//! - `freight_siding`: ballast spur track, goods transshipment shed, gantry & era cargo (`2×1`).
//! - `dock_berth`: quay extension apron, fender pilings, mooring bollards, portal dock crane & cargo (`2×2`).
//! - `dock_warehouse`: multi-bay waterfront transit warehouse with sawtooth/clerestory roof & loading dock (`2×1`).
//! - `airport_wing`: twin arched aircraft hangars (early) or modern concourse terminal wing with jetways (`3×1`).
//! - `airport_runway`: secondary asphalt/concrete runway strip with threshold piano-key markings, centerline & lights (`5×1`).
//!
//! All geometry sits in normalized `[-0.5, 0.5] × [-0.5, 0.5]` unit-square
//! space (`y >= 0.0`, except `dock_berth` quay wall reaching `-0.45`) and is
//! scaled to `[w, 1.0, d]` when placed by `service_instances`.

use crate::mesh::{darken, mat, with, Mesh, Rgba};

const CONCRETE: Rgba = with([0.70, 0.69, 0.65, 1.0], mat::CONCRETE);
const CONCRETE_DARK: Rgba = with([0.52, 0.51, 0.48, 1.0], mat::CONCRETE);
const STONE: Rgba = with([0.62, 0.59, 0.53, 1.0], mat::STONE);
const STONE_DARK: Rgba = with([0.45, 0.43, 0.39, 1.0], mat::STONE);
const ASPHALT: Rgba = with([0.24, 0.25, 0.27, 1.0], mat::ASPHALT);
const BALLAST: Rgba = with([0.48, 0.45, 0.41, 1.0], mat::BALLAST);
const BRICK: Rgba = with([0.60, 0.30, 0.22, 1.0], mat::BRICK);
const TIMBER: Rgba = with([0.46, 0.34, 0.23, 1.0], mat::PLANKS);
const TIMBER_DARK: Rgba = with([0.33, 0.24, 0.16, 1.0], mat::PLANKS);
const STEEL: Rgba = with([0.32, 0.35, 0.38, 1.0], mat::METAL);
const STEEL_LIGHT: Rgba = with([0.64, 0.67, 0.70, 1.0], mat::METAL);
const ROOF_SLATE: Rgba = with([0.28, 0.31, 0.35, 1.0], mat::SLATE);
const ROOF_TIN: Rgba = with([0.56, 0.58, 0.60, 1.0], mat::METAL);
const GLASS: Rgba = with([0.22, 0.34, 0.44, 1.0], mat::GLASS);
const GLASS_LIT: Rgba = with([0.96, 0.86, 0.58, 1.0], mat::LAMP);
const SAFETY_YELLOW: Rgba = with([0.92, 0.78, 0.18, 1.0], mat::ROADMARK);
const WHITE_MARK: Rgba = with([0.93, 0.92, 0.88, 1.0], mat::ROADMARK);
const CRANE_BLUE: Rgba = with([0.18, 0.42, 0.68, 1.0], mat::METAL);
const CRANE_ORANGE: Rgba = with([0.82, 0.38, 0.14, 1.0], mat::METAL);
const CONT_RED: Rgba = with([0.74, 0.22, 0.18, 1.0], mat::METAL);
const CONT_TEAL: Rgba = with([0.16, 0.52, 0.56, 1.0], mat::METAL);
const CONT_GOLD: Rgba = with([0.84, 0.62, 0.18, 1.0], mat::METAL);

/// 1. Extra Passenger Platform & Canopy (`2×1`, scaled `[2, 1, 1]`).
pub fn rail_platform(m: &mut Mesh, era: u8) {
    // Raised passenger platform slab + safety stripe along track edge (-Z).
    let plat_col = if era == 0 { STONE } else { CONCRETE };
    m.block([-0.48, 0.0, -0.46], [0.48, 0.065, 0.42], plat_col);
    m.block([-0.48, 0.065, -0.46], [0.48, 0.072, -0.40], SAFETY_YELLOW);
    // Access steps / walkway along front (+Z).
    m.block([-0.14, 0.0, 0.42], [0.14, 0.035, 0.48], STONE_DARK);

    // Canopy roof & columns (timber pitched -> steel arched -> modern cantilevered concrete/glass).
    let (col_mat, roof_mat, roof_h) = match era {
        0 => (TIMBER_DARK, ROOF_SLATE, 0.30),
        1 => (STEEL, ROOF_TIN, 0.34),
        _ => (STEEL_LIGHT, CONCRETE, 0.35),
    };
    for &x in &[-0.38f32, -0.14, 0.14, 0.38] {
        m.block([x - 0.012, 0.065, -0.04], [x + 0.012, roof_h, 0.04], col_mat);
        // Diagonal bracket arms supporting the canopy overhang.
        m.beam([x, roof_h - 0.07, 0.0], [x, roof_h, -0.26], 0.009, col_mat);
        m.beam([x, roof_h - 0.07, 0.0], [x, roof_h, 0.24], 0.009, col_mat);
    }
    if era == 0 {
        // Pitched double-slope Victorian canopy roof.
        m.block([-0.44, roof_h, -0.34], [0.44, roof_h + 0.025, 0.30], TIMBER);
        m.block([-0.43, roof_h + 0.025, -0.22], [0.43, roof_h + 0.065, 0.18], roof_mat);
        m.block([-0.42, roof_h + 0.065, -0.06], [0.42, roof_h + 0.09, 0.04], darken(roof_mat, 0.85));
    } else if era == 1 {
        // Steel umbrella shed with central skylight lantern.
        m.block([-0.45, roof_h, -0.36], [0.45, roof_h + 0.03, 0.32], roof_mat);
        m.block([-0.34, roof_h + 0.03, -0.10], [0.34, roof_h + 0.095, 0.08], GLASS);
        m.block([-0.35, roof_h + 0.095, -0.11], [0.35, roof_h + 0.115, 0.09], STEEL);
    } else {
        // Sleek modern cantilevered roof with translucent glass centre panel.
        m.block([-0.46, roof_h, -0.38], [0.46, roof_h + 0.028, 0.34], CONCRETE);
        m.block([-0.38, roof_h + 0.028, -0.18], [0.38, roof_h + 0.052, 0.14], GLASS);
    }

    // Small glazed waiting shelter & ticket kiosk at centre of platform.
    let kiosk_wall = if era == 0 { BRICK } else if era == 1 { STONE } else { GLASS };
    m.block([-0.10, 0.065, 0.08], [0.10, 0.26, 0.30], kiosk_wall);
    m.block([-0.08, 0.13, 0.30], [0.08, 0.23, 0.31], GLASS_LIT);
    m.block([-0.08, 0.13, 0.07], [0.08, 0.23, 0.08], GLASS_LIT);

    // Platform benches & warm station lamps.
    for &x in &[-0.26f32, 0.26] {
        m.block([x - 0.06, 0.065, 0.12], [x + 0.06, 0.105, 0.20], TIMBER);
        m.block([x - 0.06, 0.105, 0.18], [x + 0.06, 0.145, 0.205], TIMBER_DARK);
        // Lamp standard.
        m.block([x - 0.006, 0.065, -0.22], [x + 0.006, 0.26, -0.20], STEEL);
        m.block([x - 0.015, 0.25, -0.23], [x + 0.015, 0.29, -0.19], GLASS_LIT);
    }
}

/// 2. Freight Siding & Goods Shed (`2×1`, scaled `[2, 1, 1]`).
pub fn freight_siding(m: &mut Mesh, era: u8) {
    // Gravel ballast yard pad.
    m.block([-0.48, 0.0, -0.47], [0.48, 0.025, 0.47], BALLAST);
    // Dedicated siding spur track along back edge (-Z).
    for i in 0..10 {
        let x = -0.44 + i as f32 * 0.097;
        m.block([x - 0.012, 0.025, -0.43], [x + 0.012, 0.036, -0.23], TIMBER_DARK);
    }
    m.block([-0.46, 0.036, -0.39], [0.46, 0.052, -0.37], STEEL_LIGHT);
    m.block([-0.46, 0.036, -0.29], [0.46, 0.052, -0.27], STEEL_LIGHT);
    // Timber/steel buffer stop at the right end of the spur.
    m.block([0.43, 0.025, -0.42], [0.47, 0.14, -0.24], STEEL);

    // Goods transshipment shed on the left half + raised loading dock.
    let (wall, roof) = match era {
        0 => (TIMBER, ROOF_SLATE),
        1 => (BRICK, ROOF_SLATE),
        _ => (STEEL_LIGHT, ROOF_TIN),
    };
    m.block([-0.45, 0.025, -0.18], [0.08, 0.09, 0.42], CONCRETE_DARK);
    m.block([-0.43, 0.09, -0.06], [0.05, 0.36, 0.38], wall);
    // Shed roof with overhang over the trackside dock.
    m.block([-0.45, 0.36, -0.16], [0.07, 0.40, 0.41], roof);
    m.block([-0.44, 0.40, -0.02], [0.06, 0.46, 0.30], darken(roof, 0.88));
    // Sliding cargo doors.
    for &dx in &[-0.30f32, -0.08] {
        m.block([dx - 0.055, 0.09, -0.072], [dx + 0.055, 0.27, -0.055], TIMBER_DARK);
        m.block([dx - 0.055, 0.09, 0.375], [dx + 0.055, 0.27, 0.392], TIMBER_DARK);
    }

    // Right half: open cargo yard with small steel gantry + era cargo stacks.
    for &gx in &[0.14f32, 0.40] {
        m.block([gx - 0.012, 0.025, -0.44], [gx + 0.012, 0.42, -0.41], STEEL);
        m.block([gx - 0.012, 0.025, 0.26], [gx + 0.012, 0.42, 0.29], STEEL);
        m.beam([gx, 0.41, -0.42], [gx, 0.41, 0.28], 0.014, if era >= 2 { CRANE_ORANGE } else { STEEL });
    }
    m.beam([0.14, 0.41, -0.10], [0.40, 0.41, -0.10], 0.014, if era >= 2 { CRANE_ORANGE } else { STEEL_LIGHT });

    if era < 2 {
        // Wooden crates & cargo stacks.
        m.block([0.16, 0.025, -0.06], [0.27, 0.14, 0.14], TIMBER);
        m.block([0.29, 0.025, -0.04], [0.39, 0.12, 0.18], darken(TIMBER, 0.86));
        m.block([0.18, 0.14, -0.02], [0.26, 0.23, 0.10], TIMBER_DARK);
    } else {
        // Intermodal shipping containers.
        m.block([0.14, 0.025, -0.08], [0.39, 0.15, 0.05], CONT_RED);
        m.block([0.14, 0.025, 0.08], [0.39, 0.15, 0.21], CONT_TEAL);
        m.block([0.16, 0.15, -0.08], [0.37, 0.27, 0.05], CONT_GOLD);
    }
}

/// 3. Extra Dock Berth & Deep-Water Quay Terminal (`3×2`, scaled `[3, 1, 2]`).
pub fn dock_berth(m: &mut Mesh, era: u8) {
    // Deep masonry / concrete quay apron reaching into the water (-0.45..0.06).
    let quay_col = if era == 0 { STONE } else { CONCRETE };
    m.block([-0.49, -0.45, -0.47], [0.49, 0.06, 0.47], quay_col);
    m.block([-0.49, 0.06, -0.47], [0.49, 0.08, -0.41], STONE_DARK);
    // Timber fender pilings & mooring bollards along the water edge (-Z).
    for i in 0..9 {
        let x = -0.44 + i as f32 * 0.11;
        m.block([x - 0.011, -0.42, -0.49], [x + 0.011, 0.10, -0.465], TIMBER_DARK);
    }
    for &bx in &[-0.40f32, -0.14, 0.14, 0.40] {
        m.block([bx - 0.012, 0.08, -0.43], [bx + 0.012, 0.14, -0.39], STEEL);
    }

    // Rail-mounted waterfront dock cranes along the quay (-Z).
    let crane_col = match era {
        0 => STEEL,
        1 => CRANE_ORANGE,
        _ => CRANE_BLUE,
    };
    if era == 2 {
        // Modern ship-to-shore blue container gantry crane spanning the apron.
        for &cx in &[-0.22f32, 0.22] {
            for (lx, lz) in [(-0.042, -0.38), (0.042, -0.38), (-0.042, -0.16), (0.042, -0.16)] {
                m.beam([cx + lx, 0.06, lz], [cx + lx, 0.74, lz], 0.013, crane_col);
            }
            m.beam([cx - 0.042, 0.54, -0.38], [cx + 0.042, 0.54, -0.38], 0.013, crane_col);
            m.beam([cx - 0.042, 0.54, -0.16], [cx + 0.042, 0.54, -0.16], 0.013, crane_col);
            m.beam([cx - 0.042, 0.56, -0.48], [cx - 0.042, 0.56, 0.02], 0.015, crane_col);
            m.beam([cx + 0.042, 0.56, -0.48], [cx + 0.042, 0.56, 0.02], 0.015, crane_col);
            m.beam([cx - 0.042, 0.74, -0.27], [cx - 0.042, 0.56, -0.47], 0.007, STEEL_LIGHT);
            m.beam([cx + 0.042, 0.74, -0.27], [cx + 0.042, 0.56, -0.47], 0.007, STEEL_LIGHT);
            m.block([cx - 0.035, 0.48, -0.43], [cx + 0.035, 0.55, -0.33], CONCRETE);
        }
    } else {
        // Twin rail-mounted steam / lattice portal dock cranes.
        for &cx in &[-0.26f32, 0.16] {
            for (lx, lz) in [(-0.048, -0.36), (0.048, -0.36), (-0.048, -0.16), (0.048, -0.16)] {
                m.beam([cx + lx, 0.06, lz], [cx + lx * 0.6, 0.36, -0.26 + (lz + 0.26) * 0.6], 0.013, crane_col);
            }
            m.block([cx - 0.045, 0.35, -0.33], [cx + 0.045, 0.48, -0.19], crane_col);
            m.block([cx - 0.032, 0.40, -0.34], [cx + 0.032, 0.46, -0.325], GLASS_LIT);
            m.beam([cx, 0.46, -0.26], [cx + 0.01, 0.76, -0.48], 0.014, crane_col);
            m.beam([cx, 0.48, -0.20], [cx + 0.01, 0.76, -0.48], 0.007, STEEL_LIGHT);
            m.beam([cx + 0.01, 0.75, -0.47], [cx + 0.01, 0.34, -0.47], 0.005, STEEL_LIGHT);
        }
    }

    // Inland berth structures (+Z): transit shed, oil/bulk storage tanks, and cargo stacks.
    if era == 0 {
        // Brick dockside transit shed + timber cargo stacks.
        m.block([0.04, 0.06, 0.04], [0.45, 0.36, 0.40], BRICK);
        m.block([0.02, 0.36, 0.02], [0.47, 0.42, 0.42], ROOF_SLATE);
        m.block([-0.44, 0.06, 0.08], [-0.10, 0.18, 0.30], TIMBER);
        m.block([-0.40, 0.18, 0.12], [-0.14, 0.27, 0.26], TIMBER_DARK);
    } else if era == 1 {
        // Steel transit warehouse + twin cylindrical coastal fuel/oil storage tanks!
        m.block([-0.45, 0.06, 0.04], [-0.02, 0.36, 0.40], STEEL_LIGHT);
        m.block([-0.46, 0.36, 0.02], [-0.01, 0.41, 0.42], ROOF_TIN);
        for &tx in &[0.14f32, 0.35] {
            m.cylinder(tx, 0.22, 0.06, 0.34, 0.085, 12, CONCRETE, STEEL_LIGHT);
            m.cylinder(tx, 0.22, 0.34, 0.36, 0.088, 12, STEEL, STEEL);
        }
        // Pipeline header connecting tanks toward the tanker berth.
        m.beam([0.14, 0.10, 0.14], [0.35, 0.10, 0.14], 0.012, STEEL_LIGHT);
        m.beam([0.24, 0.10, 0.14], [0.24, 0.10, -0.38], 0.012, STEEL_LIGHT);
    } else {
        // Modern container marshaling stacks + liquid/bulk terminal storage tank!
        for (i, &sx) in [-0.40f32, -0.24, -0.08, 0.08].iter().enumerate() {
            let c0 = [CONT_TEAL, CONT_RED, CONT_GOLD, CRANE_BLUE][i % 4];
            let c1 = [CONT_GOLD, CONT_TEAL, CONT_RED, CONT_GOLD][i % 4];
            m.block([sx - 0.065, 0.06, 0.06], [sx + 0.065, 0.18, 0.20], c0);
            m.block([sx - 0.065, 0.06, 0.24], [sx + 0.065, 0.18, 0.38], c1);
            if i != 1 {
                m.block([sx - 0.065, 0.18, 0.06], [sx + 0.065, 0.30, 0.20], c1);
            }
        }
        // Cylindrical white coastal tanker storage tank on the right apron.
        m.cylinder(0.34, 0.22, 0.06, 0.36, 0.10, 14, CONCRETE, STEEL_LIGHT);
        m.cylinder(0.34, 0.22, 0.36, 0.385, 0.104, 14, CRANE_ORANGE, STEEL_LIGHT);
        m.beam([0.34, 0.11, 0.12], [0.34, 0.11, -0.38], 0.012, STEEL_LIGHT);
    }
}

/// 4. Port Transit Warehouse (`2×1`, scaled `[2, 1, 1]`).
pub fn dock_warehouse(m: &mut Mesh, era: u8) {
    m.block([-0.48, 0.0, -0.47], [0.48, 0.028, 0.47], CONCRETE_DARK);
    let (wall, roof) = match era {
        0 => (BRICK, ROOF_SLATE),
        1 => (BRICK, ROOF_TIN),
        _ => (CONCRETE, ROOF_TIN),
    };
    // Main multi-bay warehouse block.
    m.block([-0.42, 0.028, -0.34], [0.28, 0.36, 0.32], wall);
    // Clerestory / sawtooth roof bays.
    m.block([-0.44, 0.36, -0.37], [0.30, 0.40, 0.35], roof);
    for &bx in &[-0.30f32, -0.06, 0.16] {
        m.block([bx - 0.09, 0.40, -0.26], [bx + 0.09, 0.47, 0.24], darken(roof, 0.90));
        m.block([bx - 0.08, 0.41, 0.235], [bx + 0.08, 0.46, 0.25], GLASS);
        // Wide cargo bay doors on both front and back faces.
        m.block([bx - 0.055, 0.028, 0.315], [bx + 0.055, 0.22, 0.33], STEEL);
        m.block([bx - 0.055, 0.028, -0.35], [bx + 0.055, 0.22, -0.335], STEEL);
    }
    // Side cargo staging apron with stacked goods.
    if era < 2 {
        m.block([0.32, 0.028, -0.24], [0.44, 0.15, 0.02], TIMBER);
        m.block([0.32, 0.028, 0.08], [0.44, 0.13, 0.30], TIMBER_DARK);
    } else {
        m.block([0.31, 0.028, -0.30], [0.45, 0.16, 0.02], cont_blue_or_teal(era));
        m.block([0.31, 0.028, 0.06], [0.45, 0.16, 0.34], CONT_RED);
    }
}

fn cont_blue_or_teal(era: u8) -> Rgba {
    if era >= 2 { CONT_TEAL } else { TIMBER }
}

/// 5. Airport Terminal Wing & Hangar Apron (`3×1`, scaled `[3, 1, 1]`).
pub fn airport_wing(m: &mut Mesh, era: u8) {
    // Paved concrete ramp & taxiway apron.
    m.block([-0.49, 0.0, -0.48], [0.49, 0.024, 0.48], CONCRETE);
    // Yellow apron lead-in stripes.
    for &x in &[-0.30f32, 0.0, 0.30] {
        m.block([x - 0.005, 0.024, -0.44], [x + 0.005, 0.030, -0.10], SAFETY_YELLOW);
    }
    if era == 0 {
        // Early/mid era: twin arched corrugated aircraft hangars + control office.
        for &hx in &[-0.24f32, 0.24] {
            m.block([hx - 0.18, 0.024, -0.05], [hx + 0.18, 0.24, 0.40], STEEL_LIGHT);
            m.block([hx - 0.16, 0.24, -0.04], [hx + 0.16, 0.32, 0.39], ROOF_TIN);
            m.block([hx - 0.11, 0.32, -0.03], [hx + 0.11, 0.37, 0.38], darken(ROOF_TIN, 0.88));
            // Open hangar bay doorway facing apron (-Z).
            m.block([hx - 0.13, 0.024, -0.06], [hx + 0.13, 0.21, -0.04], STEEL);
        }
        // Central dispatch office.
        m.block([-0.05, 0.024, 0.06], [0.05, 0.22, 0.34], CONCRETE_DARK);
        m.block([-0.04, 0.12, 0.05], [0.04, 0.19, 0.065], GLASS_LIT);
    } else {
        // Modern era: sleek glass-and-concrete concourse wing with 3 boarding jetways!
        m.block([-0.44, 0.024, 0.04], [0.44, 0.28, 0.38], CONCRETE);
        // Panoramic concourse window band.
        m.block([-0.42, 0.10, 0.03], [0.42, 0.23, 0.045], GLASS_LIT);
        m.block([-0.42, 0.10, 0.375], [0.42, 0.23, 0.39], GLASS);
        // Sweeping cantilevered terminal roof.
        m.block([-0.46, 0.28, -0.02], [0.46, 0.33, 0.42], STEEL_LIGHT);
        m.block([-0.40, 0.33, 0.08], [0.40, 0.37, 0.32], CONCRETE_DARK);
        // Three telescoping passenger boarding jetways jutting out onto the apron (-Z).
        for &jx in &[-0.30f32, 0.0, 0.30] {
            m.block([jx - 0.022, 0.12, -0.34], [jx + 0.022, 0.20, 0.04], STEEL_LIGHT);
            m.block([jx - 0.012, 0.024, -0.26], [jx + 0.012, 0.12, -0.22], STEEL);
            m.block([jx - 0.030, 0.11, -0.38], [jx + 0.030, 0.21, -0.33], CONCRETE_DARK);
        }
    }
}

/// 6. Second Airport Runway & Taxiway (`5×1`, scaled `[5, 1, 1]`).
pub fn airport_runway(m: &mut Mesh, era: u8) {
    // Graded concrete/asphalt shoulder strip.
    let strip = if era == 0 { CONCRETE_DARK } else { ASPHALT };
    m.block([-0.49, 0.0, -0.42], [0.49, 0.022, 0.42], strip);
    // Crisp white edge lines.
    m.block([-0.48, 0.022, -0.36], [0.48, 0.028, -0.33], WHITE_MARK);
    m.block([-0.48, 0.022, 0.33], [0.48, 0.028, 0.36], WHITE_MARK);
    // Threshold piano-key markings at both ends.
    for &end_x in &[-0.44f32, 0.44] {
        for &z in &[-0.26f32, -0.14, -0.02, 0.10, 0.22] {
            m.block([end_x - 0.025, 0.022, z - 0.035], [end_x + 0.025, 0.029, z + 0.035], WHITE_MARK);
        }
    }
    // Dashed runway centerline.
    for i in 0..9 {
        let x = -0.34 + i as f32 * 0.085;
        m.block([x - 0.024, 0.022, -0.022], [x + 0.024, 0.029, 0.022], WHITE_MARK);
    }
    // Taxiway connector stubs toward main airport apron (+Z).
    for &tx in &[-0.36f32, 0.0, 0.36] {
        m.block([tx - 0.032, 0.0, 0.42], [tx + 0.032, 0.022, 0.49], strip);
        m.block([tx - 0.004, 0.022, 0.36], [tx + 0.004, 0.029, 0.49], SAFETY_YELLOW);
    }
    // Runway edge beacon lights along both sides.
    for i in 0..9 {
        let x = -0.44 + i as f32 * 0.11;
        for &z in &[-0.44f32, 0.44] {
            m.block([x - 0.004, 0.0, z - 0.015], [x + 0.004, 0.055, z + 0.015], STEEL);
            m.block([x - 0.006, 0.055, z - 0.020], [x + 0.006, 0.082, z + 0.020], GLASS_LIT);
        }
    }
}
