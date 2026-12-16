//! Combinatorial seed-driven procedural buildings for everyday classes
//! (`Home`, `Row`, `Apt`, `Shop`, `Industrial`), fitted to arbitrary
//! footprints (`1x1` plots up to `8x6` merged blocks) and era styles (`0..=5`).
//!
//! Composes independent axes — massing/plan x roof/crown x facade/fenestration
//! x frontage/trim x curated era palettes x mirroring — delivering 5x+ real
//! architectural variety without multiplying static model enums.

use crate::mesh::*;
use crate::models::skyscrapers::FLOOR_H;

/// Broad architectural class for a combinatorial procedural building.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ProcClass {
    Home,
    Row,
    Apt,
    Shop,
    Industrial,
}

/// Compact cacheable specification for a combinatorial building fitted to a plot.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ProcSpec {
    pub class: ProcClass,
    /// Era style (`0..=5`).
    pub style: u8,
    /// Footprint width in quarter-units (`4` = 1.0u, `8` = 2.0u, up to `36` = 9.0u).
    pub w_q: u8,
    /// Footprint depth in quarter-units (`4` = 1.0u, `8` = 2.0u, up to `28` = 7.0u).
    pub d_q: u8,
    /// Storey count (`1..=14`).
    pub floors: u8,
    /// Procedural seed (`0..=63`) selecting massing, roof, facade, trim, palette & mirror.
    pub seed: u8,
    /// Cross-street corner flag (`0` none, `1` cross street on +X, `2` on -X).
    pub corner: u8,
    /// Keep the +X side strip clear for a driveway to a rear garage (homes on deep plots).
    pub clear_drive: bool,
}

impl ProcSpec {
    #[inline]
    pub fn width(self) -> f32 {
        (self.w_q.max(3) as f32) * 0.25
    }

    #[inline]
    pub fn depth(self) -> f32 {
        (self.d_q.max(3) as f32) * 0.25
    }

    pub fn build(self) -> Mesh {
        let mut m = Mesh::new();
        let hw = (self.width() * 0.5 - 0.025).max(0.28);
        let hd = (self.depth() * 0.5 - 0.025).max(0.28);
        let floors = self.floors.clamp(1, 14);
        match self.class {
            ProcClass::Home => build_home(&mut m, hw, hd, self.style, floors, self.seed, self.clear_drive),
            ProcClass::Row => build_row(&mut m, hw, hd, self.style, floors, self.seed),
            ProcClass::Apt => build_apt(&mut m, hw, hd, self.style, floors, self.seed, self.corner),
            ProcClass::Shop => build_shop(&mut m, hw, hd, self.style, floors, self.seed, self.corner),
            ProcClass::Industrial => build_industrial(&mut m, hw, hd, self.style, floors, self.seed),
        }
        m
    }
}

// ---- Shared Curated Era Palettes & Trim Helpers ----------------------------

const TRIM_CREAM: Rgba = with([0.90, 0.88, 0.82, 1.0], mat::PAINT);
const TRIM_STONE: Rgba = with([0.78, 0.75, 0.68, 1.0], mat::STONE);
const TRIM_DARK: Rgba = with([0.22, 0.23, 0.25, 1.0], mat::METAL);
const WIN_GLASS: Rgba = with([0.24, 0.34, 0.44, 1.0], mat::GLASS);
const SHOP_GLASS: Rgba = with([0.30, 0.44, 0.56, 1.0], mat::GLASS);
const ROOF_TAR: Rgba = with([0.34, 0.35, 0.37, 1.0], mat::TARROOF);
const LAWN: Rgba = with([0.34, 0.50, 0.25, 1.0], mat::GRASS);
const WALK_CONC: Rgba = with([0.66, 0.65, 0.62, 1.0], mat::PAVING);
const WOOD_DOOR: Rgba = with([0.36, 0.22, 0.14, 1.0], mat::PLANKS);
const SHRUB_GREEN: Rgba = with([0.23, 0.42, 0.21, 1.0], mat::FOLIAGE);
const CHIMNEY_BRICK: Rgba = with([0.56, 0.26, 0.20, 1.0], mat::BRICK);

fn home_wall_palette(style: u8, idx: usize) -> Rgba {
    const EARLY: [Rgba; 10] = [
        with([0.88, 0.86, 0.80, 1.0], mat::SIDING),  // clapboard white
        with([0.76, 0.80, 0.72, 1.0], mat::SIDING),  // sage green
        with([0.86, 0.78, 0.58, 1.0], mat::SIDING),  // buttercream yellow
        with([0.68, 0.76, 0.82, 1.0], mat::SIDING),  // pale powder blue
        with([0.64, 0.30, 0.22, 1.0], mat::BRICK),   // warm red brick
        with([0.78, 0.68, 0.54, 1.0], mat::SIDING),  // warm wheat
        with([0.72, 0.58, 0.54, 1.0], mat::STUCCO),  // dusty rose stucco
        with([0.60, 0.46, 0.34, 1.0], mat::SHINGLE), // cedar craftsman shingle
        with([0.80, 0.76, 0.68, 1.0], mat::STUCCO),  // warm Tudor cream
        with([0.52, 0.34, 0.26, 1.0], mat::BRICK),   // dark colonial brick
    ];
    const POSTWAR: [Rgba; 10] = [
        with([0.88, 0.87, 0.82, 1.0], mat::SIDING),  // ranch white
        with([0.74, 0.82, 0.78, 1.0], mat::SIDING),  // 50s mint/seafoam
        with([0.84, 0.74, 0.58, 1.0], mat::BRICK),   // tan ranch brick
        with([0.72, 0.64, 0.54, 1.0], mat::SIDING),  // warm taupe
        with([0.66, 0.36, 0.28, 1.0], mat::BRICK),   // suburban red brick
        with([0.78, 0.80, 0.84, 1.0], mat::SIDING),  // pale slate blue
        with([0.84, 0.78, 0.64, 1.0], mat::STUCCO),  // sunny stucco
        with([0.58, 0.48, 0.38, 1.0], mat::PLANKS),  // mid-century redwood/cedar
        with([0.80, 0.70, 0.64, 1.0], mat::STUCCO),  // coral sand
        with([0.68, 0.72, 0.66, 1.0], mat::SIDING),  // olive siding
    ];
    const MODERN: [Rgba; 10] = [
        with([0.86, 0.86, 0.84, 1.0], mat::STUCCO),  // crisp white stucco
        with([0.36, 0.38, 0.42, 1.0], mat::SIDING),  // modern charcoal board
        with([0.64, 0.48, 0.34, 1.0], mat::PLANKS),  // warm cedar cladding
        with([0.74, 0.76, 0.78, 1.0], mat::SIDING),  // cool mist grey
        with([0.78, 0.74, 0.66, 1.0], mat::STUCCO),  // warm sand
        with([0.46, 0.54, 0.52, 1.0], mat::SIDING),  // deep eucalyptus
        with([0.62, 0.34, 0.28, 1.0], mat::BRICK),   // modern brick
        with([0.52, 0.56, 0.62, 1.0], mat::SIDING),  // steel blue
        with([0.84, 0.80, 0.72, 1.0], mat::SIDING),  // warm ivory
        with([0.44, 0.42, 0.40, 1.0], mat::CONCRETE), // architectural concrete
    ];
    match style {
        0 | 1 => EARLY[idx % EARLY.len()],
        2 | 3 => POSTWAR[idx % POSTWAR.len()],
        _ => MODERN[idx % MODERN.len()],
    }
}

fn home_roof_palette(style: u8, idx: usize) -> Rgba {
    const ROOFS: [Rgba; 6] = [
        with([0.28, 0.30, 0.34, 1.0], mat::SLATE),
        with([0.42, 0.28, 0.22, 1.0], mat::SHINGLE),
        with([0.56, 0.30, 0.22, 1.0], mat::TILE),
        with([0.24, 0.34, 0.28, 1.0], mat::SHINGLE),
        with([0.36, 0.34, 0.32, 1.0], mat::SHINGLE),
        with([0.30, 0.36, 0.40, 1.0], mat::METAL),
    ];
    let shift = if style >= 4 { 4 } else { 0 };
    ROOFS[(idx + shift) % ROOFS.len()]
}

