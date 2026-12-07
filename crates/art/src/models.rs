//! Procedural low-poly models. Each fits one tile ([-0.5, 0.5] in X and Z),
//! sits on y = 0 and faces +Z (its front, door or platform side).

use crate::mesh::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Model {
    /// Buildings: (variant, level 1..=3) or (level).
    Rowhouse(u8, u8),
    Tenement(u8, u8),
    Detached(u8, u8),
    Apartment(u8, u8),
    Mill(u8),
    Factory(u8),
    Shop(u8, u8),
    Store(u8, u8),
    Depot,
    Police,
    FireStation,
    School,
    College,
    Port,
    /// A burned-out shell: 0 small house or shop, 1 tall block, 2 mill.
    Ruin(u8),
    FireEngine,
    /// Horse-drawn steam pumper (rail era).
    FireWagon,
    /// Coastal steamer, bow toward +Z.
    Ship,
    Park,
    Hospital,
    SteelWorks,
    RailYard,
    Fairground,
    Asylum,
    Tree(u8),
    Car(u8),
    Truck,
    Wagon,
    Streetcar,
    Locomotive,
    Boxcar(u8),
    Flame,
    Smoke,
    ParkedCar(u8),
}

/// Number of colour/shape variants for models that take one.
pub const VARIANTS: u8 = 4;

impl Model {
    pub fn all() -> Vec<Model> {
        let mut v = vec![
            Model::Depot,
            Model::Police,
            Model::FireStation,
            Model::School,
            Model::College,
            Model::Port,
            Model::Park,
            Model::Hospital,
            Model::SteelWorks,
            Model::RailYard,
            Model::Fairground,
            Model::Asylum,
            Model::Truck,
            Model::Wagon,
            Model::Streetcar,
            Model::Locomotive,
            Model::Flame,
            Model::Smoke,
            Model::Ruin(0),
            Model::Ruin(1),
            Model::Ruin(2),
            Model::FireEngine,
            Model::FireWagon,
            Model::Ship,
        ];
        for l in 1..=3 {
            v.extend([Model::Mill(l), Model::Factory(l)]);
            for k in 0..VARIANTS {
                v.extend([
                    Model::Rowhouse(k, l),
                    Model::Tenement(k, l),
                    Model::Detached(k, l),
                    Model::Apartment(k, l),
                    Model::Shop(k, l),
                    Model::Store(k, l),
                ]);
            }
        }
        for k in VARIANTS..TREE_VARIANTS {
            v.push(Model::Tree(k));
        }
        for k in 0..VARIANTS {
            v.extend([
                Model::Tree(k),
                Model::Car(k),
                Model::Boxcar(k),
                Model::ParkedCar(k),
            ]);
        }
        v
    }

    /// Stable small integer id (for engines that index meshes).
    pub fn id(self) -> usize {
        Model::all().iter().position(|m| *m == self).unwrap()
    }

    pub fn build(self) -> Mesh {
        let mut m = Mesh::new();
        match self {
            Model::Rowhouse(v, l) => rowhouse(&mut m, v, l),
            Model::Tenement(v, l) => tenement(&mut m, v, l),
            Model::Detached(v, l) => detached(&mut m, v, l),
            Model::Apartment(v, l) => apartment(&mut m, v, l),
            Model::Mill(l) => mill(&mut m, l),
            Model::Factory(l) => factory(&mut m, l),
            Model::Shop(v, l) => shop(&mut m, v, l),
            Model::Store(v, l) => store(&mut m, v, l),
            Model::Depot => depot(&mut m),
            Model::Police => police(&mut m),
            Model::FireStation => fire_station(&mut m),
            Model::School => school(&mut m),
            Model::College => college(&mut m),
            Model::Port => port(&mut m),
            Model::Park => park(&mut m),
            Model::Hospital => hospital(&mut m),
            Model::SteelWorks => steel_works(&mut m),
            Model::RailYard => rail_yard(&mut m),
            Model::Fairground => fairground(&mut m),
            Model::Asylum => asylum(&mut m),
            Model::Tree(v) => tree(&mut m, v, 0.0, 0.0, 1.0),
            Model::Car(v) | Model::ParkedCar(v) => car(&mut m, v),
            Model::Truck => truck(&mut m),
            Model::Wagon => wagon(&mut m),
            Model::Streetcar => streetcar(&mut m),
            Model::Locomotive => locomotive(&mut m),
            Model::Boxcar(v) => boxcar(&mut m, v),
            Model::Flame => flame(&mut m),
            Model::Ruin(k) => ruin(&mut m, k),
            Model::FireEngine => fire_engine(&mut m),
            Model::FireWagon => fire_wagon(&mut m),
            Model::Ship => ship(&mut m),
            Model::Smoke => {
                let c = rgb(0.9, 0.9, 0.9);
                m.sphere([0.0, 0.0, 0.0], [0.08, 0.07, 0.08], c, 7, 4);
                m.sphere([0.05, 0.02, 0.03], [0.055, 0.05, 0.055], c, 6, 3);
                m.sphere([-0.04, 0.025, -0.03], [0.05, 0.045, 0.05], c, 6, 3);
            }
        }
        m
    }
}

// ---------------------------------------------------------------- palette

const BRICKS: [Rgba; 4] = [
    [0.62, 0.27, 0.20, 1.0],
    [0.54, 0.23, 0.18, 1.0],
    [0.70, 0.38, 0.27, 1.0],
    [0.48, 0.28, 0.23, 1.0],
];
const CLAPBOARD: [Rgba; 4] = [
    [0.93, 0.88, 0.72, 1.0],
    [0.70, 0.80, 0.86, 1.0],
    [0.76, 0.85, 0.70, 1.0],
    [0.94, 0.93, 0.90, 1.0],
];
const HOUSE_ROOFS: [Rgba; 4] = [
    [0.55, 0.25, 0.18, 1.0],
    [0.30, 0.40, 0.33, 1.0],
    [0.38, 0.38, 0.41, 1.0],
    [0.45, 0.30, 0.22, 1.0],
];
const AWNINGS: [Rgba; 4] = [
    [0.75, 0.18, 0.15, 1.0],
    [0.20, 0.45, 0.30, 1.0],
    [0.20, 0.35, 0.65, 1.0],
    [0.85, 0.65, 0.20, 1.0],
];
const CAR_PAINT: [Rgba; 4] = [
    [0.08, 0.08, 0.09, 1.0],
    [0.15, 0.25, 0.18, 1.0],
    [0.38, 0.10, 0.10, 1.0],
    [0.15, 0.18, 0.32, 1.0],
];

const SLATE: Rgba = [0.24, 0.26, 0.30, 1.0];
const WINDOW: Rgba = [0.14, 0.17, 0.22, 1.0];
const GLASS: Rgba = [0.52, 0.64, 0.72, 1.0];
const TRIM: Rgba = [0.88, 0.86, 0.80, 1.0];
const TAR: Rgba = [0.22, 0.21, 0.21, 1.0];
const STONE: Rgba = [0.70, 0.67, 0.60, 1.0];
const CONCRETE: Rgba = [0.75, 0.73, 0.68, 1.0];
const WOOD: Rgba = [0.50, 0.36, 0.24, 1.0];
const DARK_WOOD: Rgba = [0.32, 0.22, 0.15, 1.0];
const IRON: Rgba = [0.12, 0.12, 0.13, 1.0];
const WHEEL: Rgba = [0.07, 0.07, 0.07, 1.0];

fn v(x: f32, y: f32, z: f32) -> V3 {
    [x, y, z]
}

/// A door on the front (+Z) face of a wall at z.
fn door(m: &mut Mesh, cx: f32, z: f32, w: f32, h: f32, color: Rgba) {
    let e = 0.007;
    m.quad_out(v(cx - w / 2.0, 0.0, z + e), v(cx + w / 2.0, 0.0, z + e), v(cx + w / 2.0, h, z + e), v(cx - w / 2.0, h, z + e), color, v(cx, h / 2.0, z - 1.0));
}

fn flagpole(m: &mut Mesh, x: f32, z: f32, h: f32, flag: Rgba) {
    m.block(v(x - 0.006, 0.0, z - 0.006), v(x + 0.006, h, z + 0.006), TRIM);
    m.block(v(x + 0.006, h - 0.08, z - 0.003), v(x + 0.1, h - 0.02, z + 0.003), flag);
}

// ---------------------------------------------------------------- housing
//
// Style rules. Rail era: brick, slate, cream trim, dark-green woodwork; level
// 1 is plain, level 2 adds a storey and a cornice, level 3 is Italianate with
// bays, bracketed cornices and iron. Motor age: stucco and clapboard, tile and
// shingle roofs, deco parapets, teal and red accents; levels add size, a
// garage, setbacks and signage.

const RAIL_GREEN: Rgba = [0.16, 0.30, 0.22, 1.0];
const MOTOR_TEAL: Rgba = [0.12, 0.45, 0.46, 1.0];
const TERRACOTTA: Rgba = [0.70, 0.36, 0.24, 1.0];
const STUCCO: [Rgba; 4] = [
    [0.92, 0.86, 0.72, 1.0],
    [0.86, 0.80, 0.70, 1.0],
    [0.90, 0.78, 0.66, 1.0],
    [0.80, 0.82, 0.76, 1.0],
];

