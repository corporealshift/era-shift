//! Motor vehicles by era. Cars come in five eras of four bodies each
//! (`Model::Car(era * CAR_BODIES + body)`): the brass-era motorcars to
//! 1925, the thirties' fendered sedans to 1945, the fifties' finned
//! cruisers to 1964, the boxy seventies and eighties to 1994, and the
//! rounded cars, SUVs and minivans after. Lorries (`Model::Truck(era)`)
//! and locomotives (`Model::Locomotive(era)`) change with the years too.
//!
//! Each faces +Z and stands on y = 0. A car's body is built from its side
//! outline (`prism`) and a glasshouse on top (`glasshouse`), so the
//! silhouette reads at a distance: the upright thirties cabin, fins, the
//! flat three-box sedan, the tall SUV. The body's paint is `mat::BODY`,
//! which the traffic can repaint car by car (see `Instance::paint`).

use super::*;

pub const CAR_ERAS: u8 = 5;
pub const CAR_BODIES: u8 = 4;
/// Every car model: `Model::Car(0..CARS)`.
pub const CARS: u8 = CAR_ERAS * CAR_BODIES;
pub const TRUCK_ERAS: u8 = 4;
pub const LOCO_ERAS: u8 = 2;
pub const BUS_ERAS: u8 = 3;

/// The era of a bus built in `year`.
pub fn bus_era(year: i32) -> u8 {
    [1955, 1985].iter().filter(|&&y| year >= y).count() as u8
}

/// The era of a car built in `year`.
pub fn car_era(year: i32) -> u8 {
    [1926, 1946, 1965, 1995].iter().filter(|&&y| year >= y).count() as u8
}

/// The era of a lorry built in `year`.
pub fn truck_era(year: i32) -> u8 {
    [1936, 1961, 1991].iter().filter(|&&y| year >= y).count() as u8
}

/// Steam until 1950, diesel after.
pub fn loco_era(year: i32) -> u8 {
    if year < 1950 { 0 } else { 1 }
}

/// Where a vehicle's smoke or steam comes out (model space), if it makes
/// any: a steam engine's stack, a diesel's exhaust, an old lorry's or
/// motorcar's tailpipe.
pub fn exhaust(model: Model) -> Option<V3> {
    match model {
        Model::Locomotive(0) => Some([0.0, 0.31, 0.23]),
        Model::Locomotive(_) => Some([0.0, 0.215, 0.02]),
        Model::Truck(0) => Some([0.045, 0.03, -0.205]),
        Model::Truck(1) => Some([0.05, 0.03, -0.215]),
        Model::Truck(2) => Some([0.07, 0.24, 0.07]),
        Model::Truck(_) => Some([0.07, 0.25, 0.05]),
        Model::Car(c) if c / CAR_BODIES <= 1 => Some([0.03, 0.03, -0.13]),
        _ => None,
    }
}

/// A body paint (repainted per car by the traffic).
const fn body(r: f32, g: f32, b: f32) -> Rgba {
    with([r, g, b, 1.0], mat::BODY)
}

/// Each era's four bodies' own paint, as drawn without a repaint.
const PAINTS: [[Rgba; 4]; 4] = [
    [body(0.36, 0.12, 0.12), body(0.16, 0.26, 0.20), body(0.14, 0.18, 0.30), body(0.62, 0.55, 0.42)],
    [body(0.35, 0.68, 0.66), body(0.86, 0.56, 0.60), body(0.92, 0.84, 0.55), body(0.72, 0.16, 0.14)],
    [body(0.44, 0.29, 0.17), body(0.78, 0.62, 0.24), body(0.46, 0.50, 0.24), body(0.46, 0.11, 0.15)],
    [body(0.72, 0.73, 0.75), body(0.13, 0.19, 0.33), body(0.62, 0.09, 0.09), body(0.90, 0.90, 0.88)],
];

const CHROME: Rgba = with([0.80, 0.80, 0.78, 1.0], mat::METAL);
const DARK: Rgba = [0.08, 0.08, 0.09, 1.0];
const RUBBER: Rgba = [0.14, 0.14, 0.15, 1.0];
const CREAM: Rgba = with([0.94, 0.92, 0.86, 1.0], mat::PAINT);
const WHITEWALL: Rgba = [0.92, 0.92, 0.90, 1.0];
const WOODY: Rgba = with([0.62, 0.42, 0.24, 1.0], mat::PLANKS);
/// Amber turn signals: blink when the car turns (the surface shader).
const SIGNAL_LAMP: Rgba = with([0.95, 0.55, 0.10, 1.0], mat::SIGNAL);

/// A solid of constant section across x from x0 to x1: `prof` is its side
/// outline, (z, y) points in order round a shape every point of which can
/// be seen from `centre` (convex, or an arch over a wheel). Faces turned
/// up take `top`, the rest `side`.
fn prism_about(m: &mut Mesh, x0: f32, x1: f32, prof: &[(f32, f32)], (cz, cy): (f32, f32), side: Rgba, top: Rgba) {
    let n = prof.len();
    let inside = v(0.5 * (x0 + x1), cy, cz);
    for k in 0..n {
        let ((z0, y0), (z1, y1)) = (prof[k], prof[(k + 1) % n]);
        let (dz, dy) = (z1 - z0, y1 - y0);
        let len = (dz * dz + dy * dy).sqrt().max(1e-6);
        // How far the edge faces up, its normal turned away from the centre.
        let (nz, ny) = (dy / len, -dz / len);
        let away = nz * (0.5 * (z0 + z1) - cz) + ny * (0.5 * (y0 + y1) - cy) >= 0.0;
        let up = if away { ny } else { -ny };
        let col = if up > 0.55 { top } else { side };
        m.quad_out(v(x0, y0, z0), v(x1, y0, z0), v(x1, y1, z1), v(x0, y1, z1), col, inside);
    }
    for x in [x0, x1] {
        for k in 0..n {
            let (a, b) = (prof[k], prof[(k + 1) % n]);
            m.tri_out(v(x, cy, cz), v(x, a.1, a.0), v(x, b.1, b.0), side, inside);
        }
    }
}

/// `prism_about` a convex outline's middle.
fn prism(m: &mut Mesh, x0: f32, x1: f32, prof: &[(f32, f32)], side: Rgba, top: Rgba) {
    let n = prof.len() as f32;
    let c = prof.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    prism_about(m, x0, x1, prof, c, side, top);
}