fn masonry_wall_palette(style: u8, idx: usize) -> Rgba {
    const EARLY: [Rgba; 10] = [
        with([0.64, 0.29, 0.22, 1.0], mat::BRICK),   // classic red brick
        with([0.52, 0.26, 0.20, 1.0], mat::BRICK),   // deep kiln brick
        with([0.74, 0.58, 0.42, 1.0], mat::BRICK),   // buff brick
        with([0.56, 0.40, 0.32, 1.0], mat::STONE),   // brownstone
        with([0.78, 0.74, 0.64, 1.0], mat::STONE),   // limestone
        with([0.72, 0.44, 0.30, 1.0], mat::BRICK),   // terracotta brick
        with([0.80, 0.72, 0.58, 1.0], mat::STUCCO),  // ochre stucco
        with([0.68, 0.64, 0.58, 1.0], mat::STONE),   // dressed ashlar
        with([0.58, 0.34, 0.28, 1.0], mat::BRICK),   // clinker brick
        with([0.76, 0.66, 0.56, 1.0], mat::STUCCO),  // warm plaster
    ];
    const MID: [Rgba; 8] = [
        with([0.76, 0.66, 0.52, 1.0], mat::BRICK),   // blond postwar brick
        with([0.68, 0.38, 0.30, 1.0], mat::BRICK),   // mid-century red brick
        with([0.76, 0.75, 0.70, 1.0], mat::CONCRETE), // architectural concrete
        with([0.80, 0.76, 0.68, 1.0], mat::STUCCO),  // cream stucco
        with([0.66, 0.68, 0.66, 1.0], mat::CONCRETE), // cool grey precast
        with([0.72, 0.58, 0.48, 1.0], mat::BRICK),   // rose-tan brick
        with([0.78, 0.72, 0.60, 1.0], mat::STONE),   // travertine
        with([0.56, 0.58, 0.60, 1.0], mat::CONCRETE),
    ];
    const CONTEMP: [Rgba; 8] = [
        with([0.76, 0.76, 0.74, 1.0], mat::STUCCO),
        with([0.36, 0.38, 0.42, 1.0], mat::METAL),
        with([0.62, 0.36, 0.28, 1.0], mat::BRICK),
        with([0.72, 0.66, 0.58, 1.0], mat::STONE),
        with([0.48, 0.54, 0.58, 1.0], mat::METAL),
        with([0.82, 0.78, 0.72, 1.0], mat::CONCRETE),
        with([0.64, 0.48, 0.36, 1.0], mat::PLANKS),
        with([0.44, 0.44, 0.46, 1.0], mat::CONCRETE),
    ];
    match style {
        0 | 1 => EARLY[idx % EARLY.len()],
        2 | 3 => MID[idx % MID.len()],
        _ => CONTEMP[idx % CONTEMP.len()],
    }
}

fn accent_palette(idx: usize) -> Rgba {
    const ACCENTS: [Rgba; 8] = [
        with([0.18, 0.36, 0.26, 1.0], mat::PAINT), // forest green
        with([0.58, 0.18, 0.16, 1.0], mat::PAINT), // barn/colonial red
        with([0.18, 0.32, 0.48, 1.0], mat::PAINT), // navy slate
        with([0.24, 0.46, 0.46, 1.0], mat::PAINT), // mid-century teal
        with([0.72, 0.52, 0.22, 1.0], mat::PAINT), // ochre/mustard
        with([0.34, 0.24, 0.20, 1.0], mat::PAINT), // espresso
        with([0.66, 0.34, 0.24, 1.0], mat::PAINT), // terracotta
        with([0.26, 0.28, 0.32, 1.0], mat::METAL), // charcoal
    ];
    ACCENTS[idx % ACCENTS.len()]
}

fn entry_door(m: &mut Mesh, cx: f32, z: f32, w: f32, h: f32, col: Rgba) {
    m.mark_door(cx, z, w, h);
    m.block([cx - w * 0.56, 0.0, z], [cx + w * 0.56, h + 0.015, z + 0.014], TRIM_CREAM);
    m.block([cx - w * 0.45, 0.0, z + 0.010], [cx + w * 0.45, h, z + 0.020], col);
}

fn add_chimney(m: &mut Mesh, x: f32, z: f32, y0: f32, y1: f32, brick: Rgba) {
    m.cuboid([x - 0.032, y0, z - 0.032], [x + 0.032, y1, z + 0.032], brick, TRIM_DARK);
    m.block([x - 0.040, y1 - 0.02, z - 0.040], [x + 0.040, y1 + 0.008, z + 0.040], TRIM_STONE);
    m.smoke_at([x, y1 + 0.01, z]);
}

/// Add a pitched roof over `[x0..x1, z0..z1]` at `y` using one of 4 forms:
/// 0 side-gable, 1 front-gable, 2 hip, 3 gambrel/mansard or low shed.
#[allow(clippy::too_many_arguments)]
fn pitched_roof(
    m: &mut Mesh,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    y: f32,
    pitch_h: f32,
    form: u8,
    roof: Rgba,
    wall: Rgba,
    style: u8,
) {
    let ov = 0.024;
    match form % 4 {
        0 => m.gable(x0 - ov, z0 - ov, x1 + ov, z1 + ov, y, pitch_h, false, roof, wall),
        1 => m.gable(x0 - ov, z0 - ov, x1 + ov, z1 + ov, y, pitch_h, true, roof, wall),
        2 => m.hip(x0 - ov, z0 - ov, x1 + ov, z1 + ov, y, pitch_h * 0.92, roof),
        _ if style <= 1 => {
            // Gambrel / Dutch-Colonial mansard double-slope silhouette
            let h1 = pitch_h * 0.56;
            let in_x = (x1 - x0) * 0.14;
            let in_z = (z1 - z0) * 0.14;
            m.hip(x0 - ov, z0 - ov, x1 + ov, z1 + ov, y, h1 * 1.6, roof);
            m.cuboid([x0 + in_x, y + h1 * 0.72, z0 + in_z], [x1 - in_x, y + h1 * 1.12, z1 - in_z], roof, roof);
            m.gable(x0 + in_x - 0.01, z0 + in_z - 0.01, x1 - in_x + 0.01, z1 - in_z + 0.01, y + h1 * 1.10, pitch_h * 0.45, false, roof, wall);
        }
        _ if style <= 4 && ((x1 - x0) * 100.0) as i32 % 2 == 0 => {
            // Classic suburban pyramid/hip roof with slight eave overhang
            m.hip(x0 - ov * 1.2, z0 - ov * 1.2, x1 + ov * 1.2, z1 + ov * 1.2, y, pitch_h * 0.86, roof);
        }
        _ => {
            // Modern crisp low-slope cantilevered shed/flat roof overhang
            let cap_h = 0.045;
            m.cuboid([x0 - ov * 1.6, y, z0 - ov * 1.6], [x1 + ov * 1.6, y + cap_h, z1 + ov * 1.6], TRIM_DARK, roof);
            if style >= 4 {
                // Clerestory pop-up monitor on contemporary modern roofs
                let mx0 = x0 + (x1 - x0) * 0.22;
                let mx1 = x1 - (x1 - x0) * 0.22;
                let mz0 = z0 + (z1 - z0) * 0.24;
                let mz1 = z1 - (z1 - z0) * 0.24;
                if mx1 > mx0 + 0.12 && mz1 > mz0 + 0.10 {
                    m.cuboid([mx0, y + cap_h, mz0], [mx1, y + cap_h + 0.075, mz1], WIN_GLASS, roof);
                    m.block([mx0 - 0.02, y + cap_h + 0.07, mz0 - 0.02], [mx1 + 0.02, y + cap_h + 0.095, mz1 + 0.02], TRIM_DARK);
                }
            }
        }
    }
}

/// Add a small front dormer on a pitched roof.
fn add_dormer(m: &mut Mesh, cx: f32, z: f32, y: f32, w: f32, wall: Rgba, roof: Rgba) {
    let hw = w * 0.5;
    m.cuboid([cx - hw, y, z - 0.06], [cx + hw, y + 0.075, z + 0.03], wall, roof);
    m.gable(cx - hw - 0.01, z - 0.065, cx + hw + 0.01, z + 0.04, y + 0.075, 0.04, true, roof, wall);
    m.block([cx - hw * 0.55, y + 0.018, z + 0.028], [cx + hw * 0.55, y + 0.062, z + 0.034], WIN_GLASS);
}

