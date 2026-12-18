//! Airports and airfields (`era_world::air`): the field itself (drawn
//! over the whole site, eight units by two: the runway, taxiway and
//! apron), and the buildings stood on it at their own scale: the grass
//! field's hangar and office, each era's terminal, the control tower,
//! the parking garage; the windsock. And the planes, each era's: the
//! body, and its tail and cheatline in white, tinted with the airline's
//! colours (`LIVERIES`), level or climbing.

use super::*;

/// Field looks (`era_world::air::airport_look`), and the airfield's.
pub const FIELD_LOOKS: u8 = 4;
pub const AIRFIELD_LOOK: u8 = 4;
/// Plane eras: trimotor, twin-prop airliner, four-engine jet, twin jet,
/// and the light plane.
pub const PLANE_ERAS: u8 = 5;
pub const LIGHT_PLANE: u8 = 4;
/// Parts of a plane: the body; the tail and the cheatline (tinted).
pub const PLANE_PARTS: u8 = 3;

/// Each airline's colours: (tail, cheatline).
pub const LIVERIES: [([f32; 3], [f32; 3]); 12] = [
    ([0.55, 0.20, 0.62], [0.55, 0.20, 0.62]),
    ([0.10, 0.45, 0.42], [0.95, 0.60, 0.10]),
    ([0.15, 0.35, 0.75], [0.15, 0.35, 0.75]),
    ([0.62, 0.45, 0.70], [0.25, 0.25, 0.30]),
    ([0.25, 0.30, 0.45], [0.75, 0.78, 0.82]),
    ([0.20, 0.55, 0.25], [0.20, 0.55, 0.25]),
    ([0.70, 0.35, 0.15], [0.70, 0.35, 0.15]),
    ([0.95, 0.70, 0.10], [0.85, 0.25, 0.10]),
    ([0.72, 0.40, 0.18], [0.20, 0.20, 0.22]),
    ([0.80, 0.15, 0.15], [0.80, 0.15, 0.15]),
    ([0.80, 0.62, 0.30], [0.35, 0.25, 0.15]),
    ([0.60, 0.15, 0.35], [0.20, 0.35, 0.65]),
];

const GRASS_MOWN: Rgba = with([0.42, 0.58, 0.30, 1.0], mat::GRASS);
const STRIP: Rgba = with([0.50, 0.64, 0.34, 1.0], mat::GRASS);
const TARMAC: Rgba = with([0.30, 0.30, 0.31, 1.0], mat::ASPHALT);
const CONC_PAVE: Rgba = with([0.62, 0.61, 0.58, 1.0], mat::CONCRETE);
const PAINT_W: Rgba = with([0.92, 0.92, 0.88, 1.0], mat::PAINT);
const PAINT_Y: Rgba = with([0.90, 0.75, 0.20, 1.0], mat::PAINT);
const CORRUGATED: Rgba = with([0.62, 0.64, 0.66, 1.0], mat::METAL);
const DOOR_DARK: Rgba = with([0.30, 0.31, 0.33, 1.0], mat::METAL);
const BRICK_T: Rgba = with([0.62, 0.42, 0.32, 1.0], mat::BRICK);
const STUCCO_W: Rgba = with([0.88, 0.86, 0.80, 1.0], mat::STUCCO);
const GLASS_T: Rgba = with([0.30, 0.42, 0.50, 1.0], mat::GLASS);
const TAR_R: Rgba = with([0.26, 0.26, 0.27, 1.0], mat::TARROOF);
const WOOD_B: Rgba = with([0.52, 0.40, 0.28, 1.0], mat::PLANKS);
const RED_B: Rgba = with([0.62, 0.22, 0.16, 1.0], mat::PAINT);
const SILVER: Rgba = with([0.78, 0.80, 0.82, 1.0], mat::METAL);
const WHITE_P: Rgba = with([0.94, 0.94, 0.92, 1.0], mat::PAINT);
const DARK: Rgba = with([0.14, 0.15, 0.17, 1.0], mat::METAL);
const WIN_ROW: Rgba = with([0.12, 0.14, 0.18, 1.0], mat::GLASS);

/// Where things lie on an airport's site, in units from its front edge
/// (the street) back: the apron, taxiway and runway.
pub const APRON: (f32, f32) = (0.7, 1.12);
pub const RUNWAY: (f32, f32) = (1.24, 1.6);