/// `prism` across the whole width, -w to w.
fn hull(m: &mut Mesh, w: f32, prof: &[(f32, f32)], side: Rgba, top: Rgba) {
    prism(m, -w, w, prof, side, top);
}

/// A wing arching over a wheel at z (radius r) from x0 to x1: `lo` is how
/// far above the ground its ends come down, `len` its length.
#[allow(clippy::too_many_arguments)]
fn wing(m: &mut Mesh, x0: f32, x1: f32, z: f32, r: f32, lo: f32, len: f32, thick: f32, paint: Rgba) {
    let (h, top) = (2.0 * r + 0.008, 2.0 * r + 0.008 + thick);
    let (a, b) = (z - len / 2.0, z + len / 2.0);
    let prof = [
        (a, lo),
        (z - r * 0.85, r + 0.6 * (h - r)),
        (z, h),
        (z + r * 0.85, r + 0.6 * (h - r)),
        (b, lo),
        (b + 0.004, lo + 0.012),
        (z + r * 0.9, top - 0.002),
        (z - r * 0.9, top),
        (a - 0.002, lo + 0.014),
    ];
    prism_about(m, x0, x1, &prof, (z, 0.5 * (h + top)), paint, paint);
}

/// The glasshouse: glass all round from the waist (half-width w0 at
/// height y0, from z0 at the back to z1 at the front) up to the roof
/// (half-width w1 at y1, t0 to t1), the roof on top, and painted pillars
/// at its corners and at each z in `posts`.
fn glasshouse(m: &mut Mesh, (w0, y0, z0, z1): (f32, f32, f32, f32), (w1, y1, t0, t1): (f32, f32, f32, f32), roof: Rgba, posts: &[f32]) {
    let inside = v(0.0, 0.5 * (y0 + y1), 0.25 * (z0 + z1 + t0 + t1));
    m.quad_out(v(-w1, y1, t0), v(w1, y1, t0), v(w1, y1, t1), v(-w1, y1, t1), roof, inside);
    m.quad_out(v(-w0, y0, z1), v(w0, y0, z1), v(w1, y1, t1), v(-w1, y1, t1), CAR_GLASS, inside);
    m.quad_out(v(-w0, y0, z0), v(w0, y0, z0), v(w1, y1, t0), v(-w1, y1, t0), CAR_GLASS, inside);
    for sx in [-1.0f32, 1.0] {
        m.quad_out(v(sx * w0, y0, z0), v(sx * w0, y0, z1), v(sx * w1, y1, t1), v(sx * w1, y1, t0), CAR_GLASS, inside);
        // Pillars: a strip just outside the glass, from the waist up.
        let strip = |m: &mut Mesh, zb: f32, tb: f32, d: f32| {
            let o = sx * 0.0012;
            m.quad_out(v(sx * w0 + o, y0, zb - d), v(sx * w0 + o, y0, zb + d), v(sx * w1 + o, y1, tb + d), v(sx * w1 + o, y1, tb - d), roof, inside);
        };
        strip(m, z1 - 0.004, t1 - 0.004, 0.005);
        strip(m, z0 + 0.005, t0 + 0.005, 0.007);
        for &zb in posts {
            let f = (zb - z0) / (z1 - z0);
            strip(m, zb, t0 + (t1 - t0) * f, 0.005);
        }
    }
}

/// Four wheels at ±x, at z = back and front, radius r: rubber with a hub
/// cap (a white band round it for whitewalls).
fn four_wheels(m: &mut Mesh, x: f32, back: f32, front: f32, r: f32, hub: Rgba, whitewall: bool) {
    for z in [back, front] {
        for sx in [-x, x] {
            tyre(m, sx, z, r, 0.018, hub);
            if whitewall {
                let o = sx.signum() * 0.0095;
                m.cylinder_x(sx + o - 0.001, sx + o + 0.001, r, z, r * 0.75, 10, WHITEWALL, WHITEWALL);
                m.cylinder_x(sx + o * 1.12 - 0.001, sx + o * 1.12 + 0.001, r, z, r * 0.45, 8, hub, hub);
            }
        }
    }
}

/// Headlamps at ±x, a square or round-ish lamp facing +Z at z.
fn headlamps(m: &mut Mesh, x: f32, y: f32, z: f32, w: f32, h: f32) {
    for sx in [-x, x] {
        m.block(v(sx - w / 2.0, y, z - 0.004), v(sx + w / 2.0, y + h, z + 0.002), LAMP_GLOW);
    }
}

/// Turn signals at the four corners: amber blocks at the front (z1) and
/// back (z0), x out from the middle, at heights yf and yb.
fn signals(m: &mut Mesh, x: f32, z0: f32, yb: f32, z1: f32, yf: f32) {
    for sx in [-x, x] {
        m.block(v(sx - 0.006, yf, z1 - 0.003), v(sx + 0.006, yf + 0.008, z1 + 0.002), SIGNAL_LAMP);
        m.block(v(sx - 0.005, yb, z0 - 0.002), v(sx + 0.005, yb + 0.008, z0 + 0.003), SIGNAL_LAMP);
    }
}

/// Bumpers across the front and back.
fn bumpers(m: &mut Mesh, w: f32, back: f32, front: f32, y: f32, h: f32, col: Rgba) {
    m.block(v(-w, y, front - 0.004), v(w, y + h, front + 0.006), col);
    m.block(v(-w, y, back - 0.006), v(w, y + h, back + 0.004), col);
}

/// An open load bed behind a cab: floor, sides and tailgate, from z0 to z1.
fn load_bed(m: &mut Mesh, w: f32, y0: f32, y1: f32, z0: f32, z1: f32, paint: Rgba) {
    m.block(v(-w, y0, z0), v(w, y0 + 0.008, z1), DARK);
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-w, -w + 0.006) } else { (w - 0.006, w) };
        m.block(v(a, y0, z0), v(b, y1, z1), paint);
    }
    m.block(v(-w, y0, z0), v(w, y1, z0 + 0.006), paint);
    m.block(v(-w, y0, z1 - 0.006), v(w, y1, z1), paint);
}

