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
use crate::mesh::Motion;

pub const CAR_ERAS: u8 = 5;
pub const CAR_BODIES: u8 = 4;
/// Every car model: `Model::Car(0..CARS)`.
pub const CARS: u8 = CAR_ERAS * CAR_BODIES;
pub const TRUCK_ERAS: u8 = 4;
pub const LOCO_ERAS: u8 = 4;
pub const BOXCARS: u8 = 12;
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

/// Four locomotive eras: 1885–1924 American 4-4-0 steam, 1925–49 heavy
/// streamlined 4-6-2 Pacific steam, 1950–84 streamlined F7 diesel, 1985+ modern
/// wide-cab freight diesel.
pub fn loco_era(year: i32) -> u8 {
    [1925, 1950, 1985].iter().filter(|&&y| year >= y).count() as u8
}

/// Where a vehicle's smoke or steam comes out (model space), if it makes
/// any: a steam engine's stack, a diesel's exhaust, an old lorry's or
/// motorcar's tailpipe.
pub fn exhaust(model: Model) -> Option<V3> {
    match model {
        Model::Locomotive(0) => Some([0.0, 0.31, 0.225]),
        Model::Locomotive(1) => Some([0.0, 0.275, 0.235]),
        Model::Locomotive(2) => Some([0.0, 0.242, -0.02]),
        Model::Locomotive(_) => Some([0.0, 0.248, -0.02]),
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

const CHROME: Rgba = with([0.84, 0.84, 0.82, 1.0], mat::METAL);
const BRASS: Rgba = with([0.82, 0.66, 0.28, 1.0], mat::METAL);
const SILVER: Rgba = with([0.74, 0.75, 0.77, 1.0], mat::METAL);
const DARK: Rgba = [0.08, 0.08, 0.09, 1.0];
const TIRE: Rgba = [0.11, 0.11, 0.12, 1.0];
const RUBBER: Rgba = [0.15, 0.15, 0.16, 1.0];
const TRIM_DARK: Rgba = with([0.14, 0.14, 0.15, 1.0], mat::PAINT);
const CREAM: Rgba = with([0.94, 0.92, 0.86, 1.0], mat::PAINT);
const WHITEWALL: Rgba = [0.92, 0.92, 0.90, 1.0];
const WOODY: Rgba = with([0.60, 0.40, 0.22, 1.0], mat::PLANKS);
const WOOD_TRIM: Rgba = with([0.76, 0.58, 0.34, 1.0], mat::PLANKS);
const LEATHER: Rgba = with([0.38, 0.22, 0.13, 1.0], mat::STUCCO);
const BLACK_PAINT: Rgba = with([0.09, 0.09, 0.10, 1.0], mat::PAINT);
const PLATE_BG: Rgba = with([0.92, 0.90, 0.80, 1.0], mat::PAINT);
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

/// A smoothly curved wing arching over a wheel at z (radius r) from x0 to x1.
#[allow(clippy::too_many_arguments)]
fn wing(m: &mut Mesh, x0: f32, x1: f32, z: f32, r: f32, lo: f32, len: f32, thick: f32, paint: Rgba) {
    let from_v = m.vertex_count();
    let h = 2.0 * r + 0.008;
    let top = h + thick;
    let (a, b) = (z - len * 0.5, z + len * 0.5);
    let inner = [
        (a, lo),
        (z - r * 1.05, lo + 0.55 * (h - lo)),
        (z - r * 0.65, r + 0.86 * (h - r)),
        (z, h),
        (z + r * 0.65, r + 0.86 * (h - r)),
        (z + r * 1.05, lo + 0.55 * (h - lo)),
        (b, lo),
    ];
    let outer = [
        (b + 0.003, lo + 0.009),
        (z + r * 1.12, lo + 0.58 * (top - lo)),
        (z + r * 0.72, r + 0.88 * (top - r)),
        (z, top),
        (z - r * 0.72, r + 0.88 * (top - r)),
        (z - r * 1.12, lo + 0.58 * (top - lo)),
        (a - 0.003, lo + 0.009),
    ];
    let mut prof = Vec::with_capacity(inner.len() + outer.len());
    prof.extend_from_slice(&inner);
    prof.extend_from_slice(&outer);
    prism_about(m, x0, x1, &prof, (z, 0.5 * (h + top)), paint, paint);
    m.smooth_normals_range(from_v, 0.45);
}

// ------------------------------------------------ sculpted 3D car builders

/// Cross-section station of a lofted vehicle body along Z (ordered back to front).
#[derive(Clone, Copy)]
struct Station {
    z: f32,
    y_bot: f32,
    w_bot: f32,
    y_mid: f32,
    w_mid: f32,
    y_top: f32,
    w_top: f32,
    y_crown: f32,
}

impl Station {
    fn ring(self) -> [V3; 8] {
        [
            v(0.0, self.y_bot, self.z),
            v(self.w_bot, self.y_bot, self.z),
            v(self.w_mid, self.y_mid, self.z),
            v(self.w_top, self.y_top, self.z),
            v(0.0, self.y_crown, self.z),
            v(-self.w_top, self.y_top, self.z),
            v(-self.w_mid, self.y_mid, self.z),
            v(-self.w_bot, self.y_bot, self.z),
        ]
    }
}

/// Multi-station 3D lofted body shell with tucked rocker panels, curved flanks,
/// crowned hood/deck, tapered nose & tail, and smooth clearcoat normals.
fn loft_body(m: &mut Mesh, stations: &[Station], side: Rgba, top: Rgba, smooth_cos: f32) {
    if stations.len() < 2 {
        return;
    }
    let from_v = m.vertex_count();
    for pair in stations.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let ra = a.ring();
        let rb = b.ring();
        let inside = v(
            0.0,
            0.25 * (a.y_bot + a.y_top + b.y_bot + b.y_top),
            0.5 * (a.z + b.z),
        );
        for k in 0..8 {
            let kn = (k + 1) % 8;
            let col = match k {
                0 | 7 => DARK,
                3 | 4 => top,
                _ => side,
            };
            m.quad_out(ra[k], ra[kn], rb[kn], rb[k], col, inside);
        }
    }
    // Rear cap
    let a = stations[0];
    let ra = a.ring();
    let cy_a = 0.5 * (a.y_bot + a.y_top);
    let inside_a = v(0.0, cy_a, a.z + 0.05);
    for k in 0..8 {
        m.tri_out(v(0.0, cy_a, a.z), ra[k], ra[(k + 1) % 8], side, inside_a);
    }
    // Front cap
    let b = stations[stations.len() - 1];
    let rb = b.ring();
    let cy_b = 0.5 * (b.y_bot + b.y_top);
    let inside_b = v(0.0, cy_b, b.z - 0.05);
    for k in 0..8 {
        m.tri_out(v(0.0, cy_b, b.z), rb[k], rb[(k + 1) % 8], side, inside_b);
    }
    m.smooth_normals_range(from_v, smooth_cos);
}

/// Sculpted greenhouse with gently curved windscreen & rear glass, crowned roof,
/// solid 3D painted A/B/C(/D) pillars, window surround trim, and optional wing mirrors.
struct Cabin<'a> {
    z0: f32,
    z1: f32,
    t0: f32,
    t1: f32,
    w0: f32,
    w1: f32,
    y0: f32,
    y1: f32,
    crown: f32,
    curve_f: f32,
    curve_b: f32,
    roof_col: Rgba,
    pillar_col: Rgba,
    trim_col: Rgba,
    posts: &'a [f32],
    pillar_r: f32,
    mirrors: Option<(f32, f32, Rgba)>,
}

fn sculpted_cabin(m: &mut Mesh, c: &Cabin<'_>) {
    let inside = v(0.0, 0.5 * (c.y0 + c.y1), 0.25 * (c.z0 + c.z1 + c.t0 + c.t1));
    // Slightly inset glass core so the 3D pillars and roof rail frame it cleanly.
    let gw0 = c.w0 - 0.0022;
    let gw1 = c.w1 - 0.0018;
    let gy1 = c.y1 - 0.0015;
    let from_g = m.vertex_count();
    // Curved 2-panel windscreen (gently bowed forward at centerline).
    let wf_m = v(0.0, c.y0, c.z1 + c.curve_f);
    let tf_m = v(0.0, gy1 + 0.001, c.t1 + c.curve_f * 0.70);
    m.quad_out(v(-gw0, c.y0, c.z1), wf_m, tf_m, v(-gw1, gy1, c.t1), CAR_GLASS, inside);
    m.quad_out(wf_m, v(gw0, c.y0, c.z1), v(gw1, gy1, c.t1), tf_m, CAR_GLASS, inside);
    // Curved 2-panel rear window (gently bowed backward at centerline).
    let wb_m = v(0.0, c.y0, c.z0 - c.curve_b);
    let tb_m = v(0.0, gy1 + 0.001, c.t0 - c.curve_b * 0.70);
    m.quad_out(v(-gw0, c.y0, c.z0), wb_m, tb_m, v(-gw1, gy1, c.t0), CAR_GLASS, inside);
    m.quad_out(wb_m, v(gw0, c.y0, c.z0), v(gw1, gy1, c.t0), tb_m, CAR_GLASS, inside);
    // Side glass panels.
    for sx in [-1.0f32, 1.0] {
        m.quad_out(
            v(sx * gw0, c.y0, c.z0),
            v(sx * gw0, c.y0, c.z1),
            v(sx * gw1, gy1, c.t1),
            v(sx * gw1, gy1, c.t0),
            CAR_GLASS,
            inside,
        );
    }
    m.smooth_normals_range(from_g, 0.55);

    // Sculpted crowned roof cap using a 3-station mini-loft with flat header edges
    // (no V-notch over the windscreen) and smooth dome crown.
    let roof_mid_z = 0.5 * (c.t0 + c.t1);
    let rw_edge = c.w1 + 0.0018;
    let roof_h = c.y1 + 0.0028;
    let roof_stations = [
        Station {
            z: c.t0 - c.curve_b * 0.72,
            y_bot: c.y1 - 0.0005,
            w_bot: rw_edge * 0.94,
            y_mid: c.y1 + 0.001,
            w_mid: rw_edge * 0.95,
            y_top: roof_h,
            w_top: rw_edge * 0.86,
            y_crown: roof_h + c.crown * 0.45,
        },
        Station {
            z: roof_mid_z,
            y_bot: c.y1 - 0.0005,
            w_bot: rw_edge,
            y_mid: c.y1 + 0.0012,
            w_mid: rw_edge + 0.0005,
            y_top: roof_h + 0.0018,
            w_top: rw_edge * 0.90,
            y_crown: roof_h + c.crown,
        },
        Station {
            z: c.t1 + c.curve_f * 0.72,
            y_bot: c.y1 - 0.0005,
            w_bot: rw_edge * 0.94,
            y_mid: c.y1 + 0.001,
            w_mid: rw_edge * 0.95,
            y_top: roof_h,
            w_top: rw_edge * 0.86,
            y_crown: roof_h + c.crown * 0.45,
        },
    ];
    loft_body(m, &roof_stations, c.roof_col, c.roof_col, 0.42);
    // Crisp front & rear windshield header bars sealing the glass-to-roof seam.
    let hf_m = v(0.0, c.y1 + 0.0005, c.t1 + c.curve_f * 0.72);
    m.beam(v(-c.w1, c.y1, c.t1), hf_m, c.pillar_r * 0.85, c.roof_col);
    m.beam(hf_m, v(c.w1, c.y1, c.t1), c.pillar_r * 0.85, c.roof_col);
    let hb_m = v(0.0, c.y1 + 0.0005, c.t0 - c.curve_b * 0.72);
    m.beam(v(-c.w1, c.y1, c.t0), hb_m, c.pillar_r * 0.85, c.roof_col);
    m.beam(hb_m, v(c.w1, c.y1, c.t0), c.pillar_r * 0.85, c.roof_col);

    // Solid 3D A-pillars, C-pillars, intermediate B/C posts, and side window trim.
    let r = c.pillar_r;
    for sx in [-1.0f32, 1.0] {
        let bx = sx * (c.w0 - 0.0005);
        let tx = sx * (c.w1 - 0.0002);
        // A-pillar (front corner)
        m.beam(v(bx, c.y0 - 0.001, c.z1 - 0.002), v(tx, c.y1, c.t1 - 0.001), r, c.pillar_col);
        // Rear pillar (slightly thicker C/D-pillar)
        m.beam(v(bx, c.y0 - 0.001, c.z0 + 0.003), v(tx, c.y1, c.t0 + 0.003), r * 1.35, c.pillar_col);
        // Intermediate posts (B-pillar, C-pillar on wagons/SUVs)
        for &zb in c.posts {
            let f = ((zb - c.z0) / (c.z1 - c.z0)).clamp(0.0, 1.0);
            let zt = c.t0 + (c.t1 - c.t0) * f;
            m.beam(v(bx, c.y0, zb), v(tx, c.y1, zt), r * 0.92, c.pillar_col);
        }
        // Lower window sill trim and upper drip rail trim.
        m.beam(v(bx, c.y0 + 0.001, c.z0 + 0.002), v(bx, c.y0 + 0.001, c.z1 - 0.002), 0.0016, c.trim_col);
        m.beam(v(sx * rw_edge, c.y1 - 0.0005, c.t0), v(sx * rw_edge, c.y1 - 0.0005, c.t1), 0.0015, c.trim_col);
    }

    // Side wing mirrors.
    if let Some((mz, my, mcol)) = c.mirrors {
        for sx in [-1.0f32, 1.0] {
            let base_x = sx * (c.w0 - 0.001);
            let tip_x = sx * (c.w0 + 0.010);
            m.beam(v(base_x, my, mz), v(tip_x, my + 0.004, mz - 0.001), 0.0015, mcol);
            m.block(
                v(tip_x.min(tip_x + sx * 0.006), my + 0.001, mz - 0.004),
                v(tip_x.max(tip_x + sx * 0.006), my + 0.0085, mz + 0.003),
                mcol,
            );
        }
    }
}

/// Recessed dark wheel well + sculpted 3D arched fender flare over a wheel.
fn wheel_arch(m: &mut Mesh, body_w: f32, z: f32, r: f32, flare_col: Rgba, flare_out: f32, sill_y: f32) {
    let arch_r = r + 0.0042;
    let outer_r = arch_r + 0.0052;
    let segs = 9usize;
    let from_v = m.vertex_count();
    for sx in [-1.0f32, 1.0] {
        // Dark recessed wheel well backing plate.
        let wx = sx * (body_w + 0.0006);
        let center = v(wx, r, z);
        let inside = v(0.0, r, z);
        for k in 0..segs {
            let a0 = -0.15 + (k as f32 / segs as f32) * (std::f32::consts::PI + 0.30);
            let a1 = -0.15 + ((k + 1) as f32 / segs as f32) * (std::f32::consts::PI + 0.30);
            let p0 = v(wx, (r + arch_r * a0.sin()).max(sill_y), z + arch_r * a0.cos());
            let p1 = v(wx, (r + arch_r * a1.sin()).max(sill_y), z + arch_r * a1.cos());
            m.tri_out(center, p0, p1, DARK, inside);
        }
        // 3D sculpted wheel-arch lip/flare protruding outward over the wheel.
        let x_in = sx * (body_w - 0.001);
        let x_out = sx * (body_w + flare_out);
        for k in 0..segs {
            let a0 = -0.10 + (k as f32 / segs as f32) * (std::f32::consts::PI + 0.20);
            let a1 = -0.10 + ((k + 1) as f32 / segs as f32) * (std::f32::consts::PI + 0.20);
            let (y0_i, z0_i) = ((r + arch_r * a0.sin()).max(sill_y), z + arch_r * a0.cos());
            let (y1_i, z1_i) = ((r + arch_r * a1.sin()).max(sill_y), z + arch_r * a1.cos());
            let (y0_o, z0_o) = ((r + outer_r * a0.sin()).max(sill_y), z + outer_r * a0.cos());
            let (y1_o, z1_o) = ((r + outer_r * a1.sin()).max(sill_y), z + outer_r * a1.cos());
            let mid_inside = v(0.0, r, z);
            // Outer face of the arch flare
            m.quad_out(
                v(x_out, y0_i, z0_i),
                v(x_out, y1_i, z1_i),
                v(x_out, y1_o, z1_o),
                v(x_out, y0_o, z0_o),
                flare_col,
                mid_inside,
            );
            // Top bevel returning cleanly into the body flank
            m.quad_out(
                v(x_out, y0_o, z0_o),
                v(x_out, y1_o, z1_o),
                v(x_in, y1_o, z1_o),
                v(x_in, y0_o, z0_o),
                flare_col,
                mid_inside,
            );
            // Underside lip shading the wheel well
            m.quad_out(
                v(x_in, y0_i, z0_i),
                v(x_in, y1_i, z1_i),
                v(x_out, y1_i, z1_i),
                v(x_out, y0_i, z0_i),
                DARK,
                v(sx * (body_w + 0.02), r + outer_r + 0.02, z),
            );
        }
    }
    m.smooth_normals_range(from_v, 0.5);
}

#[derive(Clone, Copy)]
enum WheelStyle {
    BrassSpoke,
    BrassDisc,
    ThirtiesDogDish,
    FiftiesWhitewall,
    BoxyRally,
    ModernAlloy,
}

/// Multi-part detailed wheel with 16-segment rounded tyre profile and era-authentic rim.
fn car_wheel(m: &mut Mesh, x: f32, z: f32, r: f32, w: f32, style: WheelStyle, accent: Rgba) {
    let s = x.signum();
    let hw = w * 0.5;
    let from_t = m.vertex_count();
    match style {
        WheelStyle::BrassSpoke => {
            // Clincher black rubber tyre + wooden felloe + 10 artillery spokes + brass hub.
            let wood = with(rgb(0.56, 0.40, 0.24), mat::PLANKS);
            let n = 16usize;
            let at = |a: f32, rr: f32| v(x, r + rr * a.sin(), z + rr * a.cos());
            // Outer rubber tyre ring
            for k in 0..n {
                let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
                let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
                m.beam(at(a0, r * 0.90), at(a1, r * 0.90), r * 0.115, TIRE);
                m.beam(at(a0, r * 0.78), at(a1, r * 0.78), r * 0.055, wood);
            }
            for k in 0..10 {
                let a = k as f32 / 10.0 * std::f32::consts::TAU + 0.15;
                m.beam(at(a, r * 0.18), at(a, r * 0.75), r * 0.036, wood);
            }
            m.cylinder_x(x - hw * 0.85, x + hw * 0.85, r, z, r * 0.22, 10, DARK, BRASS);
            let cap_x = x + s * (hw * 0.85);
            m.cylinder_x(cap_x.min(cap_x + s * 0.004), cap_x.max(cap_x + s * 0.004), r, z, r * 0.14, 10, BRASS, BRASS);
            m.smooth_normals_range(from_t, 0.5);
            return;
        }
        _ => {
            // Main rubber tread + beveled sidewall shoulders.
            m.cylinder_x(x - hw * 0.82, x + hw * 0.82, r, z, r, 16, TIRE, TIRE);
            m.cylinder_x(x - hw, x + hw, r, z, r * 0.91, 16, TIRE, DARK);
            m.smooth_normals_range(from_t, 0.45);
        }
    }
    let face = x + s * hw;
    let slice = |m: &mut Mesh, d0: f32, d1: f32, rad: f32, segs: usize, col: Rgba| {
        let a = face + s * d0;
        let b = face + s * d1;
        m.cylinder_x(a.min(b), a.max(b), r, z, rad, segs, col, col);
    };
    match style {
        WheelStyle::BrassSpoke => {}
        WheelStyle::BrassDisc => {
            slice(m, 0.0, 0.0018, r * 0.68, 14, accent);
            slice(m, 0.0016, 0.0036, r * 0.28, 12, BRASS);
        }
        WheelStyle::ThirtiesDogDish => {
            slice(m, 0.0, 0.0015, r * 0.68, 14, CHROME);
            slice(m, 0.0012, 0.0024, r * 0.60, 14, accent);
            slice(m, 0.0022, 0.0042, r * 0.36, 12, CHROME);
        }
        WheelStyle::FiftiesWhitewall => {
            slice(m, 0.0, 0.0012, r * 0.80, 16, WHITEWALL);
            slice(m, 0.0010, 0.0028, r * 0.58, 14, CHROME);
            slice(m, 0.0026, 0.0044, r * 0.24, 12, darken(CHROME, 0.92));
        }
        WheelStyle::BoxyRally => {
            slice(m, 0.0, 0.0014, r * 0.68, 16, SILVER);
            slice(m, 0.0012, 0.0022, r * 0.58, 14, DARK);
            slice(m, 0.0020, 0.0032, r * 0.46, 12, SILVER);
            slice(m, 0.0030, 0.0040, r * 0.20, 10, DARK);
        }
        WheelStyle::ModernAlloy => {
            // Recessed dark rotor backing + outer alloy barrel + 5 crisp radial spokes.
            slice(m, 0.0, 0.0014, r * 0.68, 16, SILVER);
            slice(m, 0.0012, 0.0020, r * 0.59, 14, DARK);
            let sx_spoke = face + s * 0.0023;
            for k in 0..5 {
                let a = k as f32 / 5.0 * std::f32::consts::TAU + 0.3;
                let p0 = v(sx_spoke, r + r * 0.14 * a.sin(), z + r * 0.14 * a.cos());
                let p1 = v(sx_spoke, r + r * 0.60 * a.sin(), z + r * 0.60 * a.cos());
                m.beam(p0, p1, r * 0.075, SILVER);
            }
            slice(m, 0.0020, 0.0036, r * 0.21, 10, SILVER);
        }
    }
}

fn car_wheels(m: &mut Mesh, x: f32, back: f32, front: f32, r: f32, w: f32, style: WheelStyle, accent: Rgba) {
    for z in [back, front] {
        for sx in [-x, x] {
            car_wheel(m, sx, z, r, w, style, accent);
        }
    }
}

/// Tucked-in dark chassis underpan, axles, and chrome tailpipe (no oversized shadow slab).
fn chassis_underpan(m: &mut Mesh, w: f32, y: f32, back: f32, front: f32, z_back_ax: f32, z_front_ax: f32, wheel_r: f32, exhaust_x: f32) {
    m.block(v(-w * 0.68, y, back + 0.018), v(w * 0.68, y + 0.010, front - 0.018), DARK);
    for z in [z_back_ax, z_front_ax] {
        m.cylinder_x(-w * 0.92, w * 0.92, wheel_r, z, 0.0045, 6, DARK, DARK);
    }
    // Neat chrome exhaust tip tucked under the rear bumper.
    m.cylinder_z(exhaust_x, y + 0.002, back - 0.008, back + 0.025, 0.0032, 8, CHROME, DARK);
}

/// Forward-facing cylindrical drum or teardrop bullet headlamps on stalks/crossbar.
fn bullet_headlamps(m: &mut Mesh, x: f32, y: f32, z: f32, r: f32, len: f32, housing: Rgba, crossbar: bool) {
    if crossbar {
        m.cylinder_x(-x, x, y - r * 0.7, z - len * 0.35, 0.0022, 6, housing, housing);
    }
    for sx in [-x, x] {
        m.cylinder_z(sx, y, z - len, z, r, 12, housing, housing);
        // Slightly larger front bezel ring + glowing glass lens.
        m.cylinder_z(sx, y, z - 0.002, z + 0.0015, r * 1.08, 12, housing, housing);
        m.cylinder_z(sx, y, z + 0.0005, z + 0.0028, r * 0.84, 12, LAMP_GLOW, LAMP_GLOW);
        // Stalk down to crossbar/fender.
        m.beam(v(sx, y - r, z - len * 0.35), v(sx, y - r - 0.010, z - len * 0.35), 0.0018, housing);
    }
}

/// Hooded fifties chrome headlamp pods.
fn hooded_headlamps(m: &mut Mesh, x: f32, y: f32, z: f32, r: f32) {
    for sx in [-x, x] {
        m.cylinder_z(sx, y, z - 0.012, z + 0.004, r * 1.18, 12, CHROME, CHROME);
        m.cylinder_z(sx, y, z + 0.001, z + 0.0055, r * 0.86, 12, LAMP_GLOW, LAMP_GLOW);
    }
}

/// 1970s/80s recessed dark headlight buckets with twin rectangular lamps.
fn quad_headlamps(m: &mut Mesh, x: f32, y: f32, z: f32, w: f32, h: f32) {
    for sx in [-1.0f32, 1.0] {
        let cx = sx * x;
        m.block(v(cx - w * 0.56, y - 0.002, z - 0.003), v(cx + w * 0.56, y + h + 0.002, z + 0.002), DARK);
        let gap = 0.0015;
        let hw = (w - gap) * 0.5;
        m.block(v(cx - w * 0.5, y, z), v(cx - gap * 0.5, y + h, z + 0.0035), LAMP_GLOW);
        m.block(v(cx + gap * 0.5, y, z), v(cx + hw + gap * 0.5, y + h, z + 0.0035), LAMP_GLOW);
    }
}