/// Bracketed Italianate cornice along the front edge of a flat roof.
fn bracket_cornice(m: &mut Mesh, x0: f32, x1: f32, z1: f32, h: f32, color: Rgba) {
    m.cuboid(v(x0 - 0.025, h, z1 - 0.06), v(x1 + 0.025, h + 0.035, z1 + 0.04), color, TAR);
    let n = ((x1 - x0) / 0.07) as usize;
    for k in 0..=n {
        let x = x0 + (x1 - x0) * k as f32 / n.max(1) as f32;
        m.block(v(x - 0.008, h - 0.035, z1), v(x + 0.008, h, z1 + 0.03), color);
    }
}

/// A projecting bay window on the front face.
fn bay(m: &mut Mesh, cx: f32, z1: f32, y0: f32, y1: f32, wall: Rgba) {
    m.cuboid(v(cx - 0.06, y0, z1), v(cx + 0.06, y1, z1 + 0.05), wall, TRIM);
    let e = 0.004;
    for f in 0..((y1 - y0) / 0.12).round().max(1.0) as usize {
        let ya = y0 + 0.12 * f as f32 + 0.03;
        m.quad_out(v(cx - 0.045, ya, z1 + 0.05 + e), v(cx + 0.045, ya, z1 + 0.05 + e), v(cx + 0.045, ya + 0.07, z1 + 0.05 + e), v(cx - 0.045, ya + 0.07, z1 + 0.05 + e), WINDOW, v(cx, ya, z1));
    }
}

fn rowhouse(m: &mut Mesh, var: u8, lvl: u8) {
    // Three narrow houses sharing party walls along the street.
    let n = 3;
    let w = 0.84 / n as f32;
    let floors = lvl as usize + 1;
    for i in 0..n {
        let k = (var as usize + i) % 4;
        let brick = if lvl == 3 { mix(BRICKS[k], rgb(0.42, 0.30, 0.24), 0.5) } else { BRICKS[k] };
        let x0 = -0.42 + w * i as f32;
        let x1 = x0 + w;
        let h = 0.15 * floors as f32 + 0.03 * ((i + var as usize) % 2) as f32 * (lvl < 3) as u8 as f32;
        let (z0, z1) = (-0.28, 0.24);
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 2, 0, WINDOW);
        door(m, x0 + w * 0.3, z1, 0.06, 0.13, if lvl == 1 { DARK_WOOD } else { RAIL_GREEN });
        match lvl {
            1 => {
                m.gable(x0 - 0.005, z0 - 0.03, x1 + 0.005, z1 + 0.03, h, 0.12, false, darken(WOOD, 0.8), brick);
                m.block(v(x0 + w * 0.2, 0.0, z1), v(x0 + w * 0.4, 0.02, z1 + 0.05), WOOD);
            }
            2 => {
                m.gable(x0 - 0.005, z0 - 0.03, x1 + 0.005, z1 + 0.03, h, 0.13, false, SLATE, brick);
                m.block(v(x0 + w * 0.18, 0.0, z1), v(x0 + w * 0.42, 0.03, z1 + 0.06), STONE);
                m.block(v(x0, h - 0.02, z1), v(x1, h, z1 + 0.012), TRIM);
                m.block(v(x1 - 0.035, h + 0.04, -0.06), v(x1 - 0.005, h + 0.2, 0.0), darken(brick, 0.85));
            }
            _ => {
                // Brownstone: flat roof, bracketed cornice, bay, iron stoop rail.
                m.block(v(x0, h, z0), v(x1, h + 0.005, z1), TAR);
                bracket_cornice(m, x0, x1, z1, h, TRIM);
                bay(m, x0 + w * 0.68, z1, 0.04, h - 0.06, brick);
                m.block(v(x0 + w * 0.15, 0.0, z1), v(x0 + w * 0.45, 0.06, z1 + 0.09), STONE);
                m.block(v(x0 + w * 0.14, 0.06, z1 + 0.08), v(x0 + w * 0.46, 0.1, z1 + 0.09), IRON);
                m.block(v(x1 - 0.035, h, -0.2), v(x1 - 0.005, h + 0.1, -0.14), darken(brick, 0.85));
            }
        }
    }
    if lvl == 1 {
        // Wooden fence and a privy shed out back.
        m.block(v(-0.42, 0.0, -0.46), v(0.42, 0.06, -0.45), WOOD);
        m.cuboid(v(0.2, 0.0, -0.42), v(0.28, 0.1, -0.34), WOOD, DARK_WOOD);
    }
}

fn tenement(m: &mut Mesh, var: u8, lvl: u8) {
    let brick = darken(BRICKS[var as usize % 4], 0.92);
    let floors = 2 + lvl as usize + (var as usize % 2);
    let h = 0.18 * floors as f32;
    let (x0, z0, x1, z1) = (-0.44, -0.40, 0.44, 0.38);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 4, 3, WINDOW);
    m.block(v(x0 - 0.01, 0.0, z1 - 0.005), v(x1 + 0.01, 0.06, z1 + 0.012), STONE);
    if lvl >= 3 {
        bracket_cornice(m, x0, x1, z1, h, TRIM);
        // Shopfronts on the ground floor
        let e = 0.014;
        for cx in [-0.27, 0.27] {
            m.quad_out(v(cx - 0.12, 0.04, z1 + e), v(cx + 0.12, 0.04, z1 + e), v(cx + 0.12, 0.15, z1 + e), v(cx - 0.12, 0.15, z1 + e), GLASS, v(cx, 0.1, 0.0));
            m.quad_out(v(cx - 0.13, 0.17, z1), v(cx + 0.13, 0.17, z1), v(cx + 0.13, 0.13, z1 + 0.09), v(cx - 0.13, 0.13, z1 + 0.09), AWNINGS[(var as usize) % 4], v(cx, 0.0, z1));
        }
    } else {
        m.cuboid(v(x0 - 0.03, h, z0 - 0.03), v(x1 + 0.03, h + 0.04, z1 + 0.03), if lvl == 1 { darken(brick, 0.8) } else { TRIM }, TAR);
    }
    door(m, 0.0, z1 + 0.012, 0.1, 0.16, if lvl == 1 { DARK_WOOD } else { RAIL_GREEN });
    if lvl >= 2 {
        for f in 1..floors {
            let y = 0.18 * f as f32;
            m.block(v(0.12, y, z1 + 0.01), v(0.38, y + 0.012, z1 + 0.07), IRON);
            m.block(v(0.12, y + 0.012, z1 + 0.065), v(0.38, y + 0.06, z1 + 0.07), IRON);
        }
        m.block(v(0.33, 0.18, z1 + 0.02), v(0.345, h, z1 + 0.035), IRON);
    }
    for x in [-0.35, -0.05, 0.25] {
        m.block(v(x, h, -0.3), v(x + 0.06, h + 0.12, -0.24), darken(brick, 0.8));
    }
    if var % 2 == 0 || lvl == 3 {
        for (lx, lz) in [(-0.27, 0.0), (-0.15, 0.0), (-0.27, 0.12), (-0.15, 0.12)] {
            m.block(v(lx - 0.008, h, lz - 0.008), v(lx + 0.008, h + 0.1, lz + 0.008), DARK_WOOD);
        }
        m.cylinder(-0.21, 0.06, h + 0.1, h + 0.22, 0.08, 8, WOOD, WOOD);
        m.cone(-0.21, 0.06, h + 0.22, h + 0.29, 0.085, 8, DARK_WOOD);
    }
    if lvl == 1 {
        // Laundry lines between the chimneys.
        m.block(v(-0.4, h + 0.08, 0.2), v(0.4, h + 0.085, 0.205), TRIM);
        for k in 0..6 {
            let x = -0.35 + 0.12 * k as f32;
            m.block(v(x, h + 0.03, 0.2), v(x + 0.06, h + 0.08, 0.203), CLAPBOARD[k % 4]);
        }
    }
}

fn detached(m: &mut Mesh, var: u8, lvl: u8) {
    let wall = CLAPBOARD[var as usize % 4];
    let roof = HOUSE_ROOFS[(var as usize + 1) % 4];
    let (x0, z0, x1, z1) = if lvl == 1 { (-0.22, -0.14, 0.1, 0.12) } else { (-0.26, -0.18, 0.12, 0.14) };
    let h = if lvl == 3 { 0.36 } else { 0.2 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), if lvl == 3 { 2 } else { 1 }, 3, 2, WINDOW);
    if var % 2 == 0 || lvl == 3 {
        m.hip(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, h, 0.13, roof);
    } else {
        m.gable(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, h, 0.15, false, roof, wall);
    }
    // Porch
    m.block(v(-0.2, 0.0, z1), v(0.04, 0.025, z1 + 0.1), WOOD);
    for x in [-0.19, 0.025] {
        m.block(v(x, 0.025, z1 + 0.085), v(x + if lvl == 3 { 0.022 } else { 0.012 }, 0.15, z1 + 0.097), TRIM);
    }
    m.block(v(-0.21, 0.15, z1), v(0.05, 0.165, z1 + 0.11), roof);
    door(m, -0.08, z1, 0.05, 0.13, MOTOR_TEAL);
    let drive = rgb(0.62, 0.60, 0.56);
    if lvl == 1 {
        // Gravel drive, no garage yet: the car sits outside.
        m.block(v(0.2, 0.0, -0.1), v(0.38, 0.006, 0.5), rgb(0.66, 0.62, 0.54));
    } else {
        let garage = mix(wall, TRIM, 0.3);
        m.cuboid(v(0.2, 0.0, -0.08), v(0.42, 0.14, 0.2), garage, garage);
        m.gable(0.19, -0.1, 0.43, 0.22, 0.14, 0.07, true, roof, garage);
        door(m, 0.31, 0.2, 0.16, 0.11, mix(garage, DARK_WOOD, 0.5));
        m.block(v(0.22, 0.0, 0.2), v(0.4, 0.008, 0.5), drive);
    }
    if lvl == 3 {
        // Clipped hedge along the front and a chimney.
        m.cuboid(v(-0.46, 0.0, 0.4), v(0.16, 0.06, 0.45), rgb(0.22, 0.42, 0.2), rgb(0.26, 0.48, 0.22));
        m.block(v(x0 + 0.03, h, -0.05), v(x0 + 0.08, h + 0.2, 0.0), BRICKS[1]);
    }
    tree(m, var.wrapping_add(1), -0.36, -0.36, 0.8);
}