pub(super) fn car(m: &mut Mesh, model: u8) {
    let (era, kind) = (model / CAR_BODIES, model % CAR_BODIES);
    if era == 0 {
        // The brass era: the tile game's motorcars (`super::car`).
        super::car(m, kind);
        return;
    }
    let paint = PAINTS[(era - 1) as usize % 4][kind as usize];
    match era {
        1 => thirties(m, kind, paint),
        2 => fifties(m, kind, paint),
        3 => boxy(m, kind, paint),
        _ => modern(m, kind, paint),
    }
    // Grounding undercarriage shadow pad just above the road.
    m.flat(-0.056, -0.145, 0.056, 0.145, 0.0025, [0.04, 0.04, 0.05, 1.0]);
}

/// 1926-45: upright cabins, long bonnets with a tall grille, sweeping
/// fenders over the wheels, running boards. Sedan, coupe, pickup and a
/// woody wagon.
fn thirties(m: &mut Mesh, kind: u8, paint: Rgba) {
    let w = 0.046;
    // Running boards between wings arching over each wheel.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-0.065, -w + 0.002) } else { (w - 0.002, 0.065) };
        m.block(v(a, 0.032, -0.062), v(b, 0.037, 0.052), DARK);
        wing(m, a, b, 0.078, 0.027, 0.036, 0.1, 0.012, paint);
        wing(m, a, b, -0.088, 0.027, 0.04, 0.078, 0.01, paint);
    }
    let back = if kind == 1 { -0.13 } else { -0.122 };
    // The body: bonnet in front, the boot behind (square for the woody).
    let (body_top, bonnet) = (0.094, 0.09);
    match kind {
        2 => {
            // Pickup: bonnet and cab, a bed behind.
            hull(m, w, &[(-0.03, 0.035), (0.13, 0.035), (0.136, 0.06), (0.128, bonnet), (0.04, body_top), (-0.03, body_top)], paint, paint);
            glasshouse(m, (w - 0.002, body_top, -0.03, 0.035), (w - 0.006, 0.148, -0.028, 0.022), paint, &[]);
            load_bed(m, w + 0.004, 0.04, 0.085, -0.125, -0.032, paint);
        }
        _ => {
            let tail: &[(f32, f32)] = if kind == 3 { &[(back, body_top), (back, 0.035)] } else { &[(back + 0.025, body_top), (back, 0.07), (back, 0.035)] };
            let prof: Vec<(f32, f32)> = [(0.13, 0.035), (0.136, 0.06), (0.128, bonnet), (0.04, body_top)].into_iter().chain(tail.iter().copied()).collect();
            hull(m, w, &prof, paint, paint);
            match kind {
                0 => glasshouse(m, (w - 0.002, body_top, -0.085, 0.035), (w - 0.006, 0.152, -0.072, 0.024), paint, &[-0.025]),
                1 => {
                    // Coupe: a short cabin set back, a fastback to the tail.
                    glasshouse(m, (w - 0.002, body_top, -0.06, 0.03), (w - 0.007, 0.142, -0.035, 0.016), paint, &[]);
                    hull(m, w - 0.002, &[(-0.122, body_top - 0.01), (-0.06, body_top), (-0.06, 0.14), (-0.075, 0.13)], paint, paint);
                }
                _ => {
                    // Woody: timber framed body behind the doors, a cream roof.
                    glasshouse(m, (w - 0.002, body_top, -0.118, 0.035), (w - 0.006, 0.15, -0.115, 0.024), CREAM, &[-0.07, -0.025]);
                    for sx in [-1.0f32, 1.0] {
                        let x = sx * (w + 0.001);
                        m.quad_out(v(x, 0.042, -0.118), v(x, 0.042, 0.03), v(x, body_top - 0.002, 0.03), v(x, body_top - 0.002, -0.118), WOODY, v(0.0, 0.06, -0.04));
                    }
                }
            }
        }
    }
    // The grille, tall and narrow, with its shell; headlamps on stalks.
    m.block(v(-0.022, 0.042, 0.13), v(0.022, 0.09, 0.138), CHROME);
    m.block(v(-0.016, 0.047, 0.137), v(0.016, 0.086, 0.14), darken(CHROME, 0.35));
    for sx in [-0.042f32, 0.042] {
        m.cylinder(sx, 0.112, 0.074, 0.09, 0.011, 8, CHROME, CHROME);
        m.block(v(sx - 0.008, 0.076, 0.118), v(sx + 0.008, 0.088, 0.124), LAMP_GLOW);
    }
    bumpers(m, 0.058, back - 0.004, 0.142, 0.036, 0.008, CHROME);
    tail_lamps(m, 0.036, 0.06, back - 0.002);
    if kind != 2 {
        // A spare on the back.
        m.cylinder_x(-0.004, 0.004, 0.065, back - 0.01, 0.022, 10, WHEEL, paint);
        m.cylinder_x(-0.018, 0.018, 0.065, back - 0.008, 0.001, 4, WHEEL, WHEEL);
    }
    four_wheels(m, 0.056, -0.088, 0.078, 0.027, CHROME, false);
}