/// Modern flush 3D projector headlamp clusters with dark bezel, bright lens and
/// integrated outer corner marker, sized strictly inside the nose width so they
/// sit clean and continuous with zero fender clipping or boxy overhang.
fn aero_headlamps(m: &mut Mesh, x_in: f32, x_out: f32, y: f32, h: f32, z_in: f32, _z_out: f32) {
    let x_end = x_in + (x_out - x_in) * 0.78;
    let x_sig = x_in + (x_out - x_in) * 0.62;
    for sx in [-1.0f32, 1.0] {
        // Dark projector housing recessed cleanly back into the nose fascia.
        let a_h = (sx * x_in).min(sx * x_end);
        let b_h = (sx * x_in).max(sx * x_end);
        m.block(v(a_h, y - 0.001, z_in - 0.010), v(b_h, y + h, z_in + 0.0022), DARK);

        // Main clear glowing headlamp lens (inner ~80% of the cluster).
        let a_l = (sx * (x_in + 0.0014)).min(sx * x_sig);
        let b_l = (sx * (x_in + 0.0014)).max(sx * x_sig);
        m.block(v(a_l, y + 0.0010, z_in + 0.0005), v(b_l, y + h - 0.0012, z_in + 0.0032), LAMP_GLOW);

        // Outer amber corner marker / reflector integrated into the same housing.
        let a_s = (sx * (x_sig + 0.0008)).min(sx * (x_end - 0.0010));
        let b_s = (sx * (x_sig + 0.0008)).max(sx * (x_end - 0.0010));
        m.block(v(a_s, y + 0.0012, z_in - 0.004), v(b_s, y + h - 0.0014, z_in + 0.0029), SIGNAL_LAMP);
    }
}

/// Recessed grille with surround frame and vertical or horizontal slats.
#[allow(clippy::too_many_arguments)]
fn grille_slats(m: &mut Mesh, hw: f32, y0: f32, y1: f32, z: f32, frame: Rgba, slat_col: Rgba, vertical: bool, count: usize) {
    // Outer frame bezel + dark radiator core
    m.block(v(-hw - 0.003, y0 - 0.0025, z - 0.004), v(hw + 0.003, y1 + 0.0025, z + 0.002), frame);
    m.block(v(-hw, y0, z - 0.001), v(hw, y1, z + 0.003), DARK);
    if vertical {
        for k in 0..count {
            let f = (k as f32 + 0.5) / count as f32;
            let x = -hw + f * 2.0 * hw;
            m.block(v(x - 0.0009, y0 + 0.001, z + 0.0015), v(x + 0.0009, y1 - 0.001, z + 0.0038), slat_col);
        }
    } else {
        for k in 0..count {
            let f = (k as f32 + 0.5) / count as f32;
            let y = y0 + f * (y1 - y0);
            m.block(v(-hw + 0.001, y - 0.0009, z + 0.0015), v(hw - 0.001, y + 0.0009, z + 0.0038), slat_col);
        }
    }
}

/// Curved wrap-around bumper with optional chrome overriders (bumper guards).
#[allow(clippy::too_many_arguments)]
fn sculpted_bumper(m: &mut Mesh, w: f32, z: f32, y: f32, h: f32, wrap: f32, col: Rgba, overriders: bool, is_front: bool) {
    let dir = if is_front { 1.0f32 } else { -1.0 };
    let z_face = z + dir * 0.005;
    let z_mid = z + dir * 0.001;
    let z_wrap = z - dir * wrap;
    // Main front/rear bar
    m.block(v(-w * 0.86, y, z.min(z_face)), v(w * 0.86, y + h, z.max(z_face)), col);
    // Tapered wrap-around corner blades
    for sx in [-1.0f32, 1.0] {
        let inside = v(0.0, y + h * 0.5, z_wrap);
        let p_in = v(sx * w * 0.84, y, z_face);
        let p_out = v(sx * (w + 0.002), y, z_mid);
        let p_side = v(sx * (w + 0.002), y, z_wrap);
        let p_in_t = v(sx * w * 0.84, y + h, z_face);
        let p_out_t = v(sx * (w + 0.002), y + h, z_mid);
        let p_side_t = v(sx * (w + 0.002), y + h, z_wrap);
        m.quad_out(p_in, p_out, p_out_t, p_in_t, col, inside);
        m.quad_out(p_out, p_side, p_side_t, p_out_t, col, inside);
        m.quad_out(p_in_t, p_out_t, p_side_t, v(sx * w * 0.75, y + h, z_wrap), col, v(0.0, y - 0.02, z));
        if overriders {
            let ox = sx * (w * 0.44);
            m.block(
                v(ox - 0.003, y - 0.002, (z_face - dir * 0.002).min(z_face + dir * 0.004)),
                v(ox + 0.003, y + h + 0.006, (z_face - dir * 0.002).max(z_face + dir * 0.004)),
                col,
            );
        }
    }
}

/// Rear-mounted spare tyre facing straight backward along Z (never edge-on!).
fn rear_spare_z(m: &mut Mesh, cx: f32, cy: f32, z_back: f32, r: f32, cover_col: Rgba, hub_col: Rgba) {
    let from_v = m.vertex_count();
    m.cylinder_z(cx, cy, z_back - 0.015, z_back + 0.002, r, 14, TIRE, cover_col);
    m.cylinder_z(cx, cy, z_back - 0.017, z_back - 0.014, r * 0.46, 12, hub_col, hub_col);
    m.smooth_normals_range(from_v, 0.5);
}

/// Small framed license plate centered on front or rear fascia.
fn license_plate(m: &mut Mesh, cy: f32, z: f32, front: bool) {
    let dir = if front { 1.0f32 } else { -1.0 };
    let z0 = z.min(z + dir * 0.0025);
    let z1 = z.max(z + dir * 0.0025);
    m.block(v(-0.011, cy - 0.004, z0), v(0.011, cy + 0.004, z1), PLATE_BG);
}

/// Steering column and rimmed wheel for open cars.
fn steering_wheel(m: &mut Mesh, x: f32, y: f32, z: f32) {
    m.beam(v(x, y - 0.020, z + 0.020), v(x, y + 0.002, z), 0.0018, DARK);
    let n = 10usize;
    let r = 0.009;
    let pt = |k: usize| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        v(x + r * a.cos(), y + 0.002 + r * 0.72 * a.sin(), z + r * 0.55 * a.sin())
    };
    for k in 0..n {
        m.beam(pt(k), pt((k + 1) % n), 0.0014, DARK);
    }
}

/// Sculpted bench seat cushion + slightly reclined backrest.
fn tufted_seat(m: &mut Mesh, hw: f32, y: f32, z: f32, col: Rgba) {
    m.cuboid(v(-hw, y, z - 0.012), v(hw, y + 0.014, z + 0.012), col, col);
    let from_v = m.vertex_count();
    let prof = [(z - 0.015, y + 0.006), (z - 0.005, y + 0.006), (z - 0.008, y + 0.032), (z - 0.018, y + 0.034), (z - 0.021, y + 0.022)];
    prism(m, -hw, hw, &prof, col, col);
    m.smooth_normals_range(from_v, 0.5);
}

/// Headlamps at ±x, a square or round-ish lamp facing +Z at z (used by trucks & buses).
fn headlamps(m: &mut Mesh, x: f32, y: f32, z: f32, w: f32, h: f32) {
    for sx in [-x, x] {
        m.block(v(sx - w / 2.0, y, z - 0.004), v(sx + w / 2.0, y + h, z + 0.002), LAMP_GLOW);
    }
}

/// Turn signals at the four corners: amber blocks at the front (z1) and
/// back (z0), x out from the middle, at heights yf and yb.
fn signals(m: &mut Mesh, x: f32, z0: f32, yb: f32, z1: f32, yf: f32) {
    for sx in [-x, x] {
        m.block(v(sx - 0.0055, yf, z1 - 0.003), v(sx + 0.0055, yf + 0.007, z1 + 0.0025), SIGNAL_LAMP);
        m.block(v(sx - 0.005, yb, z0 - 0.0025), v(sx + 0.005, yb + 0.007, z0 + 0.003), SIGNAL_LAMP);
    }
}

/// Bumpers across the front and back (used by trucks & buses).
fn bumpers(m: &mut Mesh, w: f32, back: f32, front: f32, y: f32, h: f32, col: Rgba) {
    m.block(v(-w, y, front - 0.004), v(w, y + h, front + 0.006), col);
    m.block(v(-w, y, back - 0.006), v(w, y + h, back + 0.004), col);
}

/// An open load bed behind a cab: floor, sides, top rails and tailgate, from z0 to z1.
fn load_bed(m: &mut Mesh, w: f32, y0: f32, y1: f32, z0: f32, z1: f32, paint: Rgba, floor: Rgba) {
    m.block(v(-w + 0.003, y0, z0 + 0.003), v(w - 0.003, y0 + 0.009, z1 - 0.003), floor);
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-w, -w + 0.0065) } else { (w - 0.0065, w) };
        m.block(v(a, y0, z0), v(b, y1, z1), paint);
        m.block(v(a - 0.0005, y1, z0), v(b + 0.0005, y1 + 0.0025, z1), TRIM_DARK);
    }
    m.block(v(-w, y0, z0), v(w, y1, z0 + 0.0065), paint);
    m.block(v(-w, y0, z1 - 0.0065), v(w, y1, z1), paint);
    // Tailgate latch handle
    m.block(v(-0.008, y1 - 0.009, z0 - 0.0018), v(0.008, y1 - 0.005, z0 + 0.001), CHROME);
}

pub(super) fn car(m: &mut Mesh, model: u8) {
    let (era, kind) = (model / CAR_BODIES, model % CAR_BODIES);
    if era == 0 {
        let paint = super::CAR_PAINT[kind as usize % 4];
        brass(m, kind, paint);
        return;
    }
    let paint = PAINTS[(era - 1) as usize % 4][kind as usize];
    match era {
        1 => thirties(m, kind, paint),
        2 => fifties(m, kind, paint),
        3 => boxy(m, kind, paint),
        _ => modern(m, kind, paint),
    }
}

/// 1885–1925 Brass Era: crowned bonnet with gleaming brass radiator & cap,
/// sweeping black mudguards over running boards, brass drum headlamps on a
/// crossbar, brass-framed windscreen, and wooden artillery spoked wheels.
/// Open tourer, tall coach sedan, roadster coupe, and light delivery van.
fn brass(m: &mut Mesh, kind: u8, paint: Rgba) {
    let (back, front) = (-0.112f32, 0.112f32);
    // Sweeping black mudguards and wood-slatted running boards.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-0.063, -0.043) } else { (0.043, 0.063) };
        m.block(v(a, 0.030, -0.056), v(b, 0.036, 0.052), BLACK_PAINT);
        // Brass running-board edge trim
        let ex = if sx < 0.0 { a - 0.0008 } else { b + 0.0008 };
        m.beam(v(ex, 0.033, -0.054), v(ex, 0.033, 0.050), 0.0014, BRASS);
        wing(m, a, b, 0.076, 0.028, 0.034, 0.092, 0.009, BLACK_PAINT);
        wing(m, a, b, -0.078, 0.028, 0.035, 0.078, 0.009, BLACK_PAINT);
    }

    // Tapered, crowned bonnet + brass radiator shell with cap and horizontal louvers.
    let bonnet_stations = [
        Station { z: 0.042, y_bot: 0.034, w_bot: 0.042, y_mid: 0.060, w_mid: 0.044, y_top: 0.088, w_top: 0.041, y_crown: 0.097 },
        Station { z: 0.078, y_bot: 0.034, w_bot: 0.036, y_mid: 0.060, w_mid: 0.038, y_top: 0.087, w_top: 0.034, y_crown: 0.096 },
        Station { z: front, y_bot: 0.036, w_bot: 0.032, y_mid: 0.062, w_mid: 0.033, y_top: 0.088, w_top: 0.030, y_crown: 0.097 },
    ];
    loft_body(m, &bonnet_stations, paint, paint, 0.45);
    // Hood side louver vents
    for sx in [-1.0f32, 1.0] {
        for k in 0..4 {
            let z = 0.058 + k as f32 * 0.011;
            let x = sx * (0.041 - k as f32 * 0.0018);
            m.beam(v(x, 0.062, z), v(x, 0.081, z), 0.0011, DARK);
        }
    }
    // Tall brass radiator shell, honeycomb core, radiator cap & crank handle.
    grille_slats(m, 0.027, 0.046, 0.092, front + 0.002, BRASS, darken(BRASS, 0.45), true, 7);
    m.cylinder(0.0, front + 0.001, 0.094, 0.099, 0.0032, 8, BRASS, BRASS);
    m.cylinder_z(0.0, 0.040, front, front + 0.012, 0.0025, 6, DARK, BRASS);

    // Brass-framed split windscreen (for open tourer, roadster, and van/sedan front).
    let ws_z = 0.044f32;
    match kind {
        0 => {
            // Open Tourer: sculpted open tub, brass windscreen, tufted front & rear benches,
            // folded canvas top with bows, driver & steering wheel, rear spare tyre.
            let tub = [
                Station { z: back + 0.004, y_bot: 0.034, w_bot: 0.041, y_mid: 0.062, w_mid: 0.046, y_top: 0.090, w_top: 0.044, y_crown: 0.090 },
                Station { z: -0.040, y_bot: 0.034, w_bot: 0.044, y_mid: 0.062, w_mid: 0.047, y_top: 0.088, w_top: 0.046, y_crown: 0.088 },
                Station { z: 0.046, y_bot: 0.034, w_bot: 0.042, y_mid: 0.062, w_mid: 0.045, y_top: 0.090, w_top: 0.043, y_crown: 0.094 },
            ];
            loft_body(m, &tub, paint, DARK, 0.45);
            // Brass windscreen frame & glass pane
            m.quad_out(v(-0.041, 0.092, ws_z), v(0.041, 0.092, ws_z), v(0.040, 0.136, ws_z - 0.005), v(-0.040, 0.136, ws_z - 0.005), CAR_GLASS, v(0.0, 0.11, ws_z - 0.04));
            m.quad_out(v(0.041, 0.092, ws_z - 0.001), v(-0.041, 0.092, ws_z - 0.001), v(-0.040, 0.136, ws_z - 0.006), v(0.040, 0.136, ws_z - 0.006), CAR_GLASS, v(0.0, 0.11, ws_z + 0.04));
            for sx in [-0.041f32, 0.041] {
                m.beam(v(sx, 0.090, ws_z), v(sx * 0.98, 0.138, ws_z - 0.005), 0.0024, BRASS);
                // Windscreen stay rod to cowl
                m.beam(v(sx * 0.98, 0.128, ws_z - 0.004), v(sx * 0.92, 0.090, ws_z + 0.015), 0.0014, BRASS);
            }
            m.beam(v(-0.042, 0.138, ws_z - 0.005), v(0.042, 0.138, ws_z - 0.005), 0.0024, BRASS);
            m.beam(v(-0.042, 0.114, ws_z - 0.0025), v(0.042, 0.114, ws_z - 0.0025), 0.0015, BRASS);
            // Tufted leather benches & folded convertible canvas hood behind.
            tufted_seat(m, 0.039, 0.080, 0.000, LEATHER);
            tufted_seat(m, 0.039, 0.082, -0.072, LEATHER);
            m.cylinder_x(-0.044, 0.044, 0.108, -0.104, 0.013, 10, BLACK_PAINT, DARK);
            steering_wheel(m, 0.020, 0.108, 0.020);
            driver(m, 0.020, 0.080, 0.004, with(rgb(0.24, 0.22, 0.30), mat::PAINT));
            rear_spare_z(m, 0.0, 0.072, back - 0.002, 0.027, BLACK_PAINT, BRASS);
        }
        1 => {
            // Tall Coach Sedan: stately lower body, framed twin side windows, crowned roof,
            // brass roof rack & strapped wooden luggage trunk.
            let lower = [
                Station { z: back, y_bot: 0.034, w_bot: 0.043, y_mid: 0.064, w_mid: 0.047, y_top: 0.092, w_top: 0.046, y_crown: 0.093 },
                Station { z: -0.030, y_bot: 0.034, w_bot: 0.044, y_mid: 0.064, w_mid: 0.048, y_top: 0.092, w_top: 0.047, y_crown: 0.093 },
                Station { z: 0.046, y_bot: 0.034, w_bot: 0.042, y_mid: 0.064, w_mid: 0.045, y_top: 0.091, w_top: 0.043, y_crown: 0.095 },
            ];
            loft_body(m, &lower, paint, paint, 0.45);
            sculpted_cabin(m, &Cabin {
                z0: back + 0.005,
                z1: 0.044,
                t0: back + 0.008,
                t1: 0.038,
                w0: 0.046,
                w1: 0.044,
                y0: 0.092,
                y1: 0.152,
                crown: 0.007,
                curve_f: 0.001,
                curve_b: 0.001,
                roof_col: BLACK_PAINT,
                pillar_col: paint,
                trim_col: BRASS,
                posts: &[-0.028, -0.078],
                pillar_r: 0.0032,
                mirrors: None,
            });
            // Brass roof rack & strapped wooden trunk.
            m.block(v(-0.036, 0.158, -0.095), v(0.036, 0.161, -0.008), BRASS);
            m.cuboid(v(-0.028, 0.161, -0.084), v(0.028, 0.181, -0.022), with(rgb(0.46, 0.34, 0.20), mat::PLANKS), with(rgb(0.40, 0.28, 0.16), mat::PLANKS));
            for sx in [-0.015f32, 0.015] {
                m.block(v(sx - 0.002, 0.161, -0.085), v(sx + 0.002, 0.1825, -0.021), LEATHER);
            }
            rear_spare_z(m, 0.0, 0.070, back - 0.002, 0.026, BLACK_PAINT, BRASS);
        }
        2 => {
            // Two-Seat Roadster Coupe: sporty sculpted turtle-deck tail, cozy cabin,
            // side-mounted spare tyre on the running board.
            let lower = [
                Station { z: back - 0.006, y_bot: 0.036, w_bot: 0.036, y_mid: 0.058, w_mid: 0.041, y_top: 0.076, w_top: 0.036, y_crown: 0.082 },
                Station { z: -0.038, y_bot: 0.034, w_bot: 0.043, y_mid: 0.062, w_mid: 0.047, y_top: 0.090, w_top: 0.045, y_crown: 0.093 },
                Station { z: 0.046, y_bot: 0.034, w_bot: 0.042, y_mid: 0.062, w_mid: 0.045, y_top: 0.090, w_top: 0.043, y_crown: 0.095 },
            ];
            loft_body(m, &lower, paint, paint, 0.45);
            sculpted_cabin(m, &Cabin {
                z0: -0.040,
                z1: 0.044,
                t0: -0.034,
                t1: 0.036,
                w0: 0.045,
                w1: 0.042,
                y0: 0.090,
                y1: 0.144,
                crown: 0.006,
                curve_f: 0.001,
                curve_b: 0.002,
                roof_col: BLACK_PAINT,
                pillar_col: paint,
                trim_col: BRASS,
                posts: &[],
                pillar_r: 0.0032,
                mirrors: None,
            });
            // Side-mounted spare tyre tucked beside the hood on the running board.
            car_wheel(m, 0.056, 0.022, 0.025, 0.014, WheelStyle::BrassDisc, paint);
        }
        _ => {
            // Light Delivery Van: tall paneled cargo box, open-sided cab window,
            // crowned roof, cream livery signboard panel.
            let lower = [
                Station { z: back - 0.004, y_bot: 0.035, w_bot: 0.046, y_mid: 0.066, w_mid: 0.050, y_top: 0.094, w_top: 0.049, y_crown: 0.094 },
                Station { z: 0.046, y_bot: 0.035, w_bot: 0.044, y_mid: 0.066, w_mid: 0.048, y_top: 0.093, w_top: 0.046, y_crown: 0.096 },
            ];
            loft_body(m, &lower, paint, paint, 0.45);
            // Cargo box behind cab
            let box_st = [
                Station { z: back - 0.004, y_bot: 0.092, w_bot: 0.049, y_mid: 0.130, w_mid: 0.050, y_top: 0.164, w_top: 0.048, y_crown: 0.172 },
                Station { z: 0.002, y_bot: 0.092, w_bot: 0.049, y_mid: 0.130, w_mid: 0.050, y_top: 0.164, w_top: 0.048, y_crown: 0.172 },
            ];
            loft_body(m, &box_st, paint, BLACK_PAINT, 0.45);
            // Framed cream signboard panel on each side
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.051;
                m.quad_out(v(x, 0.126, back + 0.008), v(x, 0.126, -0.006), v(x, 0.154, -0.006), v(x, 0.154, back + 0.008), CREAM, v(0.0, 0.14, -0.05));
            }
            // Cab windscreen & roof overhang
            sculpted_cabin(m, &Cabin {
                z0: 0.000,
                z1: 0.044,
                t0: 0.000,
                t1: 0.042,
                w0: 0.047,
                w1: 0.047,
                y0: 0.092,
                y1: 0.162,
                crown: 0.008,
                curve_f: 0.001,
                curve_b: 0.0,
                roof_col: BLACK_PAINT,
                pillar_col: paint,
                trim_col: BRASS,
                posts: &[],
                pillar_r: 0.0032,
                mirrors: None,
            });
        }
    }

    // Forward-facing brass drum headlamps, front brass bumper, tail lamps, underpan & wheels.
    bullet_headlamps(m, 0.041, 0.076, front + 0.007, 0.0095, 0.015, BRASS, true);
    sculpted_bumper(m, 0.057, front + 0.014, 0.036, 0.007, 0.010, BRASS, false, true);
    sculpted_bumper(m, 0.054, back - 0.006, 0.036, 0.007, 0.008, BLACK_PAINT, false, false);
    tail_lamps(m, 0.038, 0.062, back - 0.003);
    license_plate(m, 0.046, back - 0.004, false);
    chassis_underpan(m, 0.046, 0.025, back, front, -0.078, 0.076, 0.028, 0.028);
    let style = if kind >= 2 { WheelStyle::BrassDisc } else { WheelStyle::BrassSpoke };
    car_wheels(m, 0.055, -0.078, 0.076, 0.028, 0.015, style, paint);
}

