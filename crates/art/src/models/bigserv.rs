//! The middle and large sizes of the services that come in three
//! (`era_world::sizes`): a precinct house and a police headquarters, a
//! goods station and a freight terminal, and so on. Each in three looks:
//! brick and stone with pitched roofs; from 1930 pale stone with bands of
//! windows; from 1970 concrete and glass. Built at true size with the
//! front at +d/2 and fitted, like the landmarks in `civic`.

use super::civic::{arched_window, fit};
use super::*;
use era_world::services::Service;

const PALE: Rgba = with([0.86, 0.82, 0.72, 1.0], mat::STONE);
/// Smooth cream walls, from 1930.
const CREAM: Rgba = with([0.80, 0.74, 0.60, 1.0], mat::CONCRETE);
const SLAB: Rgba = with([0.60, 0.59, 0.56, 1.0], mat::CONCRETE);
const DEEP_GLASS: Rgba = with([0.16, 0.30, 0.38, 1.0], mat::PAINT);
const PAVED: Rgba = with([0.60, 0.59, 0.56, 1.0], mat::PAVING);
const YARD: Rgba = with([0.56, 0.54, 0.50, 1.0], mat::BALLAST);
const POOL: Rgba = with([0.18, 0.46, 0.60, 1.0], mat::PAINT);
const SLUDGE: Rgba = with([0.36, 0.33, 0.20, 1.0], mat::PAINT);
const TIN: Rgba = with([0.58, 0.60, 0.60, 1.0], mat::METAL);
const RED: Rgba = with([0.74, 0.12, 0.10, 1.0], mat::PAINT);
const BLUE: Rgba = with([0.14, 0.30, 0.62, 1.0], mat::PAINT);
const WHITE: Rgba = with([0.95, 0.95, 0.93, 1.0], mat::PAINT);
const TRACK: Rgba = with([0.64, 0.32, 0.22, 1.0], mat::DIRT);

/// A storey.
const FLOOR: f32 = 0.15;

/// A site's look: by how up to date it is, so a refit shows; by the year
/// for those that aren't refitted with the rest.
pub fn look(s: &era_world::services::Site, year: i32) -> u8 {
    // (Waterworks have steps of their own, the last in 1950.)
    if s.kind == Service::Waterworks {
        return if s.tech < 3 { 0 } else { 1 + (year >= era_world::era::MODERN_YEAR) as u8 };
    }
    let of = if era_world::modern::modernises(s.kind) { era_world::modern::TECH_YEARS[s.tech.min(era_world::modern::TOP_TECH) as usize] } else { year };
    match of {
        ..1930 => 0,
        1930..1970 => 1,
        _ => 2,
    }
}

/// The kinds, for `Model::Big`.
pub const KINDS: [Service; 8] = [Service::Police, Service::Fire, Service::School, Service::Hospital, Service::Waterworks, Service::SewageWorks, Service::Depot, Service::FreightDepot];

/// A wing over (x0, z0)..(x1, z1), so many floors high, in a look: walls
/// in `brick` at first. Gives its top.
fn wing(m: &mut Mesh, r: [f32; 4], floors: usize, look: u8, brick: Rgba) -> f32 {
    let [x0, z0, x1, z1] = r;
    let h = floors as f32 * FLOOR + 0.03;
    let (nx, nz) = (((x1 - x0) / 0.11).round().max(1.0) as usize, ((z1 - z0) / 0.11).round().max(1.0) as usize);
    match look {
        0 => {
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
            m.windows(v(x0, 0.02, z0), v(x1, h, z1), floors, nx, nz, WINDOW);
            m.block(v(x0 - 0.012, 0.0, z0 - 0.012), v(x1 + 0.012, 0.035, z1 + 0.012), STONE);
            m.cuboid(v(x0 - 0.02, h, z0 - 0.02), v(x1 + 0.02, h + 0.03, z1 + 0.02), PALE, TAR);
            h + 0.03
        }
        1 => {
            // Bands of windows between pale spandrels.
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), CREAM, TAR);
            for k in 0..floors {
                let y = 0.06 + k as f32 * FLOOR;
                m.block(v(x0 + 0.03, y, z0 - 0.004), v(x1 - 0.03, y + 0.07, z1 + 0.004), WINDOW);
                m.block(v(x0 - 0.004, y, z0 + 0.03), v(x1 + 0.004, y + 0.07, z1 - 0.03), WINDOW);
            }
            m.cuboid(v(x0, h, z0), v(x1, h + 0.035, z1), CREAM, TAR);
            h + 0.035
        }
        _ => {
            // Glass between concrete slabs.
            m.cuboid(v(x0 + 0.012, 0.0, z0 + 0.012), v(x1 - 0.012, h, z1 - 0.012), DEEP_GLASS, TAR);
            for k in 0..=floors {
                let y = k as f32 * FLOOR;
                m.cuboid(v(x0, y, z0), v(x1, y + 0.035, z1), SLAB, if k == floors { TAR } else { SLAB });
            }
            for (x, z) in [(x0, z0), (x1 - 0.04, z0), (x0, z1 - 0.04), (x1 - 0.04, z1 - 0.04)] {
                m.block(v(x, 0.0, z), v(x + 0.04, h, z + 0.04), SLAB);
            }
            m.cuboid(v(x0 + 0.1, h, z0 + 0.1), v((x0 + 0.34).min(x1 - 0.05), h + 0.07, (z0 + 0.3).min(z1 - 0.05)), TIN, TIN);
            h + 0.035
        }
    }
}