fn apartment(m: &mut Mesh, var: u8, lvl: u8) {
    // 1920s apartment block: stucco, deco pilasters, a garage under it.
    let wall = STUCCO[var as usize % 4];
    let accent = if var % 2 == 0 { MOTOR_TEAL } else { TERRACOTTA };
    let floors = 2 + lvl as usize;
    let h = 0.17 * floors as f32;
    let (x0, z0, x1, z1) = (-0.42, -0.38, 0.42, 0.34);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, rgb(0.5, 0.5, 0.48));
    m.windows(v(x0, 0.17, z0), v(x1, h, z1), floors - 1, 5, 4, WINDOW);
    for x in [-0.3, -0.1, 0.1, 0.3] {
        m.block(v(x - 0.012, 0.17, z1), v(x + 0.012, h + 0.04, z1 + 0.012), accent);
    }
    // Stepped parapet over the entrance
    m.block(v(-0.16, h, z1 - 0.04), v(0.16, h + 0.08, z1 + 0.01), wall);
    m.block(v(-0.07, h + 0.08, z1 - 0.04), v(0.07, h + 0.14, z1 + 0.01), wall);
    m.block(v(-0.16, 0.17, z1), v(0.16, 0.19, z1 + 0.1), accent); // canopy
    door(m, 0.0, z1, 0.1, 0.15, rgb(0.25, 0.25, 0.27));
    for x in [-0.3, 0.26] {
        door(m, x, z1, 0.12, 0.12, rgb(0.42, 0.42, 0.44)); // garages
    }
    if lvl >= 3 {
        // Setback penthouse tier
        m.cuboid(v(-0.26, h, -0.26), v(0.26, h + 0.16, 0.16), wall, rgb(0.5, 0.5, 0.48));
        m.windows(v(-0.26, h, -0.26), v(0.26, h + 0.16, 0.16), 1, 3, 2, WINDOW);
        m.block(v(-0.27, h + 0.16, 0.15), v(0.27, h + 0.18, 0.18), accent);
    }
}

// ---------------------------------------------------------------- industry

fn mill(m: &mut Mesh, lvl: u8) {
    let brick = BRICKS[0];
    let (x0, z0, x1, z1) = match lvl {
        1 => (-0.40, -0.36, 0.24, 0.24),
        _ => (-0.46, -0.42, 0.38, 0.30),
    };
    let floors = lvl.max(1) as usize;
    let h = 0.2 + 0.16 * floors as f32 - if lvl == 1 { 0.06 } else { 0.0 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors + 1, 7, 5, WINDOW);
    // Sawtooth roof: teeth run along X, glazing faces north (-Z)
    let teeth = 4;
    let tz = (z1 - z0) / teeth as f32;
    for t in 0..teeth {
        let za = z0 + tz * t as f32;
        let zb = za + tz;
        let top = h + 0.12;
        let inside = v(0.5 * (x0 + x1), h + 0.04, 0.5 * (za + zb));
        m.quad_out(v(x0, h, zb), v(x1, h, zb), v(x1, top, za), v(x0, top, za), SLATE, inside);
        m.quad_out(v(x0, h, za), v(x1, h, za), v(x1, top, za), v(x0, top, za), GLASS, inside);
        m.tri_out(v(x0, h, za), v(x0, h, zb), v(x0, top, za), brick, inside);
        m.tri_out(v(x1, h, za), v(x1, h, zb), v(x1, top, za), brick, inside);
    }
    let stack = if lvl == 1 { 0.85 } else { 1.2 };
    m.cylinder(0.32, -0.34, 0.0, stack, 0.055, 10, darken(brick, 0.9), IRON);
    m.cylinder(0.32, -0.34, stack - 0.08, stack, 0.068, 10, darken(brick, 0.7), IRON);
    if lvl >= 3 {
        m.cylinder(-0.38, -0.36, 0.0, 1.1, 0.05, 10, darken(brick, 0.85), IRON);
        m.cylinder(-0.38, -0.36, 1.02, 1.1, 0.062, 10, darken(brick, 0.7), IRON);
        // Stair tower with a pyramid cap: the mill's name on it
        m.cuboid(v(-0.12, 0.0, z1 - 0.1), v(0.04, h + 0.2, z1 + 0.02), brick, brick);
        m.hip(-0.13, z1 - 0.11, 0.05, z1 + 0.03, h + 0.2, 0.1, SLATE);
        m.block(v(-0.1, h + 0.05, z1 + 0.02), v(0.02, h + 0.12, z1 + 0.03), RAIL_GREEN);
    }
    m.block(v(-0.3, 0.0, z1), v(0.1, 0.05, z1 + 0.12), STONE);
    door(m, -0.1, z1, 0.16, 0.2, DARK_WOOD);
    m.block(v(0.12, 0.0, z1 + 0.02), v(0.22, 0.08, z1 + 0.12), WOOD);
}

/// Stack top height for smoke, by level (mill, then factory).
pub fn stack_top(mill: bool, level: u8) -> (V3, f32) {
    if mill {
        ([0.32, 0.0, -0.34], if level == 1 { 0.87 } else { 1.22 })
    } else {
        let h = factory_height(level);
        ([-0.35, 0.0, -0.33], h + 0.38)
    }
}

fn factory_height(lvl: u8) -> f32 {
    [0.3, 0.44, 0.58][(lvl.clamp(1, 3) - 1) as usize]
}

fn factory(m: &mut Mesh, lvl: u8) {
    let (x0, z0, x1, z1) = if lvl == 1 { (-0.4, -0.38, 0.4, 0.3) } else { (-0.46, -0.44, 0.46, 0.34) };
    let h = factory_height(lvl);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), CONCRETE, rgb(0.55, 0.55, 0.53));
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), lvl as usize + 1, 6, 5, GLASS);
    for i in 0..=6 {
        let x = x0 + (x1 - x0) * i as f32 / 6.0;
        m.block(v(x - 0.012, 0.0, z1), v(x + 0.012, h, z1 + 0.015), darken(CONCRETE, 0.9));
    }
    m.block(v(x0, h, z1 - 0.01), v(x1, h + 0.06, z1 + 0.02), MOTOR_TEAL); // sign band
    if lvl >= 2 {
        for (lx, lz) in [(0.18, -0.25), (0.32, -0.25), (0.18, -0.11), (0.32, -0.11)] {
            m.block(v(lx - 0.01, h, lz - 0.01), v(lx + 0.01, h + 0.16, lz + 0.01), IRON);
        }
        m.cylinder(0.25, -0.18, h + 0.16, h + 0.3, 0.1, 10, WOOD, WOOD);
        m.cone(0.25, -0.18, h + 0.3, h + 0.38, 0.105, 10, DARK_WOOD);
    }
    m.cylinder(-0.35, -0.33, h, h + 0.35, 0.04, 8, rgb(0.5, 0.48, 0.45), IRON);
    if lvl >= 3 {
        // Deco office block on the front corner with a rooftop sign
        m.cuboid(v(-0.46, 0.0, 0.1), v(-0.16, h + 0.14, 0.38), STUCCO[0], rgb(0.5, 0.5, 0.48));
        m.windows(v(-0.46, 0.0, 0.1), v(-0.16, h + 0.14, 0.38), 4, 3, 2, WINDOW);
        m.block(v(-0.42, h + 0.14, 0.3), v(-0.2, h + 0.26, 0.32), TERRACOTTA);
    }
    door(m, 0.1, z1 + 0.015, 0.2, 0.18, rgb(0.35, 0.36, 0.38));
    m.block(v(-0.05, 0.0, z1), v(0.25, 0.004, z1 + 0.15), rgb(0.5, 0.5, 0.48));
}

// ---------------------------------------------------------------- commerce