/// 1926–45 Thirties Art Deco & Streamline: flowing teardrop wings, running
/// boards, crowned louvered bonnet, tall chrome waterfall grille, torpedo
/// bullet headlamps, rounded roofline, and rear-mounted spare tyre.
/// Sedan, fastback coupe, pickup, and timber-framed woody wagon.
fn thirties(m: &mut Mesh, kind: u8, paint: Rgba) {
    let w = 0.046f32;
    let back = if kind == 1 { -0.132 } else { -0.124 };
    let front = 0.132f32;
    // Flowing fenders and rubber-topped running boards.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-0.065, -w + 0.003) } else { (w - 0.003, 0.065) };
        m.block(v(a, 0.031, -0.062), v(b, 0.037, 0.052), RUBBER);
        let ex = if sx < 0.0 { a - 0.0006 } else { b + 0.0006 };
        m.beam(v(ex, 0.034, -0.060), v(ex, 0.034, 0.050), 0.0014, CHROME);
        wing(m, a, b, 0.080, 0.027, 0.035, 0.104, 0.013, paint);
        wing(m, a, b, -0.088, 0.027, 0.038, 0.084, 0.012, paint);
    }

    match kind {
        2 => {
            // Classic Thirties Pickup: crowned bonnet, rounded cab, plank-lined open bed.
            let cab_body = [
                Station { z: -0.032, y_bot: 0.034, w_bot: 0.044, y_mid: 0.064, w_mid: 0.048, y_top: 0.094, w_top: 0.046, y_crown: 0.097 },
                Station { z: 0.038, y_bot: 0.034, w_bot: 0.044, y_mid: 0.064, w_mid: 0.047, y_top: 0.094, w_top: 0.045, y_crown: 0.101 },
                Station { z: 0.095, y_bot: 0.035, w_bot: 0.038, y_mid: 0.064, w_mid: 0.040, y_top: 0.091, w_top: 0.036, y_crown: 0.100 },
                Station { z: front, y_bot: 0.038, w_bot: 0.031, y_mid: 0.062, w_mid: 0.033, y_top: 0.086, w_top: 0.029, y_crown: 0.094 },
            ];
            loft_body(m, &cab_body, paint, paint, 0.42);
            sculpted_cabin(m, &Cabin {
                z0: -0.030,
                z1: 0.038,
                t0: -0.026,
                t1: 0.022,
                w0: 0.045,
                w1: 0.040,
                y0: 0.094,
                y1: 0.146,
                crown: 0.008,
                curve_f: 0.003,
                curve_b: 0.001,
                roof_col: paint,
                pillar_col: paint,
                trim_col: CHROME,
                posts: &[],
                pillar_r: 0.0032,
                mirrors: Some((0.022, 0.098, CHROME)),
            });
            load_bed(m, w + 0.004, 0.040, 0.086, -0.126, -0.034, paint, WOODY);
        }
        _ => {
            // Crowned main body: bustle-back sedan, sleek fastback coupe, or square woody tail.
            let body_st: Vec<Station> = if kind == 3 {
                vec![
                    Station { z: back, y_bot: 0.035, w_bot: 0.044, y_mid: 0.064, w_mid: 0.048, y_top: 0.094, w_top: 0.046, y_crown: 0.096 },
                    Station { z: -0.050, y_bot: 0.034, w_bot: 0.045, y_mid: 0.065, w_mid: 0.049, y_top: 0.094, w_top: 0.047, y_crown: 0.098 },
                    Station { z: 0.038, y_bot: 0.034, w_bot: 0.044, y_mid: 0.064, w_mid: 0.048, y_top: 0.094, w_top: 0.045, y_crown: 0.101 },
                    Station { z: 0.095, y_bot: 0.035, w_bot: 0.038, y_mid: 0.064, w_mid: 0.040, y_top: 0.091, w_top: 0.036, y_crown: 0.100 },
                    Station { z: front, y_bot: 0.038, w_bot: 0.031, y_mid: 0.062, w_mid: 0.033, y_top: 0.086, w_top: 0.029, y_crown: 0.094 },
                ]
            } else {
                vec![
                    Station { z: back, y_bot: 0.038, w_bot: 0.038, y_mid: 0.058, w_mid: 0.042, y_top: 0.072, w_top: 0.037, y_crown: 0.078 },
                    Station { z: back + 0.026, y_bot: 0.035, w_bot: 0.043, y_mid: 0.064, w_mid: 0.048, y_top: 0.091, w_top: 0.045, y_crown: 0.097 },
                    Station { z: 0.038, y_bot: 0.034, w_bot: 0.044, y_mid: 0.064, w_mid: 0.048, y_top: 0.094, w_top: 0.045, y_crown: 0.101 },
                    Station { z: 0.095, y_bot: 0.035, w_bot: 0.038, y_mid: 0.064, w_mid: 0.040, y_top: 0.091, w_top: 0.036, y_crown: 0.100 },
                    Station { z: front, y_bot: 0.038, w_bot: 0.031, y_mid: 0.062, w_mid: 0.033, y_top: 0.086, w_top: 0.029, y_crown: 0.094 },
                ]
            };
            loft_body(m, &body_st, paint, paint, 0.42);
            // Chrome beltline molding along the sides & hood
            for sx in [-1.0f32, 1.0] {
                m.beam(v(sx * 0.0465, 0.088, back + 0.030), v(sx * 0.0455, 0.090, 0.038), 0.0014, CHROME);
                m.beam(v(sx * 0.0455, 0.090, 0.038), v(sx * 0.031, 0.084, front - 0.004), 0.0014, CHROME);
            }
            match kind {
                0 => {
                    sculpted_cabin(m, &Cabin {
                        z0: -0.092,
                        z1: 0.038,
                        t0: -0.072,
                        t1: 0.022,
                        w0: 0.046,
                        w1: 0.039,
                        y0: 0.094,
                        y1: 0.148,
                        crown: 0.009,
                        curve_f: 0.004,
                        curve_b: 0.004,
                        roof_col: paint,
                        pillar_col: paint,
                        trim_col: CHROME,
                        posts: &[-0.026, -0.065],
                        pillar_r: 0.0032,
                        mirrors: Some((0.024, 0.098, CHROME)),
                    });
                }
                1 => {
                    // Streamlined Art Deco Fastback Coupe.
                    sculpted_cabin(m, &Cabin {
                        z0: -0.056,
                        z1: 0.032,
                        t0: -0.032,
                        t1: 0.014,
                        w0: 0.045,
                        w1: 0.038,
                        y0: 0.094,
                        y1: 0.140,
                        crown: 0.009,
                        curve_f: 0.004,
                        curve_b: 0.004,
                        roof_col: paint,
                        pillar_col: paint,
                        trim_col: CHROME,
                        posts: &[],
                        pillar_r: 0.0032,
                        mirrors: Some((0.020, 0.098, CHROME)),
                    });
                    // Sweeping teardrop fastback spine down to the tail
                    let fast = [
                        Station { z: back + 0.006, y_bot: 0.070, w_bot: 0.036, y_mid: 0.076, w_mid: 0.035, y_top: 0.082, w_top: 0.026, y_crown: 0.087 },
                        Station { z: -0.086, y_bot: 0.086, w_bot: 0.043, y_mid: 0.104, w_mid: 0.041, y_top: 0.118, w_top: 0.034, y_crown: 0.125 },
                        Station { z: -0.038, y_bot: 0.094, w_bot: 0.044, y_mid: 0.118, w_mid: 0.042, y_top: 0.138, w_top: 0.037, y_crown: 0.146 },
                    ];
                    loft_body(m, &fast, paint, paint, 0.40);
                }
                _ => {
                    // Woody Wagon: cream crowned roof, dark wood panels with light ash framing stiles.
                    sculpted_cabin(m, &Cabin {
                        z0: back + 0.006,
                        z1: 0.038,
                        t0: back + 0.010,
                        t1: 0.022,
                        w0: 0.046,
                        w1: 0.040,
                        y0: 0.094,
                        y1: 0.148,
                        crown: 0.008,
                        curve_f: 0.003,
                        curve_b: 0.002,
                        roof_col: CREAM,
                        pillar_col: WOOD_TRIM,
                        trim_col: CHROME,
                        posts: &[-0.022, -0.070],
                        pillar_r: 0.0034,
                        mirrors: Some((0.024, 0.098, CHROME)),
                    });
                    for sx in [-1.0f32, 1.0] {
                        let x = sx * 0.0492;
                        m.quad_out(v(x, 0.044, back + 0.006), v(x, 0.044, 0.032), v(x, 0.092, 0.032), v(x, 0.092, back + 0.006), WOODY, v(0.0, 0.068, -0.04));
                        // Raised ash timber rails & vertical stiles
                        m.beam(v(x, 0.091, back + 0.006), v(x, 0.091, 0.032), 0.0022, WOOD_TRIM);
                        m.beam(v(x, 0.046, back + 0.006), v(x, 0.046, 0.032), 0.0020, WOOD_TRIM);
                        for z in [back + 0.008, -0.072, -0.022, 0.030] {
                            m.beam(v(x, 0.046, z), v(x, 0.091, z), 0.0020, WOOD_TRIM);
                        }
                    }
                }
            }
        }
    }

    // Tall Art Deco waterfall chrome grille, hood ornament, torpedo bullet headlamps.
    grille_slats(m, 0.020, 0.042, 0.089, front + 0.002, CHROME, CHROME, true, 6);
    m.beam(v(0.0, 0.095, front - 0.006), v(0.0, 0.100, front + 0.004), 0.0016, CHROME); // hood ornament
    bullet_headlamps(m, 0.043, 0.077, 0.122, 0.010, 0.022, CHROME, false);
    sculpted_bumper(m, 0.058, front + 0.010, 0.035, 0.0085, 0.016, CHROME, true, true);
    sculpted_bumper(m, 0.056, back - 0.006, 0.035, 0.0085, 0.014, CHROME, true, false);
    tail_lamps(m, 0.036, 0.060, back - 0.002);
    license_plate(m, 0.049, back - 0.003, false);
    if kind != 2 {
        rear_spare_z(m, 0.0, 0.067, back - 0.003, 0.024, paint, CHROME);
    }
    chassis_underpan(m, 0.046, 0.025, back, front, -0.088, 0.080, 0.027, 0.030);
    car_wheels(m, 0.056, -0.088, 0.080, 0.027, 0.018, WheelStyle::ThirtiesDogDish, paint);
}

/// 1946–64 Fifties Cruisers: long, low sculpted pontoon body with tapered nose,
/// chrome side spear, wrap-around panoramic windscreen, dramatic tailfins with
/// rocket lamps, hooded chrome headlamps, wide whitewalls & chrome hubcaps.
/// Finned hardtop sedan, convertible, station wagon, and rounded Beetle compact.
fn fifties(m: &mut Mesh, kind: u8, paint: Rgba) {
    if kind == 3 {
        compact(m, paint);
        return;
    }
    let w = 0.055f32;
    let (back, front, waist) = (-0.156f32, 0.152f32, 0.083f32);
    let rear_top = if kind == 2 { waist } else { 0.079 };
    let body_st = [
        Station { z: back, y_bot: 0.036, w_bot: w * 0.84, y_mid: 0.056, w_mid: w * 0.93, y_top: rear_top - 0.004, w_top: w * 0.88, y_crown: rear_top },
        Station { z: back + 0.022, y_bot: 0.032, w_bot: w * 0.90, y_mid: 0.058, w_mid: w, y_top: rear_top, w_top: w * 0.96, y_crown: rear_top + 0.005 },
        Station { z: -0.070, y_bot: 0.031, w_bot: w * 0.91, y_mid: 0.058, w_mid: w + 0.001, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.006 },
        Station { z: 0.068, y_bot: 0.031, w_bot: w * 0.91, y_mid: 0.058, w_mid: w + 0.001, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.007 },
        Station { z: front - 0.018, y_bot: 0.033, w_bot: w * 0.88, y_mid: 0.056, w_mid: w * 0.96, y_top: 0.078, w_top: w * 0.90, y_crown: 0.085 },
        Station { z: front, y_bot: 0.038, w_bot: w * 0.80, y_mid: 0.054, w_mid: w * 0.88, y_top: 0.072, w_top: w * 0.82, y_crown: 0.077 },
    ];
    loft_body(m, &body_st, paint, paint, 0.42);

    // Sculpted chrome-edged tailfins & rocket tail lamps + full-length chrome side spear.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-w * 0.96, -w * 0.78) } else { (w * 0.78, w * 0.96) };
        let fin_from = m.vertex_count();
        prism(
            m,
            a,
            b,
            &[(back + 0.002, 0.074), (-0.052, waist - 0.001), (-0.095, 0.095), (back - 0.004, 0.112), (back - 0.008, 0.088)],
            paint,
            paint,
        );
        m.smooth_normals_range(fin_from, 0.55);
        // Chrome fin crest trim & round rocket tail lamp
        let fx = sx * (w * 0.87);
        m.beam(v(fx, waist + 0.001, -0.052), v(fx, 0.112, back - 0.004), 0.0016, CHROME);
        m.cylinder_z(fx, 0.094, back - 0.011, back + 0.002, 0.0062, 10, CHROME, TAIL_LAMP);
        m.cylinder_z(fx, 0.094, back - 0.0125, back - 0.009, 0.0046, 10, TAIL_LAMP, TAIL_LAMP);
        // Sweeping chrome side spear + lower chrome rocker trim
        let x_side = sx * (w + 0.0018);
        m.beam(v(x_side, 0.063, back + 0.016), v(x_side, 0.067, front - 0.014), 0.0022, CHROME);
        m.beam(v(sx * (w * 0.93), 0.034, -0.062), v(sx * (w * 0.93), 0.034, 0.058), 0.0018, CHROME);
    }

    match kind {
        0 => {
            // Two-tone hardtop sedan with panoramic wrap-around windscreen.
            sculpted_cabin(m, &Cabin {
                z0: -0.082,
                z1: 0.054,
                t0: -0.062,
                t1: 0.014,
                w0: w * 0.93,
                w1: w * 0.82,
                y0: waist,
                y1: 0.128,
                crown: 0.008,
                curve_f: 0.007,
                curve_b: 0.006,
                roof_col: CREAM,
                pillar_col: CREAM,
                trim_col: CHROME,
                posts: &[-0.016],
                pillar_r: 0.0028,
                mirrors: Some((0.038, waist + 0.005, CHROME)),
            });
        }
        1 => {
            // Finned Convertible: wrap-around chrome-framed windscreen, interior tub,
            // two-tone bench seats, steering wheel, folded cream boot & driver.
            let inside = v(0.0, 0.10, 0.0);
            let wf_m = v(0.0, waist, 0.056);
            let tf_m = v(0.0, 0.118, 0.036);
            m.quad_out(v(-w * 0.88, waist, 0.048), wf_m, tf_m, v(-w * 0.80, 0.116, 0.028), CAR_GLASS, inside);
            m.quad_out(wf_m, v(w * 0.88, waist, 0.048), v(w * 0.80, 0.116, 0.028), tf_m, CAR_GLASS, inside);
            m.beam(v(-w * 0.80, 0.116, 0.028), tf_m, 0.0020, CHROME);
            m.beam(tf_m, v(w * 0.80, 0.116, 0.028), 0.0020, CHROME);
            for sx in [-1.0f32, 1.0] {
                m.beam(v(sx * w * 0.88, waist, 0.048), v(sx * w * 0.80, 0.116, 0.028), 0.0022, CHROME);
                // Chrome wing mirrors
                m.beam(v(sx * w * 0.92, waist + 0.003, 0.044), v(sx * (w + 0.009), waist + 0.008, 0.042), 0.0015, CHROME);
                m.cylinder_z(sx * (w + 0.010), waist + 0.008, 0.038, 0.045, 0.0042, 8, CHROME, CHROME);
            }
            // Cockpit floor, red dashboard cowl, two-tone cream seats, folded boot & driver.
            let dash = with([0.74, 0.18, 0.18, 1.0], mat::PAINT);
            m.block(v(-w * 0.84, waist - 0.008, -0.094), v(w * 0.84, waist + 0.001, 0.045), DARK);
            m.block(v(-w * 0.84, waist, 0.028), v(w * 0.84, waist + 0.010, 0.046), dash);
            tufted_seat(m, w * 0.78, waist - 0.004, -0.004, CREAM);
            tufted_seat(m, w * 0.78, waist - 0.004, -0.064, CREAM);
            m.cylinder_x(-w * 0.84, w * 0.84, waist + 0.010, -0.104, 0.013, 10, CREAM, CREAM);
            steering_wheel(m, 0.022, waist + 0.016, 0.022);
            driver(m, 0.022, waist - 0.004, 0.004, with([0.28, 0.42, 0.64, 1.0], mat::PAINT));
        }
        _ => {
            // Finned Station Wagon: full-length panoramic greenhouse & chrome roof luggage rack.
            sculpted_cabin(m, &Cabin {
                z0: back + 0.014,
                z1: 0.054,
                t0: back + 0.022,
                t1: 0.014,
                w0: w * 0.93,
                w1: w * 0.82,
                y0: waist,
                y1: 0.130,
                crown: 0.008,
                curve_f: 0.007,
                curve_b: 0.004,
                roof_col: CREAM,
                pillar_col: CREAM,
                trim_col: CHROME,
                posts: &[-0.016, -0.082],
                pillar_r: 0.0028,
                mirrors: Some((0.038, waist + 0.005, CHROME)),
            });
            for sx in [-0.030f32, 0.030] {
                m.beam(v(sx, 0.138, back + 0.034), v(sx, 0.138, -0.012), 0.0018, CHROME);
                for z in [back + 0.036, -0.072, -0.014] {
                    m.beam(v(sx, 0.131, z), v(sx, 0.138, z), 0.0016, CHROME);
                }
            }
            m.beam(v(-0.030, 0.138, back + 0.034), v(0.030, 0.138, back + 0.034), 0.0016, CHROME);
        }
    }

    // Wide chrome grille with horizontal bar, hooded chrome headlamps, Dagmar bumpers & whitewalls.
    grille_slats(m, 0.038, 0.044, 0.060, front + 0.001, CHROME, CHROME, false, 3);
    m.beam(v(0.0, 0.081, front - 0.018), v(0.0, 0.085, front - 0.004), 0.0016, CHROME); // jet hood ornament
    hooded_headlamps(m, 0.041, 0.067, front - 0.002, 0.0085);
    signals(m, 0.048, back - 0.005, 0.056, front + 0.004, 0.046);
    sculpted_bumper(m, w + 0.003, front + 0.006, 0.033, 0.011, 0.024, CHROME, true, true);
    sculpted_bumper(m, w + 0.003, back - 0.006, 0.033, 0.011, 0.022, CHROME, true, false);
    license_plate(m, 0.056, back - 0.002, false);
    wheel_arch(m, w, 0.094, 0.026, paint, 0.0035, 0.031);
    wheel_arch(m, w, -0.096, 0.026, paint, 0.0035, 0.031);
    chassis_underpan(m, w, 0.024, back, front, -0.096, 0.094, 0.026, 0.032);
    car_wheels(m, w - 0.006, -0.096, 0.094, 0.026, 0.018, WheelStyle::FiftiesWhitewall, CHROME);
}

/// The fifties' iconic rounded import compact (VW Beetle): genuinely domed
/// curved silhouette from sloping bonnet through arched cabin to louvered
/// engine deck, bulbous rounded fenders, round headlamps & curved chrome bumpers.
fn compact(m: &mut Mesh, paint: Rgba) {
    let w = 0.041f32;
    let (back, front) = (-0.108f32, 0.108f32);
    // Smoothly curved Beetle core body from tail to nose.
    let body_st = [
        Station { z: back, y_bot: 0.034, w_bot: 0.028, y_mid: 0.048, w_mid: 0.033, y_top: 0.060, w_top: 0.026, y_crown: 0.066 },
        Station { z: -0.082, y_bot: 0.030, w_bot: 0.036, y_mid: 0.056, w_mid: 0.041, y_top: 0.076, w_top: 0.035, y_crown: 0.084 },
        Station { z: -0.050, y_bot: 0.029, w_bot: 0.039, y_mid: 0.056, w_mid: 0.043, y_top: 0.079, w_top: 0.039, y_crown: 0.084 },
        Station { z: 0.044, y_bot: 0.029, w_bot: 0.039, y_mid: 0.056, w_mid: 0.043, y_top: 0.079, w_top: 0.039, y_crown: 0.084 },
        Station { z: 0.082, y_bot: 0.030, w_bot: 0.035, y_mid: 0.052, w_mid: 0.040, y_top: 0.069, w_top: 0.033, y_crown: 0.076 },
        Station { z: front, y_bot: 0.035, w_bot: 0.026, y_mid: 0.046, w_mid: 0.031, y_top: 0.056, w_top: 0.024, y_crown: 0.061 },
    ];
    loft_body(m, &body_st, paint, paint, 0.35);

    // Bulbous swept fenders & slim black running boards.
    for sx in [-1.0f32, 1.0] {
        let (a, b) = if sx < 0.0 { (-w - 0.011, -w + 0.004) } else { (w - 0.004, w + 0.011) };
        m.block(v(a + sx.min(0.0).abs() * 0.0, 0.029, -0.042), v(b, 0.034, 0.042), RUBBER);
        wing(m, a, b, 0.068, 0.024, 0.034, 0.074, 0.013, paint);
        wing(m, a, b, -0.068, 0.024, 0.034, 0.074, 0.013, paint);
    }

    // Domed Beetle greenhouse with strongly curved roofline.
    sculpted_cabin(m, &Cabin {
        z0: -0.064,
        z1: 0.044,
        t0: -0.036,
        t1: 0.012,
        w0: w * 0.94,
        w1: w * 0.72,
        y0: 0.079,
        y1: 0.118,
        crown: 0.010,
        curve_f: 0.006,
        curve_b: 0.008,
        roof_col: paint,
        pillar_col: paint,
        trim_col: CHROME,
        posts: &[-0.014],
        pillar_r: 0.0028,
        mirrors: Some((0.030, 0.084, CHROME)),
    });

    // Rear engine deck cooling louvers.
    for k in 0..4 {
        let z = -0.095 + k as f32 * 0.006;
        let y = 0.068 + k as f32 * 0.0035;
        m.beam(v(-0.016, y, z), v(0.016, y, z), 0.0012, DARK);
    }

    // Bug-eyed chrome headlamps nestled into the front fenders, curved bumpers & chrome hubcaps.
    hooded_headlamps(m, 0.038, 0.058, 0.094, 0.0082);
    signals(m, 0.032, back - 0.003, 0.054, front - 0.002, 0.046);
    sculpted_bumper(m, w + 0.006, front + 0.006, 0.032, 0.008, 0.014, CHROME, true, true);
    sculpted_bumper(m, w + 0.006, back - 0.006, 0.032, 0.008, 0.014, CHROME, true, false);
    tail_lamps(m, 0.035, 0.050, back - 0.002);
    license_plate(m, 0.050, back - 0.003, false);
    chassis_underpan(m, w, 0.023, back, front, -0.068, 0.068, 0.024, 0.018);
    car_wheels(m, w + 0.001, -0.068, 0.068, 0.024, 0.016, WheelStyle::ThirtiesDogDish, CREAM);
}

/// 1965–94 Boxy Classics: taut wedge-edged three-box proportions with crisp
/// beltline crease, recessed quad rectangular headlamps in dark grille,
/// rubber-faced impact bumpers, black side rub-strips, mirrors & rally wheels.
/// Three-box sedan, 80s compact hatchback, woodgrain wagon, and squarebody pickup.
fn boxy(m: &mut Mesh, kind: u8, paint: Rgba) {
    let w = 0.053f32;
    let (back, front, waist) = match kind {
        1 => (-0.120f32, 0.122f32, 0.080f32),
        3 => (-0.150f32, 0.144f32, 0.084f32),
        _ => (-0.146f32, 0.146f32, 0.080f32),
    };
    let (z_rb, z_rf) = (back + 0.046, front - 0.048);

    match kind {
        3 => {
            // Classic Squarebody Pickup: crisp hood & cab + plank/dark-lined bed.
            let cab_st = [
                Station { z: -0.018, y_bot: 0.035, w_bot: w * 0.92, y_mid: 0.058, w_mid: w, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.004 },
                Station { z: 0.052, y_bot: 0.035, w_bot: w * 0.92, y_mid: 0.058, w_mid: w, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.004 },
                Station { z: front - 0.008, y_bot: 0.036, w_bot: w * 0.90, y_mid: 0.058, w_mid: w * 0.98, y_top: waist - 0.002, w_top: w * 0.93, y_crown: waist + 0.002 },
                Station { z: front, y_bot: 0.040, w_bot: w * 0.86, y_mid: 0.058, w_mid: w * 0.94, y_top: waist - 0.005, w_top: w * 0.88, y_crown: waist - 0.003 },
            ];
            loft_body(m, &cab_st, paint, paint, 0.62);
            sculpted_cabin(m, &Cabin {
                z0: -0.016,
                z1: 0.046,
                t0: -0.012,
                t1: 0.022,
                w0: w * 0.94,
                w1: w * 0.88,
                y0: waist,
                y1: 0.134,
                crown: 0.004,
                curve_f: 0.002,
                curve_b: 0.001,
                roof_col: paint,
                pillar_col: paint,
                trim_col: CHROME,
                posts: &[],
                pillar_r: 0.0030,
                mirrors: Some((0.032, waist + 0.005, CHROME)),
            });
            load_bed(m, w, 0.036, waist - 0.001, back, -0.020, paint, DARK);
        }
        _ => {
            let body_st = [
                Station { z: back, y_bot: 0.038, w_bot: w * 0.88, y_mid: 0.056, w_mid: w * 0.95, y_top: waist - 0.003, w_top: w * 0.91, y_crown: waist },
                Station { z: back + 0.012, y_bot: 0.032, w_bot: w * 0.92, y_mid: 0.056, w_mid: w, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.003 },
                Station { z: 0.055, y_bot: 0.032, w_bot: w * 0.92, y_mid: 0.056, w_mid: w, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.003 },
                Station { z: front - 0.012, y_bot: 0.033, w_bot: w * 0.91, y_mid: 0.056, w_mid: w * 0.98, y_top: waist - 0.003, w_top: w * 0.94, y_crown: waist },
                Station { z: front, y_bot: 0.038, w_bot: w * 0.86, y_mid: 0.054, w_mid: w * 0.94, y_top: waist - 0.006, w_top: w * 0.89, y_crown: waist - 0.004 },
            ];
            loft_body(m, &body_st, paint, paint, 0.62);
            match kind {
                0 => {
                    // Crisp Three-Box Sedan
                    sculpted_cabin(m, &Cabin {
                        z0: -0.076,
                        z1: 0.054,
                        t0: -0.056,
                        t1: 0.018,
                        w0: w * 0.94,
                        w1: w * 0.86,
                        y0: waist,
                        y1: 0.128,
                        crown: 0.004,
                        curve_f: 0.002,
                        curve_b: 0.002,
                        roof_col: paint,
                        pillar_col: paint,
                        trim_col: TRIM_DARK,
                        posts: &[-0.012],
                        pillar_r: 0.0030,
                        mirrors: Some((0.038, waist + 0.004, TRIM_DARK)),
                    });
                }
                1 => {
                    // 80s Compact Hatchback (VW Golf / Civic silhouette)
                    sculpted_cabin(m, &Cabin {
                        z0: back + 0.008,
                        z1: 0.044,
                        t0: back + 0.034,
                        t1: 0.008,
                        w0: w * 0.94,
                        w1: w * 0.85,
                        y0: waist,
                        y1: 0.129,
                        crown: 0.004,
                        curve_f: 0.003,
                        curve_b: 0.002,
                        roof_col: paint,
                        pillar_col: paint,
                        trim_col: TRIM_DARK,
                        posts: &[-0.022],
                        pillar_r: 0.0032,
                        mirrors: Some((0.030, waist + 0.004, TRIM_DARK)),
                    });
                }
                _ => {
                    // Woodgrain Station Wagon with roof rack & bright-framed timber panels
                    sculpted_cabin(m, &Cabin {
                        z0: back + 0.008,
                        z1: 0.054,
                        t0: back + 0.018,
                        t1: 0.018,
                        w0: w * 0.94,
                        w1: w * 0.86,
                        y0: waist,
                        y1: 0.130,
                        crown: 0.004,
                        curve_f: 0.002,
                        curve_b: 0.002,
                        roof_col: paint,
                        pillar_col: paint,
                        trim_col: CHROME,
                        posts: &[-0.012, -0.078],
                        pillar_r: 0.0030,
                        mirrors: Some((0.038, waist + 0.004, CHROME)),
                    });
                    for sx in [-1.0f32, 1.0] {
                        let x = sx * (w + 0.0012);
                        m.quad_out(v(x, 0.046, back + 0.014), v(x, 0.046, front - 0.026), v(x, waist - 0.008, front - 0.026), v(x, waist - 0.008, back + 0.014), WOODY, v(0.0, 0.06, 0.0));
                        m.beam(v(x, waist - 0.007, back + 0.014), v(x, waist - 0.007, front - 0.026), 0.0015, WOOD_TRIM);
                        m.beam(v(x, 0.046, back + 0.014), v(x, 0.046, front - 0.026), 0.0015, WOOD_TRIM);
                    }
                    // Roof rack bars
                    for sx in [-0.034f32, 0.034] {
                        m.beam(v(sx, 0.136, back + 0.030), v(sx, 0.136, -0.010), 0.0018, CHROME);
                    }
                }
            }
        }
    }

    // Black side rub-strip molding (sedan, hatch, pickup)
    if kind != 2 {
        for sx in [-1.0f32, 1.0] {
            let x = sx * (w + 0.0014);
            m.beam(v(x, 0.054, z_rb + 0.032), v(x, 0.054, z_rf - 0.032), 0.0018, RUBBER);
        }
    }

    // Recessed dark egg-crate grille, quad rectangular headlamps, rubber impact bumpers,
    // full-width dark rear taillight garnish & rally wheels.
    grille_slats(m, 0.026, 0.050, 0.069, front, DARK, SILVER, false, 3);
    quad_headlamps(m, 0.038, 0.052, front, 0.018, 0.014);
    signals(m, 0.048, back - 0.003, 0.054, front + 0.001, 0.045);
    sculpted_bumper(m, w + 0.003, front + 0.004, 0.031, 0.013, 0.022, RUBBER, false, true);
    sculpted_bumper(m, w + 0.003, back - 0.004, 0.031, 0.013, 0.020, RUBBER, false, false);
    // Rear dark taillight garnish strip + wide rectangular tail lamps + license plate
    m.block(v(-w * 0.88, 0.054, back - 0.0025), v(w * 0.88, 0.068, back + 0.001), DARK);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.034 - 0.012, 0.055, back - 0.0035), v(sx * 0.034 + 0.012, 0.067, back + 0.001), TAIL_LAMP);
    }
    license_plate(m, 0.060, back - 0.0035, false);
    let flare = if kind == 1 { RUBBER } else { paint };
    wheel_arch(m, w, z_rf, 0.026, flare, 0.0038, 0.032);
    wheel_arch(m, w, z_rb, 0.026, flare, 0.0038, 0.032);
    chassis_underpan(m, w, 0.024, back, front, z_rb, z_rf, 0.026, 0.032);
    car_wheels(m, w - 0.006, z_rb, z_rf, 0.026, 0.019, WheelStyle::BoxyRally, SILVER);
}