/// The way in on a front wall at z: steps and a portico, a canopy later.
fn entrance(m: &mut Mesh, cx: f32, z: f32, look: u8, paint: Rgba) {
    if look == 0 {
        m.block(v(cx - 0.17, 0.0, z), v(cx + 0.17, 0.03, z + 0.12), STONE);
        door(m, cx, z, 0.11, 0.17, paint);
        for x in [-0.13f32, -0.08, 0.08, 0.13] {
            m.cylinder(cx + x, z + 0.075, 0.03, 0.24, 0.014, 8, PALE, PALE);
        }
        m.block(v(cx - 0.17, 0.24, z), v(cx + 0.17, 0.27, z + 0.11), PALE);
        m.gable(cx - 0.17, z, cx + 0.17, z + 0.11, 0.27, 0.07, true, PALE, PALE);
    } else {
        m.block(v(cx - 0.16, 0.0, z), v(cx + 0.16, 0.012, z + 0.14), PAVED);
        m.block(v(cx - 0.12, 0.012, z), v(cx + 0.12, 0.14, z + 0.008), GLASS);
        m.block(v(cx - 0.18, 0.15, z), v(cx + 0.18, 0.17, z + 0.14), if look == 1 { CREAM } else { SLAB });
        m.block(v(cx - 0.16, 0.17, z + 0.12), v(cx + 0.16, 0.2, z + 0.14), paint);
    }
}

/// True-scale cars parked in a row along x from x0, noses in, with painted bay stripes.
/// Placed at y = 0.015 (post-fit > 0.0095) so sloped sites never stretch tyres into stilts.
fn parked(m: &mut Mesh, n: usize, x0: f32, z: f32, paint: Option<Rgba>) {
    let pitch = 0.185;
    for k in 0..=n {
        let sx = x0 + pitch * (k as f32 - 0.5);
        m.block(v(sx - 0.003, 0.014, z - 0.125), v(sx + 0.003, 0.0165, z + 0.125), WHITE);
    }
    for k in 0..n {
        if (k * 5 + n) % 4 != 1 || paint.is_some() {
            let p = paint.unwrap_or(LOT_CAR_PAINT[(k * 7 + n) % LOT_CAR_PAINT.len()]);
            let style = ((k + n) % 4) as u8;
            let yaw = if (k + n) % 3 == 0 { std::f32::consts::PI } else { 0.0 };
            m.append(&motor::parked_car(style, p), yaw, v(x0 + pitch * k as f32, 0.015, z));
        }
    }
}

/// True-scale police cruisers parked in a row along x from x0, matching station era `look`.
fn parked_cruisers(m: &mut Mesh, n: usize, x0: f32, z: f32, look: u8) {
    let pitch = 0.19;
    for k in 0..=n {
        let sx = x0 + pitch * (k as f32 - 0.5);
        m.block(v(sx - 0.003, 0.014, z - 0.125), v(sx + 0.003, 0.0165, z + 0.125), WHITE);
    }
    for k in 0..n {
        let era = match look {
            0 => 0,
            1 => 1,
            _ => if k % 2 == 0 { 3 } else { 2 }, // mix of modern SUVs & black-and-white interceptors
        };
        m.append(&motor::parked_police_era(era), 0.0, v(x0 + pitch * k as f32, 0.015, z));
    }
}

/// A red cross on a front wall at z.
fn cross(m: &mut Mesh, cx: f32, cy: f32, z: f32, r: f32) {
    m.block(v(cx - 1.5 * r, cy - 1.5 * r, z), v(cx + 1.5 * r, cy + 1.5 * r, z + 0.004), WHITE);
    m.block(v(cx - r, cy - 0.33 * r, z), v(cx + r, cy + 0.33 * r, z + 0.008), RED);
    m.block(v(cx - 0.33 * r, cy - r, z), v(cx + 0.33 * r, cy + r, z + 0.008), RED);
}

/// A landing pad on a roof.
fn helipad(m: &mut Mesh, cx: f32, cz: f32, y: f32) {
    m.cylinder(cx, cz, y, y + 0.02, 0.2, 20, SLAB, with([0.28, 0.30, 0.32, 1.0], mat::CONCRETE));
    for x in [-0.07f32, 0.05] {
        m.block(v(cx + x, y + 0.02, cz - 0.09), v(cx + x + 0.02, y + 0.024, cz + 0.09), WHITE);
    }
    m.block(v(cx - 0.05, y + 0.02, cz - 0.01), v(cx + 0.05, y + 0.024, cz + 0.01), WHITE);
}