/// Add a columned front porch or entry portico on +Z.
fn front_porch(m: &mut Mesh, x0: f32, x1: f32, z_wall: f32, depth: f32, roof: Rgba, trim: Rgba) {
    let z1 = z_wall + depth;
    let floor_h = 0.028;
    let roof_y = 0.145;
    m.block([x0, 0.0, z_wall], [x1, floor_h, z1], TRIM_STONE);
    // Porch roof sloping slightly forward
    let inside = [0.5 * (x0 + x1), 0.05, z_wall + depth * 0.5];
    m.quad_out(
        [x0 - 0.015, roof_y + 0.025, z_wall],
        [x1 + 0.015, roof_y + 0.025, z_wall],
        [x1 + 0.015, roof_y - 0.01, z1 + 0.018],
        [x0 - 0.015, roof_y - 0.01, z1 + 0.018],
        roof,
        inside,
    );
    m.block([x0 - 0.015, roof_y - 0.018, z1 - 0.005], [x1 + 0.015, roof_y - 0.005, z1 + 0.018], trim);
    // Columns along the porch edge
    let cols = (((x1 - x0) / 0.24).round() as usize).clamp(2, 5);
    for i in 0..cols {
        let x = x0 + 0.02 + (x1 - x0 - 0.04) * (i as f32 / (cols - 1).max(1) as f32);
        m.block([x - 0.012, floor_h, z1 - 0.024], [x + 0.012, roof_y - 0.01, z1], trim);
    }
}

/// Add a rooftop wooden water tank (classic early/mid-century urban skyline detail!).
fn rooftop_water_tank(m: &mut Mesh, x: f32, z: f32, y: f32) {
    let wood = with([0.46, 0.34, 0.22, 1.0], mat::PLANKS);
    let r = 0.068;
    for &(dx, dz) in &[(-0.045, -0.045), (0.045, -0.045), (0.045, 0.045), (-0.045, 0.045)] {
        m.block([x + dx - 0.008, y, z + dz - 0.008], [x + dx + 0.008, y + 0.08, z + dz + 0.008], TRIM_DARK);
    }
    m.cylinder(x, z, y + 0.075, y + 0.20, r, 8, wood, wood);
    m.cone(x, z, y + 0.20, y + 0.265, r * 1.08, 8, ROOF_TAR);
}

// ---- 1. Homes (Single-family houses, bungalows, villas, modern homes) ------