/// 1995+ Modern Aero: wind-tunnel sculpted lofted body with tapered nose,
/// curved tumblehome, swept projector headlamps, lower air-dam grille,
/// sculpted fender arches, body-colored aero mirrors, shark-fin antenna,
/// wrap-around tail-light bar, and 5-spoke silver alloy wheels.
/// Modern sedan, muscular SUV, sleek minivan, and athletic compact hatchback.
fn modern(m: &mut Mesh, kind: u8, paint: Rgba) {
    match kind {
        0 => {
            // Sculpted Modern Sedan: tapered aero nose, sleek fastback greenhouse, short high deck.
            let (w, back, front, waist) = (0.054f32, -0.144f32, 0.146f32, 0.082f32);
            let body_st = [
                Station { z: back, y_bot: 0.036, w_bot: w * 0.84, y_mid: 0.056, w_mid: w * 0.94, y_top: 0.078, w_top: w * 0.88, y_crown: 0.082 },
                Station { z: back + 0.018, y_bot: 0.031, w_bot: w * 0.90, y_mid: 0.056, w_mid: w, y_top: waist + 0.003, w_top: w * 0.95, y_crown: waist + 0.007 },
                Station { z: -0.050, y_bot: 0.030, w_bot: w * 0.91, y_mid: 0.056, w_mid: w + 0.001, y_top: waist + 0.001, w_top: w * 0.95, y_crown: waist + 0.006 },
                Station { z: 0.066, y_bot: 0.030, w_bot: w * 0.91, y_mid: 0.055, w_mid: w, y_top: waist - 0.002, w_top: w * 0.94, y_crown: waist + 0.005 },
                Station { z: front - 0.016, y_bot: 0.031, w_bot: w * 0.88, y_mid: 0.052, w_mid: w * 0.98, y_top: 0.068, w_top: w * 0.90, y_crown: 0.074 },
                Station { z: front, y_bot: 0.035, w_bot: w * 0.78, y_mid: 0.048, w_mid: w * 0.86, y_top: 0.060, w_top: w * 0.78, y_crown: 0.064 },
            ];
            loft_body(m, &body_st, paint, paint, 0.36);
            sculpted_cabin(m, &Cabin {
                z0: -0.098,
                z1: 0.062,
                t0: -0.066,
                t1: 0.012,
                w0: w * 0.92,
                w1: w * 0.80,
                y0: waist - 0.001,
                y1: 0.122,
                crown: 0.007,
                curve_f: 0.008,
                curve_b: 0.007,
                roof_col: paint,
                pillar_col: TRIM_DARK,
                trim_col: TRIM_DARK,
                posts: &[-0.018],
                pillar_r: 0.0028,
                mirrors: Some((0.044, waist + 0.003, paint)),
            });
            // Door handles & shark-fin roof antenna
            for sx in [-1.0f32, 1.0] {
                for z in [-0.044f32, 0.004] {
                    m.beam(v(sx * (w + 0.0012), 0.072, z - 0.005), v(sx * (w + 0.0012), 0.072, z + 0.005), 0.0014, TRIM_DARK);
                }
            }
            prism(m, -0.0018, 0.0018, &[(-0.054, 0.129), (-0.040, 0.129), (-0.052, 0.138)], paint, paint);
            // Sculpted front grille + lower air dam + proud wrapped projector headlamps
            grille_slats(m, 0.024, 0.046, 0.058, front, CHROME, DARK, false, 3);
            m.block(v(-0.034, 0.034, front - 0.004), v(0.034, 0.042, front + 0.002), DARK);
            aero_headlamps(m, 0.025, 0.049, 0.052, 0.010, front - 0.001, front - 0.012);
            signals(m, 0.044, back - 0.001, 0.056, front - 0.005, 0.043);
            // Wrap-around rear LED tail lamps + dark lower diffuser + license plate
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.034 - 0.013, 0.062, back - 0.003), v(sx * 0.034 + 0.013, 0.073, back + 0.002), TAIL_LAMP);
            }
            m.block(v(-0.034, 0.033, back - 0.002), v(0.034, 0.042, back + 0.004), DARK);
            license_plate(m, 0.054, back - 0.002, false);
            wheel_arch(m, w, front - 0.048, 0.026, paint, 0.0035, 0.030);
            wheel_arch(m, w, back + 0.046, 0.026, paint, 0.0035, 0.030);
            chassis_underpan(m, w, 0.023, back, front, back + 0.046, front - 0.048, 0.026, 0.028);
            car_wheels(m, w - 0.006, back + 0.046, front - 0.048, 0.026, 0.019, WheelStyle::ModernAlloy, SILVER);
        }
        1 => {
            // Muscular Modern SUV / Crossover: sculpted hood, black lower cladding & fender flares,
            // roof rails, rear spoiler, properly-mounted covered rear spare & large 5-spoke alloys.
            let (w, back, front, waist) = (0.057f32, -0.144f32, 0.144f32, 0.098f32);
            let body_st = [
                Station { z: back, y_bot: 0.046, w_bot: w * 0.84, y_mid: 0.068, w_mid: w * 0.93, y_top: waist - 0.002, w_top: w * 0.89, y_crown: waist + 0.002 },
                Station { z: back + 0.016, y_bot: 0.040, w_bot: w * 0.90, y_mid: 0.068, w_mid: w, y_top: waist, w_top: w * 0.95, y_crown: waist + 0.005 },
                Station { z: 0.060, y_bot: 0.040, w_bot: w * 0.90, y_mid: 0.068, w_mid: w, y_top: waist, w_top: w * 0.95, y_crown: waist + 0.006 },
                Station { z: front - 0.018, y_bot: 0.042, w_bot: w * 0.88, y_mid: 0.066, w_mid: w * 0.96, y_top: 0.088, w_top: w * 0.89, y_crown: 0.094 },
                Station { z: front, y_bot: 0.046, w_bot: w * 0.78, y_mid: 0.064, w_mid: w * 0.88, y_top: 0.080, w_top: w * 0.79, y_crown: 0.084 },
            ];
            loft_body(m, &body_st, paint, paint, 0.42);
            // Black lower rocker cladding & front/rear skid plates
            for sx in [-1.0f32, 1.0] {
                let x = sx * (w * 0.96);
                m.block(v(x.min(x + sx * 0.003), 0.038, back + 0.072), v(x.max(x + sx * 0.003), 0.052, front - 0.072), RUBBER);
            }
            m.block(v(-0.032, 0.040, front - 0.002), v(0.032, 0.052, front + 0.004), SILVER);
            m.block(v(-0.032, 0.040, back - 0.004), v(0.032, 0.052, back + 0.002), SILVER);

            sculpted_cabin(m, &Cabin {
                z0: back + 0.006,
                z1: 0.060,
                t0: back + 0.020,
                t1: 0.020,
                w0: w * 0.93,
                w1: w * 0.82,
                y0: waist,
                y1: 0.162,
                crown: 0.007,
                curve_f: 0.006,
                curve_b: 0.004,
                roof_col: paint,
                pillar_col: TRIM_DARK,
                trim_col: TRIM_DARK,
                posts: &[-0.016, -0.084],
                pillar_r: 0.0032,
                mirrors: Some((0.040, waist + 0.005, paint)),
            });
            // Roof rails & rear roof spoiler
            for sx in [-0.039f32, 0.039] {
                m.beam(v(sx, 0.169, back + 0.032), v(sx, 0.169, 0.012), 0.0022, TRIM_DARK);
                for z in [back + 0.034, -0.050, 0.010] {
                    m.beam(v(sx, 0.162, z), v(sx, 0.169, z), 0.0020, TRIM_DARK);
                }
            }
            m.block(v(-0.042, 0.160, back + 0.006), v(0.042, 0.166, back + 0.022), paint);

            grille_slats(m, 0.028, 0.062, 0.082, front, SILVER, DARK, true, 5);
            aero_headlamps(m, 0.030, 0.050, 0.070, 0.013, front, front - 0.012);
            signals(m, 0.048, back - 0.002, 0.074, front - 0.004, 0.058);
            sculpted_bumper(m, w + 0.002, front + 0.004, 0.041, 0.015, 0.022, RUBBER, false, true);
            sculpted_bumper(m, w + 0.002, back - 0.004, 0.041, 0.015, 0.022, RUBBER, false, false);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.044 - 0.007, 0.084, back - 0.003), v(sx * 0.044 + 0.007, 0.104, back + 0.002), TAIL_LAMP);
            }
            // Properly Z-oriented covered spare tyre mounted on the tailgate!
            rear_spare_z(m, 0.0, 0.086, back - 0.003, 0.028, paint, SILVER);
            wheel_arch(m, w, front - 0.045, 0.033, RUBBER, 0.0052, 0.040);
            wheel_arch(m, w, back + 0.045, 0.033, RUBBER, 0.0052, 0.040);
            chassis_underpan(m, w, 0.030, back, front, back + 0.045, front - 0.045, 0.033, 0.034);
            car_wheels(m, w - 0.004, back + 0.045, front - 0.045, 0.033, 0.022, WheelStyle::ModernAlloy, SILVER);
        }
        2 => {
            // Sleek Modern Minivan: clean sculpted short aero bonnet, smooth tall greenhouse
            // (no pointy red wedge!), sliding door rail, roof spoiler & alloy wheels.
            let (w, back, front, waist) = (0.056f32, -0.146f32, 0.146f32, 0.088f32);
            let body_st = [
                Station { z: back, y_bot: 0.038, w_bot: w * 0.84, y_mid: 0.060, w_mid: w * 0.93, y_top: waist - 0.002, w_top: w * 0.89, y_crown: waist + 0.002 },
                Station { z: back + 0.016, y_bot: 0.032, w_bot: w * 0.90, y_mid: 0.060, w_mid: w, y_top: waist, w_top: w * 0.96, y_crown: waist + 0.004 },
                Station { z: 0.082, y_bot: 0.032, w_bot: w * 0.90, y_mid: 0.060, w_mid: w, y_top: waist, w_top: w * 0.95, y_crown: waist + 0.005 },
                Station { z: front - 0.020, y_bot: 0.033, w_bot: w * 0.86, y_mid: 0.054, w_mid: w * 0.95, y_top: 0.072, w_top: w * 0.86, y_crown: 0.077 },
                Station { z: front, y_bot: 0.038, w_bot: w * 0.74, y_mid: 0.050, w_mid: w * 0.84, y_top: 0.062, w_top: w * 0.74, y_crown: 0.065 },
            ];
            loft_body(m, &body_st, paint, paint, 0.38);
            sculpted_cabin(m, &Cabin {
                z0: back + 0.006,
                z1: 0.084,
                t0: back + 0.022,
                t1: 0.022,
                w0: w * 0.94,
                w1: w * 0.80,
                y0: waist,
                y1: 0.142,
                crown: 0.007,
                curve_f: 0.008,
                curve_b: 0.005,
                roof_col: paint,
                pillar_col: TRIM_DARK,
                trim_col: TRIM_DARK,
                posts: &[0.018, -0.062],
                pillar_r: 0.0030,
                mirrors: Some((0.060, waist + 0.004, paint)),
            });
            // Sliding door track channel + rear spoiler
            for sx in [-1.0f32, 1.0] {
                m.beam(v(sx * (w + 0.0012), waist - 0.008, back + 0.022), v(sx * (w + 0.0012), waist - 0.008, -0.055), 0.0013, DARK);
            }
            m.block(v(-0.042, 0.141, back + 0.006), v(0.042, 0.146, back + 0.022), paint);

            grille_slats(m, 0.026, 0.048, 0.060, front, CHROME, DARK, false, 3);
            m.block(v(-0.034, 0.036, front - 0.004), v(0.034, 0.044, front + 0.002), DARK);
            aero_headlamps(m, 0.027, 0.048, 0.056, 0.011, front - 0.001, front - 0.015);
            signals(m, 0.045, back - 0.002, 0.064, front - 0.006, 0.046);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.038 - 0.012, 0.072, back - 0.003), v(sx * 0.038 + 0.012, 0.084, back + 0.002), TAIL_LAMP);
            }
            license_plate(m, 0.060, back - 0.002, false);
            wheel_arch(m, w, front - 0.042, 0.027, paint, 0.0040, 0.032);
            wheel_arch(m, w, back + 0.044, 0.027, paint, 0.0040, 0.032);
            chassis_underpan(m, w, 0.024, back, front, back + 0.044, front - 0.042, 0.027, 0.030);
            car_wheels(m, w - 0.006, back + 0.044, front - 0.042, 0.027, 0.019, WheelStyle::ModernAlloy, SILVER);
        }
        _ => {
            // Athletic Modern Compact Hatchback: wide planted stance, curved hood,
            // raked rear hatch with roof spoiler, sculpted side crease & 5-spoke alloys.
            let (w, back, front, waist) = (0.051f32, -0.116f32, 0.118f32, 0.082f32);
            let body_st = [
                Station { z: back, y_bot: 0.036, w_bot: w * 0.82, y_mid: 0.058, w_mid: w * 0.92, y_top: waist, w_top: w * 0.86, y_crown: waist + 0.004 },
                Station { z: back + 0.014, y_bot: 0.031, w_bot: w * 0.90, y_mid: 0.058, w_mid: w, y_top: waist + 0.002, w_top: w * 0.94, y_crown: waist + 0.006 },
                Station { z: 0.046, y_bot: 0.031, w_bot: w * 0.90, y_mid: 0.056, w_mid: w, y_top: waist - 0.001, w_top: w * 0.93, y_crown: waist + 0.005 },
                Station { z: front - 0.018, y_bot: 0.032, w_bot: w * 0.86, y_mid: 0.052, w_mid: w * 0.94, y_top: 0.070, w_top: w * 0.85, y_crown: 0.075 },
                Station { z: front, y_bot: 0.036, w_bot: w * 0.74, y_mid: 0.048, w_mid: w * 0.82, y_top: 0.060, w_top: w * 0.72, y_crown: 0.064 },
            ];
            loft_body(m, &body_st, paint, paint, 0.36);
            sculpted_cabin(m, &Cabin {
                z0: back + 0.006,
                z1: 0.052,
                t0: back + 0.032,
                t1: 0.004,
                w0: w * 0.92,
                w1: w * 0.78,
                y0: waist,
                y1: 0.124,
                crown: 0.006,
                curve_f: 0.007,
                curve_b: 0.005,
                roof_col: paint,
                pillar_col: TRIM_DARK,
                trim_col: TRIM_DARK,
                posts: &[-0.026],
                pillar_r: 0.0028,
                mirrors: Some((0.032, waist + 0.004, paint)),
            });
            // Sporty rear hatch spoiler
            m.block(v(-0.036, 0.123, back + 0.016), v(0.036, 0.128, back + 0.034), paint);

            grille_slats(m, 0.022, 0.044, 0.058, front, DARK, SILVER, false, 2);
            aero_headlamps(m, 0.024, 0.044, 0.054, 0.011, front - 0.001, front - 0.014);
            signals(m, 0.040, back - 0.002, 0.062, front - 0.006, 0.045);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.034 - 0.011, 0.066, back - 0.003), v(sx * 0.034 + 0.011, 0.078, back + 0.002), TAIL_LAMP);
            }
            m.block(v(-0.030, 0.034, back - 0.002), v(0.030, 0.043, back + 0.004), RUBBER);
            license_plate(m, 0.054, back - 0.002, false);
            wheel_arch(m, w, front - 0.035, 0.025, paint, 0.0038, 0.031);
            wheel_arch(m, w, back + 0.034, 0.025, paint, 0.0038, 0.031);
            chassis_underpan(m, w, 0.023, back, front, back + 0.034, front - 0.035, 0.025, 0.026);
            car_wheels(m, w - 0.006, back + 0.034, front - 0.035, 0.025, 0.018, WheelStyle::ModernAlloy, SILVER);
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

/// How fast wheels are drawn turning, of how fast they'd roll: an engine's
/// drivers and the small wheels of its train. Trains here go so fast for
/// their size that at the true rate a dozen spokes a turn would pass a
/// sixtieth of a second apart, and look to stand still.
const DRIVER_TURN: f32 = 0.45;
pub(super) const BOGIE_TURN: f32 = 0.33;

/// Marks on the outer faces (at x either side) of a pair of plain wheels,
/// so they're seen to turn: a bright rim's edge and three cast ribs.
pub(super) fn wheel_marks(m: &mut Mesh, x: f32, y: f32, z: f32, r: f32) {
    let bright = with([0.62, 0.62, 0.60, 1.0], mat::METAL);
    for sx in [-x, x] {
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU;
            let at = |rr: f32, da: f32| v(sx, y + rr * (a + da).cos(), z + rr * (a + da).sin());
            m.quad_out(at(r * 0.22, -0.5), at(r * 0.22, 0.5), at(r * 0.94, 0.20), at(r * 0.94, -0.20), bright, v(0.0, y, z));
        }
    }
}

/// A steam engine's driving wheels on one axle: spoked, each with its
/// crank pin and the counterweight across from it, a quarter turn apart
/// from one side to the other.
fn drivers(m: &mut Mesh, x: f32, z: f32, r: f32, crank: f32, paint: Rgba) {
    let from = m.vertex_count();
    let steel = with([0.55, 0.55, 0.55, 1.0], mat::METAL);
    for sx in [-x, x] {
        spoked_wheel(m, sx, z, r, 12, paint);
        // (The far side's pin starts a quarter turn on: see the shader.)
        let a0 = if sx < 0.0 { std::f32::consts::FRAC_PI_2 } else { 0.0 };
        let out = sx.signum() * 0.007;
        let at = |rr: f32, a: f32, o: f32| v(sx + o, r + rr * (a0 + a).cos(), z + rr * (a0 + a).sin());
        for k in 0..4 {
            let (a, b) = (std::f32::consts::PI + (k as f32 - 2.0) * 0.33, std::f32::consts::PI + (k as f32 - 1.0) * 0.33);
            m.quad_out(at(r * 0.58, a, out), at(r * 0.58, b, out), at(r * 0.95, b, out), at(r * 0.95, a, out), darken(paint, 0.55), v(0.0, r, z));
        }
        m.beam(at(0.0, 0.0, out), at(crank, 0.0, out), 0.0055, steel);
        let pin = at(crank, 0.0, 0.0);
        m.cylinder_x(sx.min(sx + sx.signum() * 0.014), sx.max(sx + sx.signum() * 0.014), pin[1], pin[2], 0.0058, 8, steel, SILVER);
    }
    m.moves(from, Motion::Wheel { y: r, z, r: r / DRIVER_TURN });
}

/// The rods of an engine whose driving wheels (radius r) stand from `back`
/// to `front`: along each side a coupling rod from pin to pin, and a
/// connecting rod on to its crosshead at `head`, on a piston rod in to the
/// cylinder.
fn side_rods(m: &mut Mesh, x: f32, r: f32, crank: f32, back: f32, front: f32, head: V3) {
    let turn = r / DRIVER_TURN;
    for sx in [-x, x] {
        let out = sx + sx.signum() * 0.005;
        let from = m.vertex_count();
        m.beam(v(sx, r, back - 0.004), v(sx, r, front + 0.004), 0.0042, SILVER);
        m.moves(from, Motion::Rod { crank, r: turn });
        // Its back half goes round with the pin, its front to and fro.
        let from = m.vertex_count();
        m.beam(v(out, r, front), v(out, head[1], head[2]), 0.0036, SILVER);
        let ends: Vec<bool> = m.positions[from..].iter().map(|p| p[2] > 0.5 * (front + head[2])).collect();
        m.moves(from, Motion::Rod { crank, r: turn });
        for (k, slides) in ends.into_iter().enumerate() {
            if slides {
                m.motion[from + k] = Motion::Slide { crank, r: turn };
            }
        }
        let from = m.vertex_count();
        m.block(v(sx - 0.005, head[1] - 0.007, head[2] - 0.008), v(sx + 0.005, head[1] + 0.007, head[2] + 0.008), SILVER);
        m.beam(v(sx, head[1], head[2]), v(sx, head[1], head[2] + 0.05), 0.0026, SILVER);
        m.moves(from, Motion::Slide { crank, r: turn });
    }
}

/// Detailed 2-axle railway bogie with cast steel sideframes, bolster springs & flanged wheels.
fn rail_truck_2(m: &mut Mesh, zc: f32, r: f32) {
    let steel = with([0.20, 0.21, 0.23, 1.0], mat::METAL);
    m.block(v(-0.058, 0.018, zc - 0.044), v(0.058, 0.036, zc + 0.044), DARK);
    for sx in [-0.064f32, 0.064] {
        // Arched cast sideframe + bolster spring block
        m.block(v(sx - 0.004, 0.017, zc - 0.048), v(sx + 0.004, 0.029, zc + 0.048), steel);
        m.block(v(sx - 0.005, 0.016, zc - 0.011), v(sx + 0.005, 0.035, zc + 0.011), darken(steel, 0.85));
    }
    for dz in [-0.031f32, 0.031] {
        let from = m.vertex_count();
        m.cylinder_x(-0.058, 0.058, r, zc + dz, 0.005, 6, DARK, DARK);
        for sx in [-0.056f32, 0.056] {
            m.cylinder_x(sx - 0.006, sx + 0.006, r, zc + dz, r, 12, steel, DARK);
            m.cylinder_x(sx - 0.007, sx + 0.007, r, zc + dz, r * 0.62, 10, DARK, SILVER);
        }
        wheel_marks(m, 0.0635, r, zc + dz, r);
        m.moves(from, Motion::Wheel { y: r, z: zc + dz, r: r / BOGIE_TURN });
    }
}