fn police(m: &mut Mesh, big: bool, look: u8) {
    let brick = with([0.70, 0.66, 0.58, 1.0], mat::STONE);
    let lamps = |m: &mut Mesh, z: f32| {
        for x in [-0.22f32, 0.22] {
            m.block(v(x - 0.018, 0.17, z + 0.01), v(x + 0.018, 0.22, z + 0.045), rgb(0.25, 0.45, 1.0));
        }
    };
    if big {
        let t = wing(m, [-0.5, -0.6, 0.5, 0.5], if look == 0 { 6 } else { 8 }, look, brick);
        wing(m, [-1.3, -0.5, -0.5, 0.38], 4, look, brick);
        wing(m, [0.5, -0.5, 1.3, 0.38], 4, look, brick);
        entrance(m, 0.0, 0.5, look, BLUE);
        lamps(m, 0.5);
        match look {
            0 => {
                m.hip(-0.5, -0.6, 0.5, 0.5, t, 0.22, SLATE);
                m.cuboid(v(-0.1, t + 0.14, -0.15), v(0.1, t + 0.36, 0.05), PALE, PALE);
                m.cone(0.0, -0.05, t + 0.36, t + 0.56, 0.12, 8, SLATE);
            }
            _ => {
                // The radio mast, and a pad in later days.
                m.beam(v(0.3, t, -0.35), v(0.3, t + 0.5, -0.35), 0.012, IRON);
                for k in 1..4 {
                    m.beam(v(0.24, t + 0.12 * k as f32, -0.35), v(0.36, t + 0.12 * k as f32, -0.35), 0.005, IRON);
                }
                if look == 2 {
                    helipad(m, -0.15, 0.1, t);
                }
            }
        }
        parked_cruisers(m, 5, -1.20, 0.72, look);
        parked_cruisers(m, 5, 0.44, 0.72, look);
        flagpole(m, 0.28, 0.78, 0.8, rgb(0.7, 0.15, 0.15));
    } else {
        let t = wing(m, [-0.75, -0.6, 0.45, 0.4], 3, look, brick);
        if look == 0 {
            m.hip(-0.75, -0.6, 0.45, 0.4, t, 0.18, SLATE);
        }
        entrance(m, -0.15, 0.4, look, BLUE);
        m.block(v(0.5, 0.0, -0.7), v(0.95, 0.015, 0.95), LOT);
        for k in 0..6 {
            let z = -0.48 + 0.22 * k as f32;
            m.block(v(0.58, 0.014, z - 0.113), v(0.88, 0.0165, z - 0.107), WHITE);
            let era = match look {
                0 => 0,
                1 => 1,
                _ => if k % 2 == 0 { 3 } else { 2 },
            };
            m.append(&motor::parked_police_era(era), std::f32::consts::FRAC_PI_2, v(0.74, 0.015, z));
        }
        for x in [-0.37f32, 0.07] {
            m.block(v(x - 0.018, 0.17, 0.41), v(x + 0.018, 0.22, 0.445), rgb(0.25, 0.45, 1.0));
        }
        flagpole(m, -0.62, 0.7, 0.7, rgb(0.7, 0.15, 0.15));
    }
}

fn fire(m: &mut Mesh, big: bool, look: u8) {
    let brick = with(rgb(0.68, 0.22, 0.16), mat::BRICK);
    let (x0, x1, doors) = if big { (-1.35f32, 0.75f32, 7usize) } else { (-0.85, 0.5, 4) };
    let floors = if big { 3 } else { 2 };
    let zf = 0.35;
    let t = wing(m, [x0, -0.6, x1, zf], floors, look, brick);
    // The engine doors along the street, and the apron before them.
    let step = (x1 - x0) / doors as f32;
    for k in 0..doors {
        let x = x0 + step * (k as f32 + 0.5);
        let half = 0.4 * step;
        m.block(v(x - half - 0.012, 0.0, zf), v(x + half + 0.012, 0.2, zf + 0.008), if look == 0 { PALE } else { SLAB });
        m.block(v(x - half, 0.0, zf + 0.004), v(x + half, 0.18, zf + 0.014), RED);
        for i in 1..3 {
            m.block(v(x - half + 0.015, 0.05 * i as f32 + 0.02, zf + 0.014), v(x + half - 0.015, 0.05 * i as f32 + 0.05, zf + 0.017), WINDOW);
        }
    }
    m.block(v(x0, 0.0, zf), v(x1, 0.015, 0.97), with(rgb(0.55, 0.54, 0.51), mat::CONCRETE));
    // Two era-appropriate fire trucks out on the apron!
    for (idx, k) in [0usize, doors - 1].into_iter().enumerate() {
        let x = x0 + step * (k as f32 + 0.5);
        let truck = match look {
            0 => motor::parked_fire_vintage(),
            1 => motor::parked_fire_engine(),
            _ => if idx == 0 { motor::parked_fire_aerial() } else { motor::parked_fire_engine() },
        };
        m.append(&truck, 0.0, v(x, 0.015, 0.65));
    }
    // The hose-drying tower.
    let (a, b) = (x1 + 0.02, x1 + 0.3);
    let h = t + if big { 0.7 } else { 0.5 };
    match look {
        0 => {
            m.cuboid(v(a, 0.0, -0.4), v(b, h, -0.12), brick, brick);
            m.windows(v(a, 0.2, -0.4), v(b, h, -0.12), 4, 1, 1, WINDOW);
            m.hip(a - 0.02, -0.42, b + 0.02, -0.1, h, 0.14, SLATE);
        }
        1 => {
            m.cuboid(v(a, 0.0, -0.4), v(b, h, -0.12), CREAM, TAR);
            m.block(v(a + 0.1, 0.2, -0.13), v(b - 0.1, h - 0.05, -0.114), WINDOW);
        }
        _ => {
            for (x, z) in [(a, -0.4f32), (b - 0.03, -0.4), (a, -0.15), (b - 0.03, -0.15)] {
                m.block(v(x, 0.0, z), v(x + 0.03, h, z + 0.03), SLAB);
            }
            for k in 1..=5 {
                let y = h * k as f32 / 5.0;
                m.block(v(a, y - 0.02, -0.4), v(b, y, -0.12), SLAB);
            }
        }
    }
    if big {
        // The drill yard and its practice house.
        m.block(v(x1 + 0.35, 0.0, -0.8), v(1.45, 0.015, 0.9), LOT);
        m.cuboid(v(1.16, 0.0, -0.65), v(1.42, 0.5, -0.4), darken(SLAB, 0.8), TAR);
        m.windows(v(1.16, 0.05, -0.65), v(1.42, 0.5, -0.4), 3, 1, 1, IRON);
        parked(m, 2, 1.19, 0.35, None);
    }
}