fn build_home(m: &mut Mesh, hw: f32, hd: f32, style: u8, floors: u8, seed: u8, clear_drive: bool) {
    let plan = seed % 5;
    let roof_form = (seed / 5) % 4;
    let detail_var = (seed / 20) % 4;
    let mirror = ((seed / 10) & 1) == 1 && !clear_drive;
    let sgn = if mirror { -1.0f32 } else { 1.0 };

    let wall = home_wall_palette(style, (seed as usize).wrapping_mul(3) + style as usize);
    let wall_alt = home_wall_palette(style, (seed as usize).wrapping_mul(5) + 3);
    let roof = home_roof_palette(style, (seed / 2) as usize);
    let accent = accent_palette((seed / 3) as usize);
    let trim = if style >= 4 && seed % 3 == 0 { TRIM_DARK } else { TRIM_CREAM };

    // Lawn pad covering the lot + paved front walkway
    m.pad(-hw, -hd, hw, hd, 0.006, LAWN);

    // Match the classic handcrafted homes' residential scale on 1-wide lots
    // (real side yards & lawns) while expanding gracefully on wide/deep estate lots.
    let side_pad = if hw <= 0.55 { 0.17 } else { 0.09 };
    let (env_x0, env_x1) = if clear_drive && hw <= 0.65 {
        (-hw + 0.08, (hw - 0.28).max(0.14))
    } else {
        (-hw + side_pad, hw - side_pad)
    };
    let env_w = (env_x1 - env_x0).max(0.36);
    let cx = 0.5 * (env_x0 + env_x1);

    let fh = if style >= 2 { 0.135 } else { 0.145 };
    let story_n = floors.clamp(1, 3) as usize;
    let main_h = fh * story_n as f32;
    let pitch_h = if style >= 2 && roof_form == 3 {
        0.045
    } else if style >= 2 {
        (env_w * 0.19).clamp(0.07, 0.14)
    } else {
        (env_w * 0.28).clamp(0.10, 0.20)
    };

    // Fit house depth cleanly inside lot depth (leave front lawn & back yard)
    let front_setback = (hd * 0.38).clamp(0.17, 0.38);
    let back_setback = (hd * 0.34).clamp(0.15, 0.36);
    let z1 = hd - front_setback;
    let z0 = (-hd + back_setback).min(z1 - 0.28);
    let body_d = z1 - z0;

    let win_cols = ((env_w / 0.22).round() as usize).clamp(2, 7);
    let win_sides = ((body_d / 0.24).round() as usize).clamp(1, 6);

    match plan {
        1 => {
            // L-plan: main cross block + projecting front-gabled wing
            let main_z1 = z1 - body_d * 0.22;
            m.cuboid([env_x0, 0.0, z0], [env_x1, main_h, main_z1], wall, wall);
            m.windows([env_x0, 0.0, z0], [env_x1, main_h, main_z1], story_n, win_cols, win_sides, WIN_GLASS);
            pitched_roof(m, env_x0, z0, env_x1, main_z1, main_h, pitch_h, if roof_form % 2 == 0 { 0 } else { 2 }, roof, wall, style);

            // Projecting front wing on one side
            let wing_w = env_w * (0.44 + 0.06 * (detail_var % 2) as f32);
            let (wx0, wx1) = if sgn > 0.0 { (env_x1 - wing_w, env_x1) } else { (env_x0, env_x0 + wing_w) };
            let wing_h = if story_n >= 2 && detail_var % 2 == 0 { main_h } else { (main_h * 0.86).max(fh) };
            let wing_wall = if detail_var >= 2 { wall_alt } else { wall };
            m.cuboid([wx0, 0.0, main_z1 - 0.04], [wx1, wing_h, z1], wing_wall, wing_wall);
            m.windows([wx0, 0.0, main_z1 - 0.04], [wx1, wing_h, z1], story_n.min(2), 2, 1, WIN_GLASS);
            pitched_roof(m, wx0, main_z1 - 0.05, wx1, z1, wing_h, pitch_h * 0.85, if roof_form >= 2 { 2 } else { 1 }, roof, wing_wall, style);

            // Recessed entry porch in the L-nook
            let (px0, px1) = if sgn > 0.0 { (env_x0 + 0.02, wx0 - 0.01) } else { (wx1 + 0.01, env_x1 - 0.02) };
            let door_x = 0.5 * (px0 + px1);
            entry_door(m, door_x, main_z1, 0.055, 0.115, accent);
            front_porch(m, px0, px1, main_z1, (z1 - main_z1).min(0.14), roof, trim);
            m.pad(door_x - 0.055, main_z1, door_x + 0.055, hd, 0.008, WALK_CONC);
        }
        2 => {
            // T-plan / Cross-gable with flanking side wing + centered front gable
            let core_hw = env_w * 0.34;
            m.cuboid([cx - core_hw, 0.0, z0], [cx + core_hw, main_h, z1], wall, wall);
            m.windows([cx - core_hw, 0.0, z0], [cx + core_hw, main_h, z1], story_n, win_cols.min(4), win_sides, WIN_GLASS);
            pitched_roof(m, cx - core_hw, z0, cx + core_hw, z1, main_h, pitch_h, 1, roof, wall, style);

            // Lower side wings extending toward env_x0 and env_x1
            let wing_h = (main_h * 0.72).max(fh);
            let wz0 = z0 + body_d * 0.14;
            let wz1 = z1 - body_d * 0.16;
            m.cuboid([env_x0, 0.0, wz0], [env_x1, wing_h, wz1], wall, wall);
            m.windows([env_x0, 0.0, wz0], [env_x1, wing_h, wz1], 1, win_cols, 1, WIN_GLASS);
            pitched_roof(m, env_x0, wz0, env_x1, wz1, wing_h, pitch_h * 0.72, 0, roof, wall, style);

            entry_door(m, cx, z1, 0.058, 0.115, accent);
            front_porch(m, cx - core_hw * 0.72, cx + core_hw * 0.72, z1, 0.11, roof, trim);
            m.pad(cx - 0.055, z1, cx + 0.055, hd, 0.008, WALK_CONC);
        }
        3 if style >= 2 => {
            // Postwar / Contemporary split-level or ranch with attached garage/carport wing
            let split_x = cx + sgn * env_w * 0.14;
            let (hx0, hx1, gx0, gx1) = if sgn > 0.0 {
                (env_x0, split_x, split_x, env_x1)
            } else {
                (split_x, env_x1, env_x0, split_x)
            };
            let house_h = main_h.max(fh * 1.15);
            let gar_h = fh * 0.92;
            m.cuboid([hx0, 0.0, z0], [hx1, house_h, z1], wall, wall);
            m.windows([hx0, 0.0, z0], [hx1, house_h, z1], story_n, (win_cols - 1).max(2), win_sides, WIN_GLASS);
            pitched_roof(m, hx0, z0, hx1, z1, house_h, pitch_h * 0.72, roof_form, roof, wall, style);

            // Attached garage/sunroom wing with contrasting accent siding/brick
            let gz0 = z0 + body_d * 0.12;
            let gz1 = z1 - 0.02;
            m.cuboid([gx0, 0.0, gz0], [gx1, gar_h, gz1], wall_alt, roof);
            pitched_roof(m, gx0, gz0, gx1, gz1, gar_h, pitch_h * 0.55, 1, roof, wall_alt, style);
            // Wide garage door & short concrete apron
            let gcx = 0.5 * (gx0 + gx1);
            let gdw = ((gx1 - gx0) * 0.68).min(0.22);
            m.block([gcx - gdw * 0.5, 0.0, gz1], [gcx + gdw * 0.5, 0.10, gz1 + 0.012], TRIM_CREAM);
            m.pad(gcx - gdw * 0.55, gz1, gcx + gdw * 0.55, hd, 0.008, WALK_CONC);

            let door_x = 0.5 * (hx0 + hx1);
            entry_door(m, door_x, z1, 0.055, 0.11, accent);
            m.block([door_x - 0.075, 0.125, z1], [door_x + 0.075, 0.145, z1 + 0.065], roof);
            m.pad(door_x - 0.045, z1, door_x + 0.045, hd, 0.008, WALK_CONC);
        }
        4 if hw >= 0.75 || hd >= 0.65 => {
            // Grand Villa / Estate House / Deep-lot Home with rear sunroom & symmetrical portico
            let main_z0 = z0 + body_d * 0.28;
            m.cuboid([env_x0, 0.0, main_z0], [env_x1, main_h, z1], wall, wall);
            m.windows([env_x0, 0.0, main_z0], [env_x1, main_h, z1], story_n, win_cols, (win_sides - 1).max(1), WIN_GLASS);
            pitched_roof(m, env_x0, main_z0, env_x1, z1, main_h, pitch_h, if roof_form == 3 { 2 } else { roof_form }, roof, wall, style);

            // Rear garden wing extending smoothly into the deeper footprint
            let rw = env_w * 0.58;
            let rh = (main_h * 0.74).max(fh);
            m.cuboid([cx - rw * 0.5, 0.0, z0], [cx + rw * 0.5, rh, main_z0 + 0.02], wall, wall);
            m.windows([cx - rw * 0.5, 0.0, z0], [cx + rw * 0.5, rh, main_z0 + 0.02], 1, 3, 2, WIN_GLASS);
            pitched_roof(m, cx - rw * 0.5, z0, cx + rw * 0.5, main_z0 + 0.02, rh, pitch_h * 0.68, 2, roof, wall, style);

            // Formal columned front portico & walkway
            let pw = (env_w * 0.36).clamp(0.18, 0.42);
            entry_door(m, cx, z1, 0.065, 0.125, accent);
            front_porch(m, cx - pw * 0.5, cx + pw * 0.5, z1, 0.12, roof, trim);
            m.pad(cx - 0.065, z1, cx + 0.065, hd, 0.008, WALK_CONC);
        }
        _ => {
            // Classic rectangular house with full veranda porch, dormers, and optional bay window
            m.cuboid([env_x0, 0.0, z0], [env_x1, main_h, z1], wall, wall);
            m.windows([env_x0, 0.0, z0], [env_x1, main_h, z1], story_n, win_cols, win_sides, WIN_GLASS);
            pitched_roof(m, env_x0, z0, env_x1, z1, main_h, pitch_h, roof_form, roof, wall, style);
            if roof_form == 0 && pitch_h >= 0.11 {
                add_dormer(m, cx - env_w * 0.22, z1 - 0.04, main_h + 0.01, 0.11, wall, roof);
                add_dormer(m, cx + env_w * 0.22, z1 - 0.04, main_h + 0.01, 0.11, wall, roof);
            }
            let door_x = cx + sgn * (env_w * 0.16).min(0.12);
            entry_door(m, door_x, z1, 0.055, 0.115, accent);
            front_porch(m, env_x0 + 0.02, env_x1 - 0.02, z1, 0.11, roof, trim);
            m.pad(door_x - 0.05, z1, door_x + 0.05, hd, 0.008, WALK_CONC);
        }
    }

    // Chimney (earlier/mid eras) + lived-in residential yard life (shrubs,
    // picket fence or front hedge, backyard shade tree, side driveway on postwar lots)
    if style <= 3 {
        add_chimney(m, cx - sgn * env_w * 0.26, z0 + body_d * 0.28, main_h * 0.65, main_h + pitch_h + 0.09, CHIMNEY_BRICK);
    }
    for sx in [-1.0f32, 1.0] {
        let bx = cx + sx * (env_w * 0.36);
        let bz = (z1 + 0.13).min(hd - 0.05);
        m.block([bx - 0.04, 0.0, bz - 0.03], [bx + 0.04, 0.05, bz + 0.03], SHRUB_GREEN);
    }
    // Front picket fence or clipped hedge (eras 0-2, varied by seed)
    if style <= 2 && seed % 3 != 2 {
        let fz = hd - 0.03;
        let gap_x = cx;
        let fence_col = if style == 0 && seed % 2 == 0 { TRIM_CREAM } else { SHRUB_GREEN };
        let fh_f = if style == 0 && seed % 2 == 0 { 0.04 } else { 0.05 };
        let half_t = if style == 0 && seed % 2 == 0 { 0.006 } else { 0.022 };
        if gap_x - 0.09 > -hw + 0.03 {
            m.block([-hw + 0.03, 0.0, fz - half_t], [gap_x - 0.09, fh_f, fz + half_t], fence_col);
        }
        if gap_x + 0.09 < hw - 0.03 {
            m.block([gap_x + 0.09, 0.0, fz - half_t], [hw - 0.03, fh_f, fz + half_t], fence_col);
        }
    }
    // Yard shade tree tucked into a clear rear corner
    let tree_x = if clear_drive { -hw + 0.12 } else { sgn * (hw - 0.11) };
    let tree_z = -hd + 0.12;
    let bark = with([0.36, 0.26, 0.18, 1.0], mat::BARK);
    let leaves = with(
        if seed % 2 == 0 { [0.28, 0.48, 0.22, 1.0] } else { [0.24, 0.44, 0.20, 1.0] },
        mat::LEAVES,
    );
    m.cylinder(tree_x, tree_z, 0.0, 0.11, 0.012, 6, bark, bark);
    m.lump([tree_x, 0.16, tree_z], [0.085, 0.075, 0.085], 400 + seed as u32, leaves);
    // Side driveway strip on postwar+ homes that don't already have a garage apron
    if style >= 2 && !clear_drive && plan != 3 && hw - env_x1 >= 0.11 {
        let dx0 = (env_x1 + 0.01).min(hw - 0.12);
        let dx1 = (hw - 0.02).max(dx0 + 0.08);
        m.pad(dx0, z0 + 0.08, dx1, hd, 0.008, WALK_CONC);
    }
    // Rear wooden patio/deck on deep roomy lots
    if hd >= 0.65 && z0 - (-hd) >= 0.18 {
        m.block([cx - env_w * 0.26, 0.0, z0 - 0.12], [cx + env_w * 0.26, 0.025, z0], WOOD_DOOR);
    }
}

// ---- 2. Rowhouses & Townhouses (Auto-subdivided rhythmic street terraces) --