/// The field, over the whole site (stretched eight by two, or four by
/// one for the airfield).
pub(crate) fn field(m: &mut Mesh, look: u8) {
    // From the front (+z) back, in units of the site's depth (2).
    let z = |d: f32| 0.5 - d / 2.0;
    let x0 = -0.495;
    let x1 = 0.495;
    if look == AIRFIELD_LOOK {
        // Four by one: a narrow strip, a little apron at the left.
        let zf = |d: f32| 0.5 - d;
        m.block(v(x0, 0.0, -0.495), v(x1, 0.004, 0.495), GRASS_MOWN);
        m.block(v(-0.48, 0.004, zf(0.75)), v(0.48, 0.008, zf(0.45)), TARMAC);
        m.block(v(-0.48, 0.004, zf(0.45)), v(-0.2, 0.008, zf(0.12)), TARMAC);
        for k in 0..18 {
            let x = -0.43 + k as f32 * 0.05;
            m.block(v(x, 0.008, zf(0.605)), v(x + 0.022, 0.0095, zf(0.595)), PAINT_W);
        }
        for e in [-0.47f32, 0.45] {
            for j in 0..4 {
                let zz = zf(0.5) - 0.05 * j as f32;
                m.block(v(e, 0.008, zz - 0.012), v(e + 0.02, 0.0095, zz), PAINT_W);
            }
        }
        return;
    }
    m.block(v(x0, 0.0, -0.495), v(x1, 0.004, 0.495), GRASS_MOWN);
    let (r0, r1) = (z(RUNWAY.0), z(RUNWAY.1));
    let mid = 0.5 * (r0 + r1);
    if look == 0 {
        // A mown strip with white markers along it, the apron cinders.
        m.block(v(-0.48, 0.004, r1), v(0.48, 0.006, r0), STRIP);
        for k in 0..13 {
            let x = -0.48 + k as f32 * 0.08;
            for zz in [r0, r1] {
                m.block(v(x, 0.006, zz - 0.006), v(x + 0.012, 0.012, zz + 0.006), PAINT_W);
            }
        }
        m.block(v(-0.48, 0.004, z(APRON.1)), v(-0.12, 0.006, z(APRON.0)), with([0.45, 0.42, 0.38, 1.0], mat::DIRT));
        return;
    }
    let pave = if look == 1 { CONC_PAVE } else { TARMAC };
    let wide = if look == 3 { 0.01 } else { 0.0 };
    m.block(v(-0.485, 0.004, r1 - wide), v(0.485, 0.008, r0 + wide), pave);
    // The taxiway and its links, and the apron at the terminal's end.
    let (t0, t1) = (z(APRON.1), z(RUNWAY.0 - 0.04));
    m.block(v(-0.47, 0.004, t1), v(0.4, 0.007, t0), CONC_PAVE);
    for x in [-0.42f32, 0.0, 0.36] {
        m.block(v(x, 0.004, r0), v(x + 0.04, 0.007, t1), CONC_PAVE);
    }
    m.block(v(-0.49, 0.004, z(APRON.1)), v(-0.02, 0.0075, z(APRON.0)), CONC_PAVE);
    // Centre dashes, thresholds, the taxiway's yellow line.
    for k in 0..30 {
        let x = -0.42 + k as f32 * 0.029;
        m.block(v(x, 0.008, mid - 0.003), v(x + 0.012, 0.0095, mid + 0.003), PAINT_W);
    }
    for e in [-0.48f32, 0.462] {
        for j in 0..6 {
            let zz = r1 + 0.012 + j as f32 * (r0 - r1 - 0.024) / 5.5;
            m.block(v(e, 0.008, zz), v(e + 0.016, 0.0095, zz + 0.012), PAINT_W);
        }
    }
    let ty = 0.5 * (t0 + t1);
    m.block(v(-0.47, 0.007, ty - 0.002), v(0.4, 0.0085, ty + 0.002), PAINT_Y);
    // Edge lights on the newer runways.
    if look >= 2 {
        for k in 0..25 {
            let x = -0.48 + k as f32 * 0.04;
            for zz in [r0 + wide + 0.004, r1 - wide - 0.004] {
                m.block(v(x, 0.004, zz - 0.002), v(x + 0.004, 0.014, zz + 0.002), with([0.95, 0.92, 0.70, 1.0], mat::LAMP));
            }
        }
    }
}