/// 1946-64: long, low and wide, slab sides with a chrome spear, wrapround
/// glass, fins, two-tone roofs and whitewalls. Finned sedan, convertible,
/// station wagon and a rounded little compact.
fn fifties(m: &mut Mesh, kind: u8, paint: Rgba) {
    if kind == 3 {
        compact(m, paint);
        return;
    }
    let w = 0.054;
    let (back, front, waist) = (-0.155, 0.152, 0.084);
    // The wagon's waist runs on to the tail; the others' boots fall away.
    let deck = if kind == 2 { (back + 0.002, waist) } else { (-0.12, waist) };
    hull(m, w, &[(back, 0.032), (front, 0.032), (front + 0.004, 0.056), (front - 0.004, 0.08), (0.07, waist), deck, (back + 0.002, 0.078), (back - 0.003, 0.052)], paint, paint);
    // Fins along the tops of the rear wings, a red lamp in each tail.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-w, -w + 0.01) } else { (w - 0.01, w) };
        prism(m, a, b, &[(back + 0.002, 0.078), (-0.05, waist), (back - 0.002, 0.112)], paint, paint);
        m.block(v(sx * (w - 0.005) - 0.005, 0.08, back - 0.006), v(sx * (w - 0.005) + 0.005, 0.106, back + 0.002), TAIL_LAMP);
        // The chrome spear down the side.
        let x = sx * (w + 0.0012);
        m.quad_out(v(x, 0.062, back + 0.03), v(x, 0.062, front - 0.02), v(x, 0.066, front - 0.02), v(x, 0.066, back + 0.03), CHROME, v(0.0, 0.06, 0.0));
    }
    match kind {
        0 => glasshouse(m, (w - 0.003, waist, -0.078, 0.048), (w - 0.008, 0.128, -0.062, 0.012), CREAM, &[-0.018]),
        1 => {
            // Convertible: the top down behind the seats, a raked screen.
            let inside = v(0.0, 0.1, 0.0);
            m.quad_out(v(-w + 0.004, waist, 0.046), v(w - 0.004, waist, 0.046), v(w - 0.008, 0.118, 0.03), v(-w + 0.008, 0.118, 0.03), CAR_GLASS, inside);
            m.block(v(-w + 0.006, waist - 0.006, -0.09), v(w - 0.006, waist + 0.001, 0.04), with([0.70, 0.18, 0.16, 1.0], mat::PAINT));
            for z in [-0.06f32, 0.0] {
                m.block(v(-w + 0.008, waist, z - 0.012), v(w - 0.008, waist + 0.026, z), with([0.82, 0.80, 0.74, 1.0], mat::PAINT));
            }
            m.cylinder_x(-w + 0.006, w - 0.006, waist + 0.012, -0.105, 0.012, 8, CREAM, CREAM);
            driver(m, 0.022, waist - 0.004, 0.012, with([0.30, 0.42, 0.62, 1.0], mat::PAINT));
        }
        _ => {
            // Station wagon: the roof carried right back, a rack on it.
            glasshouse(m, (w - 0.003, waist, back + 0.012, 0.048), (w - 0.008, 0.13, back + 0.016, 0.012), CREAM, &[-0.018, -0.08]);
            for sx in [-0.03f32, 0.03] {
                m.block(v(sx - 0.002, 0.13, back + 0.03), v(sx + 0.002, 0.135, -0.01), CHROME);
            }
        }
    }
    // A wide chrome grille, lamps above its ends, chrome bumpers.
    m.block(v(-0.046, 0.04, front - 0.002), v(0.046, 0.06, front + 0.006), CHROME);
    m.block(v(-0.04, 0.044, front + 0.005), v(0.04, 0.057, front + 0.007), darken(CHROME, 0.4));
    headlamps(m, 0.04, 0.062, front + 0.002, 0.014, 0.013);
    signals(m, 0.05, back - 0.004, 0.06, front + 0.008, 0.046);
    bumpers(m, w + 0.004, back - 0.004, front + 0.006, 0.032, 0.012, CHROME);
    four_wheels(m, w - 0.008, -0.095, 0.092, 0.026, CHROME, true);
}

/// The fifties' rounded little import: a domed body on small wheels, the
/// engine behind.
fn compact(m: &mut Mesh, paint: Rgba) {
    let w = 0.042;
    hull(m, w, &[(-0.1, 0.03), (0.1, 0.03), (0.108, 0.05), (0.094, 0.07), (0.05, 0.078), (-0.06, 0.078), (-0.098, 0.068), (-0.108, 0.048)], paint, paint);
    glasshouse(m, (w - 0.002, 0.078, -0.06, 0.045), (w - 0.012, 0.118, -0.036, 0.008), paint, &[]);
    // The domed boot and bonnet ends, and round wings.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-w - 0.006, -w + 0.006) } else { (w - 0.006, w + 0.006) };
        prism(m, a, b, &[(0.04, 0.04), (0.1, 0.044), (0.095, 0.064), (0.066, 0.072), (0.048, 0.06)], paint, paint);
        prism(m, a, b, &[(-0.1, 0.044), (-0.04, 0.04), (-0.048, 0.06), (-0.066, 0.072), (-0.094, 0.064)], paint, paint);
    }
    headlamps(m, 0.034, 0.058, 0.098, 0.012, 0.012);
    signals(m, 0.026, -0.108, 0.062, 0.104, 0.05);
    bumpers(m, w + 0.004, -0.112, 0.11, 0.032, 0.008, CHROME);
    tail_lamps(m, 0.034, 0.05, -0.106);
    four_wheels(m, w - 0.004, -0.068, 0.068, 0.024, CHROME, false);
}

/// 1965-94: crisp three-box shapes, flat bonnets and boots, square
/// headlamps, black bumpers. Sedan, hatchback, wagon with wood-look sides
/// and a pickup.
fn boxy(m: &mut Mesh, kind: u8, paint: Rgba) {
    let w = 0.052;
    let (back, front, waist) = match kind {
        1 => (-0.118, 0.12, 0.08),
        3 => (-0.15, 0.142, 0.082),
        _ => (-0.145, 0.145, 0.08),
    };
    match kind {
        3 => {
            hull(m, w, &[(-0.02, 0.032), (front, 0.032), (front + 0.003, 0.05), (front, waist), (-0.02, waist)], paint, paint);
            glasshouse(m, (w - 0.002, waist, -0.02, 0.04), (w - 0.004, 0.13, -0.018, 0.02), paint, &[]);
            load_bed(m, w, 0.035, 0.08, back, -0.022, paint);
        }
        _ => {
            hull(m, w, &[(back, 0.032), (front, 0.032), (front + 0.003, 0.05), (front, waist), (back, waist), (back - 0.003, 0.05)], paint, paint);
            match kind {
                0 => glasshouse(m, (w - 0.002, waist, -0.072, 0.052), (w - 0.005, 0.127, -0.056, 0.022), paint, &[-0.012]),
                1 => glasshouse(m, (w - 0.002, waist, back + 0.01, 0.04), (w - 0.005, 0.128, back + 0.035, 0.008), paint, &[-0.02]),
                _ => {
                    glasshouse(m, (w - 0.002, waist, back + 0.006, 0.052), (w - 0.005, 0.13, back + 0.01, 0.022), paint, &[-0.012, -0.08]);
                    for sx in [-1.0f32, 1.0] {
                        let x = sx * (w + 0.001);
                        m.quad_out(v(x, 0.045, back + 0.012), v(x, 0.045, front - 0.03), v(x, waist - 0.008, front - 0.03), v(x, waist - 0.008, back + 0.012), WOODY, v(0.0, 0.06, 0.0));
                    }
                }
            }
        }
    }
    // A dark grille between square lamps; black bumpers; a band of tail
    // lamps across the back.
    m.block(v(-0.03, 0.048, front - 0.002), v(0.03, 0.068, front + 0.004), DARK);
    headlamps(m, 0.04, 0.05, front + 0.002, 0.018, 0.016);
    signals(m, 0.047, back - 0.002, 0.048, front + 0.002, 0.04);
    bumpers(m, w + 0.004, back - 0.003, front + 0.004, 0.03, 0.014, RUBBER);
    tail_lamps(m, 0.038, 0.058, back - 0.001);
    four_wheels(m, w - 0.008, back + 0.05, front - 0.05, 0.026, with([0.62, 0.62, 0.62, 1.0], mat::METAL), false);
}