fn build_row(m: &mut Mesh, hw: f32, hd: f32, style: u8, floors: u8, seed: u8) {
    let plan = seed % 5;
    let w = hw * 2.0;
    let n_units = ((w / 0.48).round() as usize).clamp(2, 12);
    let unit_w = w / n_units as f32;
    let fh = 0.15;
    let base_floors = floors.clamp(2, 5) as usize;
    let z1 = hd - 0.10;
    let z0 = (-hd + 0.10).min(z1 - 0.42);

    m.pad(-hw, -hd, hw, hd, 0.006, WALK_CONC);

    for i in 0..n_units {
        let ux0 = -hw + i as f32 * unit_w;
        let ux1 = ux0 + unit_w;
        let ucx = 0.5 * (ux0 + ux1);
        let sub_seed = (seed as usize).wrapping_mul(7) + i * 3;

        // Subtle rhythmic height & palette variation across a terrace
        let step_h = if i % 2 == 1 && plan == 4 { 0.045 } else { 0.0 };
        let h = fh * base_floors as f32 + step_h;
        let wall = masonry_wall_palette(style, sub_seed);
        let accent = accent_palette(sub_seed + 1);
        let roof = home_roof_palette(style, sub_seed);

        m.cuboid([ux0, 0.0, z0], [ux1, h, z1], wall, ROOF_TAR);
        m.windows([ux0 + 0.02, fh * 0.85, z0], [ux1 - 0.02, h, z1], (base_floors - 1).max(1), 2, 2, WIN_GLASS);

        // Front bay window (plans 1 & 2)
        if matches!(plan, 1 | 2) && style <= 2 {
            let bw = unit_w * 0.46;
            let bx0 = ux0 + 0.04;
            let bx1 = bx0 + bw;
            m.cuboid([bx0, 0.04, z1], [bx1, h - 0.02, z1 + 0.065], wall, roof);
            m.windows([bx0, 0.05, z1], [bx1, h - 0.02, z1 + 0.065], base_floors, 1, 1, WIN_GLASS);
            m.hip(bx0 - 0.01, z1 - 0.01, bx1 + 0.01, z1 + 0.075, h - 0.02, 0.055, roof);
        }

        // Ground floor: raised stone stoop (early) or garage+balcony townhome (modern)
        if style >= 3 && plan == 3 {
            let gw = (unit_w * 0.46).min(0.20);
            m.block([ux0 + 0.03, 0.0, z1], [ux0 + 0.03 + gw, 0.11, z1 + 0.012], TRIM_CREAM);
            entry_door(m, ux1 - 0.09, z1, 0.05, 0.115, accent);
            // Cantilevered upper balcony
            m.block([ux0 + 0.03, fh * 1.1, z1], [ux1 - 0.03, fh * 1.32, z1 + 0.06], accent);
        } else {
            let dx = if matches!(plan, 1 | 2) { ux1 - unit_w * 0.24 } else { ucx };
            m.block([dx - 0.055, 0.0, z1], [dx + 0.055, 0.035, z1 + 0.09], TRIM_STONE);
            entry_door(m, dx, z1, 0.052, 0.115, accent);
        }

        // Roofline / Crown
        match plan {
            2 if style <= 2 => {
                // Mansard roof with dormer
                let mh = 0.12;
                m.hip(ux0 - 0.01, z0 - 0.01, ux1 + 0.01, z1 + 0.01, h, mh * 1.35, roof);
                m.cuboid([ux0 + 0.04, h + mh * 0.55, z0 + 0.06], [ux1 - 0.04, h + mh, z1 - 0.06], roof, ROOF_TAR);
                add_dormer(m, ucx, z1 - 0.02, h + 0.01, 0.10, wall, roof);
            }
            4 => {
                // Front-gabled / Dutch stepped parapet
                m.gable(ux0, z0, ux1, z1, h, 0.12, true, roof, wall);
            }
            _ => {
                // Bracketed cornice & parapet coping
                m.block([ux0 - 0.005, h - 0.025, z1 - 0.01], [ux1 + 0.005, h + 0.035, z1 + 0.042], TRIM_STONE);
            }
        }

        if style <= 2 && i % 2 == 0 {
            add_chimney(m, ucx, z0 + 0.12, h * 0.85, h + 0.15, CHIMNEY_BRICK);
        }
    }
}

// ---- 3. Apartments & Tenements (Mid-rise urban blocks, U-courts, H-plans) --

fn build_apt(m: &mut Mesh, hw: f32, hd: f32, style: u8, floors: u8, seed: u8, corner: u8) {
    let plan = seed % 5;
    let wall = masonry_wall_palette(style, (seed as usize).wrapping_mul(3));
    let trim = if style <= 1 { TRIM_STONE } else if style >= 4 { TRIM_DARK } else { TRIM_CREAM };
    let accent = accent_palette((seed / 3) as usize);
    let roof = home_roof_palette(style, (seed / 4) as usize);

    let fh = FLOOR_H;
    let fl = floors.clamp(3, 12) as usize;
    let h = fh * fl as f32;
    let bx = (hw - 0.03).max(0.32);
    let bz = (hd - 0.04).max(0.32);

    m.pad(-hw, -hd, hw, hd, 0.006, if plan == 1 { LAWN } else { WALK_CONC });

    // Use CURTAIN glazing above 6 floors to keep large mid-rise blocks lean on vertices.
    let use_curtain = fl >= 7;
    let win_col = with([0.24, 0.34, 0.44, 1.0], if use_curtain { mat::CURTAIN } else { mat::GLASS });

    let facade_box = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, y0: f32, y1: f32| {
        let nf = (((y1 - y0) / fh).round() as usize).max(1);
        if use_curtain {
            m.cuboid([x0, y0, z0], [x1, y1, z1], win_col, ROOF_TAR);
            // Masonry corner & intermediate piers + horizontal spandrels so tall
            // mid-rise blocks read as solid brick/stone apartments, not office boxes.
            let pw = ((x1 - x0) * 0.12).clamp(0.05, 0.14);
            for &(cx, sx) in &[(x0, 1.0f32), (x1, -1.0)] {
                for &(cz, sz) in &[(z0, 1.0f32), (z1, -1.0)] {
                    m.cuboid(
                        [(cx - sx * 0.015).min(cx + sx * pw), y0, (cz - sz * 0.015).min(cz + sz * pw)],
                        [(cx - sx * 0.015).max(cx + sx * pw), y1, (cz - sz * 0.015).max(cz + sz * pw)],
                        wall,
                        wall,
                    );
                }
            }
            let span_x = (x1 - x0) - 2.0 * pw;
            let nx = ((span_x / 0.30).round() as usize).clamp(0, 8);
            for i in 1..nx {
                let x = x0 + pw + span_x * (i as f32 / nx as f32);
                m.block([x - 0.028, y0, z1 - 0.01], [x + 0.028, y1, z1 + 0.016], wall);
                m.block([x - 0.028, y0, z0 - 0.016], [x + 0.028, y1, z0 + 0.01], wall);
            }
            let step = (nf / 10).max(1);
            let mut f = 0;
            while f <= nf {
                let y = y0 + f as f32 * fh;
                m.block([x0 - 0.014, y - 0.018, z0 - 0.014], [x1 + 0.014, y + 0.018, z1 + 0.014], wall);
                f += step;
            }
            // Keep flat roof dark tar above the top spandrel lip
            m.flat(x0 + 0.02, z0 + 0.02, x1 - 0.02, z1 - 0.02, y1 + 0.022, ROOF_TAR);
        } else {
            m.cuboid([x0, y0, z0], [x1, y1, z1], wall, ROOF_TAR);
            let cols = (((x1 - x0) / 0.18).round() as usize).clamp(2, 14);
            let sides = (((z1 - z0) / 0.22).round() as usize).clamp(2, 10);
            m.windows([x0, y0 + fh * 0.3, z0], [x1, y1, z1], nf, cols, sides, WIN_GLASS);
        }
        m.block([x0 - 0.025, y1 - 0.028, z0 - 0.025], [x1 + 0.025, y1 + 0.028, z1 + 0.025], trim);
    };

    match plan {
        1 if bx >= 0.42 => {
            // Iconic U-shaped courtyard apartment (green front court between twin forward wings)
            let wing_w = (bx * 0.62).max(0.24);
            let back_z = -bz + (bz * 2.0) * 0.42;
            facade_box(m, -bx, -bz, bx, back_z, 0.0, h);
            facade_box(m, -bx, back_z - 0.04, -bx + wing_w, bz, 0.0, h);
            facade_box(m, bx - wing_w, back_z - 0.04, bx, bz, 0.0, h);
            // Central courtyard walkway & recessed arched entrance
            m.pad(-0.07, back_z, 0.07, hd, 0.009, WALK_CONC);
            entry_door(m, 0.0, back_z, 0.08, 0.14, accent);
            // Courtyard shrubs flanking the walk
            for sx in [-1.0f32, 1.0] {
                let cx = sx * (bx - wing_w - 0.06).max(0.11);
                m.block([cx - 0.045, 0.0, bz - 0.12], [cx + 0.045, 0.06, bz - 0.03], SHRUB_GREEN);
            }
        }
        2 if bx >= 0.42 && bz >= 0.42 => {
            // H-plan / dumbbell urban apartment block with side light courts
            let bar_d = (bz * 0.64).max(0.22);
            let core_w = (bx * 0.56).max(0.24);
            facade_box(m, -bx, bz - bar_d, bx, bz, 0.0, h);
            facade_box(m, -bx, -bz, bx, -bz + bar_d, 0.0, h);
            facade_box(m, -core_w, -bz + bar_d - 0.04, core_w, bz - bar_d + 0.04, 0.0, h * 0.96);
            entry_door(m, 0.0, bz, 0.085, 0.14, accent);
        }
        4 if style >= 2 => {
            // Modern podium + balcony mid-rise with setback penthouse floor
            let pod_h = (fh * 1.2).min(h * 0.35);
            let main_top = if fl >= 5 { h - fh } else { h };
            m.cuboid([-bx, 0.0, -bz], [bx, pod_h, bz], trim, ROOF_TAR);
            m.block([-bx + 0.06, 0.02, bz], [bx - 0.06, pod_h - 0.03, bz + 0.012], SHOP_GLASS);
            facade_box(m, -bx * 0.96, -bz * 0.94, bx * 0.96, bz * 0.94, pod_h, main_top);
            // Cantilevered balcony strips on alternate floors
            let mut y = pod_h + fh;
            while y < main_top - 0.05 {
                m.block([-bx * 0.78, y, bz * 0.94], [bx * 0.78, y + 0.038, bz * 0.94 + 0.055], accent);
                y += fh * 2.0;
            }
            if fl >= 5 {
                facade_box(m, -bx * 0.74, -bz * 0.72, bx * 0.74, bz * 0.72, main_top, h);
            }
            entry_door(m, 0.0, bz, 0.09, 0.15, TRIM_DARK);
        }
        _ => {
            // Articulated street-wall apartment block with projecting bays or corner turret
            facade_box(m, -bx, -bz, bx, bz, 0.0, h);
            // Twin projecting front bays
            let bay_w = (bx * 0.38).clamp(0.12, 0.34);
            for sx in [-1.0f32, 1.0] {
                let cx = sx * (bx * 0.56);
                facade_box(m, cx - bay_w * 0.5, bz - 0.04, cx + bay_w * 0.5, bz + 0.05, 0.0, h);
            }
            // Corner turret / stepped bay inset cleanly inside the plot corner
            if corner != 0 {
                let sx = if corner == 1 { 1.0f32 } else { -1.0 };
                let r = (bx.min(bz) * 0.24).clamp(0.08, 0.18);
                let tx = sx * (bx - r * 0.55);
                let tz = bz - r * 0.55;
                m.cylinder(tx, tz, 0.0, h + 0.10, r, 8, wall, roof);
                m.cone(tx, tz, h + 0.10, h + 0.28, r * 1.08, 8, roof);
            }
            // Ground-floor stone base belt & framed lobby portal
            m.block([-bx - 0.015, fh * 0.95, -bz - 0.015], [bx + 0.015, fh * 1.08, bz + 0.015], trim);
            entry_door(m, 0.0, bz, 0.09, 0.145, accent);
        }
    }

    // Authentic rooftop details: wooden water tank (early/mid) or mechanical penthouse
    if style <= 2 && fl >= 4 {
        rooftop_water_tank(m, -bx * 0.45, -bz * 0.35, h);
    } else {
        let pw = (bx * 0.35).clamp(0.10, 0.36);
        let pd = (bz * 0.32).clamp(0.08, 0.30);
        m.cuboid([-pw, h, -pd], [pw, h + 0.11, pd], trim, ROOF_TAR);
    }
}