/// A hangar: the grass field's timber one (0), the steel barrel-roofed
/// hangar (1), an airfield's row of small T-hangars (2). Its doors face
/// +x (onto the apron) for 0 and 1.
pub(crate) fn hangar(m: &mut Mesh, k: u8) {
    match k {
        0 => {
            m.cuboid(v(-0.3, 0.0, -0.28), v(0.3, 0.2, 0.28), WOOD_B, WOOD_B);
            m.gable(-0.33, -0.3, 0.33, 0.3, 0.2, 0.12, false, with([0.36, 0.30, 0.26, 1.0], mat::SHINGLE), WOOD_B);
            m.quad_out(v(0.301, 0.0, -0.22), v(0.301, 0.0, 0.22), v(0.301, 0.18, 0.22), v(0.301, 0.18, -0.22), DOOR_DARK, v(0.0, 0.1, 0.0));
            m.block(v(0.3, 0.0, -0.005), v(0.306, 0.18, 0.005), WOOD_B);
        }
        1 => {
            // A barrel roof over the hall: arches in slices.
            let (x0, x1, h, r) = (-0.42, 0.42, 0.12, 0.3);
            m.cuboid(v(x0, 0.0, -r), v(x1, h, r), CORRUGATED, CORRUGATED);
            let n = 8;
            for i in 0..n {
                let (a0, a1) = (std::f32::consts::PI * i as f32 / n as f32, std::f32::consts::PI * (i + 1) as f32 / n as f32);
                let (z0, y0, z1, y1) = (r * a0.cos(), h + 0.6 * r * a0.sin(), r * a1.cos(), h + 0.6 * r * a1.sin());
                m.quad_out(v(x0, y0, z0), v(x1, y0, z0), v(x1, y1, z1), v(x0, y1, z1), CORRUGATED, v(0.0, h, 0.0));
                for x in [x0, x1] {
                    m.tri_out(v(x, h, 0.0), v(x, y0, z0), v(x, y1, z1), CORRUGATED, v(-x, h, 0.0));
                }
            }
            m.quad_out(v(x1 + 0.002, 0.0, -0.24), v(x1 + 0.002, 0.0, 0.24), v(x1 + 0.002, 0.22, 0.24), v(x1 + 0.002, 0.22, -0.24), DOOR_DARK, v(0.0, 0.1, 0.0));
            m.windows(v(x0, 0.0, -r), v(x1, h, r), 1, 6, 0, GLASS_T);
        }
        _ => {
            for i in 0..3 {
                let x = -0.36 + i as f32 * 0.3;
                m.cuboid(v(x - 0.13, 0.0, -0.18), v(x + 0.13, 0.11, 0.18), with([0.80, 0.80, 0.76, 1.0], mat::METAL), with([0.55, 0.30, 0.25, 1.0], mat::METAL));
                m.quad_out(v(x - 0.1, 0.0, 0.181), v(x + 0.1, 0.0, 0.181), v(x + 0.1, 0.09, 0.181), v(x - 0.1, 0.09, 0.181), DOOR_DARK, v(x, 0.05, 0.0));
            }
        }
    }
}