fn shop(m: &mut Mesh, var: u8, lvl: u8) {
    let aw = AWNINGS[var as usize % 4];
    let (x0, z0, x1, z1) = (-0.4, -0.3, 0.4, 0.3);
    let e = 0.008;
    if lvl == 1 {
        // Wooden false-front general store
        let wall = CLAPBOARD[(var as usize + 1) % 4];
        m.cuboid(v(x0, 0.0, z0), v(x1, 0.24, z1), wall, wall);
        m.gable(x0, z0, x1, z1 - 0.02, 0.24, 0.1, true, darken(WOOD, 0.8), wall);
        m.block(v(x0, 0.0, z1 - 0.02), v(x1, 0.38, z1), wall); // false front
        m.block(v(-0.25, 0.28, z1), v(0.25, 0.34, z1 + 0.01), RAIL_GREEN); // sign board
        m.quad_out(v(-0.3, 0.03, z1 + e), v(0.3, 0.03, z1 + e), v(0.3, 0.17, z1 + e), v(-0.3, 0.17, z1 + e), GLASS, v(0.0, 0.1, 0.0));
        door(m, 0.0, z1 + 2.0 * e, 0.08, 0.17, DARK_WOOD);
        m.block(v(x0, 0.0, z1), v(x1, 0.02, z1 + 0.12), WOOD); // boardwalk
        m.block(v(x0, 0.2, z1), v(x1, 0.215, z1 + 0.12), darken(WOOD, 0.8)); // porch roof
        return;
    }
    let brick = BRICKS[(var as usize + 2) % 4];
    let h = if lvl == 2 { 0.46 } else { 0.66 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
    m.windows(v(x0, 0.23, z0), v(x1, h, z1), lvl as usize - 1, 3, 2, WINDOW);
    m.quad_out(v(-0.34, 0.03, z1 + e), v(0.34, 0.03, z1 + e), v(0.34, 0.2, z1 + e), v(-0.34, 0.2, z1 + e), GLASS, v(0.0, 0.1, 0.0));
    door(m, 0.0, z1 + 2.0 * e, 0.08, 0.17, RAIL_GREEN);
    m.quad_out(v(-0.38, 0.26, z1), v(0.38, 0.26, z1), v(0.38, 0.2, z1 + 0.13), v(-0.38, 0.2, z1 + 0.13), aw, v(0.0, 0.0, z1));
    if lvl == 2 {
        m.cuboid(v(x0 - 0.02, h, z1 - 0.02), v(x1 + 0.02, h + 0.06, z1 + 0.02), TRIM, TAR);
    } else {
        bracket_cornice(m, x0, x1, z1, h, TRIM);
        // Corner turret with a conical cap
        m.cylinder(x1 - 0.02, z1 - 0.02, 0.23, h + 0.1, 0.07, 8, brick, TAR);
        m.cone(x1 - 0.02, z1 - 0.02, h + 0.1, h + 0.26, 0.085, 8, SLATE);
        m.block(v(-0.2, h + 0.035, z1 - 0.02), v(0.2, h + 0.12, z1), TRIM); // name pediment
    }
}

fn store(m: &mut Mesh, var: u8, lvl: u8) {
    let wall = STUCCO[var as usize % 4];
    let (x0, z0, x1, z1) = if lvl == 1 { (-0.36, -0.26, 0.36, 0.26) } else { (-0.46, -0.32, 0.46, 0.26) };
    let h = [0.22, 0.28, 0.46][(lvl.clamp(1, 3) - 1) as usize];
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, rgb(0.45, 0.45, 0.45));
    let e = 0.008;
    m.quad_out(v(x0 + 0.04, 0.03, z1 + e), v(x1 - 0.04, 0.03, z1 + e), v(x1 - 0.04, 0.2, z1 + e), v(x0 + 0.04, 0.2, z1 + e), GLASS, v(0.0, 0.1, 0.0));
    let sign = AWNINGS[(var as usize + 1) % 4];
    m.block(v(x0 + 0.06, 0.21, z1), v(x1 - 0.06, 0.26, z1 + 0.02), sign);
    door(m, 0.0, z1 + 2.0 * e, 0.12, 0.17, rgb(0.3, 0.3, 0.32));
    if lvl >= 2 {
        m.block(v(-0.2, h, z1 - 0.03), v(0.2, h + 0.1, z1 + 0.01), wall);
        m.block(v(-0.08, h + 0.1, z1 - 0.03), v(0.08, h + 0.16, z1 + 0.01), wall);
    }
    if lvl >= 3 {
        m.windows(v(x0, 0.26, z0), v(x1, h, z1), 1, 6, 4, WINDOW);
        // Vertical blade sign and a stepped tower
        m.block(v(x1 - 0.1, 0.25, z1 + 0.02), v(x1 - 0.08, h + 0.3, z1 + 0.1), sign);
        m.cuboid(v(-0.1, h + 0.16, z1 - 0.12), v(0.1, h + 0.3, z1 - 0.02), wall, MOTOR_TEAL);
        for x in [-0.3, 0.3] {
            m.block(v(x - 0.01, 0.26, z1), v(x + 0.01, h + 0.04, z1 + 0.012), MOTOR_TEAL);
        }
    }
}

// ---------------------------------------------------------------- civic

fn park(m: &mut Mesh) {
    let lawn = rgb(0.36, 0.60, 0.28);
    let path = rgb(0.80, 0.74, 0.58);
    m.block(v(-0.48, 0.0, -0.48), v(0.48, 0.012, 0.48), lawn);
    m.block(v(-0.05, 0.012, -0.48), v(0.05, 0.016, 0.48), path);
    m.block(v(-0.48, 0.012, -0.05), v(0.48, 0.016, 0.05), path);
    // Octagonal bandstand in the middle
    m.cylinder(0.0, 0.0, 0.0, 0.04, 0.13, 8, STONE, STONE);
    for k in 0..8 {
        let a = std::f32::consts::TAU * k as f32 / 8.0;
        let (x, z) = (0.11 * a.cos(), 0.11 * a.sin());
        m.block(v(x - 0.006, 0.04, z - 0.006), v(x + 0.006, 0.15, z + 0.006), TRIM);
    }
    m.cone(0.0, 0.0, 0.15, 0.25, 0.15, 8, RAIL_GREEN);
    for (x, z, k) in [(-0.3, -0.3, 0u8), (0.3, -0.3, 1), (-0.3, 0.3, 2), (0.3, 0.3, 3)] {
        tree(m, k, x, z, 1.1);
    }
    for (x, z) in [(-0.16, 0.08), (0.16, -0.08)] {
        m.block(v(x - 0.05, 0.02, z - 0.012), v(x + 0.05, 0.035, z + 0.012), WOOD); // benches
    }
}

fn hospital(m: &mut Mesh) {
    let wall = rgb(0.90, 0.88, 0.82);
    let roof = rgb(0.40, 0.42, 0.45);
    // Central block and two wings
    m.cuboid(v(-0.16, 0.0, -0.3), v(0.16, 0.5, 0.26), wall, roof);
    m.windows(v(-0.16, 0.0, -0.3), v(0.16, 0.5, 0.26), 3, 3, 4, WINDOW);
    for x0 in [-0.46, 0.16] {
        m.cuboid(v(x0, 0.0, -0.22), v(x0 + 0.3, 0.36, 0.18), wall, roof);
        m.windows(v(x0, 0.0, -0.22), v(x0 + 0.3, 0.36, 0.18), 2, 3, 3, WINDOW);
    }
    // Pedimented entrance and a red cross
    m.block(v(-0.1, 0.0, 0.26), v(0.1, 0.2, 0.32), STONE);
    m.gable(-0.12, 0.25, 0.12, 0.34, 0.2, 0.07, true, wall, wall);
    door(m, 0.0, 0.32, 0.08, 0.14, DARK_WOOD);
    let red = rgb(0.80, 0.12, 0.12);
    m.block(v(-0.06, 0.37, 0.261), v(0.06, 0.4, 0.27), red);
    m.block(v(-0.015, 0.325, 0.261), v(0.015, 0.445, 0.27), red);
    flagpole(m, 0.0, -0.05, 0.75, red);
    // Ambulance bay
    m.block(v(0.2, 0.0, 0.18), v(0.44, 0.006, 0.46), rgb(0.6, 0.6, 0.58));
}

fn steel_works(m: &mut Mesh) {
    let shed = rgb(0.38, 0.32, 0.28);
    let rust = rgb(0.55, 0.28, 0.16);
    // Long shed with a clerestory
    m.cuboid(v(-0.48, 0.0, -0.1), v(0.2, 0.32, 0.46), shed, rgb(0.28, 0.27, 0.27));
    m.cuboid(v(-0.4, 0.32, 0.1), v(0.12, 0.42, 0.26), shed, rgb(0.28, 0.27, 0.27));
    m.windows(v(-0.4, 0.32, 0.1), v(0.12, 0.42, 0.26), 1, 6, 0, rgb(0.9, 0.55, 0.2)); // furnace glow
    door(m, -0.1, 0.46, 0.18, 0.2, rgb(0.2, 0.2, 0.2));
    // Blast furnace: tapering stack on a base, with hot-blast stoves
    m.cylinder(0.33, -0.25, 0.0, 0.15, 0.13, 10, rust, rust);
    m.cylinder(0.33, -0.25, 0.15, 0.62, 0.09, 10, rust, IRON);
    m.cone(0.33, -0.25, 0.62, 0.7, 0.07, 10, IRON);
    for (x, z) in [(0.12, -0.38), (0.22, -0.42), (0.42, -0.02)] {
        m.cylinder(x, z, 0.0, 0.46, 0.05, 8, rgb(0.45, 0.43, 0.42), IRON);
        m.sphere(v(x, 0.46, z), [0.05, 0.03, 0.05], rgb(0.45, 0.43, 0.42), 8, 3);
    }
    // Stacks
    for (x, z, h) in [(-0.4, -0.38, 1.35), (-0.22, -0.38, 1.25), (-0.04, -0.38, 1.15)] {
        m.cylinder(x, z, 0.0, h, 0.045, 10, rgb(0.32, 0.30, 0.30), IRON);
    }
    // Ore pile and a skip incline
    m.cone(0.36, 0.3, 0.0, 0.12, 0.13, 8, rgb(0.42, 0.18, 0.12));
    m.quad_out(v(0.3, 0.02, 0.12), v(0.36, 0.02, 0.12), v(0.36, 0.55, -0.18), v(0.3, 0.55, -0.18), IRON, v(0.33, 0.0, 0.0));
}