// ---- 4. Shops, Emporiums, Department Stores & Mixed-Use --------------------

fn build_shop(m: &mut Mesh, hw: f32, hd: f32, style: u8, floors: u8, seed: u8, corner: u8) {
    let plan = seed % 5;
    let crown_var = (seed / 5) % 4;
    let wall = masonry_wall_palette(style, (seed as usize).wrapping_mul(7) + 1);
    let accent = accent_palette((seed as usize).wrapping_mul(3) + 2);
    let trim = if style <= 1 {
        if (seed / 10) % 2 == 0 { TRIM_STONE } else { TRIM_CREAM }
    } else if style >= 4 {
        TRIM_DARK
    } else {
        TRIM_CREAM
    };

    let bx = (hw - 0.025).max(0.34);
    let bz = (hd - 0.03).max(0.32);
    let fl = floors.clamp(1, 8) as usize;
    let gf_h = 0.21;
    let h = gf_h + (fl - 1) as f32 * FLOOR_H;

    m.pad(-hw, -hd, hw, hd, 0.006, WALK_CONC);

    match plan {
        3 if style >= 2 && fl <= 2 => {
            // Mid-century / Modernist commercial strip pavilion with sweeping canopy & pylon
            let ph = gf_h + 0.08;
            m.cuboid([-bx, 0.0, -bz], [bx, ph, bz * 0.86], wall, ROOF_TAR);
            // Continuous display glass along front
            m.block([-bx + 0.05, 0.025, bz * 0.86], [bx - 0.05, gf_h - 0.02, bz * 0.86 + 0.012], SHOP_GLASS);
            // Dramatic cantilevered fascia canopy
            m.block([-bx - 0.02, gf_h - 0.01, bz * 0.82], [bx + 0.02, gf_h + 0.04, bz + 0.04], accent);
            // Vertical architectural fin/pylon on one corner
            let sgn = if seed % 2 == 0 { 1.0f32 } else { -1.0 };
            m.block([sgn * (bx - 0.08) - 0.04, 0.0, bz * 0.72], [sgn * (bx - 0.08) + 0.04, ph + 0.16, bz + 0.05], trim);
            entry_door(m, 0.0, bz * 0.86, 0.09, 0.15, TRIM_DARK);
        }
        2 if bx >= 0.65 || fl >= 3 => {
            // Grand Department Store / Commercial Palace with colonnade, marquee & upper setback
            let main_h = h;
            let use_curtain = fl >= 6;
            let cols = (((bx * 2.0) / 0.24).round() as usize).clamp(4, 16);
            let sides = (((bz * 2.0) / 0.26).round() as usize).clamp(3, 12);
            if use_curtain {
                let win = with([0.26, 0.36, 0.46, 1.0], mat::CURTAIN);
                m.cuboid([-bx, gf_h, -bz], [bx, main_h, bz], win, ROOF_TAR);
                m.cuboid([-bx, 0.0, -bz], [bx, gf_h, bz], trim, trim);
                // Vertical limestone piers between bays
                for i in 0..=cols.min(12) {
                    let x = -bx + (bx * 2.0) * (i as f32 / cols.min(12) as f32);
                    m.block([x - 0.022, 0.0, bz - 0.01], [x + 0.022, main_h, bz + 0.02], wall);
                }
            } else {
                m.cuboid([-bx, 0.0, -bz], [bx, main_h, bz], wall, ROOF_TAR);
                if fl > 1 {
                    m.windows([-bx, gf_h + 0.02, -bz], [bx, main_h, bz], fl - 1, cols, sides, WIN_GLASS);
                }
            }
            // Plate-glass display arcade & cantilevered marquee canopy
            m.block([-bx + 0.06, 0.025, bz], [bx - 0.06, gf_h - 0.025, bz + 0.012], SHOP_GLASS);
            m.block([-bx - 0.015, gf_h - 0.02, bz - 0.01], [bx + 0.015, gf_h + 0.032, bz + 0.095], accent);
            entry_door(m, 0.0, bz, 0.14, 0.165, TRIM_DARK);
            // Ornate upper frieze + setback rooftop pavilion
            m.block([-bx - 0.025, main_h - 0.035, -bz - 0.025], [bx + 0.025, main_h + 0.03, bz + 0.025], trim);
            m.cuboid([-bx * 0.56, main_h, -bz * 0.52], [bx * 0.56, main_h + FLOOR_H, bz * 0.44], wall, ROOF_TAR);
        }
        _ => {
            // Main-street mercantile / mixed-use block with storefront bays, awning & cornice/pediment
            m.cuboid([-bx, 0.0, -bz], [bx, h, bz], wall, ROOF_TAR);
            let cols = (((bx * 2.0) / 0.22).round() as usize).clamp(2, 14);
            let sides = (((bz * 2.0) / 0.26).round() as usize).clamp(2, 10);
            if fl > 1 {
                m.windows([-bx, gf_h + 0.01, -bz], [bx, h, bz], fl - 1, cols, sides, WIN_GLASS);
            }
            // Ground-floor storefront bays with glass windows & sloped striped awning
            let n_bays = ((bx * 2.0 / 0.48).round() as usize).clamp(1, 8);
            let bay_w = (bx * 2.0 - 0.08) / n_bays as f32;
            for i in 0..n_bays {
                let x0 = -bx + 0.04 + i as f32 * bay_w;
                let x1 = x0 + bay_w - 0.04;
                m.block([x0, 0.028, bz], [x1, gf_h - 0.03, bz + 0.012], SHOP_GLASS);
                if style <= 2 || plan == 0 {
                    let aw_col = if i % 2 == 0 { accent } else { darken(accent, 0.82) };
                    m.quad_out(
                        [x0 - 0.01, gf_h - 0.01, bz],
                        [x1 + 0.01, gf_h - 0.01, bz],
                        [x1 + 0.01, gf_h - 0.055, bz + 0.085],
                        [x0 - 0.01, gf_h - 0.055, bz + 0.085],
                        aw_col,
                        [0.5 * (x0 + x1), 0.0, bz],
                    );
                }
            }
            entry_door(m, 0.0, bz, 0.095, 0.16, WOOD_DOOR);

            // Corner turret/sign highlight inset cleanly inside the plot corner
            if corner != 0 {
                let sx = if corner == 1 { 1.0f32 } else { -1.0 };
                let r = (bx.min(bz) * 0.20).clamp(0.07, 0.15);
                let tx = sx * (bx - r * 0.55);
                let tz = bz - r * 0.55;
                m.cylinder(tx, tz, gf_h, h + 0.08, r, 8, wall, trim);
                m.cone(tx, tz, h + 0.08, h + 0.22, r * 1.08, 8, accent);
            }

            // Crown cornice + varied architectural parapet/pediment/mansard top
            m.block([-bx - 0.025, h - 0.03, -bz - 0.02], [bx + 0.025, h + 0.032, bz + 0.042], trim);
            match crown_var {
                0 if style <= 2 => {
                    let pw = (bx * 0.45).clamp(0.14, 0.44);
                    m.block([-pw, h + 0.02, bz - 0.02], [pw, h + 0.11, bz + 0.02], wall);
                    m.gable(-pw - 0.015, bz - 0.03, pw + 0.015, bz + 0.03, h + 0.11, 0.075, false, trim, trim);
                }
                1 => {
                    // Stepped commercial parapet with contrasting accent fascia band
                    m.block([-bx * 0.85, h + 0.02, bz - 0.02], [bx * 0.85, h + 0.09, bz + 0.02], wall);
                    m.block([-bx * 0.42, h + 0.09, bz - 0.02], [bx * 0.42, h + 0.15, bz + 0.02], trim);
                }
                2 if fl >= 2 => {
                    // Projecting upper-story oriel bay window + mansard cap
                    let obw = (bx * 0.42).clamp(0.14, 0.34);
                    m.cuboid([-obw, gf_h + 0.02, bz], [obw, h - 0.03, bz + 0.06], wall, trim);
                    m.windows([-obw, gf_h + 0.03, bz], [obw, h - 0.03, bz + 0.06], (fl - 1).min(3), 2, 1, WIN_GLASS);
                }
                _ => {
                    // Clean modern fascia + rooftop sign/HVAC box
                    m.block([-bx * 0.60, h + 0.02, bz - 0.02], [bx * 0.60, h + 0.07, bz + 0.02], accent);
                }
            }
        }
    }
}