/// A terminal, its front (+z) on the street, the apron behind: the 1940s
/// brick terminal with its control cab (1), the jet age's glass hall (2),
/// the regional terminal with jet bridges (3); the grass field's office
/// and its little tower (0).
pub(crate) fn terminal(m: &mut Mesh, look: u8) {
    match look {
        0 => {
            m.cuboid(v(-0.2, 0.0, -0.12), v(0.2, 0.12, 0.12), STUCCO_W, TAR_R);
            m.windows(v(-0.2, 0.0, -0.12), v(0.2, 0.12, 0.12), 1, 3, 2, GLASS_T);
            door(m, 0.0, 0.12, 0.06, 0.09, RED_B);
            m.cuboid(v(0.1, 0.12, -0.06), v(0.2, 0.2, 0.04), STUCCO_W, TAR_R);
            m.cuboid(v(0.09, 0.2, -0.07), v(0.21, 0.26, 0.05), GLASS_T, TAR_R);
        }
        1 => {
            m.cuboid(v(-0.45, 0.0, -0.18), v(0.45, 0.14, 0.18), BRICK_T, TAR_R);
            m.windows(v(-0.45, 0.0, -0.18), v(0.45, 0.14, 0.18), 1, 9, 3, GLASS_T);
            m.cuboid(v(-0.12, 0.0, -0.14), v(0.12, 0.2, 0.2), STUCCO_W, TAR_R);
            door(m, 0.0, 0.2, 0.1, 0.11, GLASS_T);
            // The cab on its roof.
            m.cuboid(v(-0.06, 0.2, -0.08), v(0.06, 0.25, 0.04), STUCCO_W, STUCCO_W);
            m.cuboid(v(-0.07, 0.25, -0.09), v(0.07, 0.31, 0.05), GLASS_T, TAR_R);
            m.block(v(-0.09, 0.31, -0.11), v(0.09, 0.318, 0.07), STUCCO_W);
        }
        2 => {
            m.cuboid(v(-0.48, 0.0, -0.2), v(0.48, 0.16, 0.2), GLASS_T, with([0.80, 0.80, 0.78, 1.0], mat::CONCRETE));
            m.block(v(-0.5, 0.16, -0.22), v(0.5, 0.18, 0.24), with([0.86, 0.86, 0.84, 1.0], mat::CONCRETE));
            for k in 0..9 {
                let x = -0.44 + k as f32 * 0.11;
                m.block(v(x, 0.0, 0.2), v(x + 0.012, 0.16, 0.212), with([0.86, 0.86, 0.84, 1.0], mat::CONCRETE));
            }
            door(m, 0.0, 0.212, 0.12, 0.1, GLASS_T);
            // A canopy over the kerb.
            m.block(v(-0.25, 0.1, 0.212), v(0.25, 0.112, 0.3), with([0.85, 0.85, 0.82, 1.0], mat::CONCRETE));
        }
        _ => {
            m.cuboid(v(-0.48, 0.0, -0.22), v(0.48, 0.14, 0.22), with([0.82, 0.83, 0.84, 1.0], mat::METAL), with([0.72, 0.74, 0.76, 1.0], mat::METAL));
            m.cuboid(v(-0.4, 0.14, -0.2), v(0.4, 0.22, 0.12), GLASS_T, with([0.72, 0.74, 0.76, 1.0], mat::METAL));
            m.windows(v(-0.48, 0.0, -0.22), v(0.48, 0.14, 0.22), 1, 10, 4, GLASS_T);
            door(m, 0.0, 0.22, 0.14, 0.1, GLASS_T);
            m.block(v(-0.3, 0.1, 0.22), v(0.3, 0.112, 0.32), with([0.88, 0.88, 0.86, 1.0], mat::METAL));
            // Jet bridges out the back toward the apron.
            for x in [-0.3f32, 0.05, 0.36] {
                m.cuboid(v(x - 0.025, 0.07, -0.42), v(x + 0.025, 0.12, -0.22), with([0.75, 0.76, 0.78, 1.0], mat::METAL), with([0.65, 0.66, 0.68, 1.0], mat::METAL));
                m.block(v(x - 0.006, 0.0, -0.4), v(x + 0.006, 0.07, -0.388), DARK);
            }
        }
    }
}

/// The control tower (from the jet age): a shaft and its glass cab.
pub(crate) fn tower(m: &mut Mesh) {
    m.cuboid(v(-0.08, 0.0, -0.08), v(0.08, 0.12, 0.08), with([0.80, 0.80, 0.78, 1.0], mat::CONCRETE), TAR_R);
    m.cylinder(0.0, 0.0, 0.12, 0.42, 0.035, 10, with([0.84, 0.84, 0.82, 1.0], mat::CONCRETE), with([0.84, 0.84, 0.82, 1.0], mat::CONCRETE));
    m.cylinder(0.0, 0.0, 0.42, 0.44, 0.07, 10, with([0.84, 0.84, 0.82, 1.0], mat::CONCRETE), with([0.84, 0.84, 0.82, 1.0], mat::CONCRETE));
    m.cylinder(0.0, 0.0, 0.44, 0.5, 0.065, 10, GLASS_T, GLASS_T);
    m.cylinder(0.0, 0.0, 0.5, 0.515, 0.075, 10, TAR_R, TAR_R);
    m.beam(v(0.0, 0.515, 0.0), v(0.0, 0.58, 0.0), 0.004, DARK);
}