/// Smoke stack tops for the steel works (for smoke puffs).
pub const STEEL_STACKS: [[f32; 4]; 3] = [[-0.4, 1.35, -0.38, 0.0], [-0.22, 1.25, -0.38, 0.0], [-0.04, 1.15, -0.38, 0.0]];

fn rail_yard(m: &mut Mesh) {
    let ballast = rgb(0.46, 0.42, 0.38);
    m.block(v(-0.5, 0.0, -0.5), v(0.5, 0.015, 0.5), ballast);
    // Sidings: parallel tracks along X
    for k in 0..5 {
        let z = -0.4 + 0.2 * k as f32;
        for t in 0..10 {
            let x = -0.47 + 0.1 * t as f32;
            m.block(v(x, 0.015, z - 0.045), v(x + 0.03, 0.025, z + 0.045), TIE_WOOD);
        }
        for dz in [-0.03, 0.03] {
            m.block(v(-0.5, 0.025, z + dz - 0.006), v(0.5, 0.035, z + dz + 0.006), rgb(0.55, 0.55, 0.58));
        }
    }
    // Waiting freight cars, a switch tower and a coal stage
    for (x, z, c) in [(-0.3, -0.4, 0usize), (0.05, -0.4, 1), (-0.1, 0.0, 2), (0.25, 0.2, 3)] {
        m.cuboid(v(x - 0.14, 0.05, z - 0.05), v(x + 0.14, 0.15, z + 0.05), BOXCAR_PAINT[c], darken(BOXCAR_PAINT[c], 0.7));
    }
    m.cuboid(v(0.34, 0.0, 0.34), v(0.46, 0.22, 0.46), rgb(0.72, 0.55, 0.38), RAIL_GREEN);
    m.hip(0.33, 0.33, 0.47, 0.47, 0.22, 0.06, SLATE);
    m.cuboid(v(-0.48, 0.0, 0.3), v(-0.24, 0.18, 0.46), DARK_WOOD, rgb(0.12, 0.12, 0.12));
}

const TIE_WOOD: Rgba = [0.30, 0.22, 0.16, 1.0];
const BOXCAR_PAINT: [Rgba; 4] = [
    [0.50, 0.20, 0.14, 1.0],
    [0.38, 0.30, 0.22, 1.0],
    [0.24, 0.28, 0.34, 1.0],
    [0.55, 0.42, 0.22, 1.0],
];

fn fairground(m: &mut Mesh) {
    m.block(v(-0.48, 0.0, -0.48), v(0.48, 0.01, 0.48), rgb(0.78, 0.72, 0.56));
    // Exhibition palace with a dome
    let white = rgb(0.95, 0.93, 0.88);
    m.cuboid(v(-0.44, 0.0, -0.1), v(0.06, 0.2, 0.44), white, white);
    m.windows(v(-0.44, 0.0, -0.1), v(0.06, 0.2, 0.44), 1, 5, 4, GLASS);
    m.cylinder(-0.19, 0.17, 0.2, 0.26, 0.11, 12, white, white);
    m.sphere(v(-0.19, 0.26, 0.17), [0.11, 0.1, 0.11], rgb(0.55, 0.72, 0.66), 12, 4);
    flagpole(m, -0.19, 0.17, 0.46, AWNINGS[0]);
    // Ferris wheel: a ring of spokes and cars in the X-Y plane
    let (cx, cy, cz, r) = (0.19, 0.38, -0.25, 0.26);
    m.block(v(cx - 0.12, 0.0, cz - 0.02), v(cx - 0.1, cy, cz + 0.02), IRON);
    m.block(v(cx + 0.1, 0.0, cz - 0.02), v(cx + 0.12, cy, cz + 0.02), IRON);
    let n = 12;
    for k in 0..n {
        let a = std::f32::consts::TAU * k as f32 / n as f32;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        let a2 = std::f32::consts::TAU * (k + 1) as f32 / n as f32;
        let (x2, y2) = (cx + r * a2.cos(), cy + r * a2.sin());
        let inside = v(cx, cy, cz);
        // rim segment (thin quad facing +Z and -Z)
        for dz in [-0.012, 0.012] {
            m.quad_out(v(x, y, cz + dz), v(x2, y2, cz + dz), v(x2 + 0.0, y2 + 0.015, cz + dz), v(x, y + 0.015, cz + dz), AWNINGS[2], v(inside[0], inside[1], cz));
        }
        // spoke
        m.quad_out(v(cx, cy, cz + 0.013), v(x, y, cz + 0.013), v(x + 0.008, y + 0.008, cz + 0.013), v(cx + 0.008, cy + 0.008, cz + 0.013), TRIM, v(cx, cy, cz - 1.0));
        m.cuboid(v(x - 0.025, y - 0.05, cz - 0.03), v(x + 0.025, y - 0.01, cz + 0.03), AWNINGS[k % 4], AWNINGS[(k + 1) % 4]);
    }
    // Tents
    for (x, z, c) in [(0.32, 0.25, 0usize), (0.18, 0.38, 3)] {
        m.cylinder(x, z, 0.0, 0.07, 0.07, 8, TRIM, TRIM);
        m.cone(x, z, 0.07, 0.17, 0.08, 8, AWNINGS[c]);
    }
}

fn asylum(m: &mut Mesh) {
    let stone = rgb(0.58, 0.55, 0.50);
    let roof = SLATE;
    // Kirkbride plan: central tower block with stepped wings, behind a wall
    m.cuboid(v(-0.12, 0.0, -0.3), v(0.12, 0.46, 0.1), stone, roof);
    m.hip(-0.13, -0.31, 0.13, 0.11, 0.46, 0.12, roof);
    m.cuboid(v(-0.05, 0.46, -0.15), v(0.05, 0.66, -0.05), stone, roof);
    m.cone(0.0, -0.1, 0.66, 0.78, 0.07, 4, roof);
    m.windows(v(-0.12, 0.0, -0.3), v(0.12, 0.46, 0.1), 3, 2, 3, WINDOW);
    for (x0, x1, z0, z1) in [(-0.44, -0.12, -0.24, 0.04), (0.12, 0.44, -0.24, 0.04), (-0.48, -0.36, -0.42, -0.24), (0.36, 0.48, -0.42, -0.24)] {
        m.cuboid(v(x0, 0.0, z0), v(x1, 0.32, z1), stone, roof);
        m.gable(x0 - 0.01, z0 - 0.01, x1 + 0.01, z1 + 0.01, 0.32, 0.08, false, roof, stone);
        m.windows(v(x0, 0.0, z0), v(x1, 0.32, z1), 2, 3, 1, WINDOW);
    }
    door(m, 0.0, 0.1, 0.07, 0.12, DARK_WOOD);
    // Perimeter wall with a gate
    let wall = darken(stone, 0.85);
    m.block(v(-0.49, 0.0, 0.38), v(-0.07, 0.1, 0.42), wall);
    m.block(v(0.07, 0.0, 0.38), v(0.49, 0.1, 0.42), wall);
    m.block(v(-0.49, 0.0, -0.49), v(-0.46, 0.1, 0.42), wall);
    m.block(v(0.46, 0.0, -0.49), v(0.49, 0.1, 0.42), wall);
    m.block(v(-0.5, 0.0, -0.5), v(0.5, 0.008, 0.38), rgb(0.40, 0.55, 0.32));
}


fn depot(m: &mut Mesh) {
    let wall = rgb(0.72, 0.55, 0.38);
    let roof = rgb(0.25, 0.38, 0.30);
    m.cuboid(v(-0.32, 0.0, -0.3), v(0.32, 0.22, 0.02), wall, wall);
    m.windows(v(-0.32, 0.0, -0.3), v(0.32, 0.22, 0.02), 1, 5, 2, WINDOW);
    door(m, 0.0, 0.02, 0.08, 0.15, DARK_WOOD);
    m.hip(-0.42, -0.38, 0.42, 0.2, 0.22, 0.12, roof); // deep eaves over the platform
    m.block(v(-0.46, 0.0, 0.02), v(0.46, 0.04, 0.48), STONE); // platform
    for x in [-0.38, -0.12, 0.12, 0.38] {
        m.block(v(x - 0.01, 0.04, 0.36), v(x + 0.01, 0.2, 0.38), DARK_WOOD);
    }
    m.block(v(-0.44, 0.2, 0.18), v(0.44, 0.215, 0.42), roof); // platform canopy
    // Clock tower
    m.cuboid(v(-0.05, 0.3, -0.12), v(0.05, 0.45, -0.02), wall, wall);
    m.block(v(-0.03, 0.38, -0.018), v(0.03, 0.43, -0.012), TRIM);
    m.hip(-0.07, -0.14, 0.07, 0.0, 0.45, 0.08, roof);
}