/// 1995 on: rounded sedans, the SUV, the minivan and a small hatch.
fn modern(m: &mut Mesh, kind: u8, paint: Rgba) {
    let silver = with([0.70, 0.70, 0.72, 1.0], mat::METAL);
    match kind {
        0 => {
            // Rounded sedan: a raked screen, a short high boot.
            let (w, back, front, waist) = (0.052, -0.14, 0.142, 0.084);
            hull(m, w, &[(back, 0.032), (front, 0.032), (front + 0.004, 0.05), (front - 0.008, 0.07), (0.06, waist - 0.002), (back + 0.01, waist + 0.002), (back - 0.002, 0.07), (back - 0.004, 0.048)], paint, paint);
            glasshouse(m, (w - 0.003, waist - 0.002, -0.085, 0.062), (w - 0.012, 0.13, -0.052, 0.0), paint, &[-0.02]);
            headlamps(m, 0.036, 0.058, front - 0.004, 0.022, 0.01);
            signals(m, 0.044, back - 0.002, 0.056, front + 0.005, 0.045);
            bumpers(m, w, back - 0.004, front + 0.004, 0.032, 0.018, paint);
            tail_lamps(m, 0.036, 0.064, back - 0.003);
            four_wheels(m, w - 0.008, back + 0.042, front - 0.045, 0.027, silver, false);
        }
        1 => {
            // SUV: tall and square, big wheels, roof rails, a spare on the
            // tailgate.
            let (w, back, front, waist) = (0.056, -0.142, 0.14, 0.1);
            hull(m, w, &[(back, 0.04), (front, 0.04), (front + 0.003, 0.06), (front - 0.004, 0.088), (0.06, waist), (back, waist), (back - 0.002, 0.06)], paint, paint);
            glasshouse(m, (w - 0.002, waist, back + 0.004, 0.06), (w - 0.006, 0.168, back + 0.008, 0.024), paint, &[-0.02, -0.085]);
            for sx in [-0.04f32, 0.04] {
                m.block(v(sx - 0.003, 0.168, back + 0.02), v(sx + 0.003, 0.174, 0.01), DARK);
            }
            m.cylinder_x(-0.012, 0.012, 0.085, back - 0.012, 0.03, 10, WHEEL, paint);
            m.block(v(-0.05, 0.03, back + 0.03), v(0.05, 0.04, front - 0.03), DARK);
            m.block(v(-0.032, 0.06, front - 0.002), v(0.032, 0.085, front + 0.003), DARK);
            headlamps(m, 0.042, 0.07, front - 0.002, 0.018, 0.014);
            signals(m, 0.05, back - 0.002, 0.07, front, 0.06);
            bumpers(m, w + 0.002, back - 0.004, front + 0.004, 0.036, 0.02, RUBBER);
            tail_lamps(m, 0.046, 0.09, back - 0.002);
            four_wheels(m, w - 0.006, back + 0.045, front - 0.045, 0.034, silver, false);
        }
        2 => {
            // Minivan: one long sloping box, the bonnet running into the
            // screen, a sliding door's rail.
            let (w, back, front) = (0.055, -0.145, 0.145);
            hull(m, w, &[(back, 0.032), (front, 0.032), (front + 0.004, 0.05), (front - 0.01, 0.072), (0.09, 0.088), (back, 0.088), (back - 0.002, 0.05)], paint, paint);
            glasshouse(m, (w - 0.002, 0.088, back + 0.004, 0.09), (w - 0.006, 0.158, back + 0.01, 0.01), paint, &[0.02, -0.06]);
            headlamps(m, 0.038, 0.06, front - 0.004, 0.02, 0.01);
            signals(m, 0.047, back - 0.002, 0.06, front + 0.005, 0.045);
            bumpers(m, w, back - 0.004, front + 0.004, 0.032, 0.016, paint);
            tail_lamps(m, 0.046, 0.075, back - 0.003);
            four_wheels(m, w - 0.008, back + 0.042, front - 0.04, 0.027, silver, false);
        }
        _ => {
            // Small hatch: short, tall for its size, a steep tail.
            let (w, back, front, waist) = (0.048, -0.11, 0.112, 0.082);
            hull(m, w, &[(back, 0.032), (front, 0.032), (front + 0.004, 0.05), (front - 0.01, 0.07), (0.05, waist), (back, waist + 0.002), (back - 0.003, 0.05)], paint, paint);
            glasshouse(m, (w - 0.002, waist, back + 0.004, 0.05), (w - 0.01, 0.138, back + 0.014, -0.004), paint, &[-0.03]);
            headlamps(m, 0.034, 0.058, front - 0.006, 0.02, 0.01);
            signals(m, 0.04, back - 0.003, 0.058, front + 0.005, 0.045);
            bumpers(m, w, back - 0.004, front + 0.004, 0.032, 0.016, RUBBER);
            tail_lamps(m, 0.04, 0.07, back - 0.003);
            four_wheels(m, w - 0.008, back + 0.034, front - 0.036, 0.025, silver, false);
        }
    }
}