fn school(m: &mut Mesh, big: bool, look: u8) {
    let brick = BRICKS[2];
    if big {
        // A quad of halls, a gymnasium, and the running track beside.
        let t = wing(m, [-1.9, -0.85, -0.1, -0.45], 3, look, brick);
        wing(m, [-1.9, -0.45, -1.5, 0.5], 3, look, brick);
        wing(m, [-0.5, -0.45, -0.1, 0.5], 3, look, brick);
        entrance(m, -1.0, -0.45, look, MOTOR_TEAL);
        if look == 0 {
            m.hip(-1.9, -0.85, -0.1, -0.45, t, 0.16, SLATE);
            m.cuboid(v(-1.08, t + 0.08, -0.73), v(-0.92, t + 0.34, -0.57), PALE, PALE);
            m.cone(-1.0, -0.65, t + 0.34, t + 0.52, 0.1, 8, rgb(0.36, 0.56, 0.48));
        }
        m.pad(-1.45, -0.4, -0.55, 0.9, 0.006, LAWN);
        m.pad(-1.06, -0.32, -0.94, 0.98, 0.0075, PAVED);
        for (k, (x, z)) in [(-1.32f32, 0.0f32), (-0.68, 0.05), (-1.3, 0.6), (-0.7, 0.62)].into_iter().enumerate() {
            tree(m, k as u8, x, z, 0.75);
        }
        // The gymnasium under its vault.
        m.cuboid(v(0.1, 0.0, -0.85), v(0.85, 0.3, -0.3), if look == 0 { brick } else { CREAM }, TIN);
        m.cylinder_x(0.1, 0.85, 0.3, -0.575, 0.272, 16, TIN, if look == 0 { brick } else { CREAM });
        oval(m, [0.05, -0.2, 1.9, 0.92], true);
        if look > 0 {
            m.block(v(1.0, 0.0, -0.88), v(1.92, 0.015, -0.35), LOT);
            parked(m, 4, 1.18, -0.62, None);
        }
        flagpole(m, -0.82, 0.75, 0.75, rgb(0.2, 0.3, 0.6));
    } else {
        let t = wing(m, [-1.35, -0.75, 0.35, -0.2], 3, look, brick);
        wing(m, [-1.35, -0.2, -0.95, 0.3], 3, look, brick);
        wing(m, [-0.05, -0.2, 0.35, 0.3], 3, look, brick);
        if look == 0 {
            m.hip(-1.35, -0.75, 0.35, -0.2, t, 0.16, SLATE);
        }
        entrance(m, -0.5, -0.2, look, MOTOR_TEAL);
        m.pad(-0.9, -0.1, -0.1, 0.9, 0.006, LAWN);
        m.pad(-0.56, -0.06, -0.44, 0.98, 0.0075, PAVED);
        tree(m, 1, -0.75, 0.55, 0.75);
        tree(m, 3, -0.24, 0.5, 0.75);
        oval(m, [0.48, -0.75, 1.42, 0.85], false);
        flagpole(m, -0.34, 0.8, 0.7, rgb(0.2, 0.3, 0.6));
    }
}