fn police(m: &mut Mesh) {
    let (x0, z0, x1, z1) = (-0.36, -0.3, 0.36, 0.22);
    let h = 0.4;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), STONE, TAR);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 4, 3, WINDOW);
    m.cuboid(v(x0 - 0.02, h, z0 - 0.02), v(x1 + 0.02, h + 0.05, z1 + 0.02), darken(STONE, 0.85), TAR);
    m.block(v(-0.12, 0.0, z1), v(0.12, 0.03, z1 + 0.1), STONE); // steps
    door(m, 0.0, z1, 0.09, 0.17, rgb(0.15, 0.2, 0.35));
    for x in [-0.09, 0.09] {
        m.block(v(x - 0.015, 0.16, z1 + 0.01), v(x + 0.015, 0.2, z1 + 0.04), rgb(0.25, 0.45, 1.0)); // blue lamps
    }
    flagpole(m, 0.3, 0.38, 0.7, rgb(0.7, 0.15, 0.15));
}

fn fire_station(m: &mut Mesh) {
    let brick = rgb(0.68, 0.22, 0.16);
    let (x0, z0, x1, z1) = (-0.4, -0.32, 0.2, 0.26);
    let h = 0.4;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
    m.windows(v(x0, h * 0.55, z0), v(x1, h, z1), 1, 3, 2, WINDOW);
    for cx in [-0.24, 0.04] {
        door(m, cx, z1, 0.18, 0.2, rgb(0.45, 0.1, 0.08));
    }
    m.block(v(x0, h, z1 - 0.01), v(x1, h + 0.04, z1 + 0.02), TRIM);
    // Hose-drying tower
    m.cuboid(v(0.2, 0.0, -0.32), v(0.4, 0.85, -0.12), brick, brick);
    m.windows(v(0.2, 0.3, -0.32), v(0.4, 0.85, -0.12), 2, 1, 1, WINDOW);
    m.hip(0.18, -0.34, 0.42, -0.1, 0.85, 0.1, SLATE);
    m.block(v(-0.36, 0.0, z1), v(0.2, 0.004, 0.5), rgb(0.55, 0.55, 0.53)); // apron
}

fn school(m: &mut Mesh) {
    let brick = BRICKS[2];
    let (x0, z0, x1, z1) = (-0.46, -0.3, 0.46, 0.2);
    let h = 0.36;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 7, 3, WINDOW);
    m.gable(x0 - 0.02, z0 - 0.03, x1 + 0.02, z1 + 0.03, h, 0.14, false, SLATE, brick);
    door(m, 0.0, z1, 0.1, 0.17, DARK_WOOD);
    m.gable(-0.1, z1, 0.1, z1 + 0.08, 0.2, 0.06, true, SLATE, TRIM); // entry gable
    // Bell cupola
    m.cuboid(v(-0.05, h + 0.1, -0.1), v(0.05, h + 0.22, 0.0), TRIM, TRIM);
    m.hip(-0.07, -0.12, 0.07, 0.02, h + 0.22, 0.1, SLATE);
    flagpole(m, -0.38, 0.38, 0.6, rgb(0.2, 0.3, 0.7));
}

fn college(m: &mut Mesh) {
    let marble = rgb(0.90, 0.88, 0.83);
    let (x0, z0, x1, z1) = (-0.42, -0.36, 0.42, 0.12);
    let h = 0.42;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), marble, rgb(0.6, 0.6, 0.58));
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 6, 3, WINDOW);
    // Portico: steps, six columns and a pediment
    m.block(v(-0.28, 0.0, z1), v(0.28, 0.04, 0.42), marble);
    for i in 0..6 {
        let x = -0.24 + 0.096 * i as f32;
        m.cylinder(x, 0.36, 0.04, 0.38, 0.022, 8, marble, marble);
    }
    m.block(v(-0.28, 0.38, z1), v(0.28, 0.42, 0.42), marble);
    m.gable(-0.28, z1, 0.28, 0.42, 0.42, 0.1, true, rgb(0.55, 0.55, 0.55), marble);
    // Drum and dome
    m.cylinder(0.0, -0.14, h, h + 0.12, 0.14, 12, marble, marble);
    for (y0, y1, r) in [(0.12, 0.18, 0.14), (0.18, 0.23, 0.12), (0.23, 0.27, 0.085), (0.27, 0.29, 0.04)] {
        m.cylinder(0.0, -0.14, h + y0, h + y1, r, 12, rgb(0.42, 0.58, 0.52), rgb(0.42, 0.58, 0.52));
    }
}

fn port(m: &mut Mesh) {
    // Warehouse at the back, pier reaching out over the water in front.
    let wall = rgb(0.56, 0.42, 0.30);
    m.cuboid(v(-0.44, 0.0, -0.46), v(0.44, 0.28, -0.06), wall, wall);
    m.gable(-0.46, -0.48, 0.46, -0.04, 0.28, 0.12, false, rgb(0.35, 0.3, 0.28), wall);
    door(m, -0.2, -0.06, 0.16, 0.2, DARK_WOOD);
    door(m, 0.2, -0.06, 0.16, 0.2, DARK_WOOD);
    m.block(v(-0.44, 0.0, -0.06), v(0.44, 0.03, 0.5), rgb(0.6, 0.55, 0.47)); // quay
    m.block(v(-0.12, -0.02, 0.5), v(0.12, 0.03, 1.35), WOOD); // pier
    for z in [0.6, 0.85, 1.1, 1.32] {
        for x in [-0.11, 0.1] {
            m.block(v(x, -0.3, z), v(x + 0.025, 0.0, z + 0.025), DARK_WOOD);
        }
    }
    // Crane
    m.block(v(0.26, 0.03, 0.2), v(0.34, 0.5, 0.28), rgb(0.25, 0.25, 0.27));
    m.block(v(0.28, 0.48, -0.05), v(0.32, 0.52, 0.75), rgb(0.25, 0.25, 0.27));
    m.block(v(0.295, 0.25, 0.72), v(0.305, 0.48, 0.73), IRON);
    for (x, z, c) in [(-0.35, 0.1, WOOD), (-0.26, 0.12, rgb(0.3, 0.4, 0.55)), (-0.3, 0.24, rgb(0.6, 0.3, 0.2))] {
        m.block(v(x, 0.03, z), v(x + 0.08, 0.1, z + 0.08), c);
    }
}

// ---------------------------------------------------------------- nature

/// Tree kinds: 0-2 round broadleaf, 3 small fir, 4 tall pine, 5 birch,
/// 6 broad oak, 7 poplar.
pub const TREE_VARIANTS: u8 = 8;
/// Tree kinds that grow in hill woods.
pub const CONIFERS: [u8; 2] = [3, 4];

fn tree(m: &mut Mesh, var: u8, x: f32, z: f32, s: f32) {
    let trunk = rgb(0.38, 0.26, 0.16);
    let greens = [rgb(0.28, 0.50, 0.25), rgb(0.22, 0.42, 0.22), rgb(0.36, 0.55, 0.28), rgb(0.20, 0.36, 0.24)];
    let g = greens[var as usize % 4];
    if var == 4 {
        // Tall pine: bare trunk, three tiers.
        let g = rgb(0.17, 0.33, 0.22);
        m.cylinder(x, z, 0.0, 0.14 * s, 0.018 * s, 5, trunk, trunk);
        m.cone(x, z, 0.1 * s, 0.3 * s, 0.1 * s, 7, g);
        m.cone(x, z, 0.2 * s, 0.4 * s, 0.08 * s, 7, darken(g, 0.92));
        m.cone(x, z, 0.3 * s, 0.5 * s, 0.055 * s, 7, darken(g, 0.85));
        return;
    }
    if var == 5 {
        // Birch: pale trunk, light airy crown.
        let bark = rgb(0.88, 0.86, 0.80);
        m.cylinder(x, z, 0.0, 0.2 * s, 0.012 * s, 5, bark, bark);
        let g = rgb(0.48, 0.64, 0.30);
        m.blob(v(x, 0.22 * s, z), [0.055 * s, 0.09 * s, 0.055 * s], g);
        m.blob(v(x + 0.03 * s, 0.17 * s, z + 0.02 * s), [0.045 * s, 0.06 * s, 0.045 * s], darken(g, 0.92));
        return;
    }
    if var == 6 {
        // Broad oak: thick trunk, wide clustered crown.
        m.cylinder(x, z, 0.0, 0.11 * s, 0.03 * s, 6, trunk, trunk);
        let g = rgb(0.25, 0.44, 0.20);
        for (dx, dy, dz, r) in [(0.0, 0.2, 0.0, 0.12), (0.08, 0.17, 0.03, 0.08), (-0.07, 0.18, -0.03, 0.08), (0.02, 0.26, -0.05, 0.08), (-0.03, 0.15, 0.07, 0.07)] {
            m.blob(v(x + dx * s, dy * s, z + dz * s), [r * s, r * 0.85 * s, r * s], mix(g, rgb(0.4, 0.58, 0.26), dx.abs() * 2.0));
        }
        return;
    }
    if var == 7 {
        // Lombardy poplar: tall and narrow.
        m.cylinder(x, z, 0.0, 0.06 * s, 0.015 * s, 5, trunk, trunk);
        let g = rgb(0.30, 0.48, 0.22);
        m.blob(v(x, 0.24 * s, z), [0.045 * s, 0.2 * s, 0.045 * s], g);
        return;
    }
    if var % 4 == 3 {
        m.cylinder(x, z, 0.0, 0.06 * s, 0.02 * s, 5, trunk, trunk);
        m.cone(x, z, 0.05 * s, 0.25 * s, 0.1 * s, 6, g);
        m.cone(x, z, 0.14 * s, 0.34 * s, 0.075 * s, 6, darken(g, 0.9));
    } else {
        m.cylinder(x, z, 0.0, 0.1 * s, 0.018 * s, 5, trunk, trunk);
        m.blob(v(x, 0.17 * s, z), [0.09 * s, 0.09 * s, 0.09 * s], g);
        m.blob(v(x + 0.04 * s, 0.22 * s, z - 0.02 * s), [0.06 * s, 0.07 * s, 0.06 * s], mix(g, rgb(0.5, 0.65, 0.3), 0.2));
    }
}