pub(super) fn truck(m: &mut Mesh, era: u8) {
    match era {
        0 => super::truck(m),
        1 => {
            // 1936-60: a rounded cab behind a long bonnet and flowing wings,
            // a stake body with a tarpaulin.
            let paint = body(0.58, 0.14, 0.12);
            let w = 0.062;
            m.cuboid(v(-0.05, 0.035, -0.215), v(0.05, 0.055, 0.2), DARK, DARK);
            hull(m, 0.04, &[(0.08, 0.055), (0.2, 0.055), (0.206, 0.085), (0.19, 0.118), (0.08, 0.122)], paint, paint);
            for sx in [-1.0f32, 1.0] {
                let (a, b) = if sx < 0.0 { (-w - 0.004, -0.038) } else { (0.038, w + 0.004) };
                wing(m, a, b, 0.14, 0.032, 0.05, 0.13, 0.016, paint);
            }
            m.block(v(-0.03, 0.06, 0.203), v(0.03, 0.112, 0.209), CHROME);
            m.block(v(-0.024, 0.065, 0.208), v(0.024, 0.108, 0.211), darken(CHROME, 0.4));
            headlamps(m, 0.05, 0.088, 0.17, 0.016, 0.014);
            // The cab, rounded over the top.
            hull(m, w, &[(0.0, 0.055), (0.085, 0.055), (0.085, 0.125), (0.075, 0.172), (0.01, 0.176), (0.0, 0.17)], paint, paint);
            m.quad_out(v(-0.052, 0.128, 0.086), v(0.052, 0.128, 0.086), v(0.05, 0.166, 0.078), v(-0.05, 0.166, 0.078), CAR_GLASS, v(0.0, 0.1, 0.0));
            for sx in [-1.0f32, 1.0] {
                let x = sx * (w + 0.001);
                m.quad_out(v(x, 0.125, 0.025), v(x, 0.125, 0.07), v(x, 0.165, 0.07), v(x, 0.165, 0.025), CAR_GLASS, v(0.0, 0.1, 0.04));
            }
            // Stake body and load.
            let wood = with([0.50, 0.38, 0.26, 1.0], mat::PLANKS);
            m.cuboid(v(-0.068, 0.055, -0.215), v(0.068, 0.066, -0.005), wood, wood);
            for k in 0..5 {
                let z = -0.21 + k as f32 * 0.05;
                for sx in [-0.068f32, 0.064] {
                    m.block(v(sx, 0.066, z), v(sx + 0.004, 0.125, z + 0.006), wood);
                }
            }
            for sx in [-0.068f32, 0.064] {
                m.block(v(sx, 0.118, -0.215), v(sx + 0.004, 0.125, -0.005), wood);
            }
            let tarp = with([0.42, 0.44, 0.34, 1.0], mat::STUCCO);
            m.cuboid(v(-0.06, 0.066, -0.2), v(0.06, 0.12, -0.015), tarp, tarp);
            bumpers(m, 0.066, -0.219, 0.212, 0.038, 0.01, CHROME);
            tail_lamps(m, 0.05, 0.045, -0.216);
            signals(m, 0.058, -0.217, 0.058, 0.172, 0.096);
            for (z, wd) in [(-0.15f32, 0.026f32), (0.14, 0.018)] {
                for sx in [-0.058f32, 0.058] {
                    tyre(m, sx, z, 0.032, wd, CHROME);
                }
            }
        }
        2 => {
            // 1961-90: a flat-fronted cab over the engine, a white box body
            // with a coloured band.
            let paint = body(0.85, 0.85, 0.82);
            let band = with([0.16, 0.34, 0.62, 1.0], mat::PAINT);
            m.cuboid(v(-0.05, 0.035, -0.23), v(0.05, 0.055, 0.2), DARK, DARK);
            m.cuboid(v(-0.064, 0.05, 0.09), v(0.064, 0.2, 0.2), paint, paint);
            m.quad_out(v(-0.058, 0.13, 0.2012), v(0.058, 0.13, 0.2012), v(0.058, 0.19, 0.2012), v(-0.058, 0.19, 0.2012), CAR_GLASS, v(0.0, 0.15, 0.1));
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0652;
                m.quad_out(v(x, 0.13, 0.15), v(x, 0.13, 0.195), v(x, 0.19, 0.195), v(x, 0.19, 0.15), CAR_GLASS, v(0.0, 0.15, 0.17));
            }
            m.block(v(-0.04, 0.062, 0.203), v(0.04, 0.09, 0.207), DARK);
            headlamps(m, 0.05, 0.07, 0.204, 0.016, 0.014);
            signals(m, 0.06, -0.232, 0.06, 0.205, 0.095);
            m.cuboid(v(-0.07, 0.055, -0.23), v(0.07, 0.235, 0.085), paint, with([0.75, 0.75, 0.73, 1.0], mat::METAL));
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0702;
                m.quad_out(v(x, 0.14, -0.22), v(x, 0.14, 0.075), v(x, 0.17, 0.075), v(x, 0.17, -0.22), band, v(0.0, 0.14, -0.07));
                // Corrugated cargo ribs & roof lip trim.
                let rx = sx * 0.0715;
                for k in 0..5 {
                    let z = -0.21 + k as f32 * 0.068;
                    m.block(v(rx.min(sx * 0.070), 0.06, z), v(rx.max(sx * 0.070), 0.23, z + 0.005), darken(paint, 0.9));
                }
            }
            // Roof wind deflector on cab.
            m.cuboid(v(-0.056, 0.20, 0.125), v(0.056, 0.228, 0.17), paint, paint);
            // A stack up behind the cab.
            m.cylinder(0.07, 0.07, 0.1, 0.24, 0.006, 6, CHROME, DARK);
            bumpers(m, 0.066, -0.234, 0.207, 0.036, 0.014, RUBBER);
            tail_lamps(m, 0.055, 0.06, -0.231);
            for (z, wd) in [(-0.16f32, 0.026f32), (0.15, 0.018)] {
                for sx in [-0.058f32, 0.058] {
                    tyre(m, sx, z, 0.032, wd, with([0.62, 0.62, 0.62, 1.0], mat::METAL));
                }
            }
        }
        _ => {
            // 1991 on: a short sloping bonnet, a big white box with a
            // coloured band.
            let paint = body(0.90, 0.90, 0.90);
            let band = with([0.78, 0.22, 0.12, 1.0], mat::PAINT);
            m.cuboid(v(-0.05, 0.035, -0.235), v(0.05, 0.055, 0.21), DARK, DARK);
            hull(m, 0.064, &[(0.08, 0.05), (0.215, 0.05), (0.22, 0.075), (0.21, 0.11), (0.165, 0.125), (0.13, 0.2), (0.08, 0.2)], paint, paint);
            m.quad_out(v(-0.058, 0.13, 0.163), v(0.058, 0.13, 0.163), v(0.058, 0.19, 0.134), v(-0.058, 0.19, 0.134), CAR_GLASS, v(0.0, 0.1, 0.1));
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0652;
                m.quad_out(v(x, 0.13, 0.095), v(x, 0.13, 0.155), v(x, 0.185, 0.135), v(x, 0.185, 0.095), CAR_GLASS, v(0.0, 0.15, 0.12));
            }
            m.block(v(-0.04, 0.06, 0.218), v(0.04, 0.09, 0.222), DARK);
            headlamps(m, 0.048, 0.08, 0.214, 0.022, 0.012);
            signals(m, 0.058, -0.237, 0.06, 0.218, 0.07);
            m.cuboid(v(-0.07, 0.055, -0.235), v(0.07, 0.25, 0.075), paint, with([0.82, 0.82, 0.80, 1.0], mat::METAL));
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0702;
                m.quad_out(v(x, 0.07, -0.225), v(x, 0.07, 0.065), v(x, 0.1, 0.065), v(x, 0.1, -0.225), band, v(0.0, 0.14, -0.07));
                let rx = sx * 0.0715;
                for k in 0..5 {
                    let z = -0.22 + k as f32 * 0.068;
                    m.block(v(rx.min(sx * 0.070), 0.105, z), v(rx.max(sx * 0.070), 0.245, z + 0.004), darken(paint, 0.9));
                }
            }
            // Aerodynamic roof fairing on cab.
            m.cuboid(v(-0.058, 0.20, 0.085), v(0.058, 0.24, 0.135), paint, paint);
            m.cylinder(0.07, 0.05, 0.09, 0.25, 0.006, 6, CHROME, DARK);
            bumpers(m, 0.066, -0.239, 0.222, 0.036, 0.016, RUBBER);
            tail_lamps(m, 0.055, 0.065, -0.236);
            for (z, wd) in [(-0.165f32, 0.026f32), (0.165, 0.018)] {
                for sx in [-0.058f32, 0.058] {
                    tyre(m, sx, z, 0.033, wd, with([0.70, 0.70, 0.72, 1.0], mat::METAL));
                }
            }
        }
    }
    // Grounding undercarriage shadow pad under trucks.
    m.flat(-0.064, -0.215, 0.064, 0.195, 0.0025, [0.04, 0.04, 0.05, 1.0]);
}