/// Heavy 3-axle diesel locomotive bogie with sideframes, traction motor boxes & wheels.
fn rail_truck_3(m: &mut Mesh, zc: f32, r: f32) {
    let steel = with([0.22, 0.23, 0.25, 1.0], mat::METAL);
    m.block(v(-0.060, 0.018, zc - 0.074), v(0.060, 0.040, zc + 0.074), DARK);
    for sx in [-0.066f32, 0.066] {
        m.block(v(sx - 0.0045, 0.018, zc - 0.078), v(sx + 0.0045, 0.034, zc + 0.078), steel);
        for dz in [-0.025f32, 0.025] {
            m.block(v(sx - 0.0055, 0.017, zc + dz - 0.009), v(sx + 0.0055, 0.038, zc + dz + 0.009), darken(steel, 0.8));
        }
    }
    for dz in [-0.050f32, 0.0, 0.050] {
        let from = m.vertex_count();
        m.cylinder_x(-0.060, 0.060, r, zc + dz, 0.0055, 6, DARK, DARK);
        for sx in [-0.058f32, 0.058] {
            m.cylinder_x(sx - 0.0065, sx + 0.0065, r, zc + dz, r, 12, steel, DARK);
            m.cylinder_x(sx - 0.0075, sx + 0.0075, r, zc + dz, r * 0.60, 10, DARK, SILVER);
        }
        wheel_marks(m, 0.066, r, zc + dz, r);
        m.moves(from, Motion::Wheel { y: r, z: zc + dz, r: r / BOGIE_TURN });
    }
}

/// Front & rear knuckle couplers at ±z_end.
fn couplers(m: &mut Mesh, z_back: f32, z_front: f32, y: f32) {
    let iron = with([0.16, 0.16, 0.18, 1.0], mat::METAL);
    m.block(v(-0.010, y - 0.006, z_back - 0.020), v(0.010, y + 0.006, z_back + 0.004), iron);
    m.block(v(-0.010, y - 0.006, z_front - 0.004), v(0.010, y + 0.006, z_front + 0.020), iron);
}

/// Four locomotive eras:
/// 0: 1885–1924 4-4-0 American Steam Locomotive with coal tender.
/// 1: 1925–1949 Heavy Streamlined 4-6-2 Pacific Steam Locomotive with tender.
/// 2: 1950–1984 Streamlined F7 Warbonnet Diesel with sculpted bulldog nose.
/// 3: 1985+ Modern Wide-Cab Intermodal Freight Diesel.
pub(super) fn locomotive(m: &mut Mesh, era: u8) {
    match era {
        0 => loco_american_440(m),
        1 => loco_pacific_462(m),
        2 => loco_f7_diesel(m),
        _ => loco_modern_diesel(m),
    }
}

/// 1885–1924 American 4-4-0 Steam Locomotive: properly aligned boiler & smokebox
/// via `cylinder_z`, gleaming brass bands & domes, flared balloon stack, ornate
/// brass lantern headlamp, slatted red cowcatcher, red-spoked driving wheels
/// with side rods & cylinders, mahogany cab, and heaped coal tender.
fn loco_american_440(m: &mut Mesh) {
    let iron = with([0.11, 0.11, 0.12, 1.0], mat::METAL);
    let jacket = with([0.16, 0.24, 0.21, 1.0], mat::PAINT);
    let red = with([0.62, 0.14, 0.12, 1.0], mat::PAINT);
    let wood_cab = with([0.46, 0.19, 0.12, 1.0], mat::PLANKS);

    // Main locomotive steel frame & side running boards with handrails.
    m.cuboid(v(-0.056, 0.042, -0.13), v(0.056, 0.068, 0.275), iron, iron);
    for sx in [-1.0f32, 1.0] {
        let bx = sx * 0.068;
        m.block(v(bx.min(sx * 0.054), 0.095, -0.02), v(bx.max(sx * 0.054), 0.103, 0.24), red);
        m.beam(v(sx * 0.072, 0.155, -0.02), v(sx * 0.072, 0.155, 0.24), 0.0022, BRASS);
        for z in [0.02f32, 0.12, 0.22] {
            m.beam(v(sx * 0.066, 0.142, z), v(sx * 0.072, 0.155, z), 0.0018, BRASS);
        }
    }

    // Smooth cylindrical boiler (-0.02..+0.19) + black smokebox (+0.19..+0.268) + convex front door!
    let from_b = m.vertex_count();
    m.cylinder_z(0.0, 0.136, -0.025, 0.190, 0.066, 16, jacket, iron);
    m.cylinder_z(0.0, 0.136, 0.188, 0.268, 0.065, 16, iron, iron);
    // Forward-facing smokebox front door & brass number plate
    m.cylinder_z(0.0, 0.136, 0.266, 0.278, 0.050, 14, darken(iron, 0.85), iron);
    m.cylinder_z(0.0, 0.136, 0.277, 0.283, 0.018, 10, BRASS, BRASS);
    // Gleaming brass boiler bands
    for z in [0.015f32, 0.085, 0.155, 0.188] {
        m.cylinder_z(0.0, 0.136, z, z + 0.007, 0.069, 16, BRASS, BRASS);
    }
    m.smooth_normals_range(from_b, 0.45);

    // Flared diamond/balloon smokestack, brass steam dome, sand dome, bell & lantern headlamp.
    m.cylinder(0.0, 0.225, 0.196, 0.268, 0.017, 12, iron, DARK);
    m.cone(0.0, 0.225, 0.258, 0.308, 0.036, 12, iron);
    m.cylinder(0.0, 0.225, 0.302, 0.312, 0.022, 12, BRASS, DARK);
    let from_d = m.vertex_count();
    m.cylinder(0.0, 0.055, 0.198, 0.242, 0.025, 12, BRASS, BRASS);
    m.sphere(v(0.0, 0.242, 0.055), [0.025, 0.016, 0.025], BRASS, 12, 5);
    m.cylinder(0.0, 0.132, 0.198, 0.236, 0.022, 12, BRASS, BRASS);
    m.sphere(v(0.0, 0.236, 0.132), [0.022, 0.013, 0.022], BRASS, 12, 5);
    m.smooth_normals_range(from_d, 0.45);
    // Brass bell in yoke
    m.cylinder(0.0, 0.178, 0.202, 0.222, 0.010, 10, BRASS, BRASS);
    // Ornate brass box headlamp on front shelf
    m.block(v(-0.022, 0.195, 0.246), v(0.022, 0.203, 0.282), iron);
    m.cuboid(v(-0.018, 0.203, 0.248), v(0.018, 0.242, 0.280), iron, BRASS);
    m.cylinder_z(0.0, 0.223, 0.278, 0.286, 0.015, 12, BRASS, LAMP_GLOW);

    // Warm mahogany cab with arched crowned roof & glazed windows.
    m.cuboid(v(-0.074, 0.068, -0.125), v(0.074, 0.242, -0.020), wood_cab, red);
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.075;
        for (z0, z1) in [(-0.112f32, -0.074f32), (-0.066, -0.028)] {
            m.quad_out(v(x, 0.162, z0), v(x, 0.162, z1), v(x, 0.224, z1), v(x, 0.224, z0), CAR_GLASS, v(0.0, 0.19, -0.07));
        }
    }
    m.quad_out(v(-0.064, 0.18, -0.019), v(0.064, 0.18, -0.019), v(0.064, 0.226, -0.019), v(-0.064, 0.226, -0.019), CAR_GLASS, v(0.0, 0.2, -0.08));
    // Crowned cab roof overhanging rear
    let cab_roof = [
        Station { z: -0.140, y_bot: 0.242, w_bot: 0.082, y_mid: 0.248, w_mid: 0.082, y_top: 0.252, w_top: 0.074, y_crown: 0.264 },
        Station { z: -0.010, y_bot: 0.242, w_bot: 0.082, y_mid: 0.248, w_mid: 0.082, y_top: 0.252, w_top: 0.074, y_crown: 0.264 },
    ];
    loft_body(m, &cab_roof, red, red, 0.45);

    // Ornate slatted crimson cowcatcher & pilot beam.
    m.block(v(-0.068, 0.056, 0.270), v(0.068, 0.074, 0.286), red);
    for k in 0..7 {
        let x = -0.058 + k as f32 * 0.0193;
        m.beam(v(x, 0.062, 0.284), v(x * 0.18, 0.012, 0.342), 0.0032, red);
    }
    m.beam(v(-0.060, 0.012, 0.282), v(0.0, 0.012, 0.344), 0.0038, red);
    m.beam(v(0.060, 0.012, 0.282), v(0.0, 0.012, 0.344), 0.0038, red);

    // 4-4-0 running gear: 2-axle pilot truck, 2 pairs of big red-spoked drivers, steam cylinders & rods.
    for z in [0.185f32, 0.245] {
        let from = m.vertex_count();
        for sx in [-0.056f32, 0.056] {
            m.cylinder_x(sx - 0.006, sx + 0.006, 0.022, z, 0.022, 12, iron, red);
        }
        wheel_marks(m, 0.0625, 0.022, z, 0.022);
        m.moves(from, Motion::Wheel { y: 0.022, z, r: 0.022 / BOGIE_TURN });
    }
    for z in [-0.052f32, 0.072] {
        drivers(m, 0.065, z, 0.048, 0.019, red);
    }
    side_rods(m, 0.076, 0.048, 0.019, -0.052, 0.072, v(0.0, 0.064, 0.148));
    for sx in [-1.0f32, 1.0] {
        // Horizontal steam cylinder
        m.cylinder_z(sx * 0.064, 0.066, 0.180, 0.242, 0.021, 12, iron, BRASS);
    }

    // Coupled Coal Tender (-0.365..-0.145) with brass pinstripe, coal heap & two 2-axle trucks.
    m.block(v(-0.020, 0.052, -0.155), v(0.020, 0.064, -0.125), iron); // drawbar
    m.cuboid(v(-0.068, 0.044, -0.362), v(0.068, 0.058, -0.146), iron, iron);
    m.cuboid(v(-0.066, 0.058, -0.358), v(0.066, 0.162, -0.150), jacket, DARK);
    for sx in [-0.067f32, 0.067] {
        m.beam(v(sx, 0.146, -0.356), v(sx, 0.146, -0.152), 0.0022, BRASS);
        m.beam(v(sx, 0.072, -0.356), v(sx, 0.072, -0.152), 0.0020, BRASS);
    }
    // Heaped dark coal load
    m.blob(v(0.0, 0.164, -0.235), [0.054, 0.028, 0.085], DARK);
    m.blob(v(0.015, 0.172, -0.205), [0.036, 0.020, 0.045], DARK);
    m.block(v(-0.014, 0.162, -0.340), v(0.014, 0.174, -0.312), iron); // water hatch
    m.cylinder_z(0.0, 0.132, -0.368, -0.358, 0.007, 8, iron, TAIL_LAMP);
    couplers(m, -0.362, 0.285, 0.052);
    rail_truck_2(m, -0.310, 0.020);
    rail_truck_2(m, -0.198, 0.020);
}

/// 1925–1949 Heavy Streamlined 4-6-2 Pacific Steam Locomotive: sleek gunmetal
/// skyline-cased boiler, bullet smokebox nose, three pairs of large spoked
/// driving wheels with valve gear, steel cab, and heavy riveted coal tender.
fn loco_pacific_462(m: &mut Mesh) {
    let steel = with([0.14, 0.15, 0.17, 1.0], mat::METAL);
    let dark_steel = with([0.09, 0.10, 0.11, 1.0], mat::METAL);
    let accent = with([0.62, 0.16, 0.14, 1.0], mat::PAINT);

    m.cuboid(v(-0.058, 0.042, -0.13), v(0.058, 0.068, 0.295), dark_steel, dark_steel);
    // Streamlined skirted running boards with brushed silver pinstripe
    for sx in [-1.0f32, 1.0] {
        let bx = sx * 0.072;
        m.block(v(bx.min(sx * 0.056), 0.098, -0.03), v(bx.max(sx * 0.056), 0.114, 0.285), steel);
        m.beam(v(sx * 0.073, 0.108, -0.03), v(sx * 0.073, 0.108, 0.285), 0.0022, SILVER);
    }

    // Heavy cylindrical boiler + tapered streamlined bullet nose + Art Deco skyline casing!
    let from_b = m.vertex_count();
    m.cylinder_z(0.0, 0.142, -0.03, 0.275, 0.069, 16, steel, dark_steel);
    m.cylinder_z(0.0, 0.142, 0.272, 0.305, 0.056, 16, dark_steel, dark_steel);
    m.cylinder_z(0.0, 0.142, 0.303, 0.314, 0.038, 14, dark_steel, dark_steel);
    m.smooth_normals_range(from_b, 0.42);
    // Recessed centered nose headlight & glowing lens
    m.cylinder_z(0.0, 0.142, 0.310, 0.320, 0.017, 12, CHROME, LAMP_GLOW);
    // Streamlined skyline casing along top of boiler covering stack & domes
    let sky = [
        Station { z: -0.025, y_bot: 0.195, w_bot: 0.032, y_mid: 0.220, w_mid: 0.030, y_top: 0.242, w_top: 0.022, y_crown: 0.248 },
        Station { z: 0.235, y_bot: 0.195, w_bot: 0.032, y_mid: 0.220, w_mid: 0.030, y_top: 0.242, w_top: 0.022, y_crown: 0.248 },
        Station { z: 0.275, y_bot: 0.195, w_bot: 0.026, y_mid: 0.212, w_mid: 0.022, y_top: 0.222, w_top: 0.014, y_crown: 0.226 },
    ];
    loft_body(m, &sky, dark_steel, steel, 0.42);
    m.cylinder(0.0, 0.235, 0.244, 0.270, 0.015, 10, dark_steel, DARK); // low streamlined stack

    // Modern enclosed steel cab with curved roof & twin windows.
    m.cuboid(v(-0.075, 0.068, -0.130), v(0.075, 0.246, -0.022), steel, dark_steel);
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.076;
        for (z0, z1) in [(-0.115f32, -0.076f32), (-0.068, -0.030)] {
            m.quad_out(v(x, 0.168, z0), v(x, 0.168, z1), v(x, 0.228, z1), v(x, 0.228, z0), CAR_GLASS, v(0.0, 0.19, -0.07));
        }
        m.beam(v(x, 0.108, -0.128), v(x, 0.108, -0.024), 0.0022, SILVER);
    }
    let cab_roof = [
        Station { z: -0.138, y_bot: 0.246, w_bot: 0.080, y_mid: 0.252, w_mid: 0.080, y_top: 0.256, w_top: 0.070, y_crown: 0.266 },
        Station { z: -0.016, y_bot: 0.246, w_bot: 0.080, y_mid: 0.252, w_mid: 0.080, y_top: 0.256, w_top: 0.070, y_crown: 0.266 },
    ];
    loft_body(m, &cab_roof, dark_steel, dark_steel, 0.45);

    // Swept Art Deco pilot shroud
    let pilot = [
        Station { z: 0.280, y_bot: 0.015, w_bot: 0.066, y_mid: 0.045, w_mid: 0.066, y_top: 0.074, w_top: 0.062, y_crown: 0.076 },
        Station { z: 0.342, y_bot: 0.012, w_bot: 0.022, y_mid: 0.032, w_mid: 0.020, y_top: 0.050, w_top: 0.016, y_crown: 0.052 },
    ];
    loft_body(m, &pilot, dark_steel, steel, 0.45);

    // 4-6-2 running gear: pilot wheels, 3 pairs of large red-spoked drivers, heavy rods & cylinders.
    for z in [0.225f32, 0.272] {
        let from = m.vertex_count();
        for sx in [-0.056f32, 0.056] {
            m.cylinder_x(sx - 0.006, sx + 0.006, 0.021, z, 0.021, 12, dark_steel, DARK);
        }
        wheel_marks(m, 0.0625, 0.021, z, 0.021);
        m.moves(from, Motion::Wheel { y: 0.021, z, r: 0.021 / BOGIE_TURN });
    }
    for z in [-0.058f32, 0.038, 0.134] {
        drivers(m, 0.065, z, 0.044, 0.018, accent);
    }
    side_rods(m, 0.076, 0.044, 0.018, -0.058, 0.134, v(0.0, 0.064, 0.176));
    for sx in [-1.0f32, 1.0] {
        m.cylinder_z(sx * 0.066, 0.064, 0.205, 0.268, 0.022, 12, dark_steel, SILVER);
    }

    // Heavy riveted coal tender (-0.37..-0.145) with silver stripe & coal heap.
    m.block(v(-0.020, 0.052, -0.155), v(0.020, 0.064, -0.125), dark_steel);
    m.cuboid(v(-0.070, 0.044, -0.370), v(0.070, 0.058, -0.146), dark_steel, dark_steel);
    m.cuboid(v(-0.069, 0.058, -0.366), v(0.069, 0.182, -0.150), steel, DARK);
    for sx in [-0.0705f32, 0.0705] {
        m.beam(v(sx, 0.108, -0.364), v(sx, 0.108, -0.152), 0.0024, SILVER);
        m.beam(v(sx, 0.172, -0.364), v(sx, 0.172, -0.152), 0.0020, accent);
    }
    m.blob(v(0.0, 0.184, -0.230), [0.056, 0.030, 0.088], DARK);
    m.cylinder_z(0.0, 0.150, -0.374, -0.364, 0.007, 8, dark_steel, TAIL_LAMP);
    couplers(m, -0.370, 0.340, 0.050);
    rail_truck_2(m, -0.314, 0.020);
    rail_truck_2(m, -0.200, 0.020);
}

/// 1950–1984 Mid-Century Streamlined F7 / E-Unit Warbonnet Diesel: sculpted
/// bulldog nose (`loft_body`), crimson & stainless-steel livery with gold
/// pinstripe, twin wrap-around cab windscreens, porthole side windows, Mars
/// beacon + headlight, rooftop cooling fans & air horns, and 2-axle Blomberg bogies.
fn loco_f7_diesel(m: &mut Mesh) {
    let crimson = with([0.72, 0.14, 0.14, 1.0], mat::PAINT);
    let silver = with([0.78, 0.80, 0.82, 1.0], mat::METAL);
    let gold = with([0.92, 0.74, 0.18, 1.0], mat::PAINT);
    let dark = with([0.14, 0.15, 0.17, 1.0], mat::METAL);

    // Sculpted rear stainless-steel carbody (-0.31..+0.13)
    let rear_st = [
        Station { z: -0.310, y_bot: 0.052, w_bot: 0.073, y_mid: 0.140, w_mid: 0.075, y_top: 0.214, w_top: 0.071, y_crown: 0.236 },
        Station { z: 0.130, y_bot: 0.052, w_bot: 0.073, y_mid: 0.140, w_mid: 0.075, y_top: 0.214, w_top: 0.071, y_crown: 0.236 },
    ];
    loft_body(m, &rear_st, silver, silver, 0.40);

    // Sculpted crimson Warbonnet cab & iconic rounded bulldog nose (+0.125..+0.328)
    let nose_st = [
        Station { z: 0.125, y_bot: 0.052, w_bot: 0.0735, y_mid: 0.140, w_mid: 0.0755, y_top: 0.214, w_top: 0.0715, y_crown: 0.2365 },
        Station { z: 0.218, y_bot: 0.052, w_bot: 0.073, y_mid: 0.140, w_mid: 0.075, y_top: 0.210, w_top: 0.068, y_crown: 0.230 },
        Station { z: 0.258, y_bot: 0.052, w_bot: 0.071, y_mid: 0.125, w_mid: 0.073, y_top: 0.168, w_top: 0.066, y_crown: 0.180 },
        Station { z: 0.308, y_bot: 0.054, w_bot: 0.064, y_mid: 0.112, w_mid: 0.066, y_top: 0.148, w_top: 0.056, y_crown: 0.160 },
        Station { z: 0.328, y_bot: 0.060, w_bot: 0.044, y_mid: 0.098, w_mid: 0.048, y_top: 0.130, w_top: 0.036, y_crown: 0.140 },
    ];
    loft_body(m, &nose_st, crimson, crimson, 0.35);

    // Twin wrap-around cab windscreens & side cab windows + stainless portholes & fluted ribs.
    let inside = v(0.0, 0.18, 0.16);
    for sx in [-1.0f32, 1.0] {
        // Raked divided windscreen (proud of the sculpted bulldog nose slope)
        m.quad_out(
            v(sx * 0.006, 0.172, 0.262),
            v(sx * 0.056, 0.172, 0.251),
            v(sx * 0.052, 0.212, 0.223),
            v(sx * 0.005, 0.214, 0.233),
            CAR_GLASS,
            inside,
        );
        // Side cab window
        let x = sx * 0.0762;
        m.quad_out(v(x, 0.170, 0.155), v(x, 0.170, 0.212), v(x, 0.210, 0.212), v(x, 0.210, 0.155), CAR_GLASS, v(0.0, 0.19, 0.18));
        // Classic chrome-rimmed porthole windows along engine room
        for z in [-0.215f32, -0.105, 0.005] {
            let px0 = sx * 0.074;
            let px1 = sx * 0.077;
            m.cylinder_x(px0.min(px1), px0.max(px1), 0.168, z, 0.016, 12, CHROME, CAR_GLASS);
        }
        // Gold-and-crimson sweeping livery stripe along the stainless flanks
        m.quad_out(v(x, 0.088, -0.305), v(x, 0.088, 0.132), v(x, 0.104, 0.132), v(x, 0.104, -0.305), crimson, v(0.0, 0.10, -0.08));
        m.beam(v(x, 0.105, -0.305), v(x, 0.105, 0.280), 0.0020, gold);
        m.beam(v(x, 0.087, -0.305), v(x, 0.087, 0.295), 0.0018, gold);
        // Stainless-steel intake grille band below roof
        m.quad_out(v(x, 0.192, -0.290), v(x, 0.192, 0.110), v(x, 0.210, 0.110), v(x, 0.210, -0.290), darken(silver, 0.72), v(0.0, 0.20, -0.08));
    }

    // Iconic twin nose headlights (upper Mars beacon + lower headlight), front plow pilot & grab irons.
    m.cylinder_z(0.0, 0.150, 0.305, 0.326, 0.014, 12, CHROME, LAMP_GLOW);
    m.cylinder_z(0.0, 0.114, 0.316, 0.334, 0.013, 12, CHROME, LAMP_GLOW);
    let pilot = [
        Station { z: 0.295, y_bot: 0.016, w_bot: 0.068, y_mid: 0.036, w_mid: 0.068, y_top: 0.054, w_top: 0.068, y_crown: 0.056 },
        Station { z: 0.342, y_bot: 0.014, w_bot: 0.038, y_mid: 0.030, w_mid: 0.036, y_top: 0.048, w_top: 0.032, y_crown: 0.050 },
    ];
    loft_body(m, &pilot, crimson, dark, 0.45);

    // Rooftop cooling fans, exhaust stacks & dual brass air horns.
    for z in [-0.245f32, -0.145, -0.055, 0.055] {
        m.cylinder(0.0, z, 0.232, 0.242, 0.032, 12, silver, dark);
    }
    m.cylinder(0.0, -0.005, 0.232, 0.245, 0.010, 8, dark, DARK);
    for sx in [-0.016f32, 0.016] {
        m.cylinder_z(sx, 0.241, 0.135, 0.168, 0.0045, 8, BRASS, DARK);
    }
    // Underframe fuel tank slung between the two 2-axle Blomberg trucks.
    m.cuboid(v(-0.056, 0.020, -0.090), v(0.056, 0.054, 0.090), dark, dark);
    couplers(m, -0.310, 0.336, 0.044);
    rail_truck_2(m, -0.195, 0.022);
    rail_truck_2(m, 0.195, 0.022);
}