// ---------------------------------------------------------------- vehicles

fn wheels(m: &mut Mesh, x: f32, zs: &[f32], r: f32) {
    for &z in zs {
        for sx in [-x, x - 0.02] {
            m.block(v(sx, 0.0, z - r), v(sx + 0.02, 2.0 * r, z + r), WHEEL);
        }
    }
}

fn car(m: &mut Mesh, var: u8) {
    // A boxy 1910s-20s motorcar.
    let paint = CAR_PAINT[var as usize % 4];
    m.cuboid(v(-0.055, 0.025, -0.12), v(0.055, 0.07, 0.12), paint, paint);
    m.cuboid(v(-0.05, 0.07, -0.09), v(0.05, 0.13, 0.03), darken(paint, 0.8), IRON);
    m.block(v(-0.045, 0.07, 0.03), v(0.045, 0.12, 0.035), GLASS);
    m.block(v(-0.04, 0.06, 0.12), v(0.04, 0.075, 0.13), rgb(0.85, 0.8, 0.6)); // lamps
    wheels(m, 0.065, &[-0.08, 0.08], 0.025);
}

fn truck(m: &mut Mesh) {
    let paint = rgb(0.25, 0.32, 0.22);
    m.cuboid(v(-0.065, 0.03, 0.06), v(0.065, 0.14, 0.18), paint, IRON);
    m.block(v(-0.055, 0.09, 0.18), v(0.055, 0.13, 0.185), GLASS);
    m.cuboid(v(-0.07, 0.03, -0.2), v(0.07, 0.06, 0.06), WOOD, WOOD);
    m.cuboid(v(-0.06, 0.06, -0.18), v(0.06, 0.14, 0.03), rgb(0.6, 0.55, 0.42), rgb(0.55, 0.5, 0.4));
    wheels(m, 0.075, &[-0.14, 0.12], 0.03);
}

fn wagon(m: &mut Mesh) {
    // Horse and cart.
    let horse = rgb(0.38, 0.25, 0.15);
    m.cuboid(v(-0.025, 0.06, 0.06), v(0.025, 0.11, 0.18), horse, horse);
    m.block(v(-0.018, 0.1, 0.17), v(0.018, 0.15, 0.22), horse);
    for (x, z) in [(-0.022, 0.07), (0.012, 0.07), (-0.022, 0.16), (0.012, 0.16)] {
        m.block(v(x, 0.0, z), v(x + 0.01, 0.06, z + 0.012), darken(horse, 0.7));
    }
    m.cuboid(v(-0.06, 0.04, -0.16), v(0.06, 0.1, 0.03), WOOD, rgb(0.7, 0.62, 0.45));
    for z in [-0.1] {
        for x in [-0.075, 0.06] {
            m.block(v(x, 0.0, z - 0.045), v(x + 0.015, 0.09, z + 0.045), DARK_WOOD);
        }
    }
}

fn streetcar(m: &mut Mesh) {
    let cream = rgb(0.92, 0.86, 0.62);
    let green = rgb(0.18, 0.40, 0.28);
    m.cuboid(v(-0.075, 0.02, -0.3), v(0.075, 0.09, 0.3), green, green);
    m.cuboid(v(-0.075, 0.09, -0.3), v(0.075, 0.17, 0.3), cream, cream);
    for i in 0..6 {
        let z = -0.25 + i as f32 * 0.09;
        for x in [-0.077, 0.077] {
            let s = if x < 0.0 { -1.0 } else { 1.0 };
            m.quad_out(v(x, 0.11, z), v(x, 0.11, z + 0.06), v(x, 0.155, z + 0.06), v(x, 0.155, z), WINDOW, v(x - s, 0.13, z));
        }
    }
    m.cuboid(v(-0.065, 0.17, -0.31), v(0.065, 0.19, 0.31), rgb(0.4, 0.4, 0.42), rgb(0.4, 0.4, 0.42));
    m.block(v(-0.004, 0.19, -0.2), v(0.004, 0.2, 0.1), IRON); // trolley pole
    wheels(m, 0.06, &[-0.2, 0.2], 0.02);
}

fn locomotive(m: &mut Mesh) {
    m.cuboid(v(-0.08, 0.03, -0.24), v(0.08, 0.06, 0.24), IRON, IRON); // frame
    // boiler along Z: build along X then rotate
    let mut b = Mesh::new();
    b.cylinder_x(-0.2, 0.12, 0.13, 0.0, 0.07, 10, rgb(0.1, 0.1, 0.11), rgb(0.2, 0.2, 0.2));
    m.append(&b, -std::f32::consts::FRAC_PI_2, [0.0, 0.0, 0.0]);
    m.cuboid(v(-0.085, 0.06, -0.24), v(0.085, 0.25, -0.11), rgb(0.15, 0.15, 0.16), rgb(0.35, 0.12, 0.1)); // cab
    m.cylinder(0.0, 0.14, 0.18, 0.3, 0.025, 8, IRON, IRON); // stack
    m.cylinder(0.0, 0.02, 0.19, 0.24, 0.03, 8, rgb(0.6, 0.5, 0.25), rgb(0.6, 0.5, 0.25)); // dome
    m.quad_out(v(-0.08, 0.0, 0.24), v(0.08, 0.0, 0.24), v(0.06, 0.06, 0.2), v(-0.06, 0.06, 0.2), rgb(0.6, 0.12, 0.1), v(0.0, 0.05, 0.0));
    wheels(m, 0.085, &[-0.16, -0.04, 0.08, 0.18], 0.035);
}

fn boxcar(m: &mut Mesh, var: u8) {
    let colors = [rgb(0.45, 0.22, 0.15), rgb(0.30, 0.30, 0.32), rgb(0.50, 0.40, 0.25), rgb(0.25, 0.30, 0.38)];
    let c = colors[var as usize % 4];
    if var % 4 == 2 {
        // Open coal hopper
        m.cuboid(v(-0.08, 0.04, -0.18), v(0.08, 0.15, 0.18), c, c);
        m.block(v(-0.07, 0.15, -0.16), v(0.07, 0.17, 0.16), rgb(0.1, 0.1, 0.1));
    } else {
        m.cuboid(v(-0.08, 0.04, -0.18), v(0.08, 0.2, 0.18), c, darken(c, 0.8));
        door(m, 0.0, 0.18, 0.08, 0.12, darken(c, 0.7));
    }
    wheels(m, 0.08, &[-0.12, 0.12], 0.025);
}

/// Roofless, smoke-blackened walls with gaping windows, charred beams and
/// rubble inside.
fn ruin(m: &mut Mesh, k: u8) {
    let (hx, hz, h) = match k {
        0 => (0.3, 0.26, 0.34),
        1 => (0.34, 0.3, 0.62),
        _ => (0.44, 0.34, 0.42),
    };
    let brick = rgb(0.36, 0.22, 0.18);
    let soot = rgb(0.10, 0.09, 0.09);
    let t = 0.035;
    m.block(v(-hx, 0.0, -hz), v(hx, 0.02, hz), rgb(0.16, 0.14, 0.13)); // ash floor
    // Four walls, each broken off at a ragged height, in short segments.
    let segs = 6;
    for side in 0..4 {
        for s in 0..segs {
            let f0 = -1.0 + 2.0 * s as f32 / segs as f32;
            let f1 = -1.0 + 2.0 * (s + 1) as f32 / segs as f32;
            let jag = [1.0, 0.75, 0.9, 0.55, 0.8, 0.95, 0.6, 0.85][(s + side * 3 + k as usize) % 8];
            let top = h * jag;
            let col = if s % 2 == 0 { brick } else { darken(brick, 0.8) };
            let (lo, hi) = match side {
                0 => (v(hx * f0, 0.0, hz - t), v(hx * f1, top, hz)),
                1 => (v(hx * f0, 0.0, -hz), v(hx * f1, top, -hz + t)),
                2 => (v(hx - t, 0.0, hz * f0), v(hx, top, hz * f1)),
                _ => (v(-hx, 0.0, hz * f0), v(-hx + t, top, hz * f1)),
            };
            m.cuboid(lo, hi, col, soot);
            // Empty window holes: dark recesses on both faces.
            let mut y = 0.09;
            while y + 0.08 < top {
                if s % 2 == 1 || k == 2 {
                    let (wlo, whi) = match side {
                        0 => (v(hx * f0 + 0.02, y, hz - t - 0.003), v(hx * f1 - 0.02, y + 0.06, hz + 0.003)),
                        1 => (v(hx * f0 + 0.02, y, -hz - 0.003), v(hx * f1 - 0.02, y + 0.06, -hz + t + 0.003)),
                        2 => (v(hx - t - 0.003, y, hz * f0 + 0.02), v(hx + 0.003, y + 0.06, hz * f1 - 0.02)),
                        _ => (v(-hx - 0.003, y, hz * f0 + 0.02), v(-hx + t + 0.003, y + 0.06, hz * f1 - 0.02)),
                    };
                    m.block(wlo, whi, soot);
                }
                y += 0.14;
            }
        }
    }
    // Fallen roof beams and rubble
    for (x, z, a) in [(-0.1, -0.05, 0.4f32), (0.08, 0.08, -0.3), (0.0, -0.12, 1.2)] {
        let (c, s) = (a.cos() * 0.2, a.sin() * 0.2);
        m.quad_out(v(x - c, 0.03, z - s), v(x + c, 0.03, z + s), v(x + c, 0.06, z + s), v(x - c, 0.12, z - s), soot, v(x, 1.0, z));
    }
    m.cone(0.05, -0.05, 0.0, 0.07, 0.12, 6, darken(brick, 0.6));
    m.cone(-0.12, 0.1, 0.0, 0.05, 0.09, 6, rgb(0.25, 0.22, 0.2));
    if k == 2 {
        m.cylinder(-0.3, -0.2, 0.0, 0.8, 0.045, 8, brick, soot); // the stack survives
    }
}