/// A playing field in (x0, z0)..(x1, z1), with a cinder track round it.
fn oval(m: &mut Mesh, [x0, z0, x1, z1]: [f32; 4], track: bool) {
    m.pad(x0, z0, x1, z1, 0.005, LAWN);
    let (cx, cz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
    if track {
        let (a, r) = (0.5 * (x1 - x0) - 0.5 * (z1 - z0), 0.5 * (z1 - z0) - 0.03);
        let n = 40;
        let at = |k: usize, r: f32| {
            let t = k as f32 / n as f32 * std::f32::consts::TAU;
            v(cx + t.cos() * r + a * t.cos().signum(), 0.008, cz + t.sin() * r)
        };
        for k in 0..n {
            m.quad_out(at(k, r), at(k + 1, r), at(k + 1, r - 0.09), at(k, r - 0.09), TRACK, v(cx, -1.0, cz));
        }
    }
    let (hx, hz) = (0.26 * (x1 - x0), 0.28 * (z1 - z0));
    for (a, b, c, d) in [(-hx, -hz, hx, -hz + 0.01), (-hx, hz - 0.01, hx, hz), (-hx, -hz, -hx + 0.01, hz), (hx - 0.01, -hz, hx, hz), (-0.005, -hz, 0.005, hz)] {
        m.pad(cx + a, cz + b, cx + c, cz + d, 0.009, WHITE);
    }
}

fn hospital(m: &mut Mesh, big: bool, look: u8) {
    let brick = with([0.78, 0.62, 0.48, 1.0], mat::BRICK);
    if big {
        let floors = [8, 10, 12][look as usize];
        wing(m, [-1.7, -0.8, 1.1, 0.3], 3, look, brick);
        let t = wing(m, [-0.95, -0.62, 0.35, 0.12], floors, look, brick);
        wing(m, [-1.6, -0.7, -0.95, 0.0], floors - 4, look, brick);
        wing(m, [0.35, -0.7, 1.0, 0.0], floors - 4, look, brick);
        entrance(m, -0.3, 0.3, look, RED);
        cross(m, -0.3, t - 0.16, 0.135, 0.07);
        match look {
            0 => m.hip(-0.95, -0.62, 0.35, 0.12, t, 0.2, SLATE),
            1 => m.cuboid(v(-0.5, t, -0.45), v(-0.1, t + 0.16, -0.1), CREAM, TAR),
            _ => helipad(m, 0.05, -0.25, t),
        }
        // The ambulance bay, and the car park beside.
        m.block(v(1.15, 0.0, -0.85), v(1.92, 0.015, 0.95), LOT);
        for r in 0..4 {
            parked(m, 4, 1.26, -0.66 + 0.46 * r as f32, None);
        }
        m.block(v(0.58, 0.0, 0.28), v(1.02, 0.015, 0.68), LOT);
        m.block(v(0.60, 0.195, 0.30), v(1.00, 0.215, 0.62), RED);
        for x in [0.62f32, 0.98] {
            m.block(v(x - 0.012, 0.0, 0.59), v(x + 0.012, 0.195, 0.614), SLAB);
        }
        m.append(&motor::parked_ambulance(), 0.0, v(0.80, 0.015, 0.47));
        m.pad(-1.7, 0.36, -0.55, 0.9, 0.006, LAWN);
        tree(m, 2, -1.45, 0.62, 0.8);
        tree(m, 4, -0.9, 0.64, 0.8);
    } else {
        let t = wing(m, [-0.9, -0.5, 0.3, 0.0], 5, look, brick);
        wing(m, [-1.3, -0.75, -0.9, 0.3], 4, look, brick);
        wing(m, [0.3, -0.75, 0.7, 0.3], 4, look, brick);
        if look == 0 {
            m.hip(-0.9, -0.5, 0.3, 0.0, t, 0.17, SLATE);
        }
        entrance(m, -0.3, 0.0, look, RED);
        cross(m, -0.3, t - 0.14, 0.015, 0.055);
        m.pad(-0.85, 0.15, 0.25, 0.9, 0.006, LAWN);
        m.pad(-0.36, 0.1, -0.24, 0.98, 0.0075, PAVED);
        tree(m, 2, -0.65, 0.5, 0.75);
        tree(m, 4, 0.05, 0.52, 0.75);
        m.block(v(0.76, 0.0, -0.85), v(1.42, 0.015, 0.95), LOT);
        for r in 0..4 {
            parked(m, 3, 0.90, -0.66 + 0.46 * r as f32, None);
        }
    }
}

/// A round tank or basin: a rim, and what's in it.
fn basin(m: &mut Mesh, cx: f32, cz: f32, r: f32, h: f32, wet: Rgba) {
    m.cylinder(cx, cz, 0.0, h, r, 24, SLAB, SLAB);
    m.cylinder(cx, cz, h - 0.005, h + 0.002, r - 0.025, 24, wet, wet);
    // The walkway and the arm that sweeps it.
    m.block(v(cx - r, h + 0.012, cz - 0.01), v(cx + r, h + 0.02, cz + 0.01), IRON);
    m.cylinder(cx, cz, 0.0, h + 0.05, 0.02, 8, IRON, IRON);
}

fn waterworks(m: &mut Mesh, big: bool, look: u8) {
    let brick = BRICKS[0];
    let x0 = if big { -1.85 } else { -0.85 };
    let x1 = x0 + if big { 1.5 } else { 1.0 };
    // The pump hall, its tall arched windows on the street.
    let h = if big { 0.5 } else { 0.4 };
    let wall = [brick, CREAM, SLAB][look as usize];
    m.cuboid(v(x0, 0.0, -0.2), v(x1, h, 0.45), wall, TAR);
    m.cuboid(v(x0 - 0.015, h, -0.215), v(x1 + 0.015, h + 0.03, 0.465), if look == 0 { PALE } else { SLAB }, TAR);
    let n = if big { 8 } else { 5 };
    for k in 0..n {
        let x = x0 + (x1 - x0) * (k as f32 + 0.5) / n as f32;
        if k == n / 2 {
            door(m, x, 0.45, 0.1, 0.18, RAIL_GREEN);
        } else if look == 0 {
            arched_window(m, x, 0.11, 0.07, h - 0.07, 0.452);
        } else {
            m.block(v(x - 0.06, 0.07, 0.45), v(x + 0.06, h - 0.06, 0.456), if look == 1 { WINDOW } else { DEEP_GLASS });
        }
    }
    if look == 0 {
        m.hip(x0, -0.2, x1, 0.45, h + 0.03, 0.2, SLATE);
        let (cx, cz, top) = (x0 + 0.2, -0.4, if big { 1.5 } else { 1.2 });
        m.cylinder(cx, cz, 0.0, top, 0.07, 14, brick, PALE);
        m.smoke_at(v(cx, top, cz));
    } else {
        // A tank on legs in place of the chimney.
        let (cx, cz, r) = (x0 + 0.3, -0.5, if big { 0.24 } else { 0.18 });
        for a in 0..4 {
            let t = (a as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
            m.beam(v(cx + 0.8 * r * t.cos(), 0.0, cz + 0.8 * r * t.sin()), v(cx + 0.8 * r * t.cos(), 0.75, cz + 0.8 * r * t.sin()), 0.014, TIN);
        }
        m.cylinder(cx, cz, 0.75, 1.05, r, 20, with([0.66, 0.78, 0.82, 1.0], mat::PAINT), TIN);
        m.cone(cx, cz, 1.05, 1.17, r, 20, TIN);
    }
    m.pad(x0, 0.5, x1, 0.95, 0.006, LAWN);
    if big {
        for (i, x) in [-0.02f32, 0.66, 1.34].into_iter().enumerate() {
            basin(m, x + 0.15, -0.5, 0.31, 0.08, POOL);
            if i < 2 || look == 0 {
                basin(m, x + 0.15, 0.3, 0.31, 0.08, POOL);
            }
        }
        if look > 0 {
            // The filter house.
            m.cuboid(v(1.2, 0.0, 0.05), v(1.8, 0.28, 0.6), wall, TAR);
            m.windows(v(1.2, 0.04, 0.05), v(1.8, 0.28, 0.6), 1, 5, 4, WINDOW);
        }
    } else {
        basin(m, 0.58, -0.45, 0.3, 0.08, POOL);
        basin(m, 0.58, 0.35, 0.3, 0.08, POOL);
    }
}

fn sewage(m: &mut Mesh, big: bool, look: u8) {
    let wall = [BRICKS[1], CREAM, SLAB][look as usize];
    let x0 = if big { -1.9 } else { -0.9 };
    let t = wing(m, [x0, 0.1, x0 + 0.75, 0.6], 2, look, BRICKS[1]);
    if look == 0 {
        m.hip(x0, 0.1, x0 + 0.75, 0.6, t, 0.14, SLATE);
    }
    door(m, x0 + 0.37, 0.6, 0.1, 0.15, RAIL_GREEN);
    // The long aeration beds, and the round settling tanks.
    let beds = if big { 4 } else { 2 };
    for k in 0..beds {
        let x = x0 + 0.02 + 0.4 * k as f32;
        m.block(v(x, 0.0, -0.9), v(x + 0.34, 0.07, -0.05), SLAB);
        m.block(v(x + 0.025, 0.065, -0.875), v(x + 0.315, 0.073, -0.075), SLUDGE);
        m.block(v(x + 0.165, 0.073, -0.875), v(x + 0.175, 0.09, -0.075), TIN);
    }
    if big {
        for (x, z) in [(0.15f32, -0.48f32), (0.95, -0.48), (0.95, 0.38), (0.15, 0.38)] {
            basin(m, x, z, 0.36, 0.07, SLUDGE);
        }
        // Digesters, domed, at the far side.
        for z in [-0.55f32, 0.05, 0.6] {
            m.cylinder(1.62, z, 0.0, 0.34, 0.22, 20, wall, wall);
            m.cone(1.62, z, 0.34, 0.44, 0.22, 20, TIN);
        }
    } else {
        basin(m, 0.45, -0.45, 0.38, 0.07, SLUDGE);
        basin(m, 0.45, 0.42, 0.34, 0.07, SLUDGE);
    }
}

/// Medium (3×1) and large (4×2) passenger railway stations, backing onto the
/// track at `-d/2` and opening to the street at `+d/2`.
fn passenger_station(m: &mut Mesh, big: bool, look: u8) {
    let (w, d) = if big { (4.0f32, 2.0f32) } else { (3.0, 1.0) };
    let (hw, zb, zf) = (0.5 * w - 0.04, -0.5 * d + 0.02, 0.5 * d - 0.02);
    let brick = BRICKS[2];
    let roof = [SLATE, with([0.36, 0.40, 0.44, 1.0], mat::METAL), with([0.24, 0.28, 0.34, 1.0], mat::METAL)][look as usize];
    let steel = with([0.22, 0.26, 0.32, 1.0], mat::METAL);
    let canopy_c = [SLATE, TIN, steel][look as usize];
    let safe_yellow = with([0.92, 0.76, 0.18, 1.0], mat::ROADMARK);
    let sign = with([0.96, 0.88, 0.62, 1.0], mat::BACKLIT);

    // Paved station forecourt & full-length raised boarding platform along the track.
    m.block(v(-hw, 0.0, zb), v(hw, 0.014, zf), PAVED);
    let plat_d = if big { 0.42 } else { 0.24 };
    m.block(v(-hw, 0.0, zb), v(hw, 0.052, zb + plat_d), CONCRETE);
    if look >= 2 {
        m.block(v(-hw, 0.052, zb), v(hw, 0.056, zb + 0.04), safe_yellow);
    }

    // Platform benches facing the railway.
    let benches = if big { 6 } else { 4 };
    for k in 0..benches {
        let bx = -hw + 0.35 + (w - 0.78) * (k as f32 + 0.5) / benches as f32;
        let bz = zb + plat_d * 0.52;
        m.block(v(bx - 0.09, 0.052, bz - 0.025), v(bx + 0.09, 0.088, bz + 0.025), DARK_WOOD);
        if look >= 2 {
            m.block(v(bx - 0.09, 0.088, bz + 0.02), v(bx + 0.09, 0.165, bz + 0.03), DEEP_GLASS);
        }
    }

    if big {
        // Large Central Station (4×2): vaulted glass-and-iron train shed along the
        // track + monumental concourse headhouse facing the street.
        let shed_x = hw - 0.12;
        let (sz0, sz1) = (zb + 0.04, -0.04);
        let rib_n = 7usize;
        let shed_h = 0.44;
        // Arched train shed roof & iron ribs over the platforms.
        m.block(v(-shed_x, shed_h, sz0 + 0.04), v(shed_x, shed_h + 0.028, sz1 - 0.04), if look == 0 { SLATE } else { canopy_c });
        m.block(v(-shed_x + 0.14, shed_h + 0.028, sz0 + 0.16), v(shed_x - 0.14, shed_h + 0.072, sz1 - 0.16), DEEP_GLASS);
        for k in 0..rib_n {
            let rx = -shed_x + (2.0 * shed_x) * k as f32 / (rib_n - 1) as f32;
            m.block(v(rx - 0.016, 0.05, sz0 + 0.04), v(rx + 0.016, shed_h, sz0 + 0.08), steel);
            m.block(v(rx - 0.016, 0.05, sz1 - 0.08), v(rx + 0.016, shed_h, sz1 - 0.04), steel);
            m.beam(v(rx, shed_h, sz0 + 0.04), v(rx, shed_h + 0.076, (sz0 + sz1) * 0.5), 0.016, steel);
            m.beam(v(rx, shed_h + 0.076, (sz0 + sz1) * 0.5), v(rx, shed_h, sz1 - 0.04), 0.016, steel);
        }
        // Central grand concourse headhouse + flanking pavilions.
        let c_top = wing(m, [-0.88, -0.02, 0.88, 0.64], if look == 2 { 3 } else { 4 }, look, brick);
        let l_top = wing(m, [-1.72, 0.04, -0.88, 0.56], 2, look, brick);
        let r_top = wing(m, [0.88, 0.04, 1.72, 0.56], 2, look, brick);
        if look == 0 {
            m.hip(-0.92, -0.06, 0.92, 0.68, c_top, 0.20, roof);
            m.hip(-1.76, 0.0, -0.86, 0.60, l_top, 0.12, roof);
            m.hip(0.86, 0.0, 1.76, 0.60, r_top, 0.12, roof);
            // Clock tower rising above the central hall.
            m.cuboid(v(-0.18, c_top + 0.06, 0.14), v(0.18, c_top + 0.44, 0.50), brick, roof);
            m.block(v(-0.12, c_top + 0.24, 0.502), v(0.12, c_top + 0.38, 0.514), sign);
            m.block(v(-0.12, c_top + 0.24, 0.126), v(0.12, c_top + 0.38, 0.138), sign);
            m.hip(-0.22, 0.10, 0.22, 0.54, c_top + 0.44, 0.18, roof);
        } else if look == 1 {
            // Art Deco stepped central crown with illuminated clock fascia.
            m.cuboid(v(-0.56, c_top, 0.08), v(0.56, c_top + 0.18, 0.56), CREAM, TAR);
            m.block(v(-0.42, c_top + 0.05, 0.562), v(0.42, c_top + 0.14, 0.574), sign);
        } else {
            // Modern cantilevered glass-and-steel entrance roof & illuminated fascia.
            m.block(v(-1.12, c_top + 0.01, -0.08), v(1.12, c_top + 0.06, 0.80), steel);
            m.block(v(-0.55, c_top - 0.04, 0.648), v(0.55, c_top + 0.02, 0.664), sign);
        }
        // Grand street entrance portico + wide steps + drop-off taxis/cars.
        entrance(m, 0.0, 0.64, look, RAIL_GREEN);
        m.block(v(-0.46, 0.014, 0.64), v(0.46, 0.052, 0.78), STONE);
        m.block(v(-0.52, 0.22, 0.64), v(0.52, 0.25, 0.84), canopy_c);
        parked(m, 4, -1.25, 0.78, None);
        parked(m, 4, 1.25, 0.78, None);
    } else {
        // Medium Passenger Station (3×1): full-length covered platform + central
        // brick/limestone/glazed waiting hall + clock cupola + street drop-off.
        let posts = 7usize;
        for k in 0..posts {
            let x = -hw + 0.12 + (w - 0.32) * k as f32 / (posts - 1) as f32;
            m.block(v(x - 0.01, 0.05, zb + 0.05), v(x + 0.01, 0.25, zb + 0.07), steel);
        }
        m.block(v(-hw + 0.04, 0.25, zb + 0.02), v(hw - 0.04, 0.275, zb + 0.26), canopy_c);
        if look >= 2 {
            m.block(v(-hw + 0.18, 0.275, zb + 0.08), v(hw - 0.18, 0.285, zb + 0.20), DEEP_GLASS);
        }
        // Central station hall + side waiting wings.
        let c_top = wing(m, [-0.56, zb + 0.24, 0.56, zf - 0.14], 2, look, brick);
        let l_top = wing(m, [-1.24, zb + 0.26, -0.56, zf - 0.18], 1, look, brick);
        let r_top = wing(m, [0.56, zb + 0.26, 1.24, zf - 0.18], 1, look, brick);
        if look == 0 {
            m.hip(-0.60, zb + 0.20, 0.60, zf - 0.10, c_top, 0.14, roof);
            m.hip(-1.28, zb + 0.22, -0.54, zf - 0.14, l_top, 0.09, roof);
            m.hip(0.54, zb + 0.22, 1.28, zf - 0.14, r_top, 0.09, roof);
            // Clock cupola.
            m.cuboid(v(-0.10, c_top + 0.05, -0.02), v(0.10, c_top + 0.26, 0.18), brick, roof);
            m.block(v(-0.07, c_top + 0.14, 0.182), v(0.07, c_top + 0.22, 0.192), sign);
            m.hip(-0.13, -0.05, 0.13, 0.21, c_top + 0.26, 0.10, roof);
        } else if look == 2 {
            m.block(v(-0.62, c_top + 0.01, zb + 0.20), v(0.62, c_top + 0.045, zf - 0.04), steel);
            m.block(v(-0.34, c_top - 0.03, zf - 0.138), v(0.34, c_top + 0.01, zf - 0.125), sign);
        }
        door(m, 0.0, zf - 0.14, 0.14, 0.17, if look == 2 { steel } else { RAIL_GREEN });
        m.block(v(-0.24, 0.19, zf - 0.14), v(0.24, 0.215, zf - 0.02), canopy_c);
        m.block(v(-0.20, 0.014, zf - 0.14), v(0.20, 0.045, zf - 0.03), STONE);
    }
}

/// Along the railway behind it (the back, at -d/2): freight sheds with a
/// loading dock to the track, goods yard crane (large), and trucks to the street.
fn freight_depot(m: &mut Mesh, big: bool, look: u8) {
    let (w, d) = if big { (5.0f32, 2.0f32) } else { (3.0, 1.0) };
    let (hw, zb, zf) = (0.5 * w - 0.06, -0.5 * d + 0.02, 0.5 * d);
    m.block(v(-hw, 0.0, zb), v(hw, 0.015, zf - 0.02), YARD);
    let brick = BRICKS[3];
    let wall = [brick, CREAM, with([0.50, 0.58, 0.64, 1.0], mat::METAL)][look as usize];
    // The platform, its canopy on posts.
    m.block(v(-hw, 0.0, zb), v(hw, 0.05, zb + 0.16), CONCRETE);
    let shed = |m: &mut Mesh, x0: f32, x1: f32, z0: f32, z1: f32, h: f32| {
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, TAR);
        if look == 2 {
            m.block(v(x0 - 0.01, h, z0 - 0.01), v(x1 + 0.01, h + 0.025, z1 + 0.01), TIN);
        } else {
            m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.13, false, if look == 0 { SLATE } else { TIN }, wall);
        }
        let n = ((x1 - x0) / 0.24).round() as usize;
        for k in 0..n {
            let x = x0 + (x1 - x0) * (k as f32 + 0.5) / n as f32;
            for (z, o) in [(z1, 0.008f32), (z0 - 0.008, 0.008)] {
                m.block(v(x - 0.07, 0.05, z), v(x + 0.07, 0.2, z + o), if look == 2 { WHITE } else { RAIL_GREEN });
            }
        }
        m.block(v(x0, 0.21, z0 - 0.17), v(x1, 0.225, z0), if look == 0 { DARK_WOOD } else { TIN });
        for k in 0..=n / 2 {
            let x = x0 + 0.02 + (x1 - x0 - 0.04) * k as f32 / (n / 2) as f32;
            m.block(v(x - 0.008, 0.05, z0 - 0.16), v(x + 0.008, 0.21, z0 - 0.144), IRON);
        }
    };
    let truck = |m: &mut Mesh, x: f32, z: f32, k: usize| {
        let paint = LOT_CAR_PAINT[(k * 5 + 1) % LOT_CAR_PAINT.len()];
        m.append(&motor::parked_truck(look, paint), 0.0, v(x, 0.015, z));
    };
    if big {
        shed(m, -2.35, 0.1, zb + 0.18, zb + 0.72, 0.32);
        // The offices on the street.
        let t = wing(m, [-2.3, 0.2, -1.3, 0.72], 4, look, brick);
        if look == 0 {
            m.hip(-2.3, 0.2, -1.3, 0.72, t, 0.18, SLATE);
        }
        entrance(m, -1.8, 0.72, look, RAIL_GREEN);
        m.block(v(-1.2, 0.0, -0.2), v(hw, 0.0155, 0.9), LOT);
        for k in 0..5 {
            truck(m, -1.00 + 0.33 * k as f32, 0.06, k);
        }
        // The yard crane, over its stacks: crates, then steel boxes.
        let c0 = 0.55f32;
        for k in 0..6 {
            for (r, z) in [-0.62f32, -0.42, -0.22].into_iter().enumerate() {
                let x = c0 + 0.12 + 0.28 * k as f32;
                let n = 1 + (k * 3 + r * 2) % 3;
                for j in 0..n {
                    let (y, col) = (0.008 + 0.085 * j as f32, if look < 2 { WOOD } else { LOT_CAR_PAINT[(k * 5 + r * 3 + j * 7) % LOT_CAR_PAINT.len()] });
                    m.block(v(x - 0.12, y, z - 0.045), v(x + 0.12, y + 0.08, z + 0.045), col);
                }
            }
        }
        let gold = with([0.86, 0.66, 0.16, 1.0], mat::PAINT);
        for x in [1.1f32, 1.7] {
            for z in [-0.82f32, 0.0] {
                m.beam(v(x, 0.0, z), v(x, 0.62, z), 0.02, gold);
            }
            m.beam(v(x, 0.62, -0.95), v(x, 0.62, 0.12), 0.025, gold);
        }
        m.beam(v(1.1, 0.62, 0.0), v(1.7, 0.62, 0.0), 0.02, gold);
        m.beam(v(1.1, 0.62, -0.82), v(1.7, 0.62, -0.82), 0.02, gold);
        m.block(v(1.3, 0.5, -0.5), v(1.5, 0.6, -0.34), IRON);
        parked(m, 6, 0.78, 0.65, None);
    } else {
        shed(m, -1.4, 0.35, zb + 0.18, zb + 0.50, 0.28);
        let t = wing(m, [0.45, zb + 0.18, 1.1, zb + 0.6], 2, look, brick);
        if look == 0 {
            m.hip(0.45, zb + 0.18, 1.1, zb + 0.6, t, 0.14, SLATE);
        }
        door(m, 0.77, zb + 0.6, 0.1, 0.15, RAIL_GREEN);
        for k in 0..4 {
            truck(m, -1.12 + 0.38 * k as f32, 0.26, k);
        }
    }
}

/// The middle (size 1) or large (2) building of `KINDS[kind]`, in a look.
pub(super) fn big(m: &mut Mesh, kind: u8, size: u8, look: u8) {
    let from = m.positions.len();
    let k = KINDS[kind as usize % KINDS.len()];
    let (w, d) = k.footprint(size);
    let large = size >= 2;
    if !matches!(k, Service::Depot | Service::FreightDepot) {
        let (hw, hd) = (0.5 * w - 0.02, 0.5 * d - 0.02);
        let ground = if matches!(k, Service::Waterworks | Service::SewageWorks | Service::School | Service::Hospital) { LAWN } else { PAVED };
        m.block(v(-hw, 0.0, -hd), v(hw, 0.004, hd), ground);
    }
    match k {
        Service::Police => police(m, large, look),
        Service::Fire => fire(m, large, look),
        Service::School => school(m, large, look),
        Service::Hospital => hospital(m, large, look),
        Service::Waterworks => waterworks(m, large, look),
        Service::SewageWorks => sewage(m, large, look),
        Service::Depot => passenger_station(m, large, look),
        _ => freight_depot(m, large, look),
    }
    fit(m, from, w, d);
}