/// An airport multi-deck parking garage (built at 1:1 true world scale inside
/// [-0.46, 0.46] x [-0.30, 0.30]): open concrete decks with parapets, safety
/// rails, warm soffit lighting, sloped ramps, glass stair tower with a blue P,
/// painted stalls, and true-scale parked cars.
pub(crate) fn garage(m: &mut Mesh) {
    const DECKS: usize = 3;
    const H: f32 = 0.172;
    let top = DECKS as f32 * H;
    let (hx, hz) = (0.45f32, 0.29f32);
    let c = with([0.76, 0.75, 0.72, 1.0], mat::CONCRETE);
    let cap = with([0.84, 0.83, 0.80, 1.0], mat::CONCRETE);
    let ramp = with([0.52, 0.52, 0.50, 1.0], mat::CONCRETE);
    let blue = with([0.12, 0.34, 0.72, 1.0], mat::PAINT);
    let blue_lit = with([0.16, 0.44, 0.88, 1.0], mat::BACKLIT);
    let white_lit = with([0.98, 0.98, 0.96, 1.0], mat::BACKLIT);
    let lamp = with([1.0, 0.93, 0.72, 1.0], mat::LAMP);
    let pi = std::f32::consts::PI;
    // Apron & decks
    m.block(v(-hx - 0.02, 0.0, -hz - 0.01), v(hx + 0.02, 0.014, hz + 0.02), CONC_PAVE);
    for k in 0..=DECKS {
        let y = k as f32 * H;
        m.cuboid(v(-hx, (y - 0.016).max(0.0), -hz), v(hx, y + 0.008, hz), c, TARMAC);
        if k >= 1 {
            // Subtle warm ceiling light strips near the outer fascia of each deck
            let ly = y - 0.022;
            for x in [-0.26f32, 0.04, 0.30] {
                m.block(v(x - 0.06, ly, hz - 0.08), v(x + 0.06, y - 0.016, hz - 0.04), lamp);
                m.block(v(x - 0.06, ly, -hz + 0.04), v(x + 0.06, y - 0.016, -hz + 0.08), lamp);
            }
            // Parapets + coping + steel safety rail
            for (a, b) in [
                ((-hx, hz - 0.020), (hx, hz)),
                ((-hx, -hz), (hx, -hz + 0.020)),
                ((-hx, -hz), (-hx + 0.020, hz)),
                ((hx - 0.020, -hz), (hx, hz)),
            ] {
                m.block(v(a.0, y, a.1), v(b.0, y + 0.044, b.1), c);
                m.block(v(a.0 - 0.002, y + 0.044, a.1 - 0.002), v(b.0 + 0.002, y + 0.052, b.1 + 0.002), cap);
            }
            let ry = y + 0.070;
            m.block(v(-hx + 0.01, ry, hz - 0.014), v(0.24, ry + 0.006, hz - 0.007), DARK);
            m.block(v(-hx + 0.01, ry, -hz + 0.007), v(hx - 0.01, ry + 0.006, -hz + 0.014), DARK);
        }
    }
    // Perimeter columns
    for i in 0..4 {
        let x = -hx + 0.025 + (2.0 * hx - 0.05) * i as f32 / 3.0;
        for z in [-hz + 0.025, hz - 0.025] {
            m.block(v(x - 0.018, 0.0, z - 0.018), v(x + 0.018, top + 0.052, z + 0.018), c);
        }
    }
    // Sloped ramp along the front-left lane connecting decks
    for k in 0..DECKS {
        let y0 = k as f32 * H + 0.008;
        let y1 = (k + 1) as f32 * H + 0.008;
        let (xa, xb) = if k % 2 == 0 { (-0.36f32, 0.14f32) } else { (0.14f32, -0.36f32) };
        m.quad_out(v(xa, y0, 0.06), v(xa, y0, 0.24), v(xb, y1, 0.24), v(xb, y1, 0.06), ramp, v(0.0, y0 - 0.5, 0.15));
    }
    // True-scale parked cars on open decks & roof (4 bays across back row, clear of ramp & stair tower)
    for k in 1..=DECKS {
        let y = k as f32 * H + 0.008;
        for i in 0..4 {
            let x = -0.30 + 0.195 * i as f32;
            m.block(v(x - 0.097, y, -hz + 0.025), v(x - 0.093, y + 0.003, 0.01), PAINT_W);
            if (i * 3 + k * 2) % 4 != 0 || k == DECKS {
                let paint = LOT_CAR_PAINT[(i * 5 + k * 7 + 1) % LOT_CAR_PAINT.len()];
                let yaw = if (i + k) % 2 == 0 { 0.0 } else { pi };
                m.append(&motor::parked_car(((i + k) % 4) as u8, paint), yaw, v(x, y, -0.13));
            }
        }
    }
    // Roof ramp curb, two parallel front bays & rooftop light poles
    let ry = top + 0.008;
    m.block(v(-0.38, ry, 0.04), v(0.16, ry + 0.055, 0.065), c);
    for (i, x) in [-0.26f32, 0.04].into_iter().enumerate() {
        let paint = LOT_CAR_PAINT[(i * 7 + 4) % LOT_CAR_PAINT.len()];
        m.append(&motor::parked_car((i as u8 + 1) % 3, paint), std::f32::consts::FRAC_PI_2, v(x, ry, 0.17));
    }
    for lx in [-0.40f32, 0.40] {
        m.block(v(lx - 0.007, ry, -0.02), v(lx + 0.007, ry + 0.20, -0.006), DARK);
        m.block(v(lx - 0.024, ry + 0.195, -0.022), v(lx + 0.024, ry + 0.205, -0.004), lamp);
    }
    // Glass stair/elevator tower on front-right corner + blue P sign
    let (x0, x1, t) = (0.24, 0.46, top + 0.15);
    m.cuboid(v(x0, 0.0, 0.06), v(x1, t, hz + 0.01), c, cap);
    m.windows(v(x0, 0.0, 0.06), v(x1, t, hz + 0.01), DECKS, 2, 2, WINDOW);
    m.block(v(0.22, t, 0.16), v(0.46, t + 0.18, 0.22), blue);
    for (z, side) in [(0.221f32, 1.0f32), (0.159, -1.0)] {
        m.quad_out(v(0.225, t + 0.008, z), v(0.455, t + 0.008, z), v(0.455, t + 0.172, z), v(0.225, t + 0.172, z), blue_lit, v(0.34, t + 0.09, 0.19 - side * 0.1));
    }
    for (z, side) in [(0.224f32, 1.0f32), (0.156, -1.0)] {
        for (a, b, y0, y1) in [
            (-0.048f32, -0.024f32, 0.03f32, 0.155f32),
            (-0.024, 0.046, 0.130, 0.155),
            (-0.024, 0.046, 0.075, 0.098),
            (0.030, 0.054, 0.085, 0.145),
        ] {
            let (a, b) = (0.34 + side * a, 0.34 + side * b);
            m.quad_out(v(a, t + y0, z), v(b, t + y0, z), v(b, t + y1, z), v(a, t + y1, z), white_lit, v(0.34, t + 0.09, 0.19));
        }
    }
}