// ---- 5. Industrial (Brick mills, sawtooth factories, monitor foundries, modern works) --

fn build_industrial(m: &mut Mesh, hw: f32, hd: f32, style: u8, floors: u8, seed: u8) {
    let plan = if style >= 4 {
        4
    } else if style >= 2 && seed % 3 == 0 {
        3
    } else {
        seed % 4
    };
    let brick = masonry_wall_palette(style.min(1), (seed as usize).wrapping_mul(3));
    let conc = [
        with([0.62, 0.62, 0.60, 1.0], mat::CONCRETE),
        with([0.70, 0.68, 0.63, 1.0], mat::CONCRETE),
        with([0.54, 0.56, 0.58, 1.0], mat::CONCRETE),
    ][(seed / 4) as usize % 3];
    let steel = [
        with([0.48, 0.50, 0.54, 1.0], mat::METAL),
        with([0.56, 0.54, 0.50, 1.0], mat::METAL),
        with([0.42, 0.46, 0.48, 1.0], mat::METAL),
    ][(seed / 3) as usize % 3];
    let accent = accent_palette((seed / 2) as usize);
    let slate = home_roof_palette(style, (seed / 4) as usize);
    let sgn = if ((seed / 8) & 1) == 1 { -1.0f32 } else { 1.0 };

    let bx = (hw - 0.03).max(0.34);
    let bz = (hd - 0.03).max(0.34);
    let fl = floors.clamp(1, 6) as usize;
    let h = 0.16 + fl as f32 * 0.15;

    m.pad(-hw, -hd, hw, hd, 0.006, with([0.42, 0.42, 0.41, 1.0], mat::ASPHALT));

    match plan {
        1 => {
            // Multi-bay Sawtooth Daylight Factory + brick/concrete office front + smokestack
            let front_z0 = bz * 0.25;
            let office_h = (h * 0.92).max(0.30);
            let wall = if style <= 1 { brick } else { conc };
            m.cuboid([-bx, 0.0, front_z0], [bx, office_h, bz], wall, ROOF_TAR);
            let cols = (((bx * 2.0) / 0.22).round() as usize).clamp(3, 14);
            m.windows([-bx, 0.06, front_z0], [bx, office_h, bz], fl.min(3), cols, 1, SHOP_GLASS);
            m.block([-bx - 0.015, office_h - 0.03, front_z0 - 0.01], [bx + 0.015, office_h + 0.01, bz + 0.015], accent);
            entry_door(m, 0.0, bz, 0.12, 0.14, TRIM_DARK);

            // Sawtooth shed behind spanning full width
            let shed_h = (office_h * 0.72).max(0.22);
            m.cuboid([-bx + 0.02, 0.0, -bz], [bx - 0.02, shed_h, front_z0], steel, steel);
            let n_teeth = (((bx * 2.0) / 0.34).round() as usize).clamp(3, 12);
            let tooth_w = (bx * 2.0 - 0.04) / n_teeth as f32;
            for k in 0..n_teeth {
                let a = -bx + 0.02 + k as f32 * tooth_w;
                let b = a + tooth_w;
                let peak = shed_h + 0.11;
                m.quad_out([a, shed_h, -bz], [a, shed_h, front_z0], [b, peak, front_z0], [b, peak, -bz], slate, [0.5 * (a + b), 0.0, 0.0]);
                m.quad_out([b, shed_h, front_z0], [b, shed_h, -bz], [b, peak, -bz], [b, peak, front_z0], SHOP_GLASS, [a, shed_h, 0.0]);
            }
            let stack_h = h + 0.45;
            m.cylinder(bx * 0.62, -bz * 0.65, 0.0, stack_h, 0.055, 8, darken(wall, 0.88), TRIM_DARK);
            m.smoke_at([bx * 0.62, stack_h, -bz * 0.65]);
        }
        2 => {
            // Monitor-Roof Heavy Foundry / Works (high clerestory nave + side aisles + twin stacks)
            let aisle_h = (h * 0.62).max(0.24);
            let nave_h = (h * 0.96).max(0.38);
            let nave_hw = bx * 0.54;
            let wall = if style <= 1 { brick } else { steel };
            m.cuboid([-bx, 0.0, -bz], [bx, aisle_h, bz], wall, slate);
            m.cuboid([-nave_hw, aisle_h - 0.02, -bz * 0.94], [nave_hw, nave_h, bz * 0.94], wall, slate);
            // Continuous clerestory glass bands along nave sides
            m.block([nave_hw, aisle_h + 0.03, -bz * 0.88], [nave_hw + 0.012, nave_h - 0.04, bz * 0.88], SHOP_GLASS);
            m.block([-nave_hw - 0.012, aisle_h + 0.03, -bz * 0.88], [-nave_hw, nave_h - 0.04, bz * 0.88], SHOP_GLASS);
            m.gable(-nave_hw - 0.02, -bz * 0.95, nave_hw + 0.02, bz * 0.95, nave_h, 0.12, true, slate, wall);
            // Wide freight doors on front
            for dx in [-bx * 0.55, 0.0, bx * 0.55] {
                entry_door(m, dx, bz, 0.14, 0.15, TRIM_DARK);
            }
            let stack_h = nave_h + 0.42;
            for sx in [-1.0f32, 1.0] {
                let x = sx * bx * 0.72;
                m.cylinder(x, -bz * 0.65, 0.0, stack_h, 0.048, 8, TRIM_DARK, TRIM_DARK);
                m.smoke_at([x, stack_h, -bz * 0.65]);
            }
        }
        3 => {
            // Mid-century concrete daylight factory with horizontal ribbon glazing & water tower
            m.cuboid([-bx, 0.0, -bz], [bx, h, bz], conc, ROOF_TAR);
            let mut f = 0;
            while f < fl.min(4) {
                let y = 0.05 + f as f32 * 0.16;
                m.block([-bx - 0.008, y, -bz - 0.008], [bx + 0.008, y + 0.085, bz + 0.008], SHOP_GLASS);
                f += 1;
            }
            m.block([-bx - 0.018, h - 0.045, -bz - 0.018], [bx + 0.018, h - 0.004, bz + 0.018], accent);
            m.flat(-bx + 0.02, -bz + 0.02, bx - 0.02, bz - 0.02, h + 0.002, ROOF_TAR);
            entry_door(m, 0.0, bz, 0.14, 0.15, TRIM_DARK);
            rooftop_water_tank(m, -bx * 0.45, -bz * 0.35, h);
        }
        4 => {
            // Modern high-bay warehouse / tech-industrial facility with corner glass office
            let wh = (h * 0.76).clamp(0.28, 0.52);
            let panel = if seed % 2 == 0 { conc } else { with([0.74, 0.76, 0.78, 1.0], mat::METAL) };
            m.cuboid([-bx, 0.0, -bz], [bx, wh, bz * 0.88], panel, ROOF_TAR);
            // Bold corporate accent stripe around fascia
            m.block([-bx - 0.012, wh - 0.055, -bz - 0.012], [bx + 0.012, wh - 0.015, bz * 0.88 + 0.012], accent);
            // Glass office wing projecting at front-left corner
            let ow = (bx * 0.52).clamp(0.18, 0.52);
            m.cuboid([-bx, 0.0, bz * 0.45], [-bx + ow, wh + 0.06, bz], with([0.28, 0.42, 0.56, 1.0], mat::CURTAIN), ROOF_TAR);
            m.block([-bx - 0.015, wh + 0.04, bz * 0.44], [-bx + ow + 0.015, wh + 0.08, bz + 0.015], TRIM_DARK);
            // Loading bay doors across the remaining front
            let dock_x0 = -bx + ow + 0.08;
            let span = (bx - 0.06) - dock_x0;
            let n_docks = ((span / 0.24).round() as usize).clamp(1, 8);
            for i in 0..n_docks {
                let dx = dock_x0 + span * ((i as f32 + 0.5) / n_docks as f32);
                m.block([dx - 0.065, 0.0, bz * 0.88], [dx + 0.065, 0.135, bz * 0.88 + 0.015], TRIM_DARK);
            }
            // Rooftop HVAC boxes
            for sx in [-0.35f32, 0.25] {
                m.cuboid([sx * bx - 0.08, wh, -bz * 0.25 - 0.06], [sx * bx + 0.08, wh + 0.06, -bz * 0.25 + 0.06], steel, steel);
            }
        }
        _ => {
            // Classic multi-story brick textile mill with stair tower, cupola & tall brick stack
            m.cuboid([-bx, 0.0, -bz], [bx, h, bz * 0.90], brick, brick);
            let cols = (((bx * 2.0) / 0.17).round() as usize).clamp(3, 16);
            let sides = (((bz * 1.8) / 0.22).round() as usize).clamp(2, 10);
            m.windows([-bx, 0.03, -bz], [bx, h, bz * 0.90], fl.min(5), cols, sides, WIN_GLASS);
            m.gable(-bx - 0.02, -bz - 0.02, bx + 0.02, bz * 0.90 + 0.02, h, 0.11, false, slate, brick);
            // Projecting stair & bell tower on front (mirrored by seed)
            let tx = -sgn * bx * 0.28;
            let tw = (bx * 0.20).clamp(0.09, 0.18);
            m.cuboid([tx - tw, 0.0, bz * 0.72], [tx + tw, h + 0.22, bz], brick, brick);
            m.hip(tx - tw - 0.015, bz * 0.70, tx + tw + 0.015, bz + 0.015, h + 0.22, 0.11, slate);
            entry_door(m, tx, bz, 0.085, 0.14, WOOD_DOOR);
            if seed % 3 == 0 {
                rooftop_water_tank(m, sgn * bx * 0.22, -bz * 0.25, h + 0.08);
            }
            // Tall tapered brick smokestack
            let stack_h = h + 0.44 + (seed % 3) as f32 * 0.08;
            m.cylinder(sgn * bx * 0.55, -bz * 0.60, 0.0, stack_h, 0.055, 8, darken(brick, 0.88), TRIM_DARK);
            m.cylinder(sgn * bx * 0.55, -bz * 0.60, stack_h - 0.07, stack_h, 0.066, 8, darken(brick, 0.68), TRIM_DARK);
            m.smoke_at([sgn * bx * 0.55, stack_h, -bz * 0.60]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_proc_classes_build_cleanly_across_footprints_and_eras() {
        let classes = [ProcClass::Home, ProcClass::Row, ProcClass::Apt, ProcClass::Shop, ProcClass::Industrial];
        for class in classes {
            for style in 0..=5u8 {
                for seed in [0u8, 1, 7, 13, 22, 39, 55] {
                    for (w_q, d_q, floors) in [(4, 4, 2), (4, 6, 2), (8, 4, 4), (12, 8, 6)] {
                        let spec = ProcSpec {
                            class,
                            style,
                            w_q,
                            d_q,
                            floors,
                            seed,
                            corner: seed % 3,
                            clear_drive: class == ProcClass::Home && w_q == 4 && seed % 2 == 0,
                        };
                        let mesh = spec.build();
                        assert!(!mesh.indices.is_empty(), "empty mesh for {spec:?}");
                        assert!(
                            mesh.positions.iter().all(|p| p[0].is_finite() && p[1].is_finite() && p[2].is_finite()),
                            "non-finite vertex in {spec:?}"
                        );
                        let (lo, hi) = mesh.bounds();
                        let hw = spec.width() * 0.5 + 0.18;
                        let hd = spec.depth() * 0.5 + 0.22;
                        assert!(lo[0] >= -hw && hi[0] <= hw, "X overflow for {spec:?}: [{}, {}] vs +/-{hw}", lo[0], hi[0]);
                        assert!(lo[2] >= -hd && hi[2] <= hd, "Z overflow for {spec:?}: [{}, {}] vs +/-{hd}", lo[2], hi[2]);
                        assert!(hi[1] > 0.12, "flat/missing height for {spec:?}: {}", hi[1]);
                    }
                }
            }
        }
    }

    #[test]
    fn combinatorial_seeds_produce_high_visual_variety() {
        use std::collections::HashSet;
        for class in [ProcClass::Home, ProcClass::Row, ProcClass::Apt, ProcClass::Shop, ProcClass::Industrial] {
            let mut sigs = HashSet::new();
            for seed in 0..64u8 {
                let spec = ProcSpec {
                    class,
                    style: 1,
                    w_q: 4,
                    d_q: 4,
                    floors: 3,
                    seed,
                    corner: 0,
                    clear_drive: false,
                };
                let mesh = spec.build();
                let (lo, hi) = mesh.bounds();
                // Hash full non-window palette + geometry signature across the building
                let col_h: u64 = mesh
                    .colors
                    .iter()
                    .filter(|c| !matches!(code_of(**c), mat::GLASS | mat::GRASS | mat::PAVING))
                    .fold(0xcbf2_9ce4_8422_2325u64, |acc, c| {
                        let k = ((c[0] * 64.0) as u64)
                            | (((c[1] * 64.0) as u64) << 8)
                            | (((c[2] * 64.0) as u64) << 16)
                            | ((code_of(*c) as u64) << 24);
                        (acc ^ k).wrapping_mul(0x100_0000_01b3)
                    });
                sigs.insert((
                    mesh.vertex_count() / 4,
                    (hi[1] * 40.0) as i32,
                    ((hi[0] - lo[0]) * 40.0) as i32,
                    col_h,
                ));
            }
            assert!(
                sigs.len() >= 32,
                "expected 5x+ variety (>=32 distinct looks out of 64 seeds) for {class:?}, got {}",
                sigs.len()
            );
        }
    }
}