/// Transit buses across three motor-age eras: 1925-54 classic coach,
/// 1955-84 streamlined transit bus, 1985+ modern low-floor city bus.
pub(super) fn bus(m: &mut Mesh, era: u8) {
    let dest = with([1.0, 0.78, 0.32, 1.0], mat::BACKLIT);
    match era {
        0 => {
            // Classic 1925-54 coach: warm cream roof, forest-green body, slight nose.
            let body_c = with([0.16, 0.36, 0.24, 1.0], mat::PAINT);
            let roof_c = CREAM;
            let band = with([0.82, 0.64, 0.24, 1.0], mat::PAINT);
            m.cuboid(v(-0.058, 0.035, -0.22), v(0.058, 0.052, 0.21), DARK, DARK);
            hull(m, 0.064, &[(-0.22, 0.05), (0.21, 0.05), (0.215, 0.095), (0.19, 0.125), (-0.22, 0.125)], body_c, body_c);
            hull(m, 0.062, &[(-0.215, 0.125), (0.185, 0.125), (0.175, 0.185), (0.15, 0.205), (-0.195, 0.205), (-0.215, 0.185)], roof_c, roof_c);
            m.quad_out(v(-0.054, 0.13, 0.186), v(0.054, 0.13, 0.186), v(0.052, 0.182, 0.176), v(-0.052, 0.182, 0.176), CAR_GLASS, v(0.0, 0.14, 0.0));
            m.block(v(-0.036, 0.184, 0.165), v(0.036, 0.200, 0.178), dest);
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.063;
                m.quad_out(v(x, 0.112, -0.205), v(x, 0.112, 0.165), v(x, 0.126, 0.165), v(x, 0.126, -0.205), band, v(0.0, 0.12, 0.0));
                for k in 0..5 {
                    let z = -0.185 + k as f32 * 0.072;
                    m.quad_out(v(x, 0.134, z), v(x, 0.134, z + 0.052), v(x, 0.178, z + 0.052), v(x, 0.178, z), CAR_GLASS, v(0.0, 0.15, z + 0.025));
                }
            }
            headlamps(m, 0.048, 0.072, 0.213, 0.015, 0.014);
            tail_lamps(m, 0.050, 0.068, -0.221);
            signals(m, 0.058, -0.221, 0.068, 0.212, 0.072);
            bumpers(m, 0.066, -0.224, 0.219, 0.036, 0.014, CHROME);
            for z in [-0.14f32, 0.13] {
                for sx in [-0.058f32, 0.058] {
                    tyre(m, sx, z, 0.032, 0.022, CHROME);
                }
            }
        }
        1 => {
            // 1955-84 streamlined GM/New Look transit bus: silver-grey ribbed skirt, cobalt blue stripe, cream roof.
            let body_c = with([0.76, 0.78, 0.80, 1.0], mat::METAL);
            let stripe = with([0.14, 0.34, 0.62, 1.0], mat::PAINT);
            m.cuboid(v(-0.06, 0.034, -0.24), v(0.06, 0.05, 0.24), DARK, DARK);
            hull(m, 0.066, &[(-0.24, 0.05), (0.24, 0.05), (0.245, 0.12), (0.23, 0.20), (0.21, 0.212), (-0.22, 0.212), (-0.24, 0.195)], body_c, CREAM);
            m.quad_out(v(-0.058, 0.125, 0.242), v(0.058, 0.125, 0.242), v(0.056, 0.188, 0.232), v(-0.056, 0.188, 0.232), CAR_GLASS, v(0.0, 0.15, 0.0));
            m.block(v(-0.04, 0.190, 0.224), v(0.04, 0.208, 0.234), dest);
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.067;
                m.quad_out(v(x, 0.095, -0.23), v(x, 0.095, 0.225), v(x, 0.12, 0.225), v(x, 0.12, -0.23), stripe, v(0.0, 0.11, 0.0));
                for k in 0..6 {
                    let z = -0.21 + k as f32 * 0.072;
                    m.quad_out(v(x, 0.128, z), v(x, 0.128, z + 0.055), v(x, 0.182, z + 0.055), v(x, 0.182, z), CAR_GLASS, v(0.0, 0.15, z + 0.025));
                }
            }
            // Rooftop ventilation hatches.
            m.block(v(-0.04, 0.212, -0.10), v(0.04, 0.224, 0.04), DARK);
            headlamps(m, 0.050, 0.070, 0.242, 0.018, 0.012);
            tail_lamps(m, 0.052, 0.070, -0.241);
            signals(m, 0.060, -0.242, 0.070, 0.243, 0.070);
            bumpers(m, 0.068, -0.245, 0.247, 0.034, 0.016, CHROME);
            for z in [-0.15f32, 0.15] {
                for sx in [-0.060f32, 0.060] {
                    tyre(m, sx, z, 0.032, 0.022, CHROME);
                }
            }
        }
        _ => {
            // 1985+ modern low-floor city bus: crisp white & teal livery, panoramic glass, roof AC pod.
            let body_c = with([0.92, 0.93, 0.94, 1.0], mat::PAINT);
            let livery = with([0.12, 0.46, 0.44, 1.0], mat::PAINT);
            m.cuboid(v(-0.06, 0.030, -0.25), v(0.06, 0.046, 0.25), DARK, DARK);
            hull(m, 0.068, &[(-0.25, 0.044), (0.25, 0.044), (0.255, 0.11), (0.245, 0.208), (0.225, 0.218), (-0.24, 0.218), (-0.25, 0.20)], body_c, body_c);
            m.quad_out(v(-0.060, 0.105, 0.251), v(0.060, 0.105, 0.251), v(0.058, 0.192, 0.244), v(-0.058, 0.192, 0.244), CAR_GLASS, v(0.0, 0.15, 0.0));
            m.block(v(-0.044, 0.194, 0.236), v(0.044, 0.212, 0.246), dest);
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.069;
                m.quad_out(v(x, 0.065, -0.24), v(x, 0.065, 0.235), v(x, 0.10, 0.235), v(x, 0.10, -0.24), livery, v(0.0, 0.08, 0.0));
                m.quad_out(v(x, 0.112, -0.23), v(x, 0.112, 0.225), v(x, 0.188, 0.225), v(x, 0.188, -0.23), CAR_GLASS, v(0.0, 0.15, 0.0));
            }
            // Rooftop HVAC & CNG pod.
            m.cuboid(v(-0.048, 0.218, -0.14), v(0.048, 0.242, 0.06), livery, body_c);
            headlamps(m, 0.052, 0.064, 0.252, 0.022, 0.012);
            tail_lamps(m, 0.054, 0.072, -0.251);
            signals(m, 0.062, -0.252, 0.064, 0.253, 0.064);
            bumpers(m, 0.070, -0.256, 0.257, 0.032, 0.016, RUBBER);
            for z in [-0.16f32, 0.16] {
                for sx in [-0.060f32, 0.060] {
                    tyre(m, sx, z, 0.032, 0.022, with([0.74, 0.75, 0.76, 1.0], mat::METAL));
                }
            }
        }
    }
    m.flat(-0.064, -0.23, 0.064, 0.22, 0.0025, [0.04, 0.04, 0.05, 1.0]);
}