/// 1985+ Modern Wide-Cab Intermodal Freight Diesel (GE Evolution / SD70 style):
/// sculpted angular safety cab, tilted windscreens, navy/yellow/silver livery,
/// flared rear radiator wings, safety-yellow walkway handrails, ditch lights &
/// heavy 3-axle radial trucks.
fn loco_modern_diesel(m: &mut Mesh) {
    let navy = with([0.15, 0.21, 0.38, 1.0], mat::PAINT);
    let yellow = with([0.94, 0.74, 0.14, 1.0], mat::PAINT);
    let grey = with([0.34, 0.36, 0.40, 1.0], mat::METAL);
    let dark = with([0.14, 0.15, 0.17, 1.0], mat::METAL);

    // Heavy frame sill & walkways
    m.cuboid(v(-0.076, 0.046, -0.325), v(0.076, 0.068, 0.325), dark, grey);
    // Safety-yellow sill stripe along full frame
    for sx in [-0.0768f32, 0.0768] {
        m.beam(v(sx, 0.058, -0.322), v(sx, 0.058, 0.322), 0.0032, yellow);
    }

    // Sculpted angular wide-nose safety cab (+0.11..+0.315)
    let cab_st = [
        Station { z: 0.110, y_bot: 0.068, w_bot: 0.072, y_mid: 0.155, w_mid: 0.074, y_top: 0.236, w_top: 0.068, y_crown: 0.250 },
        Station { z: 0.215, y_bot: 0.068, w_bot: 0.072, y_mid: 0.155, w_mid: 0.074, y_top: 0.236, w_top: 0.068, y_crown: 0.248 },
        Station { z: 0.242, y_bot: 0.068, w_bot: 0.071, y_mid: 0.130, w_mid: 0.072, y_top: 0.172, w_top: 0.066, y_crown: 0.178 },
        Station { z: 0.305, y_bot: 0.068, w_bot: 0.066, y_mid: 0.118, w_mid: 0.068, y_top: 0.158, w_top: 0.058, y_crown: 0.164 },
        Station { z: 0.318, y_bot: 0.070, w_bot: 0.050, y_mid: 0.112, w_mid: 0.052, y_top: 0.148, w_top: 0.044, y_crown: 0.152 },
    ];
    loft_body(m, &cab_st, navy, grey, 0.55);

    // High-visibility yellow nose cap & front anti-climber plow
    m.block(v(-0.052, 0.072, 0.304), v(0.052, 0.148, 0.320), yellow);
    m.block(v(-0.070, 0.056, 0.316), v(0.070, 0.076, 0.332), yellow);
    let plow = [
        Station { z: 0.305, y_bot: 0.015, w_bot: 0.068, y_mid: 0.032, w_mid: 0.068, y_top: 0.048, w_top: 0.068, y_crown: 0.048 },
        Station { z: 0.338, y_bot: 0.013, w_bot: 0.034, y_mid: 0.028, w_mid: 0.032, y_top: 0.044, w_top: 0.030, y_crown: 0.044 },
    ];
    loft_body(m, &plow, dark, dark, 0.5);

    // Tilted dual front windscreens, side cab windows, headlights & ditch lights
    let inside = v(0.0, 0.19, 0.16);
    for sx in [-1.0f32, 1.0] {
        // Tilted front windscreens sitting cleanly proud of the angled safety cab
        m.quad_out(
            v(sx * 0.006, 0.176, 0.249),
            v(sx * 0.059, 0.176, 0.245),
            v(sx * 0.057, 0.228, 0.223),
            v(sx * 0.006, 0.230, 0.227),
            CAR_GLASS,
            inside,
        );
        let x = sx * 0.0748;
        m.quad_out(v(x, 0.178, 0.125), v(x, 0.178, 0.205), v(x, 0.226, 0.205), v(x, 0.226, 0.125), CAR_GLASS, v(0.0, 0.20, 0.16));
        // Lower ditch lights on pilot deck
        m.block(v(sx * 0.044 - 0.006, 0.078, 0.318), v(sx * 0.044 + 0.006, 0.090, 0.326), LAMP_GLOW);
    }
    // Twin vertical nose headlights + illuminated number boards above cab glass
    m.block(v(-0.010, 0.118, 0.319), v(0.010, 0.140, 0.325), LAMP_GLOW);
    m.block(v(-0.052, 0.232, 0.216), v(0.052, 0.244, 0.222), PLATE_BG);

    // Long stepped engine hood (-0.30..+0.11) + flared rear radiator wings (-0.29..-0.14)
    m.cuboid(v(-0.048, 0.068, -0.302), v(0.048, 0.220, 0.112), navy, grey);
    m.cuboid(v(-0.068, 0.168, -0.292), v(0.068, 0.224, -0.142), navy, grey); // flared radiator wings
    // Dynamic brake blister + exhaust stack + rooftop AC unit + horn cluster
    m.cuboid(v(-0.056, 0.162, 0.005), v(0.056, 0.224, 0.092), navy, grey);
    m.cylinder(0.0, -0.020, 0.220, 0.242, 0.014, 10, dark, DARK);
    m.cuboid(v(-0.028, 0.246, 0.135), v(0.028, 0.260, 0.185), SILVER, SILVER); // cab HVAC
    for z in [-0.250f32, -0.185] {
        m.cylinder(0.0, z, 0.224, 0.232, 0.034, 12, grey, DARK);
    }

    // Safety-yellow livery stripes, radiator louvers & walkway handrails along both sides
    for sx in [-1.0f32, 1.0] {
        let hx = sx * 0.049;
        m.quad_out(v(hx, 0.110, -0.298), v(hx, 0.110, 0.108), v(hx, 0.128, 0.108), v(hx, 0.128, -0.298), yellow, v(0.0, 0.12, -0.09));
        let wx = sx * 0.069;
        m.quad_out(v(wx, 0.176, -0.284), v(wx, 0.176, -0.150), v(wx, 0.214, -0.150), v(wx, 0.214, -0.284), DARK, v(0.0, 0.19, -0.21));
        // Walkway handrails & stanchions
        let rx = sx * 0.072;
        m.beam(v(rx, 0.134, -0.318), v(rx, 0.134, 0.112), 0.0024, yellow);
        m.beam(v(rx, 0.102, -0.318), v(rx, 0.102, 0.112), 0.0018, yellow);
        for z in [-0.315f32, -0.215, -0.115, -0.015, 0.085] {
            m.beam(v(rx, 0.068, z), v(rx, 0.134, z), 0.0022, yellow);
        }
    }

    // Slung fuel tank & heavy 3-axle radial trucks
    m.cuboid(v(-0.056, 0.018, -0.105), v(0.056, 0.048, 0.105), dark, dark);
    couplers(m, -0.325, 0.332, 0.048);
    rail_truck_3(m, -0.205, 0.022);
    rail_truck_3(m, 0.205, 0.022);
}

/// Twelve distinct railway cars (`Model::Boxcar(0..BOXCARS)`):
/// 0: Oxide-red wooden boxcar
/// 1: Cream/yellow steel reefer (refrigerator car)
/// 2: Open coal / ore hopper (sloped bays, heaped coal)
/// 3: Pressurized steel tank car (smooth barrel, dome, catwalk, railings)
/// 4: Timber flatcar with strapped lumber & crates
/// 5: Steel gondola with rolled steel coils
/// 6: Covered cylindrical grain hopper (1950+)
/// 7: Double-stack intermodal container well car (1975+)
/// 8: Bi-level auto rack with miniature cars inside (1965+)
/// 9: Clerestory wooden passenger coach (1885–1949, lit windows at night)
/// 10: Streamlined stainless-steel passenger coach (1950+, lit windows at night)
/// 11: Cupola caboose with observation dome & glowing rear markers
pub(super) fn train_car(m: &mut Mesh, var: u8) {
    let iron = with([0.16, 0.17, 0.19, 1.0], mat::METAL);
    let kind = var % BOXCARS;
    // Shared underframe, couplers & two 2-axle bogies (well car lowers its center deck).
    if kind != 7 {
        m.cuboid(v(-0.074, 0.036, -0.195), v(0.074, 0.048, 0.195), iron, iron);
        m.cuboid(v(-0.028, 0.026, -0.065), v(0.028, 0.038, 0.065), DARK, DARK); // brake gear
    }
    couplers(m, -0.195, 0.195, 0.042);
    rail_truck_2(m, -0.125, 0.020);
    rail_truck_2(m, 0.125, 0.020);

    match kind {
        0 => {
            // Classic Oxide-Red Wooden Boxcar
            let red = with([0.48, 0.18, 0.13, 1.0], mat::PLANKS);
            let roof = with([0.28, 0.24, 0.22, 1.0], mat::TARROOF);
            m.cuboid(v(-0.074, 0.048, -0.186), v(0.074, 0.194, 0.186), red, roof);
            // Peaked roof + timber catwalk
            let r_st = [
                Station { z: -0.190, y_bot: 0.194, w_bot: 0.078, y_mid: 0.200, w_mid: 0.078, y_top: 0.205, w_top: 0.074, y_crown: 0.216 },
                Station { z: 0.190, y_bot: 0.194, w_bot: 0.078, y_mid: 0.200, w_mid: 0.078, y_top: 0.205, w_top: 0.074, y_crown: 0.216 },
            ];
            loft_body(m, &r_st, roof, roof, 0.55);
            m.block(v(-0.016, 0.215, -0.188), v(0.016, 0.220, 0.188), WOODY);
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0755;
                // Recessed sliding freight door + iron rails
                m.quad_out(v(x, 0.052, -0.042), v(x, 0.052, 0.042), v(x, 0.186, 0.042), v(x, 0.186, -0.042), darken(red, 0.72), v(0.0, 0.12, 0.0));
                m.beam(v(x, 0.188, -0.068), v(x, 0.188, 0.068), 0.0022, iron);
                m.beam(v(x, 0.052, -0.068), v(x, 0.052, 0.068), 0.0020, iron);
                // End ladder rungs & reporting mark stripe
                for y in [0.068f32, 0.098, 0.128, 0.158, 0.184] {
                    m.beam(v(x, y, 0.158), v(x, y, 0.178), 0.0018, iron);
                }
                m.quad_out(v(x, 0.148, -0.150), v(x, 0.148, -0.088), v(x, 0.166, -0.088), v(x, 0.166, -0.150), CREAM, v(0.0, 0.15, -0.12));
            }
            m.cylinder_z(0.025, 0.178, -0.193, -0.186, 0.014, 8, iron, iron); // handbrake wheel
        }
        1 => {
            // Cream & Amber Steel Reefer (Refrigerator Car) with roof ice hatches
            let reefer = with([0.90, 0.78, 0.38, 1.0], mat::PAINT);
            let band = with([0.52, 0.16, 0.12, 1.0], mat::PAINT);
            m.cuboid(v(-0.074, 0.048, -0.186), v(0.074, 0.194, 0.186), reefer, band);
            let r_st = [
                Station { z: -0.190, y_bot: 0.194, w_bot: 0.078, y_mid: 0.200, w_mid: 0.078, y_top: 0.205, w_top: 0.074, y_crown: 0.216 },
                Station { z: 0.190, y_bot: 0.194, w_bot: 0.078, y_mid: 0.200, w_mid: 0.078, y_top: 0.205, w_top: 0.074, y_crown: 0.216 },
            ];
            loft_body(m, &r_st, band, band, 0.55);
            // Four ice-bunker roof hatches
            for z in [-0.145f32, 0.145] {
                for sx in [-0.036f32, 0.036] {
                    m.block(v(sx - 0.018, 0.208, z - 0.018), v(sx + 0.018, 0.218, z + 0.018), iron);
                }
            }
            m.block(v(-0.014, 0.215, -0.186), v(0.014, 0.220, 0.186), WOODY);
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0755;
                m.quad_out(v(x, 0.048, -0.184), v(x, 0.048, 0.184), v(x, 0.074, 0.184), v(x, 0.074, -0.184), band, v(0.0, 0.06, 0.0));
                m.quad_out(v(x, 0.056, -0.036), v(x, 0.056, 0.036), v(x, 0.182, 0.036), v(x, 0.182, -0.036), darken(reefer, 0.88), v(0.0, 0.12, 0.0));
                // Vertical stiffener ribs & latch bars
                for z in [-0.14f32, -0.08, 0.08, 0.14] {
                    m.beam(v(x, 0.050, z), v(x, 0.196, z), 0.0020, darken(reefer, 0.85));
                }
                m.beam(v(x, 0.060, -0.004), v(x, 0.180, -0.004), 0.0018, iron);
                m.beam(v(x, 0.060, 0.004), v(x, 0.180, 0.004), 0.0018, iron);
            }
        }
        2 => {
            // Open Coal / Ore Hopper with sloped bottom bays, exterior steel ribs & heaped coal
            let hull_c = with([0.24, 0.25, 0.27, 1.0], mat::METAL);
            // Hollowed open hopper body walls
            m.cuboid(v(-0.074, 0.050, -0.184), v(0.074, 0.142, 0.184), hull_c, DARK);
            // Twin tapered bottom hopper chutes between the bogies
            for z in [-0.042f32, 0.042] {
                let bay = [
                    Station { z: z - 0.036, y_bot: 0.022, w_bot: 0.034, y_mid: 0.036, w_mid: 0.052, y_top: 0.052, w_top: 0.070, y_crown: 0.052 },
                    Station { z: z + 0.036, y_bot: 0.022, w_bot: 0.034, y_mid: 0.036, w_mid: 0.052, y_top: 0.052, w_top: 0.070, y_crown: 0.052 },
                ];
                loft_body(m, &bay, darken(hull_c, 0.85), DARK, 0.65);
            }
            // Top rim flange + exterior structural steel ribs
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0755;
                m.beam(v(x, 0.144, -0.186), v(x, 0.144, 0.186), 0.0036, iron);
                for z in [-0.145f32, -0.087, -0.029, 0.029, 0.087, 0.145] {
                    m.beam(v(x, 0.050, z), v(x, 0.144, z), 0.0026, iron);
                }
            }
            // Sculpted multi-hump coal heap
            for (z, ry) in [(-0.095f32, 0.032f32), (0.0, 0.038), (0.095, 0.032)] {
                m.blob(v(0.0, 0.140, z), [0.064, ry, 0.078], DARK);
            }
        }
        3 => {
            // Pressurized Steel Tank Car: smooth `cylinder_z` tank, dome caps, bolsters, catwalk & railings
            let tank = with([0.13, 0.14, 0.16, 1.0], mat::METAL);
            let stripe = with([0.86, 0.68, 0.16, 1.0], mat::PAINT);
            let from_t = m.vertex_count();
            m.cylinder_z(0.0, 0.114, -0.172, 0.172, 0.060, 16, tank, tank);
            m.sphere(v(0.0, 0.114, -0.170), [0.060, 0.060, 0.024], tank, 14, 6);
            m.sphere(v(0.0, 0.114, 0.170), [0.060, 0.060, 0.024], tank, 14, 6);
            // Yellow hazard stripe band around center of tank
            m.cylinder_z(0.0, 0.114, -0.045, 0.045, 0.0612, 16, stripe, stripe);
            // Top expansion dome & safety valves
            m.cylinder(0.0, 0.0, 0.170, 0.194, 0.024, 12, tank, tank);
            m.cylinder(0.0, 0.0, 0.194, 0.204, 0.010, 8, SILVER, SILVER);
            m.smooth_normals_range(from_t, 0.42);
            // Twin saddle bolsters + side timber catwalk + end safety handrails
            for z in [-0.118f32, 0.118] {
                m.cuboid(v(-0.064, 0.048, z - 0.016), v(0.064, 0.078, z + 0.016), iron, iron);
            }
            m.block(v(-0.078, 0.050, -0.192), v(0.078, 0.056, 0.192), WOODY);
            for sx in [-0.076f32, 0.076] {
                m.beam(v(sx, 0.098, -0.188), v(sx, 0.098, 0.188), 0.0018, SILVER);
                for z in [-0.186f32, -0.09, 0.0, 0.09, 0.186] {
                    m.beam(v(sx, 0.056, z), v(sx, 0.098, z), 0.0018, SILVER);
                }
            }
        }
        4 => {
            // Timber Flatcar with Strapped Sawn Lumber & Shipping Crates
            let deck = with([0.46, 0.34, 0.22, 1.0], mat::PLANKS);
            let lumber = with([0.78, 0.62, 0.36, 1.0], mat::PLANKS);
            let crate_c = with([0.62, 0.48, 0.28, 1.0], mat::PLANKS);
            m.cuboid(v(-0.078, 0.048, -0.192), v(0.078, 0.058, 0.192), deck, deck);
            // Side iron stakes along the flatcar deck
            for sx in [-0.076f32, 0.076] {
                for z in [-0.155f32, -0.075, 0.005, 0.085, 0.155] {
                    m.beam(v(sx, 0.056, z), v(sx, 0.135, z), 0.0024, iron);
                }
            }
            // Strapped golden lumber stack (rear half)
            m.cuboid(v(-0.062, 0.058, -0.168), v(0.062, 0.128, 0.025), lumber, lumber);
            for z in [-0.130f32, -0.070, -0.010] {
                m.block(v(-0.064, 0.058, z - 0.003), v(0.064, 0.131, z + 0.003), iron); // tie straps
            }
            // Framed wooden freight crates (front half)
            m.cuboid(v(-0.060, 0.058, 0.045), v(0.010, 0.128, 0.160), crate_c, crate_c);
            m.cuboid(v(0.015, 0.058, 0.050), v(0.062, 0.112, 0.155), darken(crate_c, 0.88), crate_c);
        }
        5 => {
            // Ribbed Steel Gondola carrying Rolled Steel Coils
            let gond = with([0.36, 0.22, 0.18, 1.0], mat::METAL);
            m.cuboid(v(-0.074, 0.048, -0.186), v(0.074, 0.062, 0.186), iron, DARK);
            // Four low ribbed steel walls
            m.cuboid(v(-0.074, 0.058, -0.186), v(-0.066, 0.118, 0.186), gond, gond);
            m.cuboid(v(0.066, 0.058, -0.186), v(0.074, 0.118, 0.186), gond, gond);
            m.cuboid(v(-0.074, 0.058, -0.186), v(0.074, 0.118, -0.178), gond, gond);
            m.cuboid(v(-0.074, 0.058, 0.178), v(0.074, 0.118, 0.186), gond, gond);
            for sx in [-0.0755f32, 0.0755] {
                m.beam(v(sx, 0.118, -0.186), v(sx, 0.118, 0.186), 0.0028, iron);
                for z in [-0.14f32, -0.07, 0.0, 0.07, 0.14] {
                    m.beam(v(sx, 0.058, z), v(sx, 0.118, z), 0.0024, iron);
                }
            }
            // Four gleaming rolled steel coils cradled inside
            for z in [-0.120f32, -0.040, 0.040, 0.120] {
                m.cylinder_x(-0.052, 0.052, 0.098, z, 0.032, 12, SILVER, darken(SILVER, 0.7));
                m.cylinder_x(-0.054, 0.054, 0.098, z, 0.012, 8, DARK, DARK);
            }
        }
        6 => {
            // Covered Cylindrical Grain Hopper (1950+): curved silver-cream bulk body & roof hatches
            let body_c = with([0.82, 0.80, 0.74, 1.0], mat::METAL);
            let accent = with([0.22, 0.36, 0.54, 1.0], mat::PAINT);
            let cyl_st = [
                Station { z: -0.182, y_bot: 0.064, w_bot: 0.044, y_mid: 0.128, w_mid: 0.074, y_top: 0.188, w_top: 0.054, y_crown: 0.206 },
                Station { z: 0.182, y_bot: 0.064, w_bot: 0.044, y_mid: 0.128, w_mid: 0.074, y_top: 0.188, w_top: 0.054, y_crown: 0.206 },
            ];
            loft_body(m, &cyl_st, body_c, body_c, 0.38);
            // Exterior structural ring ribs & blue livery stripe
            for sx in [-1.0f32, 1.0] {
                m.beam(v(sx * 0.075, 0.128, -0.178), v(sx * 0.075, 0.128, 0.178), 0.0040, accent);
                for z in [-0.12f32, -0.04, 0.04, 0.12] {
                    m.beam(v(sx * 0.074, 0.090, z), v(sx * 0.074, 0.168, z), 0.0022, darken(body_c, 0.8));
                }
            }
            // Three bottom discharge chutes + 4 circular roof loading hatches
            for z in [-0.088f32, 0.0, 0.088] {
                m.cuboid(v(-0.036, 0.028, z - 0.024), v(0.036, 0.064, z + 0.024), darken(body_c, 0.75), iron);
            }
            m.block(v(-0.016, 0.205, -0.178), v(0.016, 0.210, 0.178), iron);
            for z in [-0.12f32, -0.04, 0.04, 0.12] {
                m.cylinder(0.0, z, 0.204, 0.215, 0.015, 10, SILVER, DARK);
            }
        }
        7 => {
            // Double-Stack Intermodal Container Well Car (1975+)
            let well = with([0.78, 0.56, 0.14, 1.0], mat::PAINT);
            let cont_lo = with([0.14, 0.34, 0.62, 1.0], mat::METAL);
            let cont_hi = with([0.72, 0.24, 0.16, 1.0], mat::METAL);
            // End truck decks + lowered center steel well tub
            m.cuboid(v(-0.074, 0.038, -0.195), v(0.074, 0.056, -0.115), well, well);
            m.cuboid(v(-0.074, 0.038, 0.115), v(0.074, 0.056, 0.195), well, well);
            m.cuboid(v(-0.076, 0.022, -0.125), v(0.076, 0.034, 0.125), well, DARK);
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.074;
                m.cuboid(v(x.min(x - sx * 0.008), 0.024, -0.150), v(x.max(x - sx * 0.008), 0.088, 0.150), well, well);
            }
            // Lower corrugated shipping container (cobalt blue)
            m.cuboid(v(-0.066, 0.034, -0.155), v(0.066, 0.128, 0.155), cont_lo, darken(cont_lo, 0.85));
            // Upper corrugated shipping container (terracotta red, slightly longer overhang)
            m.cuboid(v(-0.066, 0.130, -0.175), v(0.066, 0.224, 0.175), cont_hi, darken(cont_hi, 0.85));
            // Vertical corrugation ribs on both containers
            for sx in [-0.067f32, 0.067] {
                for k in 0..9 {
                    let z = -0.140 + k as f32 * 0.035;
                    m.beam(v(sx, 0.038, z), v(sx, 0.124, z), 0.0018, darken(cont_lo, 0.78));
                    m.beam(v(sx, 0.134, z), v(sx, 0.220, z), 0.0018, darken(cont_hi, 0.78));
                }
            }
        }
        8 => {
            // Bi-Level Auto Rack (1965+): yellow perforated side screens with miniature cars inside
            let rack = with([0.90, 0.72, 0.16, 1.0], mat::PAINT);
            let roof = with([0.74, 0.76, 0.78, 1.0], mat::METAL);
            // Corner posts, mid-deck floor & corrugated roof
            m.cuboid(v(-0.074, 0.130, -0.186), v(0.074, 0.136, 0.186), iron, DARK); // upper car deck
            m.cuboid(v(-0.076, 0.224, -0.190), v(0.076, 0.232, 0.190), roof, roof);
            for sx in [-0.073f32, 0.073] {
                for z in [-0.184f32, -0.092, 0.0, 0.092, 0.184] {
                    m.beam(v(sx, 0.048, z), v(sx, 0.226, z), 0.0036, rack);
                }
                // Perforated horizontal rack rails (leaving clear glimpses of cars inside!)
                for y in [0.062f32, 0.096, 0.146, 0.184, 0.214] {
                    m.beam(v(sx, y, -0.186), v(sx, y, 0.186), 0.0042, rack);
                }
            }
            // Four miniature colorful cars visible inside upper & lower decks
            let minis = [
                (-0.085f32, 0.050f32, with([0.72, 0.16, 0.16, 1.0], mat::PAINT)),
                (0.085, 0.050, with([0.18, 0.36, 0.62, 1.0], mat::PAINT)),
                (-0.085, 0.138, with([0.86, 0.86, 0.84, 1.0], mat::PAINT)),
                (0.085, 0.138, with([0.22, 0.50, 0.34, 1.0], mat::PAINT)),
            ];
            for (z, y, col) in minis {
                m.cuboid(v(-0.048, y + 0.008, z - 0.068), v(0.048, y + 0.036, z + 0.068), col, col);
                m.cuboid(v(-0.042, y + 0.036, z - 0.035), v(0.042, y + 0.060, z + 0.030), CAR_GLASS, col);
            }
        }
        9 => {
            // Clerestory Wooden Passenger Coach (1885–1949): Pullman green, gold trim,
            // raised clerestory roof, warm lit windows at night, open end vestibules & railings!
            let pullman = with([0.14, 0.28, 0.20, 1.0], mat::PAINT);
            let roof = with([0.18, 0.18, 0.19, 1.0], mat::TARROOF);
            // Main coach body (-0.160..+0.160) leaving open end vestibule balconies
            m.cuboid(v(-0.075, 0.048, -0.160), v(0.075, 0.192, 0.160), pullman, roof);
            // Overhanging arched main roof + raised clerestory monitor with vents
            let r_st = [
                Station { z: -0.192, y_bot: 0.190, w_bot: 0.079, y_mid: 0.194, w_mid: 0.079, y_top: 0.198, w_top: 0.072, y_crown: 0.208 },
                Station { z: 0.192, y_bot: 0.190, w_bot: 0.079, y_mid: 0.194, w_mid: 0.079, y_top: 0.198, w_top: 0.072, y_crown: 0.208 },
            ];
            loft_body(m, &r_st, roof, roof, 0.45);
            let clere = [
                Station { z: -0.156, y_bot: 0.204, w_bot: 0.038, y_mid: 0.214, w_mid: 0.038, y_top: 0.220, w_top: 0.032, y_crown: 0.228 },
                Station { z: 0.156, y_bot: 0.204, w_bot: 0.038, y_mid: 0.214, w_mid: 0.038, y_top: 0.220, w_top: 0.032, y_crown: 0.228 },
            ];
            loft_body(m, &clere, pullman, roof, 0.45);
            // Warm glowing passenger windows along both sides + gold pinstripe
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0762;
                m.beam(v(x, 0.104, -0.158), v(x, 0.104, 0.158), 0.0018, BRASS);
                m.beam(v(x, 0.178, -0.158), v(x, 0.178, 0.158), 0.0018, BRASS);
                for k in 0..6 {
                    let z0 = -0.145 + k as f32 * 0.050;
                    m.quad_out(v(x, 0.114, z0), v(x, 0.114, z0 + 0.036), v(x, 0.168, z0 + 0.036), v(x, 0.168, z0), WINDOW, v(0.0, 0.14, z0 + 0.018));
                }
            }
            // Open end vestibule railings & corner posts
            for sz in [-1.0f32, 1.0] {
                let z = sz * 0.188;
                for sx in [-0.070f32, 0.070] {
                    m.beam(v(sx, 0.048, z), v(sx, 0.192, z), 0.0022, iron);
                }
                m.beam(v(-0.070, 0.098, z), v(0.070, 0.098, z), 0.0022, BRASS);
            }
        }
        10 => {
            // Streamlined Stainless-Steel Passenger Coach (1950+): fluted silver body,
            // royal-blue window band, panoramic lit windows & curved aero roof
            let silver = with([0.78, 0.80, 0.83, 1.0], mat::METAL);
            let stripe = with([0.16, 0.34, 0.64, 1.0], mat::PAINT);
            let coach_st = [
                Station { z: -0.188, y_bot: 0.048, w_bot: 0.073, y_mid: 0.128, w_mid: 0.076, y_top: 0.196, w_top: 0.070, y_crown: 0.218 },
                Station { z: 0.188, y_bot: 0.048, w_bot: 0.073, y_mid: 0.128, w_mid: 0.076, y_top: 0.196, w_top: 0.070, y_crown: 0.218 },
            ];
            loft_body(m, &coach_st, silver, silver, 0.38);
            // Dark rubber inter-car end diaphragms
            for sz in [-1.0f32, 1.0] {
                m.cuboid(v(-0.044, 0.056, (sz * 0.188).min(sz * 0.198)), v(0.044, 0.196, (sz * 0.188).max(sz * 0.198)), DARK, DARK);
            }
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0765;
                // Royal blue window stripe + panoramic warmly lit windows
                m.quad_out(v(x, 0.108, -0.182), v(x, 0.108, 0.182), v(x, 0.172, 0.182), v(x, 0.172, -0.182), stripe, v(0.0, 0.14, 0.0));
                let xw = sx * 0.0774;
                for k in 0..5 {
                    let z0 = -0.160 + k as f32 * 0.066;
                    m.quad_out(v(xw, 0.118, z0), v(xw, 0.118, z0 + 0.052), v(xw, 0.164, z0 + 0.052), v(xw, 0.164, z0), WINDOW, v(0.0, 0.14, z0 + 0.025));
                }
                // Fluted stainless lower skirt line
                m.beam(v(x, 0.078, -0.184), v(x, 0.078, 0.184), 0.0020, darken(silver, 0.85));
            }
        }
        _ => {
            // Iconic Railway-Red Cupola Caboose (1885–1984): raised glazed observation cupola,
            // yellow end handrails, open balconies, stovepipe chimney & glowing red markers!
            let red = with([0.74, 0.16, 0.14, 1.0], mat::PAINT);
            let yellow = with([0.92, 0.74, 0.18, 1.0], mat::PAINT);
            let roof = with([0.22, 0.22, 0.24, 1.0], mat::TARROOF);
            // Main caboose body (-0.145..+0.145) with open front & rear balconies
            m.cuboid(v(-0.074, 0.048, -0.145), v(0.074, 0.186, 0.145), red, roof);
            let r_st = [
                Station { z: -0.182, y_bot: 0.184, w_bot: 0.078, y_mid: 0.188, w_mid: 0.078, y_top: 0.192, w_top: 0.072, y_crown: 0.202 },
                Station { z: 0.182, y_bot: 0.184, w_bot: 0.078, y_mid: 0.188, w_mid: 0.078, y_top: 0.192, w_top: 0.072, y_crown: 0.202 },
            ];
            loft_body(m, &r_st, roof, roof, 0.45);
            // Raised center observation cupola
            m.cuboid(v(-0.068, 0.196, -0.052), v(0.068, 0.252, 0.052), red, roof);
            let cup_r = [
                Station { z: -0.058, y_bot: 0.250, w_bot: 0.074, y_mid: 0.254, w_mid: 0.074, y_top: 0.258, w_top: 0.066, y_crown: 0.266 },
                Station { z: 0.058, y_bot: 0.250, w_bot: 0.074, y_mid: 0.254, w_mid: 0.074, y_top: 0.258, w_top: 0.066, y_crown: 0.266 },
            ];
            loft_body(m, &cup_r, roof, roof, 0.45);
            // Glazed side & cupola windows + thin iron stovepipe chimney
            for sx in [-1.0f32, 1.0] {
                let x = sx * 0.0752;
                for z in [-0.095f32, 0.095] {
                    m.quad_out(v(x, 0.112, z - 0.022), v(x, 0.112, z + 0.022), v(x, 0.158, z + 0.022), v(x, 0.158, z - 0.022), WINDOW, v(0.0, 0.13, z));
                }
                let cx = sx * 0.0692;
                m.quad_out(v(cx, 0.212, -0.036), v(cx, 0.212, 0.036), v(cx, 0.242, 0.036), v(cx, 0.242, -0.036), WINDOW, v(0.0, 0.22, 0.0));
            }
            for sz in [-1.0f32, 1.0] {
                let cz = sz * 0.053;
                m.quad_out(v(-0.044, 0.214, cz), v(0.044, 0.214, cz), v(0.044, 0.242, cz), v(-0.044, 0.242, cz), WINDOW, v(0.0, 0.22, 0.0));
            }
            m.cylinder(0.030, 0.095, 0.198, 0.248, 0.007, 8, iron, DARK);
            // Yellow end safety balconies, railings & glowing red rear markers
            for sz in [-1.0f32, 1.0] {
                let z = sz * 0.184;
                for sx in [-0.070f32, 0.070] {
                    m.beam(v(sx, 0.048, z), v(sx, 0.184, z), 0.0024, yellow);
                }
                m.beam(v(-0.070, 0.098, z), v(0.070, 0.098, z), 0.0024, yellow);
            }
            for sx in [-0.064f32, 0.064] {
                m.cylinder_z(sx, 0.168, -0.192, -0.180, 0.007, 8, iron, TAIL_LAMP);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// True-scale parked vehicles (exact 1:1 scale parity with road `motor::car`
// and `motor::truck`, built with a lean vertex budget for parking garages,
// surface lots, driveways, and civic aprons; all lamps unlit when parked).
// ---------------------------------------------------------------------------

pub(crate) const PARKED_SEDAN: u8 = 0;
pub(crate) const PARKED_SUV: u8 = 1;
pub(crate) const PARKED_COMPACT: u8 = 2;
pub(crate) const PARKED_PICKUP: u8 = 3;
pub(crate) const PARKED_CLASSIC: u8 = 4;

/// Unlit headlamp lens & deep ruby unlit tail lens (never glow at night).
const PARKED_HEAD: Rgba = with([0.88, 0.90, 0.92, 1.0], mat::METAL);
const PARKED_TAIL: Rgba = with([0.56, 0.08, 0.08, 1.0], mat::PAINT);

/// Lean 8-sided wheel + hubcap for parked vehicles (stands cleanly on y = 0).
fn parked_wheel(m: &mut Mesh, x: f32, z: f32, r: f32, w: f32, hub: Rgba) {
    let sign = x.signum();
    let (a, b) = (x - w * 0.5, x + w * 0.5);
    m.cylinder_x(a, b, r, z, r, 8, TIRE, DARK);
    let ox = x + sign * (w * 0.5 + 0.0008);
    let ix = x + sign * (w * 0.5 - 0.002);
    m.cylinder_x(ox.min(ix), ox.max(ix), r, z, r * 0.56, 8, hub, hub);
}

/// Tapered parked-car cabin: sloped windshield/rear glass, angled side panes,
/// painted roof cap and crisp A/C pillars.
#[allow(clippy::too_many_arguments)]
fn parked_cabin(
    m: &mut Mesh,
    w0: f32,
    w1: f32,
    y0: f32,
    y1: f32,
    z0: f32,
    z1: f32,
    t0: f32,
    t1: f32,
    roof_col: Rgba,
    pillar_col: Rgba,
) {
    let inside = v(0.0, 0.5 * (y0 + y1), 0.5 * (z0 + z1));
    // Front windshield, rear glass, left & right side glass
    m.quad_out(v(-w0, y0, z1), v(w0, y0, z1), v(w1, y1, t1), v(-w1, y1, t1), CAR_GLASS, inside);
    m.quad_out(v(w0, y0, z0), v(-w0, y0, z0), v(-w1, y1, t0), v(w1, y1, t0), CAR_GLASS, inside);
    m.quad_out(v(w0, y0, z1), v(w0, y0, z0), v(w1, y1, t0), v(w1, y1, t1), CAR_GLASS, inside);
    m.quad_out(v(-w0, y0, z0), v(-w0, y0, z1), v(-w1, y1, t1), v(-w1, y1, t0), CAR_GLASS, inside);
    // Painted roof panel (slight crown lip)
    m.cuboid(
        v(-w1 - 0.001, y1 - 0.001, t0 - 0.002),
        v(w1 + 0.001, y1 + 0.007, t1 + 0.002),
        roof_col,
        roof_col,
    );
    // Corner A & C pillars so the greenhouse reads cleanly from any zoom
    for sx in [-1.0f32, 1.0] {
        m.beam(v(sx * w0, y0, z1 - 0.001), v(sx * w1, y1, t1 - 0.001), 0.0032, pillar_col);
        m.beam(v(sx * w0, y0, z0 + 0.002), v(sx * w1, y1, t0 + 0.002), 0.0042, pillar_col);
    }
}

/// One true-scale parked car facing +Z, standing on y = 0.
/// Exact scale parity with road `motor::car`:
/// - `PARKED_SEDAN` (0):   0.104 W x 0.260 L x 0.118 H
/// - `PARKED_SUV` (1):     0.112 W x 0.272 L x 0.138 H
/// - `PARKED_COMPACT` (2): 0.100 W x 0.230 L x 0.114 H
/// - `PARKED_PICKUP` (3):  0.110 W x 0.280 L x 0.132 H
/// - `PARKED_CLASSIC` (4): 0.104 W x 0.264 L x 0.134 H
pub(crate) fn parked_car(style: u8, paint: Rgba) -> Mesh {
    let mut m = Mesh::new();
    match style % 5 {
        PARKED_SEDAN => {
            let (w, back, front, waist) = (0.052f32, -0.130f32, 0.130f32, 0.076f32);
            // Sculpted 3-box lower hull with gently sloping bonnet & rear deck
            hull(
                &mut m,
                w,
                &[
                    (back, 0.028),
                    (front, 0.026),
                    (front, 0.056),
                    (front - 0.014, 0.064),
                    (0.044, waist),
                    (-0.076, waist),
                    (back + 0.012, 0.071),
                    (back, 0.063),
                ],
                paint,
                paint,
            );
            // Dark lower rocker/underbody
            m.cuboid(v(-w * 0.92, 0.020, back + 0.004), v(w * 0.92, 0.030, front - 0.004), DARK, DARK);
            parked_cabin(&mut m, w * 0.92, w * 0.78, waist - 0.002, 0.112, -0.078, 0.048, -0.048, 0.010, paint, TRIM_DARK);
            // Bumpers, grille & unlit headlamps / tail lamps
            m.block(v(-w * 0.98, 0.024, front - 0.003), v(w * 0.98, 0.038, front + 0.005), RUBBER);
            m.block(v(-w * 0.98, 0.024, back - 0.005), v(w * 0.98, 0.039, back + 0.003), RUBBER);
            m.block(v(-0.024, 0.040, front - 0.002), v(0.024, 0.054, front + 0.003), DARK);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.035 - 0.010, 0.044, front - 0.003), v(sx * 0.035 + 0.010, 0.056, front + 0.003), PARKED_HEAD);
                m.block(v(sx * 0.035 - 0.011, 0.050, back - 0.003), v(sx * 0.035 + 0.011, 0.062, back + 0.002), PARKED_TAIL);
            }
            for z in [back + 0.044, front - 0.044] {
                for sx in [-1.0f32, 1.0] {
                    parked_wheel(&mut m, sx * (w - 0.005), z, 0.025, 0.018, SILVER);
                }
            }
        }
        PARKED_SUV => {
            let (w, back, front, waist) = (0.056f32, -0.136f32, 0.136f32, 0.088f32);
            hull(
                &mut m,
                w,
                &[
                    (back, 0.036),
                    (front, 0.034),
                    (front, 0.068),
                    (front - 0.014, 0.079),
                    (0.054, waist),
                    (back + 0.008, waist),
                    (back, waist - 0.006),
                ],
                paint,
                paint,
            );
            // Black lower SUV cladding & bumpers
            m.cuboid(v(-w * 0.96, 0.026, back + 0.004), v(w * 0.96, 0.040, front - 0.004), RUBBER, RUBBER);
            parked_cabin(&mut m, w * 0.93, w * 0.81, waist - 0.002, 0.131, back + 0.008, 0.056, back + 0.022, 0.020, paint, TRIM_DARK);
            // Roof rails
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.038 - 0.003, 0.137, back + 0.026), v(sx * 0.038 + 0.003, 0.143, 0.016), TRIM_DARK);
            }
            m.block(v(-w, 0.032, front - 0.003), v(w, 0.048, front + 0.005), RUBBER);
            m.block(v(-w, 0.032, back - 0.005), v(w, 0.048, back + 0.003), RUBBER);
            m.block(v(-0.028, 0.052, front - 0.002), v(0.028, 0.068, front + 0.003), DARK);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.039 - 0.010, 0.056, front - 0.003), v(sx * 0.039 + 0.010, 0.069, front + 0.003), PARKED_HEAD);
                m.block(v(sx * 0.042 - 0.008, 0.064, back - 0.003), v(sx * 0.042 + 0.008, 0.084, back + 0.002), PARKED_TAIL);
            }
            for z in [back + 0.044, front - 0.044] {
                for sx in [-1.0f32, 1.0] {
                    parked_wheel(&mut m, sx * (w - 0.004), z, 0.030, 0.020, SILVER);
                }
            }
        }
        PARKED_COMPACT => {
            let (w, back, front, waist) = (0.050f32, -0.114f32, 0.116f32, 0.074f32);
            hull(
                &mut m,
                w,
                &[
                    (back, 0.028),
                    (front, 0.026),
                    (front, 0.054),
                    (front - 0.014, 0.063),
                    (0.042, waist),
                    (back + 0.008, waist),
                    (back, waist - 0.006),
                ],
                paint,
                paint,
            );
            m.cuboid(v(-w * 0.92, 0.020, back + 0.004), v(w * 0.92, 0.030, front - 0.004), DARK, DARK);
            parked_cabin(&mut m, w * 0.91, w * 0.77, waist - 0.002, 0.109, back + 0.008, 0.044, back + 0.032, 0.008, paint, TRIM_DARK);
            m.block(v(-w * 0.98, 0.024, front - 0.003), v(w * 0.98, 0.037, front + 0.004), RUBBER);
            m.block(v(-w * 0.98, 0.024, back - 0.004), v(w * 0.98, 0.037, back + 0.003), RUBBER);
            m.block(v(-0.022, 0.038, front - 0.002), v(0.022, 0.052, front + 0.003), DARK);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.033 - 0.009, 0.043, front - 0.003), v(sx * 0.033 + 0.009, 0.054, front + 0.003), PARKED_HEAD);
                m.block(v(sx * 0.034 - 0.009, 0.052, back - 0.003), v(sx * 0.034 + 0.009, 0.064, back + 0.002), PARKED_TAIL);
            }
            for z in [back + 0.038, front - 0.038] {
                for sx in [-1.0f32, 1.0] {
                    parked_wheel(&mut m, sx * (w - 0.005), z, 0.024, 0.017, SILVER);
                }
            }
        }
        PARKED_PICKUP => {
            let (w, back, front, waist) = (0.055f32, -0.140f32, 0.140f32, 0.084f32);
            // Front hood + cab lower body
            hull(
                &mut m,
                w,
                &[
                    (-0.018, 0.034),
                    (front, 0.034),
                    (front, 0.072),
                    (front - 0.012, 0.080),
                    (0.058, waist),
                    (-0.018, waist),
                ],
                paint,
                paint,
            );
            // Open rear bed: dark bed floor, left & right walls, tailgate
            m.cuboid(v(-w, 0.034, back), v(w, 0.054, -0.018), paint, DARK);
            for sx in [-1.0f32, 1.0] {
                let (xa, xb) = if sx < 0.0 { (-w, -w + 0.010) } else { (w - 0.010, w) };
                m.cuboid(v(xa, 0.054, back), v(xb, waist, -0.018), paint, paint);
            }
            m.cuboid(v(-w, 0.054, back), v(w, waist, back + 0.010), paint, paint);
            // Cab greenhouse
            parked_cabin(&mut m, w * 0.92, w * 0.80, waist - 0.002, 0.126, -0.014, 0.062, -0.010, 0.032, paint, paint);
            // Chrome bumpers & grille
            m.block(v(-w * 1.02, 0.030, front - 0.002), v(w * 1.02, 0.044, front + 0.006), CHROME);
            m.block(v(-w * 1.02, 0.030, back - 0.006), v(w * 1.02, 0.044, back + 0.002), CHROME);
            m.block(v(-0.030, 0.048, front - 0.002), v(0.030, 0.070, front + 0.003), CHROME);
            m.block(v(-0.025, 0.051, front + 0.001), v(0.025, 0.067, front + 0.004), DARK);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.040 - 0.009, 0.054, front - 0.002), v(sx * 0.040 + 0.009, 0.068, front + 0.003), PARKED_HEAD);
                m.block(v(sx * 0.046 - 0.006, 0.056, back - 0.003), v(sx * 0.046 + 0.006, 0.078, back + 0.002), PARKED_TAIL);
            }
            for z in [back + 0.048, front - 0.046] {
                for sx in [-1.0f32, 1.0] {
                    parked_wheel(&mut m, sx * (w - 0.004), z, 0.029, 0.020, SILVER);
                }
            }
        }
        _ => {
            // PARKED_CLASSIC (1930s-50s rounded sedan with chrome grille & bumpers)
            let (w, back, front, waist) = (0.052f32, -0.132f32, 0.132f32, 0.082f32);
            hull(
                &mut m,
                w,
                &[
                    (back, 0.030),
                    (front, 0.030),
                    (front, 0.066),
                    (front - 0.016, 0.078),
                    (0.044, waist),
                    (-0.074, waist),
                    (back + 0.014, 0.072),
                    (back, 0.056),
                ],
                paint,
                paint,
            );
            // Running boards / chrome side trim strip
            m.cuboid(v(-w * 1.04, 0.024, -0.062), v(w * 1.04, 0.032, 0.062), BLACK_PAINT, BLACK_PAINT);
            parked_cabin(&mut m, w * 0.90, w * 0.78, waist - 0.002, 0.126, -0.074, 0.046, -0.056, 0.022, paint, paint);
            // Chrome bumpers & tall classic radiator grille
            m.block(v(-w * 1.02, 0.028, front - 0.002), v(w * 1.02, 0.040, front + 0.007), CHROME);
            m.block(v(-w * 1.02, 0.028, back - 0.007), v(w * 1.02, 0.040, back + 0.002), CHROME);
            m.block(v(-0.020, 0.042, front - 0.002), v(0.020, 0.070, front + 0.004), CHROME);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.036 - 0.008, 0.050, front - 0.002), v(sx * 0.036 + 0.008, 0.064, front + 0.004), PARKED_HEAD);
                m.block(v(sx * 0.038 - 0.007, 0.048, back - 0.003), v(sx * 0.038 + 0.007, 0.060, back + 0.002), PARKED_TAIL);
            }
            for z in [back + 0.044, front - 0.044] {
                for sx in [-1.0f32, 1.0] {
                    parked_wheel(&mut m, sx * (w - 0.005), z, 0.027, 0.017, WHITEWALL);
                }
            }
        }
    }
    m
}