/// A coastal steamer: black hull with a red waterline, white deckhouse,
/// a funnel and two masts.
fn ship(m: &mut Mesh) {
    let hull = rgb(0.10, 0.10, 0.11);
    let red = rgb(0.62, 0.16, 0.12);
    let white = rgb(0.92, 0.90, 0.84);
    let deck = rgb(0.62, 0.50, 0.36);
    let (hw, l) = (0.16, 0.62);
    // Hull: a box with a pointed bow.
    m.cuboid(v(-hw, -0.06, -l), v(hw, -0.02, l - 0.18), red, red);
    m.cuboid(v(-hw, -0.02, -l), v(hw, 0.1, l - 0.18), hull, deck);
    let bow = l + 0.05;
    for (y0, y1, c) in [(-0.06, -0.02, red), (-0.02, 0.1, hull)] {
        m.quad_out(v(-hw, y0, l - 0.18), v(0.0, y0, bow), v(0.0, y1, bow), v(-hw, y1, l - 0.18), c, v(0.3, 0.0, l - 0.3));
        m.quad_out(v(hw, y0, l - 0.18), v(0.0, y0, bow), v(0.0, y1, bow), v(hw, y1, l - 0.18), c, v(-0.3, 0.0, l - 0.3));
    }
    m.tri_out(v(-hw, 0.1, l - 0.18), v(hw, 0.1, l - 0.18), v(0.0, 0.1, bow), deck, v(0.0, -1.0, l - 0.1));
    // Deckhouse and bridge
    m.cuboid(v(-0.1, 0.1, -0.22), v(0.1, 0.2, 0.18), white, white);
    m.windows(v(-0.1, 0.1, -0.22), v(0.1, 0.2, 0.18), 1, 4, 0, WINDOW);
    m.cuboid(v(-0.08, 0.2, 0.06), v(0.08, 0.27, 0.16), white, rgb(0.5, 0.5, 0.5));
    // Funnel
    m.cylinder(0.0, -0.06, 0.2, 0.42, 0.045, 10, rgb(0.78, 0.30, 0.12), IRON);
    m.cylinder(0.0, -0.06, 0.38, 0.42, 0.047, 10, IRON, IRON);
    // Masts and cargo hatches
    for z in [-0.45, 0.38] {
        m.cylinder(0.0, z, 0.1, 0.6, 0.012, 6, DARK_WOOD, DARK_WOOD);
        m.block(v(-0.08, 0.45, z - 0.006), v(0.08, 0.46, z + 0.006), DARK_WOOD);
    }
    for z in [-0.36, 0.3] {
        m.cuboid(v(-0.08, 0.1, z - 0.06), v(0.08, 0.13, z + 0.06), WOOD, rgb(0.3, 0.28, 0.25));
    }
}

/// Funnel top of the ship, for smoke.
pub const SHIP_FUNNEL: [f32; 3] = [0.0, 0.44, -0.06];

/// Horse-drawn steam pumper red, with a ladder and brass boiler.
fn fire_engine(m: &mut Mesh) {
    let red = rgb(0.78, 0.12, 0.10);
    let brass = rgb(0.85, 0.68, 0.30);
    m.cuboid(v(-0.065, 0.03, -0.2), v(0.065, 0.12, 0.12), red, red);
    m.cuboid(v(-0.065, 0.03, 0.12), v(0.065, 0.16, 0.2), red, IRON);
    m.block(v(-0.055, 0.1, 0.2), v(0.055, 0.15, 0.205), GLASS);
    m.cylinder(0.0, -0.12, 0.12, 0.22, 0.035, 8, brass, brass);
    for x in [-0.05, 0.05] {
        m.block(v(x - 0.006, 0.125, -0.2), v(x + 0.006, 0.135, 0.1), rgb(0.7, 0.6, 0.45)); // ladder rails
    }
    for k in 0..6 {
        let z = -0.18 + 0.05 * k as f32;
        m.block(v(-0.05, 0.126, z), v(0.05, 0.134, z + 0.008), rgb(0.7, 0.6, 0.45));
    }
    m.block(v(-0.02, 0.16, 0.14), v(0.02, 0.18, 0.17), rgb(1.0, 0.85, 0.3)); // lamp
    wheels(m, 0.075, &[-0.13, 0.12], 0.03);
}

fn fire_wagon(m: &mut Mesh) {
    // A pair of greys pulling a red steam pumper with a brass boiler.
    let red = rgb(0.72, 0.12, 0.10);
    let brass = rgb(0.85, 0.68, 0.30);
    let grey = rgb(0.78, 0.76, 0.72);
    for x in [-0.035, 0.035] {
        m.cuboid(v(x - 0.022, 0.06, 0.1), v(x + 0.022, 0.11, 0.22), grey, grey);
        m.block(v(x - 0.016, 0.1, 0.21), v(x + 0.016, 0.15, 0.26), grey);
        for (dx, z) in [(-0.018, 0.11), (0.008, 0.11), (-0.018, 0.2), (0.008, 0.2)] {
            m.block(v(x + dx, 0.0, z), v(x + dx + 0.01, 0.06, z + 0.012), darken(grey, 0.6));
        }
    }
    m.block(v(-0.004, 0.07, 0.02), v(0.004, 0.08, 0.12), DARK_WOOD); // pole
    m.cuboid(v(-0.06, 0.05, -0.18), v(0.06, 0.1, 0.03), red, red); // chassis
    m.block(v(-0.05, 0.1, 0.0), v(0.05, 0.15, 0.04), DARK_WOOD); // driver's box
    m.cylinder(0.0, -0.11, 0.1, 0.24, 0.04, 10, brass, brass); // boiler
    m.cylinder(0.0, -0.11, 0.24, 0.3, 0.015, 6, IRON, IRON); // stack
    wheels(m, 0.07, &[-0.13, 0.0], 0.035);
}

fn flame(m: &mut Mesh) {
    m.blob([0.0, 0.12, 0.0], [0.14, 0.14, 0.14], rgb(0.95, 0.35, 0.08));
    m.blob([0.05, 0.22, -0.03], [0.08, 0.12, 0.08], rgb(1.0, 0.6, 0.12));
    m.blob([-0.04, 0.18, 0.05], [0.07, 0.1, 0.07], rgb(1.0, 0.85, 0.3));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_builds_with_sane_geometry() {
        for model in Model::all() {
            let m = model.build();
            assert!(m.triangle_count() > 4, "{model:?} is empty");
            assert_eq!(m.positions.len(), m.normals.len());
            assert_eq!(m.positions.len(), m.colors.len());
            assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
            for n in &m.normals {
                assert!((dot(*n, *n) - 1.0).abs() < 1e-3, "{model:?} has a bad normal");
            }
            let (lo, hi) = m.bounds();
            if model == Model::Ship {
                continue; // a vessel, not a building on a lot
            }
            let reach = if model == Model::Port { 1.4 } else { 0.5 };
            assert!(lo[0] >= -0.5 && hi[0] <= 0.5, "{model:?} too wide: {lo:?} {hi:?}");
            assert!(lo[2] >= -0.5 && hi[2] <= reach, "{model:?} too deep: {lo:?} {hi:?}");
            assert!(lo[1] >= -0.31, "{model:?} sinks: {lo:?}");
        }
    }

    #[test]
    fn faces_point_outward() {
        // For a closed convex box every normal points away from its centre.
        let mut m = Mesh::new();
        m.cuboid([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], rgb(1.0, 1.0, 1.0), rgb(1.0, 1.0, 1.0));
        for t in m.indices.chunks(3) {
            let c = scale(add(add(m.positions[t[0] as usize], m.positions[t[1] as usize]), m.positions[t[2] as usize]), 1.0 / 3.0);
            let n = m.normals[t[0] as usize];
            assert!(dot(n, sub(c, [0.5, 0.5, 0.5])) > 0.0);
            // and the winding agrees with the normal (counter-clockwise from outside)
            let w = cross(sub(m.positions[t[1] as usize], m.positions[t[0] as usize]), sub(m.positions[t[2] as usize], m.positions[t[0] as usize]));
            assert!(dot(w, n) > 0.0);
        }
    }

    #[test]
    fn model_ids_are_unique() {
        let all = Model::all();
        for (k, m) in all.iter().enumerate() {
            assert_eq!(m.id(), k);
        }
    }
}