/// A windsock on its pole, streaming east (+x).
pub(crate) fn windsock(m: &mut Mesh) {
    m.beam(v(0.0, 0.0, 0.0), v(0.0, 0.3, 0.0), 0.004, PAINT_W);
    for k in 0..4 {
        let (a, b) = (k as f32 * 0.03, (k + 1) as f32 * 0.03);
        let (ra, rb) = (0.02 - 0.003 * k as f32, 0.02 - 0.003 * (k + 1) as f32);
        let col = if k % 2 == 0 { with([0.95, 0.45, 0.10, 1.0], mat::PAINT) } else { PAINT_W };
        m.quad_out(v(a, 0.3 - a * 0.3, -ra), v(b, 0.3 - b * 0.3, -rb), v(b, 0.3 - b * 0.3 + rb, 0.0), v(a, 0.3 - a * 0.3 + ra, 0.0), col, v(a, 0.0, 1.0));
        m.quad_out(v(a, 0.3 - a * 0.3, ra), v(b, 0.3 - b * 0.3, rb), v(b, 0.3 - b * 0.3 + rb, 0.0), v(a, 0.3 - a * 0.3 + ra, 0.0), col, v(a, 0.0, -1.0));
        m.quad_out(v(a, 0.3 - a * 0.3, -ra), v(b, 0.3 - b * 0.3, -rb), v(b, 0.3 - b * 0.3, rb), v(a, 0.3 - a * 0.3, ra), col, v(a, 1.0, 0.0));
    }
}

/// A body of revolution along z: (z, radius, centre height) from tail
/// to nose.
fn hull(m: &mut Mesh, prof: &[(f32, f32, f32)], segs: usize, color: Rgba) {
    let pt = |k: usize, (z, r, y): (f32, f32, f32)| {
        let a = k as f32 / segs as f32 * std::f32::consts::TAU;
        [r * a.cos(), y + r * a.sin(), z]
    };
    for w in prof.windows(2) {
        let inside = [0.0, 0.5 * (w[0].2 + w[1].2), 0.5 * (w[0].0 + w[1].0)];
        for k in 0..segs {
            m.quad_out(pt(k, w[0]), pt(k + 1, w[0]), pt(k + 1, w[1]), pt(k, w[1]), color, inside);
        }
    }
}

/// A flat wing panel: root at (x0, z0..z1), tip at (x1, tip z0..z1), at
/// height y, `t` thick.
fn wing(m: &mut Mesh, x0: f32, z0: f32, z1: f32, x1: f32, tz0: f32, tz1: f32, y: f32, t: f32, color: Rgba) {
    for s in [-1.0f32, 1.0] {
        let (a, b, c, d) = (v(s * x0, y, z0), v(s * x0, y, z1), v(s * x1, y, tz1), v(s * x1, y, tz0));
        let up = |p: V3| v(p[0], p[1] + t, p[2]);
        m.quad_out(up(a), up(b), up(c), up(d), color, v(s * 0.5 * (x0 + x1), y - 1.0, 0.5 * (z0 + z1)));
        m.quad_out(a, b, c, d, color, v(s * 0.5 * (x0 + x1), y + 1.0, 0.5 * (z0 + z1)));
        m.quad_out(b, c, up(c), up(b), color, v(s * 0.5 * (x0 + x1), y, z0 - 1.0));
        m.quad_out(a, d, up(d), up(a), color, v(s * 0.5 * (x0 + x1), y, z1 + 1.0));
        m.quad_out(c, d, up(d), up(c), color, v(0.0, y, 0.5 * (z0 + z1)));
    }
}