pub(super) fn locomotive(m: &mut Mesh, era: u8) {
    if era == 0 {
        super::locomotive(m);
        return;
    }
    // A diesel road switcher: a long hood behind the cab, a short nose in
    // front, walkways with handrails, two three-axle trucks.
    let paint = with([0.20, 0.24, 0.42, 1.0], mat::PAINT);
    let stripe = with([0.92, 0.74, 0.18, 1.0], mat::PAINT);
    let grey = with([0.36, 0.37, 0.39, 1.0], mat::METAL);
    m.cuboid(v(-0.075, 0.045, -0.31), v(0.075, 0.068, 0.31), DARK, grey); // frame and walkway
    m.cuboid(v(-0.05, 0.068, -0.29), v(0.05, 0.19, 0.12), paint, grey); // long hood
    m.cuboid(v(-0.07, 0.068, 0.12), v(0.07, 0.25, 0.215), paint, grey); // cab
    m.cuboid(v(-0.072, 0.25, 0.115), v(0.072, 0.258, 0.22), grey, grey);
    m.cuboid(v(-0.045, 0.068, 0.215), v(0.045, 0.165, 0.295), paint, grey); // short nose
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.0705;
        m.quad_out(v(x, 0.18, 0.13), v(x, 0.18, 0.205), v(x, 0.235, 0.205), v(x, 0.235, 0.13), CAR_GLASS, v(0.0, 0.2, 0.17));
        let hx = sx * 0.0505;
        m.quad_out(v(hx, 0.1, -0.285), v(hx, 0.1, 0.115), v(hx, 0.112, 0.115), v(hx, 0.112, -0.285), stripe, v(0.0, 0.13, -0.08));
        let nx = sx * 0.0455;
        m.quad_out(v(nx, 0.1, 0.215), v(nx, 0.1, 0.29), v(nx, 0.112, 0.29), v(nx, 0.112, 0.215), stripe, v(0.0, 0.13, 0.25));
        // Handrails along the walkway.
        let rx = sx * 0.07;
        m.beam(v(rx, 0.13, -0.3), v(rx, 0.13, 0.115), 0.0025, stripe);
        for z in [-0.3f32, -0.17, -0.04, 0.09] {
            m.beam(v(rx, 0.068, z), v(rx, 0.13, z), 0.0022, stripe);
        }
    }
    m.quad_out(v(-0.06, 0.18, 0.2155), v(0.06, 0.18, 0.2155), v(0.06, 0.235, 0.2155), v(-0.06, 0.235, 0.2155), CAR_GLASS, v(0.0, 0.2, 0.17));
    m.block(v(-0.012, 0.14, 0.294), v(0.012, 0.158, 0.3), LAMP_GLOW);
    m.block(v(-0.06, 0.07, 0.3), v(0.06, 0.09, 0.31), stripe); // pilot
    // Exhaust stacks and fans on the hood.
    m.cylinder(0.0, 0.02, 0.19, 0.205, 0.012, 8, DARK, DARK);
    for z in [-0.22f32, -0.12] {
        m.cylinder(0.0, z, 0.19, 0.196, 0.035, 10, grey, DARK);
    }
    // Trucks: a frame and three axles each.
    for zc in [-0.2f32, 0.2] {
        m.block(v(-0.066, 0.02, zc - 0.075), v(0.066, 0.045, zc + 0.075), DARK);
        wheels(m, 0.06, &[zc - 0.05, zc, zc + 0.05], 0.022);
    }
}