/// Live road-going police cruiser by era:
/// - `0`: 1910–1934 dark navy touring prowl car with brass trim & single red beacon
/// - `1`: 1935–1959 rounded two-tone classic cruiser with white roof, whitewalls & cherry beacon
/// - `2`: 1960–1994 iconic boxy black-and-white interceptor with push-bumper & red/blue lightbar
/// - `3`: 1995+ contemporary Police Interceptor SUV with dark navy livery & sleek LED lightbar
pub(crate) fn police_cruiser(m: &mut Mesh, era: u8) {
    let base = parked_police_era(era);
    m.append(&base, 0.0, [0.0, 0.0, 0.0]);
    let (hz_f, hz_b, hy_f, hy_b, hx) = match era {
        0 => (0.132, -0.135, 0.056, 0.052, 0.036),
        1 => (0.133, -0.136, 0.056, 0.054, 0.036),
        3 => (0.140, -0.145, 0.058, 0.068, 0.039),
        _ => (0.132, -0.143, 0.054, 0.058, 0.038),
    };
    // Lit headlamps & taillights for live road duty.
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * hx - 0.009, hy_f - 0.006, hz_f), v(sx * hx + 0.009, hy_f + 0.006, hz_f + 0.005), with([1.0, 0.96, 0.78, 1.0], mat::LAMP));
        m.block(v(sx * hx - 0.009, hy_b - 0.006, hz_b - 0.005), v(sx * hx + 0.009, hy_b + 0.006, hz_b), with([0.85, 0.08, 0.06, 1.0], mat::TAIL));
    }
}

/// Live road-going mid-century pumper fire engine (1955–1989) with lit headlamps & taillights.
pub(crate) fn modern_fire_engine(m: &mut Mesh) {
    let base = parked_fire_engine();
    m.append(&base, 0.0, [0.0, 0.0, 0.0]);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.048 - 0.011, 0.059, 0.185), v(sx * 0.048 + 0.011, 0.079, 0.191), with([1.0, 0.96, 0.78, 1.0], mat::LAMP));
        m.block(v(sx * 0.050 - 0.010, 0.055, -0.190), v(sx * 0.050 + 0.010, 0.083, -0.184), with([0.85, 0.08, 0.06, 1.0], mat::TAIL));
    }
}

/// Live road-going contemporary heavy aerial ladder truck (1990+) with extended crew cab,
/// high-visibility lime-yellow safety striping, telescoping steel aerial ladder, and lit lamps.
pub(crate) fn aerial_fire_engine(m: &mut Mesh) {
    let base = parked_fire_aerial();
    m.append(&base, 0.0, [0.0, 0.0, 0.0]);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.050 - 0.011, 0.058, 0.214), v(sx * 0.050 + 0.011, 0.076, 0.220), with([1.0, 0.96, 0.78, 1.0], mat::LAMP));
        m.block(v(sx * 0.052 - 0.010, 0.054, -0.224), v(sx * 0.052 + 0.010, 0.084, -0.218), with([0.85, 0.08, 0.06, 1.0], mat::TAIL));
    }
}

/// A true-scale parked police cruiser by era (`0` brass/prohibition prowl car,
/// `1` 40s/50s two-tone chrome gumball cruiser, `2` 60s-90s boxy black-and-white
/// interceptor, `3` 1995+ contemporary Police Interceptor SUV).
pub(crate) fn parked_police_era(era: u8) -> Mesh {
    let white = with([0.95, 0.95, 0.94, 1.0], mat::PAINT);
    let navy = with([0.11, 0.16, 0.28, 1.0], mat::PAINT);
    let red = with([0.84, 0.14, 0.14, 1.0], mat::PAINT);
    let blue = with([0.14, 0.36, 0.88, 1.0], mat::PAINT);
    match era {
        0 => {
            // 1910–1934 Prohibition / brass-era tall navy-black prowl car.
            let mut m = parked_car(PARKED_CLASSIC, navy);
            // Brass radiator surround & single red roof beacon + brass bell on bumper.
            m.block(v(-0.022, 0.044, 0.130), v(0.022, 0.074, 0.137), BRASS);
            m.cylinder(0.0, -0.014, 0.126, 0.142, 0.009, 8, red, BRASS);
            m
        }
        1 => {
            // 1935–1959 Classic two-tone black-and-white chrome cruiser with whitewalls & cherry beacon.
            let black = with([0.10, 0.11, 0.13, 1.0], mat::PAINT);
            let mut m = parked_car(PARKED_CLASSIC, black);
            // Crisp white roof cap & white front door panel.
            m.cuboid(v(-0.043, 0.118, -0.056), v(0.043, 0.128, 0.024), white, white);
            m.cuboid(v(-0.053, 0.036, -0.036), v(0.053, 0.080, 0.040), white, white);
            // Iconic central red "gumball" cherry dome beacon + chrome spotlight on driver A-pillar.
            m.cylinder(0.0, -0.016, 0.128, 0.145, 0.010, 10, red, CHROME);
            m.cylinder(-0.048, 0.048, 0.088, 0.098, 0.006, 8, CHROME, CHROME);
            m
        }
        3 => {
            // 1995+ Contemporary Police Interceptor Utility SUV (crisp white with navy stripe & sleek LED lightbar).
            let mut m = parked_car(PARKED_SUV, white);
            // Bold dark navy interceptor flank belt stripe + rear privacy stripe.
            m.block(v(-0.0565, 0.048, -0.136), v(0.0565, 0.068, 0.124), navy);
            m.block(v(-0.057, 0.068, -0.136), v(0.057, 0.074, 0.124), with([0.88, 0.74, 0.24, 1.0], mat::PAINT));
            // Heavy modern matte-black front push-bumper.
            m.block(v(-0.028, 0.028, 0.138), v(0.028, 0.062, 0.145), TRIM_DARK);
            for sx in [-0.022f32, 0.022] {
                m.block(v(sx - 0.004, 0.026, 0.136), v(sx + 0.004, 0.068, 0.146), TRIM_DARK);
            }
            // Low-profile aerodynamic red/white/blue LED lightbar + twin comms antennas.
            let y = 0.144;
            m.block(v(-0.036, y, -0.012), v(-0.006, y + 0.008, 0.002), red);
            m.block(v(-0.006, y, -0.012), v(0.006, y + 0.008, 0.002), white);
            m.block(v(0.006, y, -0.012), v(0.036, y + 0.008, 0.002), blue);
            m.cylinder(0.0, -0.088, 0.142, 0.170, 0.002, 6, TRIM_DARK, TRIM_DARK);
            m
        }
        _ => {
            // 1960–1994 Iconic boxy black-and-white interceptor sedan.
            let black = with([0.12, 0.13, 0.15, 1.0], mat::PAINT);
            let mut m = parked_car(PARKED_SEDAN, black);
            // White doors & white roof cap (iconic black-and-white livery)
            m.cuboid(v(-0.053, 0.030, -0.058), v(0.053, 0.074, 0.038), white, white);
            m.cuboid(v(-0.041, 0.112, -0.050), v(0.041, 0.120, 0.012), white, white);
            // Red & blue roof lightbar (unlit paint while parked)
            let y = 0.120;
            m.block(v(-0.030, y, -0.020), v(-0.004, y + 0.011, -0.008), red);
            m.block(v(-0.004, y, -0.020), v(0.004, y + 0.011, -0.008), white);
            m.block(v(0.004, y, -0.020), v(0.030, y + 0.011, -0.008), blue);
            // Push-bumper up front
            m.block(v(-0.024, 0.026, 0.134), v(0.024, 0.054, 0.140), TRIM_DARK);
            m
        }
    }
}