/// A propeller disc (blurred) facing +z at (x, y, z).
fn prop(m: &mut Mesh, x: f32, y: f32, z: f32, r: f32) {
    let n = 8;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        let p = |a: f32| v(x + r * a.cos(), y + r * a.sin(), z);
        m.tri_out(v(x, y, z), p(a0), p(a1), with([0.25, 0.25, 0.27, 1.0], mat::METAL), v(x, y, z - 1.0));
        m.tri_out(v(x, y, z), p(a0), p(a1), with([0.25, 0.25, 0.27, 1.0], mat::METAL), v(x, y, z + 1.0));
    }
}

/// An engine nacelle along z (a short hull) at (x, y), from z0 to z1.
fn nacelle(m: &mut Mesh, x: f32, y: f32, z0: f32, z1: f32, r: f32, color: Rgba) {
    let start = m.positions.len();
    hull(m, &[(z0, r * 0.7, y), (z0 + 0.3 * (z1 - z0), r, y), (z1, r * 0.9, y)], 8, color);
    for p in &mut m.positions[start..] {
        p[0] += x;
    }
}

/// Plane `era`'s `part` (0 body, 1 tail, 2 cheatline), nose to +z, about
/// a unit long; `climb` tilts its nose up.
pub(crate) fn plane(m: &mut Mesh, era: u8, part: u8, climb: bool) {
    let start = m.positions.len();
    let body = if era <= 1 { SILVER } else { WHITE_P };
    let (len, r, cy) = match era {
        0 => (0.8, 0.06, 0.09),
        1 => (0.9, 0.065, 0.08),
        2 => (1.0, 0.06, 0.08),
        3 => (0.95, 0.065, 0.085),
        _ => (0.7, 0.05, 0.12),
    };
    let (zt, zn) = (-0.5 * len, 0.5 * len);
    match part {
        0 => {
            hull(m, &[(zt, 0.012, cy + r * 0.6), (zt + 0.2 * len, r * 0.75, cy + r * 0.2), (0.0, r, cy), (zn - 0.12 * len, r, cy), (zn - 0.02, r * 0.55, cy - r * 0.15), (zn, 0.01, cy - r * 0.2)], 10, body);
            // The window line.
            for s in [-1.0f32, 1.0] {
                m.quad_out(v(s * (r + 0.002), cy + r * 0.25, zt + 0.28 * len), v(s * (r + 0.002), cy + r * 0.25, zn - 0.14 * len), v(s * (r + 0.002), cy + r * 0.45, zn - 0.14 * len), v(s * (r + 0.002), cy + r * 0.45, zt + 0.28 * len), WIN_ROW, v(0.0, cy, 0.0));
            }
            // The tailplane.
            wing(m, 0.0, zt + 0.02, zt + 0.14, 0.17, zt + 0.0, zt + 0.08, cy + r * 0.4, 0.008, body);
            match era {
                0 => {
                    // A high, thick wing; three engines, one in the nose.
                    wing(m, 0.0, -0.06, 0.1, 0.5, -0.03, 0.07, cy + r * 0.9, 0.018, body);
                    prop(m, 0.0, cy - r * 0.2, zn + 0.005, 0.06);
                    for s in [-1.0f32, 1.0] {
                        nacelle(m, s * 0.16, cy - 0.01, -0.02, 0.14, 0.03, body);
                        prop(m, s * 0.16, cy - 0.01, 0.145, 0.05);
                    }
                    // Fixed wheels.
                    for s in [-1.0f32, 1.0] {
                        m.beam(v(s * 0.06, cy - r, 0.05), v(s * 0.1, 0.02, 0.05), 0.006, DARK);
                        m.block(v(s * 0.1 - 0.008, 0.0, 0.03), v(s * 0.1 + 0.008, 0.04, 0.07), DARK);
                    }
                }
                1 => {
                    wing(m, 0.0, -0.06, 0.1, 0.52, -0.02, 0.05, cy - r * 0.5, 0.014, body);
                    for s in [-1.0f32, 1.0] {
                        nacelle(m, s * 0.18, cy - r * 0.4, -0.06, 0.16, 0.032, body);
                        prop(m, s * 0.18, cy - r * 0.4, 0.165, 0.065);
                        m.beam(v(s * 0.18, cy - r * 0.6, 0.06), v(s * 0.18, 0.01, 0.06), 0.006, DARK);
                    }
                }
                2 | 3 => {
                    // Swept wings, podded engines under them.
                    wing(m, 0.0, -0.12, 0.1, 0.5, -0.32, -0.24, cy - r * 0.5, 0.014, body);
                    let pods: &[f32] = if era == 2 { &[0.17, 0.33] } else { &[0.2] };
                    for &x in pods {
                        let zz = 0.06 - 0.44 * (x / 0.5);
                        for s in [-1.0f32, 1.0] {
                            nacelle(m, s * x, cy - r * 0.5 - 0.04, zz - 0.12, zz + 0.06, if era == 3 { 0.038 } else { 0.026 }, body);
                        }
                    }
                    for s in [-1.0f32, 1.0] {
                        m.beam(v(s * 0.08, cy - r * 0.8, -0.04), v(s * 0.08, 0.01, -0.04), 0.006, DARK);
                    }
                    m.beam(v(0.0, cy - r * 0.8, zn - 0.12), v(0.0, 0.01, zn - 0.12), 0.005, DARK);
                }
                _ => {
                    // The light plane: a high wing on struts, one prop.
                    wing(m, 0.0, -0.04, 0.12, 0.42, -0.03, 0.1, cy + r * 1.1, 0.012, body);
                    prop(m, 0.0, cy - r * 0.1, zn + 0.005, 0.07);
                    for s in [-1.0f32, 1.0] {
                        m.beam(v(s * 0.05, cy - r * 0.6, 0.06), v(s * 0.22, cy + r * 1.1, 0.04), 0.004, body);
                        m.beam(v(s * 0.05, cy - r, 0.05), v(s * 0.1, 0.015, 0.05), 0.005, DARK);
                        m.block(v(s * 0.1 - 0.007, 0.0, 0.035), v(s * 0.1 + 0.007, 0.03, 0.065), DARK);
                    }
                }
            }
        }
        1 => {
            // The fin, white, for the airline's colour: root from the
            // tail's end forward, its tip shorter and swept back.
            let top = cy + r + if era == 4 { 0.12 } else { 0.18 };
            let sweep = if era >= 2 { 0.07 } else { 0.02 };
            let base = cy + r * 0.5;
            let (rt, rl, tl, tt) = (zt + 0.01, zt + 0.17, zt + 0.1 - sweep, zt + 0.01 - sweep * 0.3);
            for s in [-1.0f32, 1.0] {
                let x = s * 0.006;
                m.quad_out(v(x, base, rt), v(x, base, rl), v(x, top, tl), v(x, top, tt), WHITE_P, v(-x, base, rt));
            }
            m.quad_out(v(-0.006, top, tt), v(0.006, top, tt), v(0.006, top, tl), v(-0.006, top, tl), WHITE_P, v(0.0, base, 0.5 * (tt + tl)));
            m.quad_out(v(-0.006, base, rl), v(0.006, base, rl), v(0.006, top, tl), v(-0.006, top, tl), WHITE_P, v(0.0, base, rt));
        }
        _ => {
            // The cheatline along each side under the windows, and a
            // pinstripe above them.
            for s in [-1.0f32, 1.0] {
                let x = s * (r + 0.003);
                m.quad_out(v(x, cy + r * 0.02, zt + 0.22 * len), v(x, cy + r * 0.02, zn - 0.04), v(x, cy + r * 0.2, zn - 0.04), v(x, cy + r * 0.2, zt + 0.22 * len), WHITE_P, v(0.0, cy, 0.0));
                m.quad_out(v(x, cy + r * 0.52, zt + 0.26 * len), v(x, cy + r * 0.52, zn - 0.12 * len), v(x, cy + r * 0.58, zn - 0.12 * len), v(x, cy + r * 0.58, zt + 0.26 * len), WHITE_P, v(0.0, cy, 0.0));
            }
        }
    }
    if climb {
        let (s, c) = (0.17f32).sin_cos();
        for p in &mut m.positions[start..] {
            let (y, z) = (p[1] - 0.08, p[2]);
            p[1] = 0.08 + y * c + z * s;
            p[2] = z * c - y * s;
        }
        for n in &mut m.normals[start..] {
            let (y, z) = (n[1], n[2]);
            n[1] = y * c + z * s;
            n[2] = z * c - y * s;
        }
    }
}