/// A true-scale parked vintage 1920s–40s open-cab motor fire pumper (for early aprons).
pub(crate) fn parked_fire_vintage() -> Mesh {
    let mut m = Mesh::new();
    let red = with([0.78, 0.12, 0.10, 1.0], mat::PAINT);
    let wood = with([0.70, 0.56, 0.36, 1.0], mat::PLANKS);
    m.cuboid(v(-0.058, 0.034, -0.175), v(0.058, 0.058, 0.165), TRIM_DARK, TRIM_DARK);
    m.cuboid(v(-0.044, 0.058, 0.075), v(0.044, 0.112, 0.165), red, red);
    m.block(v(-0.042, 0.055, 0.164), v(0.042, 0.118, 0.172), BRASS);
    m.block(v(-0.052, 0.110, 0.070), v(0.052, 0.155, 0.076), CAR_GLASS);
    m.cuboid(v(-0.060, 0.058, -0.175), v(0.060, 0.120, 0.035), red, red);
    m.cylinder(0.0, 0.030, 0.060, 0.155, 0.026, 10, BRASS, BRASS);
    for sx in [-0.064f32, 0.060] {
        m.block(v(sx, 0.105, -0.175), v(sx + 0.005, 0.132, 0.055), wood);
    }
    for z in [-0.115f32, 0.118] {
        for sx in [-1.0f32, 1.0] {
            parked_wheel(&mut m, sx * 0.056, z, 0.032, 0.020, BRASS);
        }
    }
    m
}

/// A true-scale parked contemporary heavy aerial ladder truck (1990+, 0.136 W x 0.435 L x 0.215 H)
/// with extended crew cab, high-vis lime-yellow safety stripes, and gleaming telescoping steel aerial ladder.
pub(crate) fn parked_fire_aerial() -> Mesh {
    let mut m = Mesh::new();
    let red = with([0.78, 0.10, 0.09, 1.0], mat::PAINT);
    let white = with([0.96, 0.96, 0.95, 1.0], mat::PAINT);
    let hi_vis = with([0.84, 0.92, 0.16, 1.0], mat::PAINT);
    // Long low-slung apparatus body with silver roll-up equipment bays & lime-yellow safety stripe
    m.cuboid(v(-0.068, 0.038, -0.220), v(0.068, 0.136, 0.068), red, SILVER);
    m.block(v(-0.0695, 0.054, -0.200), v(0.0695, 0.118, 0.054), SILVER);
    m.block(v(-0.070, 0.082, -0.218), v(0.070, 0.094, 0.210), hi_vis);
    // Extended modern flat-front crew cab (crimson lower, crisp white upper roof)
    m.cuboid(v(-0.066, 0.038, 0.068), v(0.066, 0.132, 0.214), red, red);
    m.cuboid(v(-0.066, 0.132, 0.068), v(0.066, 0.174, 0.214), white, white);
    m.quad_out(v(-0.058, 0.108, 0.2155), v(0.058, 0.108, 0.2155), v(0.058, 0.158, 0.2155), v(-0.058, 0.158, 0.2155), CAR_GLASS, v(0.0, 0.13, 0.12));
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.0675;
        m.quad_out(v(x, 0.108, 0.082), v(x, 0.108, 0.204), v(x, 0.156, 0.204), v(x, 0.156, 0.082), CAR_GLASS, v(0.0, 0.13, 0.14));
    }
    // Modern LED cab lightbar (crimson/white)
    m.block(v(-0.050, 0.174, 0.174), v(0.050, 0.186, 0.194), red);
    m.block(v(-0.016, 0.174, 0.173), v(0.016, 0.187, 0.195), white);
    // Rear turntable pedestal + telescoping steel aerial ladder bed resting forward over cab!
    m.cylinder(0.0, -0.155, 0.136, 0.166, 0.044, 12, SILVER, CHROME);
    for sx in [-0.028f32, 0.028] {
        // Tapered heavy steel truss side rails from rear turntable up & forward over the cab.
        m.beam(v(sx, 0.160, -0.175), v(sx, 0.192, 0.155), 0.007, CHROME);
        m.beam(v(sx, 0.182, -0.175), v(sx, 0.210, 0.155), 0.006, CHROME);
    }
    for k in 0..9 {
        let f = k as f32 / 8.0;
        let z = -0.165 + 0.310 * f;
        let y = 0.164 + 0.030 * f;
        m.block(v(-0.028, y, z - 0.003), v(0.028, y + 0.006, z + 0.003), CHROME);
        for sx in [-0.028f32, 0.028] {
            m.block(v(sx - 0.003, y, z - 0.003), v(sx + 0.003, y + 0.020, z + 0.003), SILVER);
        }
    }
    // Extended stainless front bumper, grille & unlit lamps + tandem rear axles
    m.block(v(-0.070, 0.032, 0.212), v(0.070, 0.054, 0.228), CHROME);
    m.block(v(-0.038, 0.056, 0.213), v(0.038, 0.096, 0.219), CHROME);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.050 - 0.010, 0.060, 0.213), v(sx * 0.050 + 0.010, 0.076, 0.218), PARKED_HEAD);
        m.block(v(sx * 0.052 - 0.009, 0.054, -0.223), v(sx * 0.052 + 0.009, 0.084, -0.218), PARKED_TAIL);
    }
    for z in [-0.168f32, -0.096, 0.146] {
        for sx in [-1.0f32, 1.0] {
            parked_wheel(&mut m, sx * 0.060, z, 0.034, 0.024, CHROME);
        }
    }
    m
}

/// A road-going ambulance: a tall van on a 1910s car's frame, a long low
/// car of the 1950s, or today's box (`parked_ambulance`, its lamps lit).
pub(super) fn ambulance(m: &mut Mesh, era: u8) {
    let white = with([0.95, 0.94, 0.90, 1.0], mat::PAINT);
    let red = with([0.78, 0.13, 0.13, 1.0], mat::PAINT);
    let head = with([1.0, 0.96, 0.78, 1.0], mat::LAMP);
    let tail = with([0.85, 0.08, 0.06, 1.0], mat::TAIL);
    let cross = |m: &mut Mesh, x: f32, y: f32, z: f32, r: f32| {
        for s in [-1.0f32, 1.0] {
            let (a, b) = (s * x, s * (x + 0.0014));
            m.block(v(a.min(b), y - 0.32 * r, z - r), v(a.max(b), y + 0.32 * r, z + r), red);
            m.block(v(a.min(b), y - r, z - 0.32 * r), v(a.max(b), y + r, z + 0.32 * r), red);
        }
    };
    match era {
        0 => {
            m.cuboid(v(-0.050, 0.030, -0.150), v(0.050, 0.042, 0.135), BLACK_PAINT, BLACK_PAINT); // frame
            m.cuboid(v(-0.026, 0.042, 0.066), v(0.026, 0.082, 0.132), BLACK_PAINT, BLACK_PAINT); // bonnet
            m.block(v(-0.027, 0.040, 0.131), v(0.027, 0.086, 0.138), BRASS);
            m.cuboid(v(-0.050, 0.042, -0.152), v(0.050, 0.158, 0.012), white, white); // van
            m.cuboid(v(-0.044, 0.042, 0.010), v(0.044, 0.090, 0.068), white, white); // cab
            m.block(v(-0.042, 0.090, 0.062), v(0.042, 0.140, 0.066), CAR_GLASS);
            m.block(v(-0.052, 0.156, -0.156), v(0.052, 0.163, 0.080), BLACK_PAINT); // roof
            for s in [-1.0f32, 1.0] {
                m.beam(v(s * 0.045, 0.088, 0.064), v(s * 0.047, 0.157, 0.072), 0.0026, BLACK_PAINT);
                m.block(v(s * 0.0505 - 0.0006, 0.116, -0.050), v(s * 0.0505 + 0.0006, 0.146, -0.006), CAR_GLASS);
                for z in [-0.098f32, 0.104] {
                    parked_wheel(m, s * 0.050, z, 0.032, 0.013, WOOD_TRIM);
                }
                // Wings over the wheels, a running board between.
                m.block(v(s * 0.050 - 0.010, 0.064, 0.076), v(s * 0.050 + 0.010, 0.069, 0.136), BLACK_PAINT);
                m.block(v(s * 0.056 - 0.006, 0.030, -0.066), v(s * 0.056 + 0.006, 0.034, 0.076), BLACK_PAINT);
                m.cylinder(s * 0.036, 0.134, 0.066, 0.082, 0.009, 8, BRASS, BRASS);
                m.block(v(s * 0.036 - 0.007, 0.067, 0.142), v(s * 0.036 + 0.007, 0.081, 0.144), head);
                m.block(v(s * 0.042 - 0.005, 0.048, -0.155), v(s * 0.042 + 0.005, 0.058, -0.152), tail);
            }
            cross(m, 0.0500, 0.098, -0.092, 0.024);
            m.cylinder(0.034, 0.060, 0.088, 0.100, 0.007, 8, BRASS, BRASS); // the bell
            m.block(v(-0.0010, 0.048, -0.1535), v(0.0010, 0.152, -0.1518), BLACK_PAINT);
        }
        1 => {
            // Long and low, glass all round, fins and a roof light.
            hull(
                m,
                0.056,
                &[(-0.182, 0.032), (0.168, 0.032), (0.170, 0.062), (0.158, 0.080), (0.060, 0.086), (-0.180, 0.090), (-0.186, 0.060)],
                white,
                white,
            );
            parked_cabin(m, 0.053, 0.046, 0.086, 0.130, -0.176, 0.066, -0.164, 0.034, white, white);
            m.block(v(-0.0568, 0.060, -0.180), v(0.0568, 0.066, 0.160), red);
            // (Curtained behind.)
            for s in [-1.0f32, 1.0] {
                m.quad_out(v(s * 0.0528, 0.092, -0.156), v(s * 0.0528, 0.092, -0.060), v(s * 0.0482, 0.124, -0.060), v(s * 0.0482, 0.124, -0.150), CREAM, v(0.0, 0.1, -0.1));
                m.block(v(s * 0.0515 - 0.004, 0.086, -0.186), v(s * 0.0515 + 0.004, 0.100, -0.130), white); // fins
                m.block(v(s * 0.0515 - 0.004, 0.074, -0.189), v(s * 0.0515 + 0.004, 0.096, -0.185), tail);
                m.block(v(s * 0.040 - 0.009, 0.052, 0.168), v(s * 0.040 + 0.009, 0.068, 0.173), head);
                for z in [-0.116f32, 0.108] {
                    parked_wheel(m, s * 0.050, z, 0.028, 0.016, CHROME);
                }
            }
            m.block(v(-0.058, 0.030, 0.168), v(0.058, 0.044, 0.177), CHROME);
            m.block(v(-0.058, 0.030, -0.192), v(0.058, 0.044, -0.184), CHROME);
            m.block(v(-0.028, 0.046, 0.169), v(0.028, 0.066, 0.172), CHROME);
            cross(m, 0.0560, 0.075, -0.030, 0.0105);
            m.cylinder(0.0, 0.020, 0.136, 0.152, 0.011, 10, red, red);
            m.block(v(-0.034, 0.137, 0.014), v(-0.018, 0.146, 0.034), CHROME); // siren horns
            m.block(v(0.018, 0.137, 0.014), v(0.034, 0.146, 0.034), CHROME);
        }
        _ => {
            m.append(&parked_ambulance(), 0.0, [0.0, 0.0, 0.0]);
            for sx in [-1.0f32, 1.0] {
                m.block(v(sx * 0.040 - 0.009, 0.054, 0.151), v(sx * 0.040 + 0.009, 0.068, 0.154), head);
                m.block(v(sx * 0.046 - 0.008, 0.056, -0.154), v(sx * 0.046 + 0.008, 0.078, -0.151), tail);
            }
        }
    }
}

/// A true-scale parked hospital ambulance (0.120 W x 0.296 L x 0.165 H).
pub(crate) fn parked_ambulance() -> Mesh {
    let mut m = Mesh::new();
    let white = with([0.95, 0.95, 0.94, 1.0], mat::PAINT);
    let red = with([0.78, 0.14, 0.14, 1.0], mat::PAINT);
    // Box patient module
    m.cuboid(v(-0.060, 0.034, -0.148), v(0.060, 0.158, 0.044), white, white);
    // Red stripe & cross on both sides
    m.block(v(-0.0615, 0.068, -0.146), v(0.0615, 0.084, 0.134), red);
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.0615;
        m.block(v(x.min(x + sx * 0.002), 0.104, -0.072), v(x.max(x + sx * 0.002), 0.120, -0.028), red);
        m.block(v(x.min(x + sx * 0.002), 0.092, -0.058), v(x.max(x + sx * 0.002), 0.132, -0.042), red);
    }
    // Van front cab
    hull(
        &mut m,
        0.055,
        &[
            (0.040, 0.034),
            (0.148, 0.034),
            (0.148, 0.074),
            (0.114, 0.090),
            (0.040, 0.090),
        ],
        white,
        white,
    );
    parked_cabin(&mut m, 0.052, 0.046, 0.088, 0.134, 0.042, 0.116, 0.044, 0.084, white, white);
    // Roof emergency lightbar + front grille & bumpers
    m.block(v(-0.040, 0.158, 0.026), v(0.040, 0.169, 0.042), red);
    m.block(v(-0.014, 0.158, 0.025), v(0.014, 0.170, 0.043), white);
    m.block(v(-0.058, 0.030, 0.145), v(0.058, 0.044, 0.153), CHROME);
    m.block(v(-0.062, 0.030, -0.153), v(0.062, 0.044, -0.145), CHROME);
    m.block(v(-0.028, 0.050, 0.146), v(0.028, 0.068, 0.151), DARK);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.040 - 0.009, 0.054, 0.146), v(sx * 0.040 + 0.009, 0.068, 0.151), PARKED_HEAD);
        m.block(v(sx * 0.046 - 0.008, 0.056, -0.151), v(sx * 0.046 + 0.008, 0.078, -0.146), PARKED_TAIL);
    }
    for z in [-0.094f32, 0.096] {
        for sx in [-1.0f32, 1.0] {
            parked_wheel(&mut m, sx * 0.052, z, 0.029, 0.020, SILVER);
        }
    }
    m
}

/// A true-scale parked pumper fire engine (0.132 W x 0.370 L x 0.180 H).
pub(crate) fn parked_fire_engine() -> Mesh {
    let mut m = Mesh::new();
    let red = with([0.76, 0.12, 0.10, 1.0], mat::PAINT);
    let white = with([0.95, 0.95, 0.94, 1.0], mat::PAINT);
    // Main pumper body & silver side roll-up equipment doors
    m.cuboid(v(-0.066, 0.038, -0.185), v(0.066, 0.148, 0.064), red, red);
    m.block(v(-0.0675, 0.054, -0.165), v(0.0675, 0.128, 0.048), SILVER);
    m.block(v(-0.068, 0.098, -0.180), v(0.068, 0.108, 0.180), white);
    // Flat-front fire cab with split windshield & roof lightbar
    m.cuboid(v(-0.064, 0.038, 0.064), v(0.064, 0.166, 0.185), red, white);
    m.quad_out(v(-0.056, 0.102, 0.1865), v(0.056, 0.102, 0.1865), v(0.056, 0.152, 0.1865), v(-0.056, 0.152, 0.1865), CAR_GLASS, v(0.0, 0.12, 0.10));
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.0655;
        m.quad_out(v(x, 0.102, 0.090), v(x, 0.102, 0.176), v(x, 0.150, 0.176), v(x, 0.150, 0.090), CAR_GLASS, v(0.0, 0.12, 0.13));
    }
    // Roof emergency lightbar + silver extension ladder along the top
    m.block(v(-0.046, 0.166, 0.148), v(0.046, 0.180, 0.166), red);
    m.block(v(-0.014, 0.166, 0.147), v(0.014, 0.181, 0.167), white);
    for sx in [-0.022f32, 0.022] {
        m.block(v(sx - 0.005, 0.148, -0.190), v(sx + 0.005, 0.164, 0.060), CHROME);
    }
    for k in 0..7 {
        let z = -0.172 + 0.036 * k as f32;
        m.block(v(-0.022, 0.152, z - 0.003), v(0.022, 0.160, z + 0.003), CHROME);
    }
    // Chrome front bumper, grille & unlit lamps
    m.block(v(-0.068, 0.032, 0.183), v(0.068, 0.054, 0.194), CHROME);
    m.block(v(-0.036, 0.056, 0.184), v(0.036, 0.094, 0.189), CHROME);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.048 - 0.010, 0.060, 0.184), v(sx * 0.048 + 0.010, 0.078, 0.189), PARKED_HEAD);
        m.block(v(sx * 0.050 - 0.009, 0.056, -0.188), v(sx * 0.050 + 0.009, 0.082, -0.183), PARKED_TAIL);
    }
    for z in [-0.118f32, 0.126] {
        for sx in [-1.0f32, 1.0] {
            parked_wheel(&mut m, sx * 0.058, z, 0.034, 0.024, CHROME);
        }
    }
    m
}

/// A true-scale parked freight truck (0.136 W x 0.410 L x 0.220 H, matching
/// road `Model::Truck`). `look == 0` builds a wooden stake/tarp lorry; later
/// looks build a corrugated white box van with a coloured livery band.
pub(crate) fn parked_truck(look: u8, band: Rgba) -> Mesh {
    let mut m = Mesh::new();
    let white = with([0.92, 0.92, 0.90, 1.0], mat::PAINT);
    // Undercarriage frame
    m.cuboid(v(-0.048, 0.034, -0.205), v(0.048, 0.054, 0.195), DARK, DARK);
    if look == 0 {
        let wood = with([0.52, 0.36, 0.22, 1.0], mat::PLANKS);
        let tarp = with([0.46, 0.48, 0.38, 1.0], mat::STUCCO);
        // Classic hood & cab
        m.cuboid(v(-0.054, 0.050, 0.015), v(0.054, 0.168, 0.115), band, band);
        m.cuboid(v(-0.042, 0.050, 0.115), v(0.042, 0.112, 0.195), band, band);
        m.quad_out(v(-0.046, 0.114, 0.1165), v(0.046, 0.114, 0.1165), v(0.046, 0.158, 0.1165), v(-0.046, 0.158, 0.1165), CAR_GLASS, v(0.0, 0.13, 0.06));
        // Wooden stake bed & canvas tarp
        m.cuboid(v(-0.066, 0.054, -0.205), v(0.066, 0.116, 0.008), wood, wood);
        m.cuboid(v(-0.060, 0.116, -0.198), v(0.060, 0.175, 0.002), tarp, tarp);
        m.block(v(-0.056, 0.034, 0.194), v(0.056, 0.048, 0.202), CHROME);
    } else {
        // Modern cab-over / short-nose box truck
        m.cuboid(v(-0.062, 0.048, 0.088), v(0.062, 0.188, 0.198), band, band);
        m.quad_out(v(-0.056, 0.122, 0.1995), v(0.056, 0.122, 0.1995), v(0.056, 0.178, 0.1995), v(-0.056, 0.178, 0.1995), CAR_GLASS, v(0.0, 0.15, 0.12));
        for sx in [-1.0f32, 1.0] {
            let x = sx * 0.0635;
            m.quad_out(v(x, 0.122, 0.132), v(x, 0.122, 0.192), v(x, 0.176, 0.192), v(x, 0.176, 0.132), CAR_GLASS, v(0.0, 0.15, 0.16));
        }
        m.block(v(-0.038, 0.060, 0.197), v(0.038, 0.092, 0.202), DARK);
        m.block(v(-0.064, 0.034, 0.196), v(0.064, 0.050, 0.205), RUBBER);
        // Tall white cargo box with coloured livery stripe
        m.cuboid(v(-0.068, 0.054, -0.205), v(0.068, 0.220, 0.082), white, SILVER);
        m.block(v(-0.0695, 0.118, -0.198), v(0.0695, 0.146, 0.074), band);
    }
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.046 - 0.009, 0.064, 0.194), v(sx * 0.046 + 0.009, 0.080, 0.201), PARKED_HEAD);
        m.block(v(sx * 0.052 - 0.009, 0.058, -0.208), v(sx * 0.052 + 0.009, 0.074, -0.203), PARKED_TAIL);
    }
    for (z, w) in [(-0.142f32, 0.026f32), (0.145, 0.020)] {
        for sx in [-1.0f32, 1.0] {
            parked_wheel(&mut m, sx * 0.058, z, 0.033, w, SILVER);
        }
    }
    m
}

/// A true-scale parked yellow school bus (0.118 W x 0.356 L x 0.164 H).
pub(crate) fn parked_school_bus() -> Mesh {
    let mut m = Mesh::new();
    let yellow = with([0.94, 0.72, 0.10, 1.0], mat::PAINT);
    // Main passenger body + short engine hood
    m.cuboid(v(-0.058, 0.036, -0.178), v(0.058, 0.158, 0.118), yellow, yellow);
    m.cuboid(v(-0.044, 0.036, 0.118), v(0.044, 0.104, 0.178), yellow, yellow);
    // Front windshield, rear glass, and dark side window strip (never glows!)
    m.quad_out(v(-0.050, 0.104, 0.1195), v(0.050, 0.104, 0.1195), v(0.048, 0.148, 0.114), v(-0.048, 0.148, 0.114), CAR_GLASS, v(0.0, 0.12, 0.05));
    m.quad_out(v(0.046, 0.100, -0.1795), v(-0.046, 0.100, -0.1795), v(-0.046, 0.144, -0.1795), v(0.046, 0.144, -0.1795), CAR_GLASS, v(0.0, 0.12, 0.0));
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.0592;
        m.quad_out(v(x, 0.102, -0.166), v(x, 0.102, 0.108), v(x, 0.142, 0.108), v(x, 0.142, -0.166), CAR_GLASS, v(0.0, 0.12, 0.0));
        // Black rub-rails along the flanks
        m.block(v(x.min(x + sx * 0.002), 0.086, -0.174), v(x.max(x + sx * 0.002), 0.094, 0.114), DARK);
    }
    // Roof crown, grille & bumpers
    m.cuboid(v(-0.048, 0.158, -0.170), v(0.048, 0.164, 0.112), yellow, yellow);
    m.block(v(-0.030, 0.052, 0.177), v(0.030, 0.092, 0.181), DARK);
    m.block(v(-0.056, 0.032, 0.176), v(0.056, 0.046, 0.184), DARK);
    m.block(v(-0.060, 0.032, -0.183), v(0.060, 0.046, -0.176), DARK);
    for sx in [-1.0f32, 1.0] {
        m.block(v(sx * 0.038 - 0.008, 0.060, 0.176), v(sx * 0.038 + 0.008, 0.074, 0.181), PARKED_HEAD);
        m.block(v(sx * 0.044 - 0.008, 0.060, -0.181), v(sx * 0.044 + 0.008, 0.076, -0.177), PARKED_TAIL);
    }
    for z in [-0.112f32, 0.128] {
        for sx in [-1.0f32, 1.0] {
            parked_wheel(&mut m, sx * 0.052, z, 0.031, 0.020, SILVER);
        }
    }
    m
}
