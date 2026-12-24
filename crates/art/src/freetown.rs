//! Drawing the free world's plots and the buildings on them: zoned plots
//! staked out on their outlines in their zone's colour, buildings on their
//! plots facing the road (their walls carried down to the ground where it
//! falls away: see `stand`), and,
//! while zoning, every plot's outline. New buildings go up behind
//! scaffolding (`crate::site`).

use std::collections::HashMap;

use crate::freeworld::ground_y;
use crate::mesh::{darken, mat, mix, rot_y, with, Mesh, Rgba};
use crate::models::{BUILDING_VARIANTS, WIDE_VARIANTS, WORKS_VARIANTS};
use crate::scene::Instance;
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use era_world::plots::{centroid, BKind, Plot, Zone};

pub fn zone_colour(z: Zone) -> Rgba {
    match z {
        Zone::Res => [0.30, 0.72, 0.32, 1.0],
        Zone::Com => [0.30, 0.52, 0.90, 1.0],
        Zone::Ind => [0.92, 0.72, 0.22, 1.0],
        Zone::Farm => [0.70, 0.52, 0.28, 1.0],
    }
}

const PAVE_STONE: Rgba = with([0.56, 0.53, 0.48, 1.0], mat::PAVING);
const PAVE_CONC: Rgba = with([0.58, 0.57, 0.54, 1.0], mat::CONCRETE);
const PAVE_SETTS: Rgba = with([0.46, 0.44, 0.41, 1.0], mat::SETTS);
const PAVE_GRAVEL: Rgba = with([0.49, 0.46, 0.41, 1.0], mat::BALLAST);
const PAVE_ASPHALT: Rgba = with([0.30, 0.30, 0.32, 1.0], mat::ASPHALT);
const PAVE_PATH: Rgba = with([0.52, 0.48, 0.42, 1.0], mat::DIRT);

/// A building's points this close to its base (its walls' feet, doorsteps,
/// paths) follow the ground down where it falls away under it.
pub const HUG: f32 = 0.03;
/// Lawns, lots and yards lie on the ground whole, with what stands on them.
pub const LAY: f32 = 1000.0;
/// Car parks are draped over the ground, every point of them at the
/// ground's height under it (the shader has the heights), so a hump or a
/// hollow never buries the asphalt or its cars.
pub const DRAPE: f32 = 2000.0;

/// The ground under an outline, fitted with a plane in drawn heights: its
/// rise along x and along z, and its height at `o`.
fn ground_plane(g: &Game, foot: &[P], o: P) -> (f32, f32, f32) {
    let n = foot.len();
    let mut pts = vec![centroid(foot)];
    for k in 0..n {
        let (a, b) = (foot[k], foot[(k + 1) % n]);
        pts.push(lerp(a, centroid(foot), 0.04));
        pts.push(lerp(lerp(a, b, 0.5), centroid(foot), 0.04));
    }
    let hs: Vec<(f32, f32, f32)> = pts.iter().map(|q| (q[0] - o[0], q[1] - o[1], ground_y(&g.map, q[0], q[1]))).collect();
    let m = hs.len() as f32;
    let (mx, mz, mh) = hs.iter().fold((0.0, 0.0, 0.0), |a, h| (a.0 + h.0 / m, a.1 + h.1 / m, a.2 + h.2 / m));
    let (mut sxx, mut sxz, mut szz, mut sxh, mut szh) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for &(x, z, h) in &hs {
        let (x, z, h) = (x - mx, z - mz, h - mh);
        (sxx, sxz, szz, sxh, szh) = (sxx + x * x, sxz + x * z, szz + z * z, sxh + x * h, szh + z * h);
    }
    let det = sxx * szz - sxz * sxz;
    let (gx, gz) = if det.abs() > 1e-6 { ((sxh * szz - szh * sxz) / det, (szh * sxx - sxh * sxz) / det) } else { (0.0, 0.0) };
    (gx, gz, mh - gx * mx - gz * mz)
}

/// Cached structural wall box [x0, x1, z0, z1] and front doors [(cx, z, w)] for a model.
#[derive(Clone)]
struct ModelFront {
    wall: Option<[f32; 4]>,
    doors: Vec<(f32, f32, f32)>,
}

fn model_front(m: Model) -> ModelFront {
    use std::sync::{LazyLock, Mutex};
    static CACHE: LazyLock<Mutex<HashMap<Model, ModelFront>>> = LazyLock::new(Default::default);
    if let Some(f) = CACHE.lock().unwrap().get(&m) {
        return f.clone();
    }
    let mesh = m.build();
    let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    let mut any = false;
    for (p, &c) in mesh.positions.iter().zip(&mesh.colors) {
        let code = crate::mesh::code_of(c);
        if p[1] > 0.05 && !matches!(code, mat::BARK | mat::LEAVES | mat::FOLIAGE) {
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[2]), b[3].max(p[2])];
            any = true;
        }
    }
    let mut doors: Vec<(f32, f32, f32)> = mesh
        .doors
        .iter()
        .filter(|d| d.along_x && d.plane > -0.15)
        .map(|d| (0.5 * (d.u[0] + d.u[1]), d.plane, d.u[1] - d.u[0]))
        .collect();
    doors.sort_by(|a, c| a.0.total_cmp(&c.0));
    let front = ModelFront { wall: any.then_some(b), doors };
    CACHE.lock().unwrap().insert(m, front.clone());
    front
}

/// Stand a building on the ground under its outline: its floor stays near or
/// slightly above the uphill ground across its structural walls (so doors and
/// windows are never buried), while its foundation walls extend down into the
/// actual heightmap on downhill slopes.
pub fn stand(inst: &mut Instance, g: &Game, foot: &[P]) {
    let o = [inst.pos[0], inst.pos[2]];
    let (gx, gz, h_plane) = ground_plane(g, foot, o);
    let mut h_min = f32::MAX;
    let mut h_max = f32::MIN;
    let mut h_sum = 0.0f32;
    let mut n = 0usize;
    let mut h_front_max = f32::MIN;
    let mut h_front_mid = h_plane;

    let wall = if matches!(inst.model, Model::Port(_) | Model::Lighthouse | Model::Park(..)) {
        None
    } else {
        model_front(inst.model).wall
    };
    if let Some([x0, x1, z0, z1]) = wall {
        let (sx, sz) = (inst.scale[0].max(0.05), inst.scale[2].max(0.05));
        for ix in 0..4 {
            let lx = (x0 + (x1 - x0) * ix as f32 / 3.0) * sx;
            for iz in 0..4 {
                let lz = (z0 + (z1 - z0) * iz as f32 / 3.0) * sz;
                let w = rot_y([lx, 0.0, lz], inst.yaw);
                let h = ground_y(&g.map, o[0] + w[0], o[1] + w[2]);
                h_min = h_min.min(h);
                h_max = h_max.max(h);
                h_sum += h;
                n += 1;
                if iz == 3 {
                    h_front_max = h_front_max.max(h);
                }
            }
        }
        let fm = rot_y([0.5 * (x0 + x1) * sx, 0.0, z1 * sz], inst.yaw);
        h_front_mid = ground_y(&g.map, o[0] + fm[0], o[1] + fm[2]);
    } else if !foot.is_empty() {
        for &q in foot {
            let h = ground_y(&g.map, q[0], q[1]);
            h_min = h_min.min(h);
            h_max = h_max.max(h);
            h_sum += h;
            n += 1;
        }
        let fm = if foot.len() >= 2 { lerp(foot[0], foot[1], 0.5) } else { o };
        h_front_mid = ground_y(&g.map, fm[0], fm[1]);
        h_front_max = h_front_mid;
    }

    let base_y = if n == 0 {
        h_plane
    } else {
        let h_avg = h_sum / n as f32;
        let relief = h_max - h_min;
        if relief < 0.015 {
            h_avg
        } else {
            let sink = (relief * 0.12).min(0.012);
            let max_step = if matches!(inst.model, Model::FireStation(_)) { 0.07 } else { 0.14 };
            (h_max - sink).min(h_front_mid + max_step).max(h_front_max - 0.006)
        }
    };
    inst.pos[1] = base_y;
    inst.ground = [gx, gz, base_y, HUG];
}

/// Stand a service's model: a graded landmark flat on its pad (the
/// ground at its front is drawn stepped, under its retaining wall: see
/// `Game::grade_look`), anything else on the ground under `foot`.
fn stand_service(inst: &mut Instance, g: &Game, s: &era_world::services::Site, foot: &[P]) {
    if era_world::civic::graded(s.kind) {
        let c = s.centre();
        let h = ground_y(&g.map, c[0], c[1]);
        inst.pos[1] = h;
        inst.ground = [0.0, 0.0, h, HUG];
    } else {
        stand(inst, g, foot);
    }
}

/// Lay a lawn, lot or yard (and what stands on it) on the ground under
/// its outline.
pub fn lay(inst: &mut Instance, g: &Game, foot: &[P]) {
    let o = [inst.pos[0], inst.pos[2]];
    let (gx, gz, h0) = ground_plane(g, foot, o);
    inst.pos[1] = h0;
    inst.ground = [gx, gz, h0, LAY];
}

/// Drape a car park over the ground under it (see `DRAPE`).
pub fn drape(inst: &mut Instance, g: &Game) {
    let h = ground_y(&g.map, inst.pos[0], inst.pos[2]);
    inst.pos[1] = h;
    inst.ground = [0.0, 0.0, h, DRAPE];
}

/// Lay grounds draped over the terrain heightmap.
fn lay_grounds(inst: &mut Instance, g: &Game, _foot: &[P]) {
    drape(inst, g);
}

/// The outline of square k of n across a service's site.
fn square_of(s: &era_world::services::Site, k: usize, n: usize) -> [P; 4] {
    let [f0, f1, b1, b0] = s.corners;
    let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
    [lerp(f0, f1, t0), lerp(f0, f1, t1), lerp(b0, b1, t1), lerp(b0, b1, t0)]
}

/// Measure a plot's actual building footprint `(width, depth)` in quarter-units
/// directly from `Plot::foot` (supports 1x1, 2x1 merged, deep lots, and future
/// multi-plot / whole-block footprints up to 8x6+).
pub(crate) fn footprint_quarters(p: &Plot, b: &era_world::plots::Building) -> (u8, u8) {
    let right = [p.face[1], -p.face[0]];
    let (mut u0, mut u1) = (f32::MAX, f32::MIN);
    let (mut v0, mut v1) = (f32::MAX, f32::MIN);
    for &q in &p.foot {
        let d = sub(q, p.centre);
        let u = dot(d, right);
        let v = dot(d, p.face);
        u0 = u0.min(u);
        u1 = u1.max(u);
        v0 = v0.min(v);
        v1 = v1.max(v);
    }
    let front_len = dist(p.foot[0], p.foot[1]);
    let back_len = dist(p.foot[2], p.foot[3]);
    let w = (u1 - u0).min(front_len.min(back_len)).max(0.75);
    let mut d = (v1 - v0).max(0.75);
    if b.roomy_now() && d < 1.25 {
        d = ROOMY_DEPTH;
    }
    let w_q = (w * 4.0).round().clamp(3.0, 36.0) as u8;
    let d_q = (d * 4.0).round().clamp(3.0, 28.0) as u8;
    (w_q, d_q)
}

/// Stable 6-bit procedural seed (`0..=63`) for combinatorial building variety.
/// Postwar tract streets keep a coherent plan while varying paint, roof & mirror.
fn plot_seed(p: &Plot, b: &era_world::plots::Building) -> u8 {
    let ph = (p.centre[0].to_bits() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (p.centre[1].to_bits() as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    let pos_mix = ((ph >> 32) ^ (ph >> 17)) as u8;
    if b.style >= 2 && b.variant < 6 && b.kind == BKind::Detached {
        let plan = b.variant % 5;
        let rest = (pos_mix % 12) * 5;
        (plan + rest) % 64
    } else {
        b.variant.wrapping_mul(13).wrapping_add(pos_mix) % 64
    }
}

/// Whether `m` needs legacy Z-stretching for a `roomy` home on a deep plot
/// (new footprint-fitted `Proc` / `Skyscraper` meshes already build to `d_q`).
#[inline]
pub(crate) fn stretch_roomy(m: Model) -> bool {
    !matches!(m, Model::Proc(_) | Model::Skyscraper(_))
}

/// The model for a plot's building.
pub fn model(p: &Plot, year: i32) -> Option<Model> {
    use crate::models::{ProcClass, ProcSpec, SkySpec};

    let b = p.building?;
    if b.ruin {
        return Some(Model::Ruin(match b.kind {
            BKind::Tenement => 1,
            BKind::Mill | BKind::Factory => 2,
            _ => 0,
        }));
    }
    let v = b.variant % BUILDING_VARIANTS;
    // The handcrafted models come in three sizes, a storey or so apart: a
    // house's goes by its level, any other building's by its floors. One
    // with more floors than they run to is drawn by the generators.
    let houselike = b.kind.wealthy() || b.kind == BKind::Farmstead;
    let size = if houselike { b.level } else { (b.floors + 1).saturating_sub(b.kind.storeys(1) + (b.wide > 1) as u8) };
    let l = size.clamp(1, 3);
    let tall = !houselike && size > 3;
    let k3 = b.variant % crate::models::LATER_VARIANTS;
    let long = b.wide > 1;
    let (w_q, d_q) = footprint_quarters(p, &b);
    let seed = plot_seed(p, &b);
    let corner = if p.corner > 0 { 1 } else if p.corner < 0 { 2 } else { 0 };

    // 1. Towers & Offices: always true-scale modular era skyscrapers fitted to footprint!
    if matches!(b.kind, BKind::Tower | BKind::Office) {
        return Some(Model::Skyscraper(SkySpec {
            style: b.style.min(5),
            w_q,
            d_q,
            floors: b.floors,
            residential: b.kind == BKind::Tower,
            seed,
        }));
    }

    // 2. Preserve special setting/corner/trade handcrafted buildings (hilltop
    //    mansions, waterside cabins, mill houses, corner stores, Victorians,
    //    diners, drive-ins) on 1-wide lots, including deep roomy plots!
    if !long && w_q < 6 && !tall && let Some(m) = homes_model(p, &b, l) {
        return Some(m);
    }

    // 4. Farms stay classic era farmsteads.
    if b.kind == BKind::Farmstead {
        return Some(Model::Farmstead(crate::scene::farm_era(year), b.variant % 4));
    }

    // 5. Larger/merged/deep footprints (or ~70% of standard 1x1 lots) use our
    //    combinatorial footprint-fitted procedural generator (`Model::Proc`),
    //    blended with the classic handcrafted models on standard 1x1 / 2x1 lots
    //    for 5x+ silhouette & streetscape variety!
    // (The postwar single-storey stores stand for no more than three.)
    let strip_store = b.kind == BKind::Store && (2..=3).contains(&b.style);
    let use_proc = w_q > 8
        || (strip_store && b.floors > 3)
        || d_q >= 6
        || tall
        || (long && b.variant % 4 != 0)
        || (!long && (seed % 10) >= 3);

    if use_proc {
        let class = match b.kind {
            BKind::Cottage | BKind::Detached => ProcClass::Home,
            BKind::Rowhouse | BKind::Townhouse => ProcClass::Row,
            BKind::Tenement | BKind::Apartment | BKind::Garden => ProcClass::Apt,
            BKind::Shop | BKind::Store => ProcClass::Shop,
            BKind::Mill | BKind::Factory => ProcClass::Industrial,
            BKind::Tower | BKind::Office | BKind::Farmstead => unreachable!(),
        };
        // Some small postwar shops are single-storey strips.
        let strip = class == ProcClass::Shop && b.style >= 2 && !long && l == 1 && seed % 3 == 0;
        let floors = if strip { 1 } else { b.floors };
        let clear_drive = class == ProcClass::Home && year >= era_world::era::SHIFT_YEAR && p.keeps_yard();
        return Some(Model::Proc(ProcSpec {
            class,
            style: b.style.min(5),
            w_q,
            d_q,
            floors,
            seed,
            corner,
            clear_drive,
        }));
    }

    // 6. Classic handcrafted models blended into the remaining ~30% of 1x1 / 2x1 lots.
    if b.style >= 2 && !long && matches!(b.kind, BKind::Detached | BKind::Apartment | BKind::Store | BKind::Factory) {
        let st = (b.style - 2).min(crate::models::LATER_STYLES - 1);
        return Some(match b.kind {
            BKind::Detached => Model::House(st, k3, l),
            // (The seventies' slab runs to 5, 7 and 9 floors.)
            BKind::Apartment if st == 1 => Model::Block(st, k3, match b.floors { 0..=5 => 1, 6 | 7 => 2, _ => 3 }),
            BKind::Apartment => Model::Block(st, k3, l),
            BKind::Store => Model::Retail(st, k3, l),
            _ => Model::Works(st, k3, l),
        });
    }
    match b.kind {
        BKind::Apartment => return Some(Model::Apartment(v, l)),
        BKind::Townhouse => return Some(Model::Townhouse(b.style.saturating_sub(1).min(crate::models::TOWNHOUSE_STYLES - 1), k3, l)),
        BKind::Garden => return Some(Model::Block(if b.style >= 4 { 2 } else { 0 }, k3, l)),
        BKind::Cottage if b.suburb => return Some(Model::Suburban(v, l)),
        _ => {}
    }
    if long {
        let k = match b.kind {
            BKind::Shop => 0,
            BKind::Store => 1,
            BKind::Mill => 2,
            BKind::Factory => 3,
            BKind::Rowhouse | BKind::Tenement => 4,
            BKind::Cottage => 6,
            _ => 7,
        };
        return Some(Model::Wide(k, b.variant % WIDE_VARIANTS, l));
    }
    Some(match b.kind {
        BKind::Cottage => Model::Cottage(v, l),
        BKind::Detached => Model::Detached(v, l),
        BKind::Rowhouse => Model::Rowhouse(v, l),
        BKind::Tenement => Model::Tenement(v, l),
        BKind::Shop => Model::Shop(v, l),
        BKind::Store => Model::Store(v, l),
        BKind::Mill => Model::Mill(b.variant % WORKS_VARIANTS, l),
        BKind::Factory => Model::Factory(b.variant % WORKS_VARIANTS, l),
        BKind::Farmstead | BKind::Apartment | BKind::Townhouse | BKind::Garden | BKind::Tower | BKind::Office => return None,
    })
}

/// One-plot homes and shops drawn by their setting, corner, era or trade
/// (`models::homes`), if any applies.
fn homes_model(p: &Plot, b: &era_world::plots::Building, l: u8) -> Option<Model> {
    use era_world::looks::*;
    let hv = b.variant % crate::models::HOME_LOOKS;
    let single = matches!(b.kind, BKind::Cottage | BKind::Detached) && !b.suburb;
    match (b.kind, b.setting) {
        _ if single && b.setting == WATERSIDE => return Some(Model::Cabin(match b.style { 0 | 1 => 0, 2 | 3 => 1, _ => 2 }, hv, l)),
        // Queen Anne for the rail era's, Colonial Revival between the wars
        // (detached houses are all motor-age: saves from before style 1
        // have them at 0), modern after.
        _ if single && b.setting == HILLTOP => return Some(Model::Mansion(if b.style >= 2 { 2 } else if b.kind == BKind::Detached || b.style == 1 { 1 } else { 0 }, hv, l)),
        (BKind::Cottage, MILL_TOWN) if !b.suburb => return Some(Model::MillHouse(0, b.variant % 2, l)),
        (BKind::Rowhouse, MILL_TOWN) => return Some(Model::MillHouse(1, b.variant % 2, l)),
        _ => {}
    }
    match b.kind {
        // Corner stores, flats over them, before the war.
        BKind::Shop | BKind::Store if b.style <= 1 && p.corner != 0 => Some(Model::Corner(b.style.min(1), hv, l, p.corner > 0)),
        // Painted bay-fronted rows for three in eight rail-era terraces.
        BKind::Rowhouse if b.style == 0 && b.variant % 8 >= 5 => Some(Model::Victorian(b.variant % BUILDING_VARIANTS, l)),
        // Between the wars most new houses are bungalows (the detached
        // house's later looks).
        BKind::Detached if b.style <= 1 && b.variant % 8 >= 2 => Some(Model::Detached(4 + b.variant % 4, l)),
        // Postwar to the seventies: garden apartments round a court.
        BKind::Garden if b.style == 3 => Some(Model::GardenApt(b.variant % crate::models::LATER_VARIANTS, l)),
        // 2000s: gabled townhomes over garages, beside the flat-roofed ones.
        BKind::Townhouse if b.style >= 5 && b.variant % 3 != 2 => Some(Model::Townhouse(5, b.variant % crate::models::LATER_VARIANTS, l)),
        // The postwar strip's diner and drive-in.
        BKind::Store if b.style == 2 && b.floors < 4 => match crate::shops::trade(plot_id(p), 2) {
            "Diner" => Some(Model::Diner(hv)),
            "Drive-in" => Some(Model::DriveIn(hv)),
            _ => None,
        },
        _ => None,
    }
}

/// Steps of the ground reach that carry a building's wear look to the
/// surface shader (its reach proper is `HUG`, well under one step).
pub const WEAR_STEP: f32 = 10.0;
/// Land this cheap looks poor; this dear, well kept and full, spruced up.
pub const POOR_LAND: f32 = 0.33;
pub const RICH_LAND: f32 = 0.78;

/// How worn or spruced up a plot's building looks: 0 as built, 1 shabby
/// (getting worn, or on poor land), 2 run down, 3 empty and boarded up,
/// 4 spruced up (fresh paint, and new porches or shopfronts: `add_ons`).
pub fn wear_look(p: &Plot) -> u8 {
    let Some(b) = p.building else { return 0 };
    if b.ruin || b.fire > 0 || b.kind == BKind::Farmstead {
        return 0;
    }
    if b.abandoned {
        return 3;
    }
    let poor = p.st.land_value < POOR_LAND && matches!(b.zone(), Zone::Res | Zone::Com);
    if b.condition < 0.35 {
        2
    } else if b.condition < 0.6 || poor {
        1
    } else if b.condition >= 0.85 && p.st.land_value >= RICH_LAND && b.occupancy() >= 0.7 {
        4
    } else {
        0
    }
}

/// Where a model's front doors have room for a new porch: (x, z of the
/// wall) for each (measured once).
fn porch_spots(m: Model) -> Vec<[f32; 2]> {
    use std::sync::{LazyLock, Mutex};
    static SPOTS: LazyLock<Mutex<HashMap<Model, Vec<[f32; 2]>>>> = LazyLock::new(Default::default);
    if let Some(v) = SPOTS.lock().unwrap().get(&m) {
        return v.clone();
    }
    let mesh = m.build();
    let spots: Vec<[f32; 2]> = mesh
        .doors
        .iter()
        .filter(|d| d.along_x && d.plane > 0.0 && d.plane < 0.36 && d.u[1] - d.u[0] < 0.1)
        .map(|d| [0.5 * (d.u[0] + d.u[1]), d.plane])
        .filter(|&[x, z]| {
            !mesh.positions.iter().any(|q| (q[0] - x).abs() < 0.1 && q[2] > z + 0.02 && q[2] < z + 0.11 && q[1] > 0.03 && q[1] < 0.2)
        })
        .collect();
    SPOTS.lock().unwrap().insert(m, spots.clone());
    spots
}

/// Where a shop model's ground-floor front has room for an awning: (z of
/// the wall, x from, x to), measured once.
fn awning_spot(m: Model) -> Option<[f32; 3]> {
    use std::sync::{LazyLock, Mutex};
    static SPOTS: LazyLock<Mutex<HashMap<Model, Option<[f32; 3]>>>> = LazyLock::new(Default::default);
    if let Some(v) = SPOTS.lock().unwrap().get(&m) {
        return *v;
    }
    let mesh = m.build();
    let low = |q: &&[f32; 3]| q[1] > 0.02 && q[1] < 0.1 && q[0].abs() < 0.3;
    let zf = mesh.positions.iter().filter(low).map(|q| q[2]).fold(f32::MIN, f32::max);
    let spot = (zf > 0.0 && zf < 0.4).then(|| {
        let on: Vec<f32> = mesh.positions.iter().filter(|q| (q[2] - zf).abs() < 0.004 && q[1] < 0.1).map(|q| q[0]).collect();
        let (x0, x1) = (on.iter().copied().fold(0.0f32, f32::min).max(-0.46), on.iter().copied().fold(0.0f32, f32::max).min(0.46));
        let clear = !mesh.positions.iter().any(|q| q[2] > zf + 0.01 && q[2] < zf + 0.09 && q[1] > 0.06 && q[1] < 0.15 && q[0] > x0 && q[0] < x1);
        (clear && x1 - x0 > 0.3).then_some([zf, x0, x1])
    });
    let spot = spot.flatten();
    SPOTS.lock().unwrap().insert(m, spot);
    spot
}

/// Where a cabin by the water keeps its boat: the nearest shore behind
/// or beside it, the boathouse's doors toward the water.
fn boathouse_at(g: &Game, p: &Plot) -> Option<([f32; 3], f32)> {
    let ground = &g.map.ground;
    let mut best: Option<(f32, P)> = None;
    for i in 0..24 {
        let a = i as f32 / 24.0 * std::f32::consts::TAU;
        let d = [a.cos(), a.sin()];
        if dot(d, p.face) > 0.3 {
            continue; // not out over the street
        }
        for s in 0..18 {
            let r = 0.55 + 0.1 * s as f32;
            let q = add(p.centre, mul(d, r));
            if !ground.inside(q) {
                break;
            }
            if era_world::water::wet(ground, q) {
                if best.is_none_or(|(br, _)| r < br) {
                    best = Some((r, d));
                }
                break;
            }
        }
    }
    let (r, d) = best?;
    let at = add(p.centre, mul(d, r - 0.04));
    if g.net.over_way(at, 0.0) || g.plots.iter().any(|q| !std::ptr::eq(q, p) && era_world::plots::inside(&q.poly, at)) {
        return None;
    }
    Some(([at[0], crate::terrain::WATER_Y + 0.03, at[1]], d[0].atan2(d[1])))
}

/// What a building has besides itself: a cabin's boathouse; a garage or
/// car park behind a home on a deep plot in the motor age; once its
/// street is spruced up, a new porch at each free front door of a house
/// and a new awning and planters on a shopfront.
pub(crate) fn add_ons(g: &Game, k: usize, p: &Plot, m: Model, look: u8, base: &Instance, out: &mut Vec<Instance>) {
    let b = p.building.unwrap();
    if matches!(m, Model::Cabin(..))
        && let Some((at, yaw)) = boathouse_at(g, p)
    {
        out.push(Instance::new(Model::Boathouse((b.style >= 2) as u8), at, yaw));
    }
    out_back(g, k, &b, m, base, out);
    if look != 4 {
        return;
    }
    let c = base.pos;
    let place = |lx: f32, lz: f32| {
        let o = rot_y([lx, 0.0, lz * base.scale[2]], base.yaw);
        [c[0] + o[0], c[1], c[2] + o[2]]
    };
    // An add-on stands on the building's floor, its feet down the same
    // slope (the ground's height carried over to its own origin).
    let on_base = |mut i: Instance| {
        i.ground = base.ground;
        i.ground[2] += base.ground[0] * (i.pos[0] - c[0]) + base.ground[1] * (i.pos[2] - c[2]);
        i.tint = base.tint;
        i
    };
    match m {
        Model::Cottage(..)
        | Model::Detached(..)
        | Model::House(..)
        | Model::Townhouse(..)
        | Model::MillHouse(..)
        | Model::Proc(crate::models::ProcSpec { class: crate::models::ProcClass::Home | crate::models::ProcClass::Row, .. }) => {
            for [x, z] in porch_spots(m) {
                out.push(on_base(Instance::new(Model::Porch((b.style >= 2) as u8), place(x, z), base.yaw)));
            }
        }
        Model::Shop(..)
        | Model::Store(..)
        | Model::Retail(..)
        | Model::Proc(crate::models::ProcSpec { class: crate::models::ProcClass::Shop, .. }) => {
            if let Some([z, x0, x1]) = awning_spot(m) {
                let mut aw = on_base(Instance::new(Model::Awning(b.variant % 4), place(0.5 * (x0 + x1), z), base.yaw));
                aw.scale[0] = x1 - x0;
                out.push(aw);
            }
        }
        _ => {}
    }
}

/// A home on a deep plot in the motor age, with its own room for cars
/// behind it (`Game::home_garage`): a house's garage at the back, its
/// drive down beside the house (`garage_drive`), or a car park behind
/// flats.
fn out_back(g: &Game, k: usize, b: &era_world::plots::Building, m: Model, base: &Instance, out: &mut Vec<Instance>) {
    if g.year() < era_world::era::SHIFT_YEAR || !g.home_garage(k) {
        return;
    }
    let p = &g.plots[k];
    let local = |lx: f32, lz: f32| {
        let o = rot_y([lx, 0.0, lz], p.yaw());
        [p.centre[0] + o[0], p.centre[1] + o[2]]
    };
    if matches!(b.kind, BKind::Cottage | BKind::Detached) {
        let drive_x = if let Some((_, x)) = garage_drive(g, k, b, m) {
            x
        } else if let Model::Proc(spec) = m
            && spec.class == crate::models::ProcClass::Home
            && spec.clear_drive
        {
            (spec.width() * 0.5 - 0.13).clamp(0.28, 0.42)
        } else {
            return;
        };
        let x = drive_x;
        let era = (b.style >= 2) as u8;
        let hw = crate::models::GARAGE_HALF[era as usize];
        // The garage keeps to its plot, the drive meeting its apron.
        let gx = x.signum() * x.abs().min(0.49 - hw);
        let (back, door) = (-1.38, -1.12 + crate::models::GARAGE_APRON);
        let at = local(gx, -1.25);
        let mut gi = Instance::new(Model::BackGarage(era), [at[0], 0.0, at[1]], p.yaw());
        stand(&mut gi, g, &[local(gx - hw, back), local(gx + hw, back), local(gx + hw, door), local(gx - hw, door)]);
        gi.tint = base.tint;
        out.push(gi);
        // The drive, draped over the terrain from the apron to the front of the plot.
        let (z0, z1) = (door - 0.02, 0.48);
        let at = local(x, 0.5 * (z0 + z1));
        let mut di = Instance::new(Model::Drive(era), [at[0], 0.0, at[1]], p.yaw());
        di.scale[2] = z1 - z0;
        drape(&mut di, g);
        out.push(di);
    } else {
        let c = add(p.centre, mul(p.face, -1.0));
        let mut lot = Instance::new(Model::Grounds(crate::models::GROUNDS_PARKING), [c[0], 0.0, c[1]], p.yaw());
        lot.scale[0] = dist(p.foot[0], p.foot[1]);
        drape(&mut lot, g);
        out.push(lot);
    }
}

/// A house on plot `k` drawn as `m` with a garage out back: the house,
/// to be drawn with its side yard kept clear (`Model::Driven`), and where
/// its drive runs down beside it (`models::drive_x`). None for anything
/// else, and for a house with no room down either side for a drive.
pub(crate) fn garage_drive(g: &Game, k: usize, b: &era_world::plots::Building, m: Model) -> Option<(crate::models::Home, f32)> {
    if g.year() < era_world::era::SHIFT_YEAR || !matches!(b.kind, BKind::Cottage | BKind::Detached) || !g.home_garage(k) {
        return None;
    }
    let h = crate::models::Home::of(m)?;
    Some((h, crate::models::drive_x(h)?))
}

/// How far a model reaches from where it stands, the farthest way
/// (measured once).
pub fn model_reach(m: Model) -> f32 {
    let [x0, x1, z0, z1, top] = model_box(m);
    x1.max(-x0).max(z1).max(-z0).max(top)
}

/// A model's box: x and z extents and its top (measured once).
pub(crate) fn model_box(m: Model) -> [f32; 5] {
    use std::collections::HashMap;
    use std::sync::{LazyLock, RwLock};
    static BOXES: LazyLock<RwLock<HashMap<Model, [f32; 5]>>> = LazyLock::new(Default::default);
    if let Some(b) = BOXES.read().unwrap().get(&m) {
        return *b;
    }
    *BOXES.write().unwrap().entry(m).or_insert_with(|| {
        let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN, 0.0];
        for p in &m.build().positions {
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[2]), b[3].max(p[2]), b[4].max(p[1])];
        }
        b
    })
}

/// The look and layout of each plot laid out as park: the era's look
/// (parks on plots are always up to date); its biggest plot has the
/// layout the park is known by, the rest the others, mixed.
pub(crate) fn park_layouts(g: &Game) -> HashMap<usize, (u8, u8)> {
    use crate::models::{park_look, PARK_VARIANTS};
    let look = park_look(g.tech_for(era_world::services::Service::Park));
    let mut out = HashMap::new();
    for park in g.green_parks() {
        let main = park.iter().copied().max_by(|&a, &b| g.plots[a].area().total_cmp(&g.plots[b].area()).then(b.cmp(&a))).unwrap();
        for &k in &park {
            let var = if k == main { 0 } else { 1 + ((k * 7919 + park.len()) % (PARK_VARIANTS as usize - 1)) as u8 };
            out.insert(k, (look, var));
        }
    }
    out
}

/// The pieces a park on plot k is drawn as (looks, layouts and middles):
/// one on the plot's front, and more behind on a deep one. None if it's
/// no park.
pub(crate) fn park_pieces(k: usize, p: &Plot, parks: &HashMap<usize, (u8, u8)>) -> Vec<(u8, u8, P)> {
    let Some(&(look, var)) = parks.get(&k) else { return Vec::new() };
    let mut out = vec![(look, var, p.centre)];
    for j in 1..3 {
        let sh = mul(p.face, -(j as f32));
        let foot = p.foot.map(|q| add(q, sh));
        let c = add(p.centre, sh);
        if !foot.iter().all(|&q| era_world::plots::inside(&p.poly, lerp(q, c, 0.08))) {
            break;
        }
        out.push((look, 1 + ((k * 31 + j * 7 + var as usize) % (crate::models::PARK_VARIANTS as usize - 1)) as u8, c));
    }
    out
}

/// How deep a roomy home on a deep plot is drawn, in plot depths
/// (`Building::roomy`): on back into the yard, half a unit of it left.
pub const ROOMY_DEPTH: f32 = 1.5;
/// How long the dust hangs about where the ground is broken.
const DUST_SECONDS: f32 = 2.8;
/// When something that was there already went up.
const LONG_AGO: f32 = -1000.0;

/// What a plot's building is, as far as going up again goes: a new kind,
/// level, width, look or style is a new building.
type Ident = (BKind, u8, u8, u8, u8, u8);

/// A building as last seen on its plot: when it began to go up, how long
/// it takes, and how high what it was built on already was (drawn).
#[derive(Clone, Copy)]
struct Up {
    id: Ident,
    model: Model,
    born: f32,
    takes: f32,
    from: f32,
}

impl Up {
    /// How long ago it was done, by the sites' clock (less than 0: not yet).
    fn done(&self, clock: f32) -> f32 {
        clock - self.born - self.takes
    }
}

/// A service as last seen on its site, and what it's drawn with while it
/// goes up (as the town stands, `ver`).
struct ServiceUp {
    is: (era_world::services::Service, u8),
    born: f32,
    takes: f32,
    drawn: Option<(u64, Vec<Instance>)>,
}

/// When each plot's building went up, so new ones go up in the open; and
/// where buildings finished going up since the last frame (for the
/// chime). What was standing when a town was loaded, or after a jump in
/// time, is just there.
pub struct Rise {
    seen: HashMap<(u32, u32), Up>,
    services: HashMap<(u32, u32), ServiceUp>,
    was_burning: std::collections::HashSet<(u32, u32)>,
    week: Option<u32>,
    /// The sites' own clock, which stands while the game is paused and
    /// goes on faster as the game does: seconds so far, as of the last
    /// frame, and that frame's time.
    clock: f32,
    at: Option<f32>,
    /// How fast it goes (0: the game is paused).
    pub pace: f32,
    /// Where the camera looks and how far round there what's about a site
    /// is drawn (None: everywhere).
    pub near: Option<(P, f32)>,
    /// For screenshots: everything there is, this many seconds into going
    /// up.
    pub pretend: Option<f32>,
    /// Where buildings finished going up in the last call.
    pub finished: Vec<P>,
    /// The services going up (their places in the game's list), drawn by
    /// `dynamic_buildings` meanwhile; and a number that changes with them.
    pub raising: Vec<usize>,
    pub raising_key: u64,
    /// Where something is going up now.
    pub sites: Vec<P>,
    calm: Option<Calm>,
}

impl Default for Rise {
    fn default() -> Self {
        Rise {
            seen: HashMap::new(),
            services: HashMap::new(),
            was_burning: Default::default(),
            week: None,
            clock: 0.0,
            at: None,
            pace: 1.0,
            near: None,
            pretend: None,
            finished: Vec::new(),
            raising: Vec::new(),
            raising_key: 0,
            sites: Vec::new(),
            calm: None,
        }
    }
}

impl Rise {
    /// The signs and emblems of the shops with nothing going on, to draw
    /// with what `dynamic_buildings` gives (only ever added to until the
    /// town changes).
    pub fn signs(&self) -> &[Instance] {
        self.calm.as_ref().map_or(&[], |c| &c.signs)
    }

    /// What's there next time is just there, whatever it was (an undo).
    pub fn settle(&mut self) {
        self.week = None;
    }

    /// Whether a service at this centre is still going up.
    pub fn is_raising(&self, centre: P) -> bool {
        !self.raising.is_empty() && self.services.get(&(centre[0].to_bits(), centre[1].to_bits())).is_some_and(|s| self.clock < s.born + s.takes)
    }

    fn near(&self, p: P) -> bool {
        self.near.is_none_or(|(at, far)| dist(at, p) < far)
    }

    /// The services going up now: those new since the last frame begin.
    fn raise_services(&mut self, g: &Game, live: bool) {
        use era_world::services::Service;
        let was = std::mem::take(&mut self.services);
        self.raising.clear();
        let mut key = 0u64;
        for (k, s) in g.services.iter().enumerate() {
            // (Parks are laid out rather than built.)
            if era_world::parks::is_area(s.kind) || matches!(s.kind, Service::Park | Service::HistoricDistrict | Service::AirportRunway) {
                continue;
            }
            let c = s.centre();
            let at = (c[0].to_bits(), c[1].to_bits());
            let is = (s.kind, s.size);
            let up = match was.get(&at) {
                Some(u) if u.is == is => (u.born, u.takes),
                _ if live || self.pretend.is_some() => {
                    let h = service_instances(g, s).iter().filter(|i| built(i)).map(|i| model_box(i.model)[4] * i.scale[1]).fold(0.0, f32::max);
                    // (Begun already when it's placed, so there's something
                    // to see of it with the game paused.)
                    let takes = crate::site::seconds(h, 0.0) * 1.15;
                    (self.clock - self.pretend.unwrap_or(0.14 * takes), takes)
                }
                _ => (LONG_AGO, 0.0),
            };
            if self.clock < up.0 + up.1 {
                self.raising.push(k);
                key = key.wrapping_mul(0x100_0000_01b3) ^ ((at.0 as u64) << 32 | at.1 as u64) ^ 1;
            }
            self.services.insert(at, ServiceUp { is, born: up.0, takes: up.1, drawn: None });
        }
        for (at, mut u) in was {
            if let Some(new) = self.services.get_mut(&at)
                && new.born == u.born
            {
                new.drawn = u.drawn.take();
            }
        }
        self.raising_key = key;
    }
}

/// Whether a service's instance is something built (that goes up), rather
/// than its grounds or what stands about them.
fn built(i: &Instance) -> bool {
    i.ground[3] > 0.0 && i.ground[3] < 100.0
}

/// What the buildings with nothing going on need drawn over their blocks'
/// meshes, kept while the town stays as it is (`ver`).
struct Calm {
    ver: u64,
    /// Shop signs and emblems.
    signs: Vec<Instance>,
    /// The plots whose chimneys smoke, with their building.
    smoke: Vec<(usize, Model, Instance)>,
    /// The abandoned ones' plots, and where their markers stand.
    alerts: Vec<(usize, [f32; 3])>,
    /// Farms' fields.
    fields: Vec<usize>,
    /// The rest: going up, on fire, or waiting for their block's mesh.
    busy: Vec<usize>,
}

impl Calm {
    fn add(&mut self, c: CalmOne) {
        self.signs.extend(c.signs);
        self.smoke.extend(c.smoke);
        self.alerts.extend(c.alert);
    }
}

/// One building's part of `Calm`.
struct CalmOne {
    signs: Vec<Instance>,
    smoke: Option<(usize, Model, Instance)>,
    alert: Option<(usize, [f32; 3])>,
}

impl CalmOne {
    fn of(g: &Game, k: usize, m: Model) -> CalmOne {
        let p = &g.plots[k];
        let b = p.building.unwrap();
        let mut signs = Vec::new();
        if let Some((sign, emblem, _)) = sign_at(g, p, m) {
            signs.push(sign);
            signs.extend(emblem);
        }
        let (mut smoke, mut alert) = (None, None);
        if b.abandoned && !b.ruin {
            let (mut inst, _) = standing(g, k, p, &b, m);
            if p.st.burn == 0 {
                inst.scale[1] *= ABANDONED_SAG;
            }
            alert = Some((k, [inst.pos[0], inst.pos[1] + model_box(m)[4] * inst.scale[1], inst.pos[2]]));
        } else if !b.ruin && b.occ > 0 && !crate::models::smoke_tops(m).is_empty() {
            let (inst, _) = standing(g, k, p, &b, m);
            let mut some = Vec::new();
            chimney_smoke(g, p, &b, m, &inst, 0.0, k, &mut some);
            smoke = (!some.is_empty()).then_some((k, m, inst));
        }
        CalmOne { signs, smoke, alert }
    }
}

/// How much of its height an abandoned building keeps.
const ABANDONED_SAG: f32 = 0.92;

/// The marker over an abandoned building whose top is at `top`.
fn alert_over(k: usize, top: [f32; 3], time: f32) -> Instance {
    let bob = 0.05 * (time * 2.2 + k as f32).sin();
    Instance::new(Model::Alert, [top[0], top[1] + 0.22 + bob, top[2]], time * 1.3 + k as f32)
}

/// Plot k's building (drawn as `m`) where it stands, and its look of wear.
fn standing(g: &Game, k: usize, p: &Plot, b: &era_world::plots::Building, m: Model) -> (Instance, u8) {
    let deep = if b.roomy_now() { ROOMY_DEPTH } else { 1.0 };
    let c = add(p.centre, mul(p.face, -0.5 * (deep - 1.0)));
    let drawn = garage_drive(g, k, b, m).map_or(m, |(h, _)| Model::Driven(h));
    let mut inst = Instance::new(drawn, [c[0], 0.0, c[1]], p.yaw());
    if stretch_roomy(drawn) {
        inst.scale[2] *= deep;
    }
    if deep > 1.0 {
        let front = p.foot.iter().map(|&q| dot(q, p.face)).fold(f32::MIN, f32::max);
        let foot = p.foot.map(|q| add(q, mul(p.face, (dot(q, p.face) - front) * (deep - 1.0))));
        stand(&mut inst, g, &foot);
    } else {
        stand(&mut inst, g, &p.foot);
    }
    let look = wear_look(p);
    let look = if look <= 1 && !b.abandoned && b.condition >= 0.55 && era_world::civic::kept(p) { 4 } else { look };
    inst.ground[3] += WEAR_STEP * look as f32;
    (inst, look)
}

/// Output of `dynamic_buildings`: everything that animates per frame or is
/// waiting for its static chunk bake to finish.
pub struct DynamicSplit {
    /// Dynamic instances drawn via `MultiMesh` this frame (rising/burning
    /// buildings, buildings in `handoff`, dust, smoke, flames, alert markers,
    /// and animated farm fields; the settled shops' signs are `Rise::signs`).
    pub instances: Vec<Instance>,
    /// Plot centre-bit keys currently rising or burning (excluded from chunk baking).
    pub changing: std::collections::HashSet<(u32, u32)>,
    /// Plots that just transitioned from rising/burning to settled this frame.
    pub newly_settled: Vec<((u32, u32), P)>,
}

/// Stable centre-bit key identifying a plot across frames/ticks.
#[inline]
pub fn plot_key(p: &Plot) -> (u32, u32) {
    (p.centre[0].to_bits(), p.centre[1].to_bits())
}

/// Emit the static settled instances (building + add-ons, parking lot, or park)
/// for plot `k`, without overlay tinting (baked chunks apply overlays in the shader).
pub(crate) fn settled_plot_instances(g: &Game, k: usize, p: &Plot, parks: &HashMap<usize, (u8, u8)>, out: &mut Vec<Instance>) {
    if p.building.is_some_and(|b| b.kind == BKind::Farmstead && !b.ruin) && g.crop(k) != era_world::farms::Crop::Farmstead {
        return;
    }
    if p.parking {
        let mut lot = Instance::new(Model::Grounds(crate::models::GROUNDS_PARKING), [p.centre[0], 0.0, p.centre[1]], p.yaw());
        drape(&mut lot, g);
        out.push(lot);
        return;
    }
    let pieces = park_pieces(k, p, parks);
    if !pieces.is_empty() {
        for (look, var, c) in pieces {
            let mut park = Instance::new(Model::Park(look, var), [c[0], 0.0, c[1]], p.yaw());
            drape(&mut park, g);
            out.push(park);
        }
        return;
    }
    let Some(m) = model(p, g.year()) else { return };
    let b = p.building.unwrap();
    let deep = if b.roomy_now() { ROOMY_DEPTH } else { 1.0 };
    let c = add(p.centre, mul(p.face, -0.5 * (deep - 1.0)));
    let drawn = garage_drive(g, k, &b, m).map_or(m, |(h, _)| Model::Driven(h));
    let mut inst = Instance::new(drawn, [c[0], 0.0, c[1]], p.yaw());
    if stretch_roomy(drawn) {
        inst.scale[2] *= deep;
    }
    if deep > 1.0 {
        let front = p.foot.iter().map(|&q| dot(q, p.face)).fold(f32::MIN, f32::max);
        let foot = p.foot.map(|q| add(q, mul(p.face, (dot(q, p.face) - front) * (deep - 1.0))));
        stand(&mut inst, g, &foot);
    } else {
        stand(&mut inst, g, &p.foot);
    }
    let look = wear_look(p);
    let look = if look <= 1 && !b.abandoned && b.condition >= 0.55 && era_world::civic::kept(p) { 4 } else { look };
    inst.ground[3] += WEAR_STEP * look as f32;
    let burn = p.st.burn;
    if !b.ruin && burn > 0 {
        inst.tint = darken(inst.tint, 1.0 - 0.04 * burn as f32);
    } else if b.abandoned && !b.ruin {
        inst.scale[1] *= 0.92;
        inst.pitch = if k % 2 == 0 { 0.035 } else { -0.035 };
    }
    let base = inst;
    out.push(inst);
    if b.fire == 0 && !b.ruin {
        add_ons(g, k, p, m, look, &base, out);
    }
}

/// What changes from frame to frame about the buildings: those going up
/// (`crate::site`), burning, or in `handoff` (still awaiting their chunk
/// rebake), dust, smoke, flames, abandoned alert markers, shop signs/emblems and animated farm
/// fields. Settled buildings themselves are baked per chunk by `crate::chunks`.
/// `ver`: a number that changes whenever the town (or the ground) does.
pub fn dynamic_buildings(g: &Game, time: f32, overlay: crate::overlay::Overlay, rise: &mut Rise, handoff: &std::collections::HashSet<(u32, u32)>, ver: u64) -> DynamicSplit {
    let year = g.year();
    let mut out = Vec::new();
    let mut changing = std::collections::HashSet::new();
    let mut newly_settled = Vec::new();
    let mut now_burning = std::collections::HashSet::new();
    let live = rise.week.is_some_and(|m| g.week == m || g.week == m + 1);
    // The sites' clock: none of the time a load or an undo took.
    let went = rise.at.replace(time).map_or(0.0, |t| (time - t).max(0.0)) * rise.pace;
    let last = rise.clock;
    rise.clock += went;
    let clock = rise.clock;
    let new_town = rise.week.is_none();
    rise.week = Some(g.week);
    rise.finished.clear();
    rise.sites.clear();
    // As the town stood last time (`ver`), only the buildings with
    // something going on are gone over again.
    let mut calm = match rise.calm.take().filter(|c| c.ver == ver) {
        Some(c) => c,
        None => {
            rise.raise_services(g, live);
            let mut c = Calm { ver, signs: Vec::new(), smoke: Vec::new(), alerts: Vec::new(), fields: Vec::new(), busy: Vec::new() };
            let mut seen = HashMap::with_capacity(rise.seen.len());
            let mut quiet: Vec<(usize, Model)> = Vec::new();
            let models = era_world::par::map(g.plots.len(), 512, |k| model(&g.plots[k], year));
            for (k, p) in g.plots.iter().enumerate() {
                if p.building.is_some_and(|b| b.kind == BKind::Farmstead && !b.ruin) && g.crop(k) != era_world::farms::Crop::Farmstead {
                    c.fields.push(k);
                    continue;
                }
                if p.parking {
                    continue;
                }
                let Some(m) = models[k] else { continue };
                let b = p.building.unwrap();
                let key = plot_key(p);
                let id = (b.kind, b.level, b.wide, b.variant, b.style, b.floors);
                let starts = |from: f32| {
                    let h = model_box(m)[4];
                    let takes = crate::site::seconds(h, from);
                    Up { id, model: m, born: clock - rise.pretend.unwrap_or(0.0), takes, from }
                };
                let up = match rise.seen.get(&key) {
                    Some(&u) if u.id == id => u,
                    // Floors added on top go up from where it was; for
                    // anything else what stood there comes down first.
                    Some(u) if live && !b.ruin => {
                        let was = model_box(u.model)[4];
                        let on_top = u.id.0 == id.0 && u.id.2 == id.2 && u.id.3 == id.3 && u.id.4 == id.4 && model_box(m)[4] > 1.05 * was && u.done(clock) >= 0.0;
                        starts(if on_top { 0.9 * was } else { 0.0 })
                    }
                    None if !b.ruin && ((live && b.age_weeks == 0) || (new_town && rise.pretend.is_some())) => starts(0.0),
                    _ => Up { id, model: m, born: LONG_AGO, takes: 0.0, from: 0.0 },
                };
                seen.insert(key, up);
                if quiet_now(p, &b, up.done(clock)) && up.done(last) >= 0.0 && !rise.was_burning.contains(&key) && !handoff.contains(&key) {
                    quiet.push((k, m));
                } else {
                    c.busy.push(k);
                }
            }
            rise.seen = seen;
            era_world::par::map(quiet.len(), 256, |i| CalmOne::of(g, quiet[i].0, quiet[i].1)).into_iter().for_each(|one| c.add(one));
            c
        }
    };
    for &k in &calm.fields {
        field(g, k, time, &mut out);
    }
    for (k, m, inst) in &calm.smoke {
        let p = &g.plots[*k];
        chimney_smoke(g, p, &p.building.unwrap(), *m, inst, time, *k, &mut out);
    }
    out.extend(calm.alerts.iter().map(|&(k, top)| alert_over(k, top, time)));
    for k in std::mem::take(&mut calm.busy) {
        let p = &g.plots[k];
        let Some(m) = model(p, year) else { continue };
        let b = p.building.unwrap();
        let key = plot_key(p);
        let burning = b.fire > 0;
        let up = rise.seen.get(&key).copied();
        let age = up.map_or(1e6, |u| clock - u.born);
        // (One that catches fire is done with, as far as it's got.)
        let done = up.map_or(1e6, |u| u.done(clock));
        let rising = done < 0.0 && !burning;
        if burning {
            now_burning.insert(key);
        }
        if rising || burning {
            changing.insert(key);
        }
        let finished_rise = up.is_some_and(|u| u.done(last) < 0.0) && done >= 0.0;
        if finished_rise {
            rise.finished.push(p.centre);
        }
        let finished_burn = !burning && rise.was_burning.contains(&key);
        if (finished_rise || finished_burn) && !rising && !burning {
            newly_settled.push((key, p.centre));
        }

        let in_handoff = handoff.contains(&key) || finished_rise || finished_burn;
        if !in_handoff && quiet_now(p, &b, done) {
            calm.add(CalmOne::of(g, k, m));
            for (k, m, inst) in calm.smoke.iter().rev().take_while(|s| s.0 == k) {
                chimney_smoke(g, p, &b, *m, inst, time, *k, &mut out);
            }
            out.extend(calm.alerts.iter().rev().take_while(|a| a.0 == k).map(|&(k, top)| alert_over(k, top, time)));
            continue;
        }
        calm.busy.push(k);
        let draw_body = rising || burning || in_handoff;
        let needs_base = draw_body
            || (!b.abandoned && b.occ > 0 && !b.ruin)
            || (b.abandoned && !b.ruin)
            || (b.ruin && p.st.burn > 18);
        if !needs_base {
            if !rising
                && let Some((sign, emblem, _)) = sign_at(g, p, m)
            {
                out.push(sign);
                out.extend(emblem);
            }
            continue;
        }

        let (mut inst, look) = standing(g, k, p, &b, m);
        let y = inst.pos[1];
        let burn = p.st.burn;
        if burning {
            let flick = 0.5 + 0.5 * (time * 7.0 + k as f32).sin();
            let char = (b.fire as f32 * 0.25).min(0.7);
            inst.tint = mix(darken(inst.tint, 1.0 - char), [1.0, 0.45, 0.15, 1.0], 0.25 + 0.15 * flick);
        } else if !b.ruin && burn > 0 {
            inst.tint = darken(inst.tint, 1.0 - 0.04 * burn as f32);
        } else if b.abandoned && !b.ruin {
            inst.scale[1] *= ABANDONED_SAG;
            inst.pitch = if k % 2 == 0 { 0.035 } else { -0.035 };
        }
        if rising && (0.0..DUST_SECONDS).contains(&age) {
            let size = if b.wide > 1 { 1.4 } else { 1.0 };
            let ph = age / DUST_SECONDS;
            let fade = 0.5 * (1.0 - ph) * (age * 3.0).min(1.0);
            let h = |q: usize| (((k * 7919 + q * 104729) % 1000) as f32) / 1000.0;
            for q in 0..6 {
                let a = q as f32 / 6.0 * std::f32::consts::TAU + h(40 + q) * 0.9;
                let r = (0.22 + 0.2 * ph + 0.08 * h(50 + q)) * size;
                let mut d = Instance::new(Model::Smoke, [p.centre[0] + r * a.cos(), y + 0.03 + 0.09 * ph, p.centre[1] + r * a.sin()], a);
                let sz = (0.8 + 1.5 * ph) * f32::sqrt(size);
                d.scale = [sz * 1.3, sz * 0.7, sz * 1.3];
                let gg = 0.72 + 0.12 * h(60 + q);
                d.tint = [0.95 * gg, 0.86 * gg, 0.70 * gg, fade];
                out.push(d);
            }
        }
        inst.tint = crate::freeoverlay::tint(g, k, overlay, inst.tint);
        let (sy, sz, inst_yaw, at) = (inst.scale[1], inst.scale[2], inst.yaw, inst.pos);
        let base = inst;
        if rising {
            let up = up.unwrap();
            rise.sites.push(p.centre);
            let half = p.foot.iter().map(|&q| dot(sub(q, p.centre), right_of(p.face)).abs()).fold(0.0, f32::max);
            crate::site::draw(&crate::site::Going { g, inst, model: m, t: age / up.takes.max(0.1), from: up.from, seed: k, time: clock, near: rise.near(p.centre), half }, &mut out);
            continue;
        }
        if draw_body {
            out.push(inst);
            if !burning && !b.ruin {
                add_ons(g, k, p, m, look, &base, &mut out);
            }
        }
        if !burning && !b.ruin && !b.abandoned && b.occ > 0 {
            chimney_smoke(g, p, &b, m, &base, time, k, &mut out);
        }
        if b.abandoned && !b.ruin && !burning {
            let top = y + model_box(m)[4] * sy;
            out.push(alert_over(k, [at[0], top, at[2]], time));
        }
        if let Some((sign, emblem, _)) = sign_at(g, p, m) {
            out.push(sign);
            out.extend(emblem);
        }
        let c = [at[0], y, at[2]];
        if burning {
            emit_fire_blaze(k, m, &b, c, y, sy, sz, inst_yaw, time, &mut out);
        } else if b.ruin && burn > 18 {
            for q in 0..3 {
                let ph = (time * 0.25 + q as f32 / 3.0 + (k % 7) as f32 * 0.13).fract();
                let mut s = Instance::new(Model::Smoke, [c[0] + ph * 0.3, y + 0.2 + ph * 1.2, c[2]], 0.0);
                let sz = 0.6 + ph * 1.6;
                s.scale = [sz, sz, sz];
                let gr = 0.35 + 0.25 * ph;
                s.tint = [gr, gr, gr, 0.7 * (1.0 - ph)];
                out.push(s);
            }
        }
    }
    rise.calm = Some(calm);
    rise.was_burning = now_burning;
    raising_services(g, ver, rise, &mut out);
    DynamicSplit { instances: out, changing, newly_settled }
}

/// The services going up, and those done since the last frame let go of.
fn raising_services(g: &Game, ver: u64, rise: &mut Rise, out: &mut Vec<Instance>) {
    if rise.raising.is_empty() {
        return;
    }
    let clock = rise.clock;
    let mut done = Vec::new();
    for &k in &rise.raising {
        let s = &g.services[k];
        let c = s.centre();
        let near = rise.near(c);
        let Some(u) = rise.services.get_mut(&(c[0].to_bits(), c[1].to_bits())) else { continue };
        let t = (clock - u.born) / u.takes.max(0.1);
        if t >= 1.0 {
            done.push(k);
            continue;
        }
        if u.drawn.as_ref().is_none_or(|d| d.0 != ver) {
            u.drawn = Some((ver, service_instances(g, s)));
        }
        rise.sites.push(c);
        for (j, i) in u.drawn.as_ref().unwrap().1.iter().enumerate() {
            if built(i) {
                crate::site::draw(&crate::site::Going { g, inst: *i, model: i.model, t, from: 0.0, seed: k * 31 + j, time: clock, near, half: 0.5 * s.kind.footprint(s.size).0 }, out);
            } else if i.ground[3] >= 100.0 || matches!(i.model, Model::Grounds(_)) {
                out.push(*i);
            } else if matches!(i.model, Model::Jetty(_)) {
                // A pier is built out from the quay.
                let mut j = *i;
                j.scale[2] *= (t * 1.4).clamp(0.08, 1.0);
                out.push(j);
            }
            // (Who and what goes about it comes once it's done.)
        }
    }
    if !done.is_empty() {
        rise.finished.extend(done.iter().map(|&k| g.services[k].centre()));
        rise.raising.retain(|k| !done.contains(k));
        rise.raising_key = rise.raising_key.wrapping_mul(0x100_0000_01b3) ^ rise.raising.len() as u64;
        if rise.raising.is_empty() {
            rise.raising_key = 0;
        }
    }
}

/// Sideways of a way it faces.
fn right_of(d: P) -> P {
    [d[1], -d[0]]
}

/// Emit organic multi-tongued flames, spiraling glowing embers, dark billowing
/// thermal smoke, and (when fire crews are spraying water) rising white steam.
#[allow(clippy::too_many_arguments)]
fn emit_fire_blaze(k: usize, m: Model, b: &era_world::plots::Building, c: [f32; 3], y: f32, sy: f32, sz_depth: f32, inst_yaw: f32, time: f32, out: &mut Vec<Instance>) {
    let top_h = model_box(m)[4] * sy;
    // `model_box(m)[4]` includes chimneys & spires on low houses, so seat roof
    // flames cleanly inside the actual roof body rather than floating at chimney height.
    let roof_y = y + (top_h * 0.56).max(0.08);
    let h = y + top_h;
    let [x0, x1, z0, z1, _] = model_box(m);
    let bw = (x1 - x0).max(0.25);
    let bd = ((z1 - z0) * sz_depth).max(0.25);
    let footprint = (bw * bd).sqrt().clamp(0.35, 1.25);
    let (sn, cs) = inst_yaw.sin_cos();
    let world = |lx: f32, lz: f32| [c[0] + cs * lx + sn * lz * sz_depth, c[2] - sn * lx + cs * lz * sz_depth];
    let intensity = (0.85 + 0.14 * b.fire.min(3) as f32) * (0.68 + 0.42 * footprint);

    // 1. Layered organic flame clusters roaring out of the roof ridge, eaves, and upper windows.
    let n = 7 + b.fire.min(3) as usize + if b.wide > 1 { 3 } else { 0 };
    for q in 0..n {
        let a = q as f32 * 2.399 + k as f32 * 0.7;
        let u = (((k * 31 + q * 17) % 13) as f32 + 0.5) / 13.0;
        let v = (((k * 19 + q * 29) % 11) as f32 + 0.5) / 11.0;
        let (at, fy, roof) = if q % 3 != 0 {
            // Clustered tightly across the roof & ridge.
            let lx = (x0 + (x1 - x0) * (0.18 + 0.64 * u)) * 0.85;
            let lz = (z0 + (z1 - z0) * (0.18 + 0.64 * v)) * 0.85;
            (world(lx, lz), roof_y - 0.02 + 0.04 * v, true)
        } else {
            // Licking out from upper-storey windows along the walls (kept snug to the building!).
            let (lx, lz) = match q % 4 {
                0 => (x0 * 0.86, z0 * 0.70 + (z1 - z0) * 0.70 * u),
                1 => (x1 * 0.86, z0 * 0.70 + (z1 - z0) * 0.70 * u),
                2 => (x0 * 0.70 + (x1 - x0) * 0.70 * u, z0 * 0.86),
                _ => (x0 * 0.70 + (x1 - x0) * 0.70 * u, z1 * 0.86),
            };
            (world(lx, lz), y + (roof_y - y) * (0.35 + 0.45 * v), false)
        };
        let pulse = 0.86 + 0.18 * (time * (6.2 + (q % 5) as f32 * 1.1) + a).sin();
        let mut fl = Instance::new(Model::Flame, [at[0], fy, at[1]], a + (time * 0.35 + a).sin() * 0.45);
        // Proportioned to the structure so flames wrap the roof & windows cleanly without spilling into the street.
        let w_sc = pulse * intensity * if roof { 0.48 } else { 0.34 };
        let h_sc = w_sc * (1.10 + 0.42 * ((q as f32 * 1.7).sin() * 0.5 + 0.5));
        fl.scale = [w_sc, h_sc, w_sc];
        out.push(fl);
    }

    // 2. Tiny spiraling incandescent embers & sparks carried upward in the heat draft.
    for q in 0..8 {
        let ph = (time * (0.58 + (q % 3) as f32 * 0.14) + q as f32 / 8.0 + (k % 11) as f32 * 0.09).fract();
        let ang = ph * 5.6 + q as f32 * 1.1 + k as f32;
        let rad = 0.08 + 0.22 * ph;
        let ex = c[0] + rad * ang.cos() + ph * 0.26;
        let ey = h + 0.04 + ph * 1.15;
        let ez = c[2] + rad * ang.sin() + ph * 0.10;
        let mut emb = Instance::new(Model::Flame, [ex, ey, ez], ang);
        let es = (0.055 + 0.025 * (1.0 - ph)) * (1.0 - ph * 0.55);
        emb.scale = [es, es * 1.15, es];
        emb.tint = [1.0, 0.78, 0.25, (1.0 - ph).clamp(0.0, 1.0)];
        out.push(emb);
    }

    // 3. Thick rolling dark charcoal thermal smoke column.
    for q in 0..8 {
        let ph = (time * 0.34 + q as f32 / 8.0 + (k % 7) as f32 * 0.13).fract();
        let swirl = (ph * 3.8 + q as f32 * 1.7).sin() * 0.14 * ph;
        let mut s = Instance::new(Model::Smoke, [c[0] + ph * 0.52 + swirl, h + 0.06 + ph * 2.1, c[2] + ph * 0.18 - swirl * 0.6], 0.0);
        let sc = 0.52 + ph * 2.25;
        s.scale = [sc, sc * 0.92, sc];
        let gr = 0.08 + 0.20 * ph;
        s.tint = [gr, gr, gr, 0.88 * (1.0 - ph)];
        out.push(s);
    }

    // 4. White billowing steam puffs rising off the structure while fire crews fight the blaze.
    if b.crew.is_some() {
        for q in 0..4 {
            let ph = (time * 0.52 + q as f32 / 4.0 + (k % 5) as f32 * 0.19).fract();
            let mut st = Instance::new(Model::Smoke, [c[0] + ph * 0.30 - 0.10, h - 0.02 + ph * 1.15, c[2] + ph * 0.14], 0.0);
            let sc = 0.42 + ph * 1.35;
            st.scale = [sc, sc, sc];
            st.tint = [0.94, 0.96, 1.0, 0.78 * (1.0 - ph)];
            out.push(st);
        }
    }
}

/// Whether nothing is going on at a building done this long ago: it's up,
/// and nothing burns or smoulders.
fn quiet_now(p: &Plot, b: &era_world::plots::Building, done: f32) -> bool {
    done >= 0.0 && b.fire == 0 && !(b.ruin && p.st.burn > 18)
}

/// A number for a plot that stays put while it does (its centre), so a
/// shop keeps its name until it is rebuilt.
fn plot_id(p: &Plot) -> usize {
    (p.centre[0].to_bits() as usize).wrapping_mul(0x9E37_79B9) ^ p.centre[1].to_bits() as usize
}

/// The sign by the street for a shop drawn as `m` on plot `p` (one-plot
/// shops still trading): the sign, the trade's emblem, and what it says
/// (the tile game's).
pub fn sign_at(g: &Game, p: &Plot, m: Model) -> Option<(Instance, Option<Instance>, crate::shops::ShopSign)> {
    let b = p.building.as_ref()?;
    if b.abandoned || b.ruin || b.fire > 0 || b.wide > 1 {
        return None;
    }
    let sign = crate::shops::shop_sign(plot_id(p), m)?;
    let yaw = p.yaw();
    let mut base = Instance::new(m, [p.centre[0], 0.0, p.centre[1]], yaw);
    stand(&mut base, g, &p.foot);
    let c = base.pos;
    // Signs stand end-on to the street, so passing traffic reads them: the
    // board's +X runs out from the shop towards the road.
    let turn = yaw - std::f32::consts::FRAC_PI_2;
    if crate::shops::wall_mounted(sign.style) {
        // A bracket off the front wall near the right-hand corner, above
        // the shop window; the barber's pole by the other corner.
        let (front, top) = crate::shops::shopfront(m);
        let hy = (top - 0.05).clamp(0.22, 0.36);
        let at = add3(c, rot_y([0.36, hy, front], yaw));
        let emblem = crate::shops::emblem(sign.kind).map(|k| {
            if k == 0 {
                Instance::new(Model::Emblem(0), add3(c, rot_y([-0.36, hy - 0.02, front], yaw)), turn)
            } else {
                // Hung under the middle of the board.
                let (f, _, h) = crate::shops::sign_face(sign.style);
                Instance::new(Model::Emblem(k), add3(at, rot_y([f[0], f[1] - h / 2.0 - 0.012, 0.0], turn)), turn)
            }
        });
        return Some((Instance::new(Model::Sign(sign.style, sign.colour), at, turn), emblem, sign));
    }
    // Post signs stand at the front corner (the later strip shops have a
    // pylon on the right already, so theirs goes on the left).
    let sx = if matches!(m, Model::Retail(..)) { -0.40 } else { 0.40 };
    let mut at = add3(c, rot_y([sx, 0.0, 0.40], yaw));
    at[1] = ground_y(&g.map, at[0], at[2]);
    Some((Instance::new(Model::Sign(sign.style, sign.colour), at, turn), None, sign))
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Lettering for a shop sign: where it goes, which way it faces, the
/// face's width and height, the name, ink colour and sign style.
pub struct SignLabel {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub width: f32,
    pub height: f32,
    pub name: String,
    pub ink: Rgba,
    pub style: u8,
    /// Letters one under another (a movie palace's blade sign).
    pub vertical: bool,
}

/// The lettering on the shop signs within `reach` of (x, z), nearest
/// first, at most `max` faces (each sign is lettered on both).
pub fn shop_labels(g: &Game, x: f32, z: f32, reach: f32, max: usize) -> Vec<SignLabel> {
    let year = g.year();
    let mut out: Vec<(f32, SignLabel)> = Vec::new();
    for p in &g.plots {
        let d2 = (p.centre[0] - x).powi(2) + (p.centre[1] - z).powi(2);
        if d2 > reach * reach || p.building.is_none() || p.parking {
            continue;
        }
        let Some(m) = model(p, year) else { continue };
        let Some((inst, _, sign)) = sign_at(g, p, m) else { continue };
        let (f, width, height) = crate::shops::sign_face(sign.style);
        let ink = crate::shops::ink(sign.style, sign.colour);
        for (dz, turn) in [(f[2] + 0.003, 0.0), (-(f[2] + 0.003), std::f32::consts::PI)] {
            let pos = add3(inst.pos, rot_y([f[0], f[1], dz], inst.yaw));
            out.push((d2, SignLabel { pos, yaw: inst.yaw + turn, width, height, name: sign.name.clone(), ink, style: sign.style, vertical: false }));
        }
    }
    for s in g.services.iter().filter(|s| s.kind.is_landmark() || s.sanatorium || s.kind == era_world::services::Service::College) {
        let c = s.centre();
        let d2 = (c[0] - x).powi(2) + (c[1] - z).powi(2);
        if d2 <= reach * reach {
            out.extend(landmark_labels(g, s).into_iter().map(|l| (d2, l)));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().take(max).map(|p| p.1).collect()
}

/// A thin strip along the edge a to b, `w` wide, inside the plot (toward
/// `c`), draped on the ground.
fn edge(m: &mut Mesh, g: &Game, a: P, b: P, c: P, w: f32, col: Rgba) {
    edge_at(m, g, a, b, c, 0.0, w, col);
}

/// As `edge`, the strip `o` further in.
#[allow(clippy::too_many_arguments)]
fn edge_at(m: &mut Mesh, g: &Game, a: P, b: P, c: P, o: f32, w: f32, col: Rgba) {
    let d = norm(sub(b, a));
    let mut n = left(d);
    if dot(sub(c, a), n) < 0.0 {
        n = mul(n, -1.0);
    }
    let steps = ((dist(a, b) / 0.25).ceil() as usize).max(1);
    let y = |p: P| ground_y(&g.map, p[0], p[1]) + 0.014;
    for k in 0..steps {
        let (p0, p1) = (lerp(a, b, k as f32 / steps as f32), lerp(a, b, (k + 1) as f32 / steps as f32));
        let (p0, p1) = (add(p0, mul(n, o)), add(p1, mul(n, o)));
        let (q0, q1) = (add(p0, mul(n, w)), add(p1, mul(n, w)));
        m.quad_out([p0[0], y(p0), p0[1]], [p1[0], y(p1), p1[1]], [q1[0], y(q1), q1[1]], [q0[0], y(q0), q0[1]], col, [p0[0], y(p0) - 1.0, p0[1]]);
    }
}

/// A plot's outline along one side, `w` wide in its colour with a thin
/// dark line inside it, painted (as road markings are) so snow doesn't
/// cover it: the colour reads on grass, the dark line on snow.
fn outline(m: &mut Mesh, g: &Game, a: P, b: P, c: P, w: f32, col: Rgba) {
    edge(m, g, a, b, c, w, with(col, mat::PAINT));
    edge_at(m, g, a, b, c, w, OUTLINE_RIM, OUTLINE_DARK);
}

/// The dark line inside plots' outlines (see `outline`).
const OUTLINE_RIM: f32 = 0.009;
const OUTLINE_DARK: Rgba = with([0.16, 0.17, 0.19, 1.0], mat::PAINT);
/// A bare plot's outline: white on the grass, slate under snow (white
/// would be lost in it).
const BARE: Rgba = [0.93, 0.93, 0.88, 1.0];
const BARE_IN_SNOW: Rgba = [0.24, 0.27, 0.32, 1.0];

/// Whether snow lies thick enough (December to March) for bare plots'
/// outlines to be drawn dark.
fn snowy(g: &Game) -> bool {
    crate::snow_cover(g.season()) >= 0.4
}

/// Names a movie palace may have.
const PALACES: [&str; 8] = ["Rialto", "Majestic", "Palace", "Bijou", "Regent", "Strand", "Lyric", "Empress"];
/// Names a drive-in may have.
const DRIVE_INS: [&str; 8] = ["Skyview", "Moonlite", "Twilight", "Sunset", "Hi-Way", "Stardust", "Comet", "Big Sky"];

/// The lettering on a landmark: the town's name on its water tower and
/// over the station's doors; the opera house's, museum's and courthouse's
/// names on their fronts; a movie palace's on its marquee and down its
/// blade sign (lit in its heyday and once restored).
fn landmark_labels(g: &Game, s: &era_world::services::Site) -> Vec<SignLabel> {
    use crate::models::amenity::{DRIVE_IN_NAME, FAIR_GATE, STADIUM_NAME};
    use crate::models::civic::{PALACE_BLADE, PALACE_MARQUEE, TOWER_TANK};
    use era_world::services::Service;
    let c = s.centre();
    let mut inst = Instance::new(Model::WaterTower, [c[0], 0.0, c[1]], s.yaw());
    stand_service(&mut inst, g, s, &s.corners);
    // An older station turned round to its track turns its name with it.
    let yaw = s.yaw() + if turned_to_track(g, s) { std::f32::consts::PI } else { 0.0 };
    let at = |p: [f32; 3]| add3(inst.pos, rot_y(p, yaw));
    let paint = [0.16, 0.20, 0.34, 1.0];
    let carved = [0.30, 0.26, 0.20, 1.0];
    let label = |p: [f32; 3], turn: f32, width: f32, height: f32, name: String, ink: Rgba, style: u8, vertical: bool| SignLabel { pos: at(p), yaw: yaw + turn, width, height, name, ink, style, vertical };
    let town = g.town_name();
    // A name that stays with the site (whatever else is built or pulled down).
    let k = (c[0] * 13.0 + c[1] * 7.0).abs() as usize;
    match s.kind {
        Service::WaterTower => {
            let (r, y0, y1) = TOWER_TANK;
            let y = 0.5 * (y0 + y1);
            [(r + 0.004, 0.0), (-(r + 0.004), std::f32::consts::PI)].into_iter().map(|(z, t)| label([0.0, y, z], t, 1.5 * r, 0.06, town.to_uppercase(), paint, 0, false)).collect()
        }
        Service::GrandStation => vec![label([0.0, 0.595, 0.86 + 0.08 + 0.003], 0.0, 0.7, 0.045, town.to_uppercase(), carved, 0, false)],
        Service::OperaHouse => vec![label([0.0, 0.555, 0.78 + 0.04 + 0.003], 0.0, 1.0, 0.05, format!("{} Opera House", town).to_uppercase(), carved, 0, false)],
        Service::Museum => vec![label([0.0, 0.32, 0.345 + 0.003], 0.0, 0.6, 0.03, "MUSEUM OF ART".into(), carved, 0, false)],
        Service::Courthouse => vec![label([0.0, 0.32, 0.4 + 0.003], 0.0, 0.38, 0.03, "COURTHOUSE".into(), carved, 0, false)],
        Service::MoviePalace => {
            let lit = g.draw_of(s.kind) >= 0.5;
            let name = PALACES[(k + g.map.seed as usize) % PALACES.len()];
            let (mz, my0, my1) = PALACE_MARQUEE;
            let (bz, by0, by1) = PALACE_BLADE;
            let (style, marquee_ink, blade_ink) = if lit { (3, [0.10, 0.08, 0.08, 1.0], [1.0, 0.86, 0.40, 1.0]) } else { (0, [0.26, 0.24, 0.22, 1.0], [0.5, 0.42, 0.3, 1.0]) };
            let front = if lit { format!("THE {}", name.to_uppercase()) } else { "CLOSED".to_string() };
            let mid = 0.5 * (0.85 + bz + 0.04);
            let mut v = vec![label([0.0, 0.5 * (my0 + my1), mz + 0.062 + 0.004], 0.0, 0.8, my1 - my0 - 0.024, front, marquee_ink, style, false)];
            for (x, t) in [(0.034, std::f32::consts::FRAC_PI_2), (-0.034, -std::f32::consts::FRAC_PI_2)] {
                v.push(label([x, 0.5 * (by0 + by1), mid], t, 0.07, by1 - by0, name.to_uppercase(), blade_ink, if lit { 2 } else { 0 }, true));
            }
            v
        }
        Service::CountyFair => {
            let (x, y, z) = FAIR_GATE;
            vec![label([x, y, z + 0.003], 0.0, 0.3, 0.035, "COUNTY FAIR".into(), [0.96, 0.94, 0.86, 1.0], 0, false)]
        }
        Service::Sanatorium => vec![label([0.0, 0.2, 0.333], 0.0, 0.36, 0.03, format!("{town} Sanatorium").to_uppercase(), carved, 0, false)],
        Service::Hospital => vec![label([0.0, 0.2, 0.333], 0.0, 0.36, 0.03, format!("{town} Hospital").to_uppercase(), carved, 0, false)],
        Service::DriveIn => {
            let open = g.draw_of(s.kind) >= 0.5;
            let (x, y, z) = DRIVE_IN_NAME;
            let name = DRIVE_INS[(k + g.map.seed as usize) % DRIVE_INS.len()];
            let (ink, style) = if open { ([1.0, 0.28, 0.46, 1.0], 2) } else { ([0.78, 0.66, 0.6, 1.0], 0) };
            vec![
                label([x, y + 0.06, z + 0.004], 0.0, 1.1, 0.1, name.to_uppercase(), ink, style, false),
                label([x, y - 0.1, z + 0.004], 0.0, 0.7, 0.04, "DRIVE-IN THEATER".into(), [0.98, 0.9, 0.6, 1.0], style, false),
            ]
        }
        Service::HistoricDistrict => {
            use crate::models::amenity::MARKER_SIGN;
            let (x, y, z) = MARKER_SIGN;
            let gilt = [0.92, 0.80, 0.46, 1.0];
            vec![
                label([x, y + 0.026, z], 0.0, 0.36, 0.034, town.to_uppercase(), gilt, 0, false),
                label([x, y - 0.024, z], 0.0, 0.36, 0.022, "HISTORIC DISTRICT".into(), gilt, 0, false),
            ]
        }
        // Over the old hall's portico: a college, a state college once it
        // has its dormitories, a university once it does research.
        Service::College => {
            let name = match s.tech {
                0..=2 => format!("{town} College"),
                3 => format!("{town} State College"),
                _ => format!("{town} State University"),
            };
            vec![label([0.0, 0.36, 0.763], 0.0, 0.56, 0.028, name.to_uppercase(), carved, 0, false)]
        }
        Service::Stadium => {
            let (x, y, z) = STADIUM_NAME;
            vec![label([x, y - 0.04, z + 0.004], 0.0, 1.6, 0.05, format!("{town} Memorial Stadium").to_uppercase(), [0.92, 0.88, 0.78, 1.0], 0, false)]
        }
        _ => Vec::new(),
    }
}

/// The wear look (as `wear_look`) of a landmark drawing `d`.
fn landmark_look(d: f32) -> u8 {
    if d < 0.3 {
        2
    } else if d < 0.55 {
        1
    } else if d >= 1.2 {
        4
    } else {
        0
    }
}

/// Subdivided ground-draped quad over (p00, p10, p11, p01) at `dy` above
/// terrain, with a small vertical skirt down into the ground so slopes never
/// leave an air gap.
#[allow(clippy::too_many_arguments)]
fn draped_quad(m: &mut Mesh, g: &Game, p00: P, p10: P, p11: P, p01: P, dy: f32, col: Rgba) {
    let w = dist(p00, p10).max(dist(p01, p11));
    let d = dist(p00, p01).max(dist(p10, p11));
    let nx = (w / 0.16).ceil().clamp(2.0, 14.0) as usize;
    let nz = (d / 0.16).ceil().clamp(2.0, 14.0) as usize;
    let mut grid = Vec::with_capacity((nx + 1) * (nz + 1));
    for j in 0..=nz {
        let v = j as f32 / nz as f32;
        let a = lerp(p00, p01, v);
        let b = lerp(p10, p11, v);
        for i in 0..=nx {
            let u = i as f32 / nx as f32;
            let q = lerp(a, b, u);
            let y = ground_y(&g.map, q[0], q[1]) + dy;
            grid.push([q[0], y, q[1]]);
        }
    }
    let idx = |i: usize, j: usize| j * (nx + 1) + i;
    for j in 0..nz {
        for i in 0..nx {
            let q00 = grid[idx(i, j)];
            let q10 = grid[idx(i + 1, j)];
            let q11 = grid[idx(i + 1, j + 1)];
            let q01 = grid[idx(i, j + 1)];
            let inside = [0.25 * (q00[0] + q10[0] + q11[0] + q01[0]), 0.25 * (q00[1] + q10[1] + q11[1] + q01[1]) - 1.0, 0.25 * (q00[2] + q10[2] + q11[2] + q01[2])];
            m.quad_out(q00, q10, q11, q01, col, inside);
        }
    }
    let mid = grid[idx(nx / 2, nz / 2)];
    let inside = [mid[0], mid[1] - 0.05, mid[2]];
    let side = darken(col, 0.84);
    let skirt = 0.032;
    for i in 0..nx {
        for (a, b) in [(grid[idx(i, 0)], grid[idx(i + 1, 0)]), (grid[idx(i + 1, nz)], grid[idx(i, nz)])] {
            m.quad_out([a[0], a[1] - skirt, a[2]], [b[0], b[1] - skirt, b[2]], b, a, side, inside);
        }
    }
    for j in 0..nz {
        for (a, b) in [(grid[idx(0, j + 1)], grid[idx(0, j)]), (grid[idx(nx, j)], grid[idx(nx, j + 1)])] {
            m.quad_out([a[0], a[1] - skirt, a[2]], [b[0], b[1] - skirt, b[2]], b, a, side, inside);
        }
    }
}

/// Draped frontage for a built plot: walk-up paths, driveways, and commercial/
/// industrial forecourts connecting the building cleanly to its street edge.
fn plot_frontage(m: &mut Mesh, g: &Game, k: usize, p: &Plot) {
    let Some(b) = p.building else { return };
    if b.ruin || p.parking || p.green {
        return;
    }
    if b.kind == BKind::Farmstead && g.crop(k) != era_world::farms::Crop::Farmstead {
        return;
    }
    let Some(mod_base) = model(p, g.year()) else { return };
    let wide = b.wide > 1;
    let drawn = garage_drive(g, k, &b, mod_base).map_or(mod_base, |(h, _)| Model::Driven(h));
    let mf = model_front(drawn);
    let wall = mf.wall.unwrap_or(if wide { [-0.88, 0.88, -0.34, 0.28] } else { [-0.30, 0.30, -0.24, 0.20] });
    let yaw = p.yaw();
    let fwd = p.face;
    let rx3 = rot_y([1.0, 0.0, 0.0], yaw);
    let right = [rx3[0], rx3[2]];
    let u0 = dot(sub(p.front[0], p.centre), right);
    let u1 = dot(sub(p.front[1], p.centre), right);
    let (f_left, f_right, u_min, u_max) = if u0 <= u1 { (p.front[0], p.front[1], u0, u1) } else { (p.front[1], p.front[0], u1, u0) };
    let local = |lx: f32, lz: f32| add(p.centre, add(mul(right, lx), mul(fwd, lz)));
    let front_at = |lx: f32| {
        if u_max - u_min > 0.1 {
            let t = ((lx - u_min) / (u_max - u_min)).clamp(0.0, 1.0);
            add(lerp(f_left, f_right, t), mul(fwd, 0.015))
        } else {
            local(lx, 0.515)
        }
    };
    let span_lim = |lx: f32| lx.clamp(u_min + 0.02, u_max - 0.02);
    let band = |m: &mut Mesh, x0: f32, x1: f32, z_in: f32, dy: f32, col: Rgba| {
        let (x0, x1) = (span_lim(x0.min(x1)), span_lim(x0.max(x1)));
        if x1 - x0 > 0.02 {
            draped_quad(m, g, local(x0, z_in), local(x1, z_in), front_at(x1), front_at(x0), dy, col);
        }
    };
    let year = g.year();
    let walk_col = if year < 1945 { PAVE_STONE } else { PAVE_CONC };
    let drive_col = if year < 1945 { PAVE_GRAVEL } else { PAVE_CONC };
    let path_col = if year < 1915 && matches!(drawn, Model::Cottage(..) | Model::Cabin(..)) { PAVE_PATH } else { walk_col };

    match b.zone() {
        Zone::Com => {
            let col = if matches!(drawn, Model::Retail(0..=2, ..) | Model::Diner(_) | Model::DriveIn(_)) {
                PAVE_ASPHALT
            } else if year < 1930 {
                PAVE_STONE
            } else {
                PAVE_CONC
            };
            let z_in = wall[3].clamp(0.05, 0.40) - 0.04;
            let has_internal_lot = matches!(drawn, Model::Retail(0..=2, ..));
            if has_internal_lot {
                band(m, u_min + 0.02, u_max - 0.02, 0.46, 0.0125, col);
            } else {
                band(m, wall[0].min(-0.44), wall[1].max(0.44), z_in, 0.0125, col);
            }
            if p.corner != 0 && !wide && !has_internal_lot {
                let s = if p.corner > 0 { 1.0 } else { -1.0 };
                let (sx0, sx1) = if s > 0.0 { (wall[1] - 0.02, 0.49) } else { (-0.49, wall[0] + 0.02) };
                if sx1 - sx0 > 0.04 {
                    draped_quad(m, g, local(sx0, wall[2].max(-0.38)), local(sx1, wall[2].max(-0.38)), local(sx1, wall[3].min(0.42)), local(sx0, wall[3].min(0.42)), 0.0125, col);
                }
            }
        }
        Zone::Ind => {
            let col = if year < 1925 { PAVE_SETTS } else if matches!(drawn, Model::Works(0..=2, ..)) { PAVE_ASPHALT } else { PAVE_GRAVEL };
            let z_in = wall[3].clamp(0.05, 0.40) - 0.04;
            band(m, u_min + 0.03, u_max - 0.03, z_in, 0.0125, col);
        }
        Zone::Farm => {
            band(m, -0.09, 0.09, 0.10, 0.0125, PAVE_GRAVEL);
        }
        Zone::Res => {
            let dense_urban = matches!(drawn, Model::Tenement(..) | Model::Apartment(..) | Model::Block(..) | Model::Tower(..) | Model::GardenApt(..))
                || matches!(drawn, Model::Wide(4 | 5, ..));
            if dense_urban {
                let z_in = wall[3].clamp(0.12, 0.42) - 0.03;
                band(m, wall[0].min(-0.42), wall[1].max(0.42), z_in, 0.0125, walk_col);
                for &(dx, dz, _) in &mf.doors {
                    band(m, dx - 0.06, dx + 0.06, (dz - 0.01).min(0.42), 0.015, PAVE_STONE);
                }
                return;
            }
            if matches!(drawn, Model::Rowhouse(..) | Model::Victorian(..) | Model::Townhouse(..) | Model::MillHouse(1, ..)) {
                if mf.doors.is_empty() {
                    band(m, -0.06, 0.06, wall[3].clamp(0.10, 0.40), 0.015, walk_col);
                } else {
                    for &(dx, dz, _) in &mf.doors {
                        band(m, dx - 0.04, dx + 0.04, (dz - 0.01).min(0.42), 0.015, walk_col);
                    }
                }
                return;
            }
            // Single-family home: walk-up path from primary front door + driveway.
            let (dx, dz) = mf.doors.first().map(|d| (d.0, d.1)).unwrap_or((0.5 * (wall[0] + wall[1]), wall[3]));
            let pz = (dz - 0.01).clamp(0.06, 0.42);
            let hw = if wide { 0.06 } else { 0.042 };
            band(m, dx - hw, dx + hw, pz, 0.015, path_col);
            let lz1 = (pz + 0.08).min(0.46);
            draped_quad(m, g, local(dx - hw * 1.45, pz), local(dx + hw * 1.45, pz), local(dx + hw * 1.45, lz1), local(dx - hw * 1.45, lz1), 0.015, path_col);

            if let Some((_, gx)) = garage_drive(g, k, &b, mod_base) {
                band(m, gx - 0.065, gx + 0.065, 0.45, 0.0125, drive_col);
            } else if drawn.build().own_parking {
                // Model draws its own internal driveway/garage approach to ~0.48: bridge cleanly to street curb.
                band(m, 0.08, 0.45, 0.45, 0.0125, drive_col);
            } else if year >= 1920 && !wide {
                // Standard plot home in motor age: add a neat side driveway on whichever side has room.
                let (wx0, wx1) = (wall[0], wall[1]);
                let cottage_tree_right = matches!(drawn, Model::Cottage(..));
                let (dx0, dx1) = if 0.46 - wx1 >= 0.16 && !cottage_tree_right {
                    ((wx1 + 0.03).clamp(0.16, 0.30), (wx1 + 0.17).min(0.44))
                } else if wx0 + 0.46 >= 0.16 {
                    ((wx0 - 0.17).max(-0.44), (wx0 - 0.03).clamp(-0.30, -0.16))
                } else if 0.46 - wx1 >= 0.14 {
                    ((wx1 + 0.02).clamp(0.08, 0.24), (wx1 + 0.15).min(0.24))
                } else {
                    (0.0, 0.0)
                };
                if dx1 - dx0 >= 0.10 {
                    band(m, dx0, dx1, 0.04, 0.0125, drive_col);
                }
            }
        }
    }
}

/// Draped aprons, forecourts and walk-up paths for placed services so fire
/// stations, schools, police stations, hospitals and civic landmarks connect
/// smoothly into their streets and grounds.
fn service_frontage(m: &mut Mesh, g: &Game, services: &[usize]) {
    use era_world::services::Service;
    let year = g.year();
    let walk_col = if year < 1945 { PAVE_STONE } else { PAVE_CONC };
    let apron_col = if year < 1925 { PAVE_SETTS } else { PAVE_CONC };

    for s in services.iter().map(|&k| &g.services[k]) {
        if era_world::parks::is_area(s.kind) {
            crate::bigparks::park_ground(m, g, s);
            continue;
        }
        if matches!(s.kind, Service::Airport | Service::Airfield | Service::Park | Service::HistoricDistrict | Service::Port | Service::Lighthouse | Service::CountyFair | Service::DriveIn | Service::Stadium | Service::WaterTower) {
            continue;
        }
        let yaw = s.yaw();
        let fwd = s.face;
        let rx3 = rot_y([1.0, 0.0, 0.0], yaw);
        let right = [rx3[0], rx3[2]];
        let pt = |base: P, lx: f32, lz: f32| add(base, add(mul(right, lx), mul(fwd, lz)));
        let sq = s.squares();
        let quad_in = |m: &mut Mesh, base: P, x0: f32, z0: f32, x1: f32, z1: f32, dy: f32, col: Rgba| {
            draped_quad(m, g, pt(base, x0, z0), pt(base, x1, z0), pt(base, x1, z1), pt(base, x0, z1), dy, col);
        };

        if s.kind.sized() && s.size > 0 {
            // The big ones have their grounds to the pavement: just the way in.
            let half = 0.5 * s.kind.footprint(s.size).1;
            if !era_world::services::by_rail(s.kind) {
                quad_in(m, s.centre(), -0.3, half - 0.04, 0.3, half + 0.015, 0.0145, walk_col);
            }
            continue;
        }
        match s.kind {
            Service::Fire => {
                // Wide flared engine-bay apron straight to the street + tower entry walk.
                draped_quad(m, g, pt(sq[0], -0.42, 0.24), pt(sq[0], 0.24, 0.24), pt(sq[0], 0.28, 0.515), pt(sq[0], -0.46, 0.515), 0.0125, apron_col);
                quad_in(m, sq[0], 0.24, 0.24, 0.36, 0.515, 0.0145, walk_col);
            }
            Service::School => {
                // Front terrace + wide entrance walk + path connecting over to the playing field.
                quad_in(m, sq[0], -0.36, 0.18, 0.36, 0.32, 0.014, walk_col);
                quad_in(m, sq[0], -0.18, 0.30, 0.18, 0.515, 0.0145, walk_col);
                if sq.len() >= 2 {
                    let dir_to_field = dot(sub(sq[1], sq[0]), right);
                    if dir_to_field > 0.0 {
                        quad_in(m, sq[0], 0.34, 0.18, 1.05, 0.30, 0.014, walk_col);
                    } else {
                        quad_in(m, sq[0], -1.05, 0.18, -0.34, 0.30, 0.014, walk_col);
                    }
                }
            }
            Service::Police => {
                quad_in(m, sq[0], -0.16, 0.20, 0.16, 0.515, 0.0145, walk_col);
                quad_in(m, sq[0], 0.20, -0.06, 0.46, 0.515, 0.0125, apron_col);
            }
            Service::Hospital | Service::Sanatorium => {
                let base = if s.sanatorium { s.centre() } else { sq[0] };
                quad_in(m, base, -0.20, 0.26, 0.20, 0.515, 0.0145, walk_col);
                quad_in(m, base, 0.18, 0.14, 0.46, 0.515, 0.0125, apron_col);
                if !s.sanatorium && sq.len() >= 2 {
                    let dir_to_g = dot(sub(sq[1], sq[0]), right);
                    if dir_to_g > 0.0 {
                        quad_in(m, sq[0], 0.40, 0.22, 1.05, 0.34, 0.014, walk_col);
                    } else {
                        quad_in(m, sq[0], -1.05, 0.22, -0.40, 0.34, 0.014, walk_col);
                    }
                }
            }
            Service::Depot => {
                // Passenger station forecourt: stone/concrete walk & paved drop-off apron.
                quad_in(m, sq[0], -0.20, 0.28, 0.20, 0.515, 0.0150, walk_col);
                quad_in(m, sq[0], -0.46, 0.28, 0.46, 0.515, 0.0130, apron_col);
            }
            Service::FreightDepot => {
                // Gravel/asphalt freight truck loading apron across the street front.
                quad_in(m, sq[0], -0.48, 0.18, 0.48, 0.515, 0.0130, PAVE_GRAVEL);
            }
            Service::Waterworks | Service::SewageWorks | Service::GrainElevator => {
                quad_in(m, sq[0], -0.26, 0.14, 0.26, 0.515, 0.0125, PAVE_GRAVEL);
            }
            Service::Courthouse | Service::Museum => {
                quad_in(m, s.centre(), -0.32, 0.24, 0.32, 0.515, 0.0145, walk_col);
            }
            Service::GrandStation | Service::OperaHouse | Service::MoviePalace | Service::College => {
                let d_half = 0.5 * s.kind.depth();
                quad_in(m, s.centre(), -0.45, d_half - 0.16, 0.45, d_half + 0.015, 0.0145, walk_col);
            }
            Service::Power | Service::SteelWorks => {
                let d_half = 0.5 * s.kind.depth();
                quad_in(m, s.centre(), -0.35, d_half - 0.22, 0.35, d_half + 0.015, 0.0125, PAVE_GRAVEL);
            }
            Service::Garage => {
                let d_half = 0.5 * s.kind.depth();
                quad_in(m, s.centre(), -0.42, d_half - 0.1, 0.42, d_half + 0.015, 0.0125, apron_col);
            }
            _ => {}
        }
    }
}

/// Plots: zoned ones staked out, every built plot and service fitted with
/// terrain-draped frontage (paths, driveways, forecourts and aprons), and with
/// `all`, every bare plot's outline (while zoning).
pub fn plots(g: &Game, all: bool) -> Mesh {
    let mut m = Mesh::new();
    for b in lot_blocks(g, all, 0) {
        m.append(&b.mesh(g, all), 0.0, [0.0; 3]);
    }
    m
}

/// A block of the map's lots (`crate::chunks::land_of`), drawn as one
/// mesh; or (`at` None) the edges of the town and its historic district.
pub struct LotBlock {
    pub at: Option<crate::chunks::ChunkId>,
    /// Changes when what's drawn does.
    pub key: u64,
    /// Whether anything in it stands up enough to cast a shadow: stakes,
    /// the posts of the town line.
    pub casts: bool,
    plots: Vec<usize>,
    services: Vec<usize>,
}

impl LotBlock {
    pub fn mesh(&self, g: &Game, all: bool) -> Mesh {
        match self.at {
            Some(_) => plots_of(g, all, &self.plots, &self.services),
            None => town_edges(g),
        }
    }
}

/// A hash to eat numbers into, and whatever's hashable.
pub(crate) struct Eat(u64);

impl std::hash::Hasher for Eat {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_u64(b as u64));
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(23);
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
    fn write_isize(&mut self, v: isize) {
        self.write_u64(v as u64);
    }
}

impl Eat {
    pub(crate) fn new(seed: u64) -> Eat {
        Eat(0xcbf2_9ce4_8422_2325 ^ seed)
    }

    pub(crate) fn at(&mut self, p: P) {
        use std::hash::Hasher;
        self.write_u64(p[0].to_bits() as u64 | ((p[1].to_bits() as u64) << 32));
    }
}

/// The blocks `plots` draws, each with a key to what it shows (`ground`: a
/// key to the map's ground).
pub fn lot_blocks(g: &Game, all: bool, ground: u64) -> Vec<LotBlock> {
    use std::hash::{Hash, Hasher};
    let mut at: std::collections::BTreeMap<crate::chunks::ChunkId, (Vec<usize>, Vec<usize>)> = Default::default();
    for (k, p) in g.plots.iter().enumerate() {
        at.entry(crate::chunks::land_of(p.centre[0], p.centre[1])).or_default().0.push(k);
    }
    for (k, s) in g.services.iter().enumerate() {
        let c = s.centre();
        at.entry(crate::chunks::land_of(c[0], c[1])).or_default().1.push(k);
    }
    let at: Vec<_> = at.into_iter().collect();
    let year = g.year();
    // The years the pavings change.
    let paving = [1915, 1920, 1925, 1930, 1945].iter().filter(|&&y| year >= y).count();
    let bare = all.then(|| 1 + snowy(g) as u64);
    let mut out: Vec<LotBlock> = era_world::par::map(at.len(), 4, |i| {
        let (id, (plots, services)) = &at[i];
        let mut h = Eat::new(paving as u64);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for &k in plots {
            let p = &g.plots[k];
            match (p.zone, p.building) {
                (None, None) => match bare {
                    Some(b) => h.write_u64(b),
                    None => continue,
                },
                (Some(z), None) => h.write_u64(8 + z as u64),
                (_, Some(b)) => {
                    let m = model(p, year);
                    (m, b.kind as u8, b.zone() as u8, b.wide, b.ruin, p.parking, p.green, p.corner as u8).hash(&mut h);
                    (m.and_then(|m| garage_drive(g, k, &b, m)).is_some(), g.crop(k) == era_world::farms::Crop::Farmstead).hash(&mut h);
                }
            }
            for &q in p.poly.iter().chain(&p.front).chain([&p.centre, &p.face]) {
                h.at(q);
            }
            for q in &p.poly {
                (lo, hi) = ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]);
            }
        }
        for s in services.iter().map(|&k| &g.services[k]) {
            (s.kind as u8, s.size, s.sanatorium).hash(&mut h);
            // A city park's paths go by its era's look.
            if era_world::parks::is_area(s.kind) {
                crate::models::park_look(g.tech_for(era_world::services::Service::Park)).hash(&mut h);
            }
            for q in s.corners {
                h.at(q);
                (lo, hi) = ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]);
            }
            h.at(s.face);
        }
        // The ground they lie on.
        let f = g.map.ground.drawn();
        if lo[0] <= hi[0] {
            const OVER: f32 = 1.5;
            let cell = |v: f32, n: usize| ((v / f.step).max(0.0) as usize).min(n - 1);
            let (x0, x1) = (cell(lo[0] - OVER, f.nx), cell(hi[0] + OVER + f.step, f.nx));
            for y in cell(lo[1] - OVER, f.ny)..=cell(hi[1] + OVER + f.step, f.ny) {
                for v in &f.v[y * f.nx + x0..=y * f.nx + x1] {
                    h.write_u64(v.to_bits() as u64);
                }
            }
        }
        let casts = plots.iter().any(|&k| g.plots[k].zone.is_some() && g.plots[k].building.is_none());
        LotBlock { at: Some(*id), key: h.finish(), casts, plots: plots.clone(), services: services.clone() }
    });
    let mut h = Eat::new(ground);
    h.write_u64(crate::ways::key(g));
    h.write_u64(g.land.all as u64);
    for r in &g.land.rects {
        h.at(r[0]);
        h.at(r[1]);
    }
    for p in g.plots.iter().filter(|p| p.historic) {
        p.poly.iter().chain(&p.front).for_each(|&q| h.at(q));
    }
    out.push(LotBlock { at: None, key: h.finish(), casts: true, plots: Vec::new(), services: Vec::new() });
    out
}

/// These plots and services, as `plots` draws them.
fn plots_of(g: &Game, all: bool, plots: &[usize], services: &[usize]) -> Mesh {
    let mut m = Mesh::new();
    for &k in plots {
        let p = &g.plots[k];
        let c = centroid(&p.poly);
        let n = p.poly.len();
        match (p.zone, p.building) {
            (Some(z), None) => {
                let col = zone_colour(z);
                for j in 0..n {
                    let (a, b) = (p.poly[j], p.poly[(j + 1) % n]);
                    outline(&mut m, g, lerp(a, c, 0.03), lerp(b, c, 0.03), c, 0.03, col);
                    // A stake at each corner.
                    let q = lerp(a, c, 0.05);
                    let y = ground_y(&g.map, q[0], q[1]);
                    m.block([q[0] - 0.012, y, q[1] - 0.012], [q[0] + 0.012, y + 0.08, q[1] + 0.012], darken(col, 0.8));
                }
            }
            (_, Some(_)) => plot_frontage(&mut m, g, k, p),
            (None, None) if all => {
                for j in 0..n {
                    let (a, b) = (p.poly[j], p.poly[(j + 1) % n]);
                    outline(&mut m, g, lerp(a, c, 0.03), lerp(b, c, 0.03), c, 0.018, if snowy(g) { BARE_IN_SNOW } else { BARE });
                }
            }
            _ => {}
        }
    }
    service_frontage(&mut m, g, services);
    m
}

/// The edges of the historic district, and the town line.
fn town_edges(g: &Game) -> Mesh {
    let mut m = Mesh::new();
    historic_edges(&mut m, g);
    // The town line: posts and a rope along the edge of its land, and a
    // painted band just inside it, red-brown to read on grass and on snow;
    // open where a road or the railway crosses it.
    let on_way = |q: P| g.net.nearest_on(q, 1.2, |_| true).is_some_and(|(s, _, _, d)| !g.net.raised(s) && d < g.net.segs[s].way.half() + 0.1);
    for [a, b] in g.town_line() {
        let n = (dist(a, b) / 1.0).round().max(1.0) as usize;
        for k in 0..=n {
            let q = lerp(a, b, k as f32 / n as f32);
            if g.map.wet(q) || on_way(q) {
                continue;
            }
            let y = ground_y(&g.map, q[0], q[1]);
            m.block([q[0] - 0.02, y, q[1] - 0.02], [q[0] + 0.02, y + 0.16, q[1] + 0.02], TOWN_LINE);
            if k < n {
                let r = lerp(a, b, (k as f32 + 1.0) / n as f32);
                if !g.map.wet(r) && !on_way(r) && !on_way(lerp(q, r, 0.5)) {
                    let yr = ground_y(&g.map, r[0], r[1]);
                    let d = norm(sub(r, q));
                    let s = mul(left(d), 0.006);
                    let (p0, p1) = (add(q, s), sub(q, s));
                    let (p2, p3) = (sub(r, s), add(r, s));
                    m.quad_out([p0[0], y + 0.12, p0[1]], [p1[0], y + 0.12, p1[1]], [p2[0], yr + 0.12, p2[1]], [p3[0], yr + 0.12, p3[1]], TOWN_LINE, [q[0], y - 1.0, q[1]]);
                    // The band, on the town's side.
                    let mid = lerp(q, r, 0.5);
                    let inward = if g.owns(add(mid, mul(left(d), 0.3))) { left(d) } else { mul(left(d), -1.0) };
                    let (qi, ri) = (add(q, mul(inward, TOWN_BAND)), add(r, mul(inward, TOWN_BAND)));
                    let yb = |p: P| ground_y(&g.map, p[0], p[1]) + 0.015;
                    m.quad_out([q[0], yb(q), q[1]], [r[0], yb(r), r[1]], [ri[0], yb(ri), ri[1]], [qi[0], yb(qi), qi[1]], TOWN_LINE, [mid[0], yb(mid) - 1.0, mid[1]]);
                }
            }
        }
    }
    m
}

/// A historic district's edge: a dashed plum line just inside its plots'
/// sides and backs, where the next plot isn't in it (the street bounds it
/// in front).
fn historic_edges(m: &mut Mesh, g: &Game) {
    let hist: Vec<&Plot> = g.plots.iter().filter(|p| p.historic).collect();
    let painted = |q: P| hist.iter().any(|p| dist(p.centre, q) < 3.0 && era_world::plots::inside(&p.poly, q));
    for p in &hist {
        let c = centroid(&p.poly);
        let n = p.poly.len();
        for k in 0..n {
            let (a, b) = (p.poly[k], p.poly[(k + 1) % n]);
            let front = |q: P| p.front.iter().any(|&f| dist(f, q) < 0.03);
            if front(a) && front(b) {
                continue;
            }
            let mid = lerp(a, b, 0.5);
            let mut out = left(norm(sub(b, a)));
            if dot(sub(c, mid), out) > 0.0 {
                out = mul(out, -1.0);
            }
            if [0.06, 0.2].iter().any(|&d| painted(add(mid, mul(out, d)))) {
                continue;
            }
            let (a, b) = (lerp(a, c, 0.03), lerp(b, c, 0.03));
            let len = dist(a, b);
            let dashes = (len / HISTORIC_DASH).round().max(1.0) as usize;
            for d in 0..dashes {
                let t0 = d as f32 / dashes as f32;
                let t1 = t0 + 0.6 / dashes as f32;
                edge(m, g, lerp(a, b, t0), lerp(a, b, t1), c, 0.05, HISTORIC_LINE);
            }
        }
    }
}

/// The historic district's line: plum paint (apart from the zones' and
/// the town line's colours), in dashes this long (with their gaps).
pub const HISTORIC_LINE: Rgba = with([0.68, 0.22, 0.64, 1.0], mat::PAINT);
const HISTORIC_DASH: f32 = 0.2;

/// The posts, rope and band of the town line: a surveyor's red-brown,
/// painted (snow doesn't settle on it, so it reads in winter too).
const TOWN_LINE: Rgba = with([0.70, 0.27, 0.12, 1.0], mat::PAINT);
/// How wide the band is, inside the line (units).
const TOWN_BAND: f32 = 0.22;

/// A key that changes whenever what `plots` draws does.
pub fn key(g: &Game, all: bool) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ all as u64;
    let mut eat = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100_0000_01b3);
    };
    eat(g.plots.len() as u64);
    eat(g.services.len() as u64 * 7919);
    // A mall dying, redeveloped or a service refitted changes its look.
    eat(g.mall_dead() as u64);
    for s in &g.services {
        eat(s.kind as u64 * 31 + s.tech as u64);
    }
    eat(g.offers.fair_until.is_some() as u64);
    eat(snowy(g) as u64);
    eat(((g.year() >= 1915) as u64) | (((g.year() >= 1920) as u64) << 1) | (((g.year() >= 1925) as u64) << 2) | (((g.year() >= 1930) as u64) << 3) | (((g.year() >= 1945) as u64) << 4));
    eat(g.land.all as u64);
    for r in &g.land.rects {
        for v in [r[0][0], r[0][1], r[1][0], r[1][1]] {
            eat(v.to_bits() as u64);
        }
    }
    for s in &g.net.segs {
        eat((s.tram as u64) | ((s.bus as u64) << 1));
    }
    for p in &g.plots {
        eat(p.centre[0].to_bits() as u64 ^ ((p.centre[1].to_bits() as u64) << 32));
        eat(p.zone.map(|z| z as u64 + 1).unwrap_or(0) + 8 * p.historic as u64);
        eat(p.building.map(|b| b.kind as u64 * 16 + b.wide as u64 + ((b.loft as u64) << 10) + ((b.rooming as u64) << 11)).unwrap_or(99));
    }
    h
}

/// Where trees mayn't stand: on the ways and on zoned or built plots.
pub fn clear_mask(g: &Game) -> era_world::ground::Field {
    let mut f = g.way_mask(0.12);
    let polys = g.plots.iter().filter(|p| p.cleared()).map(|p| p.poly.as_slice()).chain(g.services.iter().map(|s| s.corners.as_slice()));
    for poly in polys {
        let (mut lo, mut hi) = (poly[0], poly[0]);
        for q in poly {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        f.each_near(lo, hi, 0.5, |q, v| {
            if era_world::ground::poly_distance(poly, q) < 0.3 {
                *v = 1.0;
            }
        });
    }
    f
}

/// Whether a station is drawn turned round so its platform faces the
/// railway: one from an older save, placed by its road, with the track on
/// its street side (one placed now always backs onto the track).
fn turned_to_track(g: &Game, s: &era_world::services::Site) -> bool {
    if !era_world::services::by_rail(s.kind) {
        return false;
    }
    let c = s.centre();
    g.net.nearest_on(c, era_world::rail::DEPOT_TRACK + 0.5, |x| x.way == era_world::net::Way::Rail).is_some_and(|(_, _, q, _)| dot(sub(q, c), s.face) > 0.0)
}

/// Whether the town's industry is active enough to keep freight yards busy.
pub(crate) fn rail_yard_active(g: &Game) -> bool {
    let ind_jobs: u32 = g.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == era_world::plots::Zone::Ind).map(|b| b.occ as u32).sum();
    ind_jobs >= 30 || g.services.iter().any(|x| x.kind == era_world::services::Service::SteelWorks && x.staff > 0)
}

/// Real rolling-stock `Model::Boxcar` instances standing on a freight yard's sidings,
/// reflecting the era (steam freight -> diesel -> intermodal containers/auto racks) and
/// the town's current weekly industrial activity (busy boom vs sparse Depression/post-industrial).
fn rail_yard_cars(g: &Game, s: &era_world::services::Site, mi: &Instance, yard_era: u8) -> Vec<Instance> {
    let mut out = Vec::new();
    let ind_jobs: u32 = g.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == era_world::plots::Zone::Ind).map(|b| b.occ as u32).sum();
    let steel = g.services.iter().any(|x| x.kind == era_world::services::Service::SteelWorks && x.staff > 0);
    let activity = ind_jobs + if steel { 80 } else { 0 };
    // Siding slots in true-scale yard local coordinates (middle siding z = +0.02, south z = -0.22)
    let slots: [(f32, f32); 6] = [
        (-0.40, 0.02),
        (0.14, 0.02),
        (0.68, 0.02),
        (-0.10, -0.22),
        (0.44, -0.22),
        (-0.96, 0.26), // occasional parked cut on west lead when very busy
    ];
    let want: usize = if yard_era == 3 {
        // Quiet post-industrial yard: at most 1 weathered car left on sidings.
        if activity > 10 { 1 } else { 0 }
    } else if activity >= 180 {
        5
    } else if activity >= 90 {
        4
    } else if activity >= 35 {
        3
    } else {
        2
    };
    let palette: &[u8] = match yard_era {
        0 => &[0, 1, 2, 3, 4, 11],       // Steam: boxcar, reefer, coal hopper, tank, lumber flat, caboose
        1 => &[0, 2, 3, 5, 6, 11],       // Diesel: boxcar, hopper, tank, steel coil gondola, grain hopper, caboose
        2 => &[7, 8, 6, 3, 5, 0],        // Intermodal: double-stack wells, auto rack, grain hopper, tank, coil, boxcar
        _ => &[0, 2, 6],                 // Quiet: stray older freight cars
    };
    let seed = (g.week / 2) as usize ^ ((s.centre()[0] * 17.0) as usize).wrapping_mul(31);
    let (sn, cs) = mi.yaw.sin_cos();
    let car_yaw = mi.yaw + std::f32::consts::FRAC_PI_2;
    for k in 0..want.min(slots.len()) {
        let (lx, lz) = slots[(k + seed % 2) % slots.len()];
        // Skip the lead track slot if we aren't at peak load so the switcher has full run
        if lz > 0.20 && want < 5 {
            continue;
        }
        let kind = palette[(seed + k * 3) % palette.len()];
        let wx = mi.pos[0] + cs * lx + sn * lz;
        let wz = mi.pos[2] - sn * lx + cs * lz;
        let wy = mi.pos[1] + 0.036;
        out.push(Instance::new(Model::Boxcar(kind), [wx, wy, wz], car_yaw));
    }
    out
}

/// Waiting commuters/travellers on a station's platform, facing the tracks.
fn depot_riders(g: &Game, s: &era_world::services::Site, main: &Instance) -> Vec<Instance> {
    let mut out = Vec::new();
    let pop = g.population();
    let base = match s.tech {
        0 => 2,
        1..=3 => 3,
        _ => 4,
    };
    let count = if pop >= 1200 {
        (base + 2).min(6)
    } else if pop >= 300 {
        (base + 1).min(5)
    } else {
        base
    };
    let era = crate::models::car_era(g.year());
    let (sn, cs) = main.yaw.sin_cos();
    let seed = (g.week as usize).wrapping_mul(13) ^ (s.centre()[0] as usize * 7);
    for k in 0..count {
        let lx = -0.34 + 0.68 * ((k as f32 + 0.5) / count as f32);
        let lz = -0.34 - 0.04 * ((k % 2) as f32);
        let wx = main.pos[0] + cs * lx + sn * lz;
        let wz = main.pos[2] - sn * lx + cs * lz;
        let look = era * 4 + ((seed + k * 3) % 4) as u8;
        let ped = Instance::new(Model::Pedestrian(look * crate::models::PED_FRAMES), [wx, main.pos[1] + 0.048, wz], main.yaw + std::f32::consts::PI);
        out.push(ped);
    }
    out
}

/// All drawn instances for a single service/landmark site (used both by
/// `services()` for built sites and by `offer_ghost()` so offer previews match
/// the built landmark's exact model, seating, grounds and orientation).
pub fn service_instances(g: &Game, s: &era_world::services::Site) -> Vec<Instance> {
    use crate::models::{GROUNDS_FIELD, GROUNDS_GREEN, GROUNDS_PARKING};
    use era_world::services::Service;
    // A city park, drawn whole (`bigparks`).
    if era_world::parks::is_area(s.kind) {
        return crate::bigparks::park_instances(g, s);
    }
    let mut out = Vec::new();
    let sq = s.squares();
    // (Asked of rail yards alone: it goes through every mill in town.)
    let yard_era = if s.kind == Service::RailYard { crate::models::rail_yard_era(g.year(), rail_yard_active(g)) } else { 0 };
    let civic_era = match s.tech {
        0..=1 => 0,
        2..=3 => 1,
        4 => 2,
        _ => 3,
    };
    let m = match s.kind {
        Service::Police => Model::Police(civic_era),
        Service::Fire => Model::FireStation(civic_era),
        Service::School => Model::School,
        Service::Park => Model::Park(crate::models::park_look(s.tech), 0),
        Service::Hospital => Model::Hospital,
        Service::Depot => Model::Depot(match s.tech {
            0 => 0,
            1..=3 => 1,
            _ => 2,
        }),
        Service::FreightDepot => Model::FreightDepot(match s.tech {
            0 => 0,
            1..=3 => 1,
            _ => 2,
        }),
        Service::Waterworks => Model::Waterworks(s.tech.min(2)),
        Service::SewageWorks => Model::SewageWorks,
        Service::GrainElevator => Model::GrainElevator((g.year() >= 1915) as u8),
        Service::Mall => Model::Mall(g.mall_dead() as u8),
        Service::TownCentre => Model::TownCentre,
        Service::SteelWorks => Model::SteelWorks,
        Service::RailYard => Model::RailYard(yard_era),
        Service::Asylum => Model::Asylum,
        Service::Fairground => Model::Fairground,
        Service::College => Model::College(s.tech.clamp(1, 6)),
        Service::Port => Model::Port(if g.year() < 1920 && s.tech < 2 { 0 } else if g.year() < 1965 && s.tech < 4 { 1 } else { 2 }),
        Service::Power => Model::Plant(s.tech.min(crate::models::PLANT_KINDS - 1)),
        Service::Airport => Model::Field(era_world::air::airport_look(s.tech)),
        Service::Airfield => Model::Field(4),
        Service::GrandStation => Model::GrandStation,
        Service::Courthouse => Model::Courthouse,
        Service::WaterTower => Model::WaterTower,
        Service::OperaHouse => Model::OperaHouse,
        Service::Museum => Model::Museum((g.draw_of(s.kind) >= 1.1) as u8),
        Service::MoviePalace => Model::MoviePalace((g.draw_of(s.kind) < 0.5) as u8),
        Service::CountyFair => Model::CountyFair,
        Service::Sanatorium => Model::Sanatorium(0),
        Service::DriveIn => Model::DriveInTheater((g.draw_of(s.kind) < 0.5) as u8),
        Service::Stadium => Model::Stadium,
        Service::Lighthouse => Model::Lighthouse,
        Service::HistoricDistrict => Model::HistoricMarker,
        Service::Garage => Model::ParkingGarage((g.year() >= era_world::era::POSTWAR_YEAR) as u8),
        Service::RailPlatform => Model::RailPlatform(match s.tech {
            0 => 0,
            1..=3 => 1,
            _ => 2,
        }),
        Service::FreightSiding => Model::FreightSiding(match s.tech {
            0 => 0,
            1..=3 => 1,
            _ => 2,
        }),
        Service::DockBerth => Model::DockBerth(if g.year() < 1920 { 0 } else if g.year() < 1965 { 1 } else { 2 }),
        Service::DockWarehouse => Model::DockWarehouse(if g.year() < 1920 { 0 } else if g.year() < 1965 { 1 } else { 2 }),
        Service::AirportWing => Model::AirportWing((g.year() >= 1955) as u8),
        Service::AirportRunway => Model::AirportRunway((g.year() >= 1950) as u8),
        // (Drawn whole above.)
        Service::CityPark | Service::Plaza | Service::Playground | Service::BallFields => return out,
    };
    let m = if s.sanatorium { Model::Sanatorium(1) } else { m };
    // The middle and large sizes have buildings of their own, over the
    // whole site.
    let sized = s.kind.sized() && s.size > 0 && !s.sanatorium;
    let m = match crate::models::bigserv::KINDS.iter().position(|&k| k == s.kind) {
        Some(k) if sized => Model::Big(k as u8, s.size.min(2), crate::models::bigserv::look(s, g.year())),
        _ => m,
    };
    if matches!(s.kind, Service::Airport | Service::Airfield) {
        out.extend(airport(g, s));
        return out;
    }
    let at = |p: P| [p[0], ground_y(&g.map, p[0], p[1]), p[1]];
    if s.kind.is_annex() && s.kind != Service::DockBerth {
        let c = s.centre();
        let (w, d) = (s.kind.width(), s.kind.depth());
        let mut mi = Instance::new(m, at(c), s.yaw());
        mi.scale = [w, 1.0, d];
        stand_service(&mut mi, g, s, &s.corners);
        out.push(mi);
        return out;
    }
    // A mall or town centre spreads over its whole site, its car park
    // (or square) on the ground under it.
    if matches!(s.kind, Service::Mall | Service::TownCentre | Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground | Service::College | Service::Power | Service::Garage) || s.kind.is_landmark() || s.sanatorium || sized {
        let c = s.centre();
        let (w, d) = s.kind.footprint(s.size);
        let grounds = match m {
            Model::Mall(0) => Some(crate::models::GROUNDS_MALL_LOT),
            Model::Mall(_) => Some(crate::models::GROUNDS_DEAD_LOT),
            Model::TownCentre => Some(crate::models::GROUNDS_PLAZA),
            Model::SteelWorks => Some(crate::models::GROUNDS_YARD),
            Model::Fairground => Some(crate::models::GROUNDS_FAIR),
            Model::Asylum => Some(GROUNDS_GREEN),
            Model::College(_) => Some(crate::models::GROUNDS_CAMPUS),
            Model::Plant(_) => Some(crate::models::GROUNDS_WORKS),
            Model::GrandStation | Model::OperaHouse | Model::MoviePalace(_) => Some(crate::models::GROUNDS_PLAZA),
            Model::Courthouse | Model::Museum(_) => Some(GROUNDS_GREEN),
            Model::Sanatorium(_) => Some(GROUNDS_GREEN),
            _ => None,
        };
        if let Some(gk) = grounds {
            let mut gi = Instance::new(Model::Grounds(gk), at(c), s.yaw());
            gi.scale = [w, 1.0, d];
            lay_grounds(&mut gi, g, &s.corners);
            out.push(gi);
        }
        // The rail yard's tracks lie along the railway behind it.
        let mut mi = Instance::new(m, at(c), if matches!(m, Model::RailYard(_)) || turned_to_track(g, s) { s.yaw() + std::f32::consts::PI } else { s.yaw() });
        mi.scale = [w, 1.0 + 0.35 * (w.min(d) - 1.0), d];
        // A lighthouse stands on its quay, level with the street (its
        // back is out over the bank, as a port's is).
        let [f0, f1, b1, b0] = s.corners;
        let foot = if s.kind == Service::Lighthouse { vec![f0, f1, lerp(f1, b1, 0.5), lerp(f0, b0, 0.5)] } else { s.corners.to_vec() };
        stand_service(&mut mi, g, s, &foot);
        if m == Model::Fairground && g.offers.fair_until.is_none() {
            mi.tint = [0.55, 0.5, 0.45, 1.0]; // closed and decaying
        }
        // A landmark out of favour looks it; one in its heyday shines.
        if s.kind.is_landmark() {
            mi.ground[3] += WEAR_STEP * landmark_look(g.draw_of(s.kind)) as f32;
        }
        if matches!(m, Model::RailYard(_)) {
            out.extend(rail_yard_cars(g, s, &mi, yard_era));
        }
        out.push(mi);
        return out;
    }
    // A port (or a berth added to one).
    if matches!(s.kind, Service::Port | Service::DockBerth) {
        return port_instances(g, s, m).0;
    }
    // The main building on its square (a park lies draped on the ground
    // whole), and its grounds beside it.
    let main_yaw = if turned_to_track(g, s) { s.yaw() + std::f32::consts::PI } else { s.yaw() };
    let mut main = Instance::new(m, at(sq[0]), main_yaw);
    if s.kind == Service::Park {
        drape(&mut main, g);
    } else {
        stand(&mut main, g, &square_of(s, 0, sq.len()));
    }
    if s.kind == Service::Depot {
        out.extend(depot_riders(g, s, &main));
    }
    out.push(main);
    if let Some(&q) = sq.get(1) {
        let k = match s.kind {
            Service::School => GROUNDS_FIELD,
            Service::Hospital if g.year() >= 1950 => GROUNDS_PARKING,
            _ => GROUNDS_GREEN,
        };
        let mut gi = Instance::new(Model::Grounds(k), at(q), s.yaw());
        lay_grounds(&mut gi, g, &square_of(s, 1, sq.len()));
        out.push(gi);
    }
    out
}

/// How far along from the middle of a port (or a berth) its two finger
/// piers are, as a share of its width; the sheds' doors face them.
const PIER: f32 = 0.22;

/// A port, or a berth added to one: its transit sheds on the street, its
/// quay out to the water, its finger piers (reaching further out as it
/// grows), and the ships moored there; and how it lies, for those who
/// work it (`dock`). `m`: its main model.
fn port_instances(g: &Game, s: &era_world::services::Site, m: Model) -> (Vec<Instance>, Option<crate::dock::Berth>) {
    use crate::models::GROUNDS_QUAY;
    use era_world::services::Service;
    let mut out = Vec::new();
    let away = mul(s.face, -1.0);
    let along = norm(sub(s.corners[1], s.corners[0]));
    let w = dist(s.corners[0], s.corners[1]);
    let depth = dist(s.corners[0], s.corners[3]);
    let reach = depth + era_world::services::PORT_WATER + 0.5;
    let water_y = crate::terrain::WATER_Y;
    let era: u8 = if s.kind == Service::Port {
        if g.year() < 1920 && s.tech < 2 { 0 } else if g.year() < 1965 && s.tech < 4 { 1 } else { 2 }
    } else if g.year() < 1920 {
        0
    } else if g.year() < 1965 {
        1
    } else {
        2
    };

    // Main waterfront terminal building or dock berth crane apron.
    let [f0, f1, b1, b0] = s.corners;
    let dry_foot = [f0, f1, lerp(f1, b1, 0.5), lerp(f0, b0, 0.5)];
    let c = s.centre();
    let yaw = if s.kind == Service::Port { s.yaw() + std::f32::consts::PI } else { s.yaw() };
    let mut main = Instance::new(m, [c[0], ground_y(&g.map, c[0], c[1]), c[1]], yaw);
    main.scale = [w, 1.0, depth];
    stand_service(&mut main, g, s, &dry_foot);
    let quay_y = main.pos[1];
    out.push(main);

    // Locate the straight quay wall along the water's edge behind the site.
    let front_mid = lerp(f0, f1, 0.5);
    let probe_xs = [-0.35 * w, 0.0, 0.35 * w];
    let wet_at = |front: P| (0..=(reach * 40.0) as usize).map(|i| i as f32 * 0.025).find(|&dd| era_world::water::wet(&g.map.ground, add(front, mul(away, dd))));
    let wall = probe_xs
        .iter()
        .filter_map(|&ox| wet_at(add(front_mid, mul(along, ox))))
        .fold(None, |acc: Option<f32>, dd| Some(acc.map_or(dd, |m| m.max(dd))))
        .map(|dd| (dd - 0.04).max(depth));

    let Some(wall) = wall else {
        return (out, None);
    };

    // Quay apron extension if the water starts past the back of the site.
    if wall > depth + 0.05 {
        let mid = add(front_mid, mul(away, 0.5 * (depth + wall)));
        let mut qi = Instance::new(Model::Grounds(GROUNDS_QUAY), [mid[0], quay_y, mid[1]], s.yaw() + std::f32::consts::PI);
        qi.scale = [w, 1.0, wall - depth];
        out.push(qi);
    }

    // Determine how deep this port or berth's finger piers reach out into the water:
    // initial port starts at 1.80u (much longer than old 1.0u) and grows deeper as
    // annexes attach; each successive DockBerth extends progressively deeper (2.30u..3.40u)!
    let (annex_count, berth_rank) = if s.kind == Service::Port {
        let idx = g.services.iter().position(|o| o.kind == Service::Port && dist(o.centre(), c) < 0.1);
        let (b, wh) = idx.map(|i| g.port_annexes(i)).unwrap_or((0, 0));
        (b + wh, 0usize)
    } else {
        let mut rank = 0usize;
        for o in &g.services {
            if o.kind == Service::DockBerth && dist(o.centre(), c) < era_world::annex::PORT_ANNEX_REACH {
                if (o.centre()[0] < c[0] - 0.05) || ((o.centre()[0] - c[0]).abs() <= 0.05 && o.centre()[1] < c[1] - 0.05) {
                    rank += 1;
                }
            }
        }
        (rank + 1, rank)
    };
    let target_pier = if s.kind == Service::Port {
        (1.85 + 0.25 * annex_count as f32).min(2.60)
    } else {
        (2.70 + 0.40 * berth_rank as f32).min(3.50)
    };

    // Place two wide finger piers reaching out into open water (clamped if a narrow river).
    let pier_offs = [-PIER * w, PIER * w];
    let mut pier_len = target_pier;
    while pier_len > 1.0 {
        let ok = pier_offs.iter().all(|&ox| {
            let base = add(add(front_mid, mul(along, ox)), mul(away, wall));
            era_world::water::wet(&g.map.ground, add(base, mul(away, pier_len)))
                && era_world::water::wet(&g.map.ground, add(base, mul(away, pier_len * 0.5)))
        });
        if ok {
            break;
        }
        pier_len -= 0.25;
    }
    pier_len = pier_len.max(0.95);

    let mut heads: Vec<P> = Vec::new();
    for &ox in &pier_offs {
        let edge = add(add(front_mid, mul(along, ox)), mul(away, wall));
        let mut pier = Instance::new(Model::Jetty(era), [edge[0], quay_y - 0.03, edge[1]], s.yaw() + std::f32::consts::PI);
        pier.scale = [1.0, 1.0, pier_len];
        out.push(pier);
        heads.push(add(edge, mul(away, pier_len)));
    }

    // Moored vessels: varied freighters, oil tankers, bulk carriers, container ships & harbor tugs!
    let working = (s.kind == Service::Port && s.staff >= era_world::services::PORT_MIN_STAFF)
        || (s.kind == Service::DockBerth && s.staff > 0);
    let mut moored = None;
    if working && !heads.is_empty() {
        let site_hash = ((c[0] * 7.3).abs() as usize).wrapping_mul(31) ^ ((c[1] * 11.7).abs() as usize);
        let slot = if s.kind == Service::Port { 0 } else { berth_rank + 1 };
        let (ship_kind, ship_scale) = pick_ship_kind(g.year(), slot, site_hash);
        let beam = 0.21 * ship_scale;
        let half_len = 0.88 * ship_scale;
        let afloat = |pos: P, dir: P, hl: f32, bm: f32| {
            [-0.85f32, 0.0, 0.85].iter().all(|&t| {
                [-1.0f32, 1.0].iter().all(|&o| {
                    let q = add(add(pos, mul(dir, t * hl)), mul(left(dir), o * bm));
                    g.map.ground.inside(q) && era_world::water::wet(&g.map.ground, q)
                })
            })
        };

        let far = wall + pier_len;
        let across = add(front_mid, mul(away, far + beam + 0.08));
        // Flip bow direction alternatingly so ships along a waterfront don't all point identically.
        let heading = if (slot + site_hash) % 2 == 0 { along } else { mul(along, -1.0) };
        let (ship_p, ship_d) = if afloat(across, heading, half_len, beam) {
            (across, heading)
        } else {
            // Narrow river: moor parallel along the outer side of the first finger pier.
            let side_p = add(add(heads[0], mul(away, -0.35 * pier_len)), mul(along, -(0.30 + beam + 0.06)));
            (side_p, away)
        };
        let mut ship = Instance::new(Model::Ship(ship_kind), [ship_p[0], water_y + 0.06, ship_p[1]], ship_d[0].atan2(ship_d[1]));
        ship.scale = [ship_scale; 3];
        out.push(ship);
        moored = Some((ship_kind, ship_scale, ship_p, ship_d));

        // Second vessel berthed neatly inside the deep slip between the two finger piers:
        // harbor tugboat tending the flagship, or a secondary coastal cargo ship / barge
        // when the piers have expanded deep enough into the water!
        if g.year() >= 1895 && pier_len >= 1.65 {
            let (k2, sc2, hl2, bm2) = if s.kind == Service::Port || berth_rank % 2 == 1 || pier_len < 2.25 {
                (6u8, 1.12f32, 0.30, 0.14) // Harbor tugboat tending the ships
            } else {
                // Secondary freighter / coaster / barge tucked cleanly into the deep slip.
                let slip_kind = match g.year() {
                    ..1925 => 1u8, // Timber Cargo Barge
                    1925..1955 => if (slot + site_hash) % 2 == 0 { 0 } else { 2 }, // Coastal Steamer or Liberty Freighter
                    _ => if (slot + site_hash) % 2 == 0 { 3 } else { 4 }, // Coastal Oil Tanker or Bulk Carrier
                };
                let sc = if slip_kind <= 1 { 1.25 } else { 1.05 };
                (slip_kind, sc, 0.86 * sc, 0.21 * sc)
            };
            let p2 = add(front_mid, mul(away, wall + pier_len * 0.50));
            let d2 = if (slot + site_hash) % 2 == 0 { away } else { mul(away, -1.0) };
            let clear_slip = k2 == 6 || (hl2 * 2.0 < pier_len - 0.35 && bm2 * 2.0 < 2.0 * PIER * w - 0.60);
            if clear_slip && afloat(p2, d2, hl2, bm2) && dist(p2, ship_p) > half_len * 0.35 + hl2 * 0.35 {
                let mut ship2 = Instance::new(Model::Ship(k2), [p2[0], water_y + 0.055, p2[1]], d2[0].atan2(d2[1]));
                ship2.scale = [sc2; 3];
                out.push(ship2);
            }
        }
    }
    let half = 0.5 * depth;
    // (The sheds' doors, and the tops of the aprons: `models::ships::port`,
    // `annexes::dock_berth`.)
    let (door, deck) = match (s.kind, era) {
        (Service::Port, 2) => (-0.06, 0.045),
        (Service::Port, _) => (0.10, 0.045),
        (_, 2) => (-0.16, 0.06),
        _ => (-0.08, 0.06),
    };
    let berth = crate::dock::Berth {
        c,
        along,
        away,
        era,
        door,
        edge: half,
        wall: wall - half,
        head: wall + pier_len - half,
        deck: quay_y + deck,
        pier: quay_y + 0.03,
        piers: pier_offs,
        ship: moored,
        working,
    };
    (out, Some(berth))
}

/// How a port or a berth lies, if it's one, and there's water by it.
pub(crate) fn berth(g: &Game, s: &era_world::services::Site) -> Option<crate::dock::Berth> {
    use era_world::services::Service;
    // (Any model: only where things are is asked.)
    matches!(s.kind, Service::Port | Service::DockBerth).then(|| port_instances(g, s, Model::Port(0)).1).flatten()
}

/// Pick an era-appropriate vessel class (`Model::Ship(0..=6)`) and world scale
/// for a port or dock berth slot, cycling cleanly across freighters, oil tankers,
/// bulk carriers, and container ships as the harbor expands.
fn pick_ship_kind(year: i32, slot: usize, seed: usize) -> (u8, f32) {
    let pool: &[(u8, f32)] = if year < 1925 {
        &[(0, 1.45), (1, 1.42)]
    } else if year < 1950 {
        &[(2, 1.42), (3, 1.42), (0, 1.44)]
    } else if year < 1965 {
        &[(3, 1.44), (4, 1.42), (2, 1.42)]
    } else {
        &[(5, 1.42), (3, 1.44), (4, 1.42), (2, 1.40)]
    };
    pool[(slot + seed) % pool.len()]
}

/// The services: the main building on its first unit square, facing its
/// road, and (two wide) its grounds beside it.
pub fn services(g: &Game) -> Vec<Instance> {
    services_but(g, &[])
}

/// The services but these (still going up: `Rise::raising`).
pub fn services_but(g: &Game, but: &[usize]) -> Vec<Instance> {
    era_world::par::map(g.services.len(), 16, |k| if but.contains(&k) { Vec::new() } else { service_instances(g, &g.services[k]) }).into_iter().flatten().collect()
}

/// A power plant as `services` stands it: where its unit square's points
/// fall in the world.
fn plant_frame(g: &Game, s: &era_world::services::Site) -> impl Fn(f32, f32, f32) -> [f32; 3] {
    let c = s.centre();
    let mut mi = Instance::new(Model::Plant(0), [c[0], ground_y(&g.map, c[0], c[1]), c[1]], s.yaw());
    stand(&mut mi, g, &s.corners);
    let (y0, (sn, cs)) = (mi.pos[1], s.yaw().sin_cos());
    let (w, d) = (s.kind.width(), s.kind.depth());
    let h = 1.0 + 0.35 * (w.min(d) - 1.0);
    move |lx: f32, ly: f32, lz: f32| [c[0] + cs * w * lx + sn * d * lz, y0 + h * ly, c[1] - sn * w * lx + cs * d * lz]
}

/// Where a point of an airport's site lies: `x` along it from its middle
/// (its own +x), `d` back from the street; and its yaw.
fn field_at(g: &Game, s: &era_world::services::Site) -> (impl Fn(f32, f32) -> [f32; 3], f32) {
    let c = s.centre();
    let ys = s.yaw();
    let (sn, cs) = ys.sin_cos();
    let half = s.kind.depth() / 2.0;
    let front = lerp(s.corners[0], s.corners[1], 0.5);
    let y = ground_y(&g.map, front[0], front[1]);
    (move |x: f32, d: f32| {
        let z = half - d;
        [c[0] + cs * x + sn * z, y, c[1] - sn * x + cs * z]
    }, ys)
}

/// An airport or airfield: the field over its site, its buildings as its
/// era has them, planes waiting on the apron in their airlines' colours.
fn airport(g: &Game, s: &era_world::services::Site) -> Vec<Instance> {
    use era_world::services::Service;
    let mut out = Vec::new();
    let (at, ys) = field_at(g, s);
    let field = s.kind == Service::Airfield;
    let look = if field { 4 } else { era_world::air::airport_look(s.tech) };
    let c = s.centre();
    let mut fi = Instance::new(Model::Field(look), [c[0], ground_y(&g.map, c[0], c[1]), c[1]], ys);
    fi.scale = [s.kind.width(), 1.0, s.kind.depth()];
    lay(&mut fi, g, &s.corners);
    out.push(fi);
    let put = |m: Model, x: f32, d: f32, sc: f32, yaw: f32, out: &mut Vec<Instance>| {
        let p = at(x, d);
        let mut i = Instance::new(m, p, yaw);
        i.scale = [sc; 3];
        out.push(i);
    };
    let parts: &[(Model, f32, f32, f32)] = match look {
        0 => &[(Model::Terminal(0), -1.6, 0.3, 1.2), (Model::Hangar(0), -2.9, 0.45, 1.3), (Model::Windsock, 0.3, 0.9, 1.0)],
        1 => &[(Model::Terminal(1), -2.6, 0.34, 1.6), (Model::Hangar(1), 2.2, 0.42, 1.4), (Model::Windsock, 0.8, 0.95, 1.0)],
        2 => &[(Model::Terminal(2), -2.5, 0.36, 1.8), (Model::ControlTower, -0.6, 0.35, 1.3), (Model::Hangar(1), 2.4, 0.42, 1.4)],
        3 => &[(Model::Garage, -3.48, 0.33, 1.0), (Model::Terminal(3), -2.1, 0.36, 1.7), (Model::ControlTower, -0.5, 0.35, 1.3), (Model::Hangar(1), 2.4, 0.42, 1.4)],
        _ => &[(Model::Hangar(2), 0.9, 0.2, 1.0), (Model::Windsock, 1.8, 0.3, 0.8)],
    };
    for &(m, x, d, sc) in parts {
        put(m, x, d, sc, ys, &mut out);
    }
    if (1..=3).contains(&look) {
        // Two near-square lots side by side so parked cars keep true proportions.
        for &(cx, x0, x1) in &[(0.48f32, 0.06f32, 0.90f32), (1.32, 0.90, 1.74)] {
            let p = at(cx, 0.34);
            let mut lot = Instance::new(Model::Grounds(crate::models::GROUNDS_PARKING), p, ys);
            lot.scale = [0.82, 1.0, 0.66];
            lay(&mut lot, g, &[at2(&at, x0, 0.01), at2(&at, x1, 0.01), at2(&at, x1, 0.67), at2(&at, x0, 0.67)]);
            out.push(lot);
        }
    }
    // Planes waiting on the apron, one for each airline (light planes at
    // an airfield), heading along the field.
    let carriers: Vec<u8> = if field { vec![1, 7] } else if s.staff > 0 { g.air.carriers.clone() } else { Vec::new() };
    let era = plane_era(look);
    for (i, &id) in carriers.iter().take(3).enumerate() {
        let (x, d) = if field { (-1.6 + 0.55 * i as f32, 0.3) } else { (-3.45 + 0.95 * i as f32, 0.92) };
        out.extend(plane(at(x, d), ys + std::f32::consts::FRAC_PI_2, era, id, false));
    }
    out
}

fn at2(at: &impl Fn(f32, f32) -> [f32; 3], x: f32, d: f32) -> P {
    let p = at(x, d);
    [p[0], p[2]]
}

/// The planes an airport of this look sees.
fn plane_era(look: u8) -> u8 {
    if look >= 4 { crate::models::LIGHT_PLANE } else { look }
}

/// A plane of this era in airline `id`'s colours at p, heading `yaw`.
fn plane(p: [f32; 3], yaw: f32, era: u8, id: u8, climb: bool) -> Vec<Instance> {
    let sc = [0.55, 0.65, 0.8, 0.75, 0.38][era.min(4) as usize];
    let (tail, line) = crate::models::LIVERIES[id as usize % crate::models::LIVERIES.len()];
    (0..3u8)
        .map(|part| {
            let mut i = Instance::new(Model::Plane(era, part, climb), p, yaw);
            i.scale = [sc; 3];
            if part > 0 {
                let c = if part == 1 { tail } else { line };
                i.tint = [c[0], c[1], c[2], 1.0];
            }
            i
        })
        .collect()
}

/// Planes taking off and landing at the working airports and airfields:
/// one rolls out and climbs away, the next comes in and lands, in turn.
pub fn air_motion(g: &Game, time: f32, open: impl Fn(P) -> bool) -> Vec<Instance> {
    use era_world::services::Service;
    let mut out = Vec::new();
    for (k, s) in g.services.iter().enumerate().filter(|(_, s)| matches!(s.kind, Service::Airport | Service::Airfield) && s.staff > 0 && open(s.centre())) {
        let field = s.kind == Service::Airfield;
        let (at, ys) = field_at(g, s);
        let look = if field { 4 } else { era_world::air::airport_look(s.tech) };
        let era = plane_era(look);
        let carriers: Vec<u8> = if field { vec![3, 9] } else { g.air.carriers.clone() };
        if carriers.is_empty() {
            continue;
        }
        // Runway: where along it a plane starts its roll and lifts off.
        let (d, x0, x1, len) = if field { (0.6, -1.7, 0.4, 0.5) } else { (0.5 * (crate::models::RUNWAY.0 + crate::models::RUNWAY.1), -3.6, 1.0, 1.0) };
        let period = if field { 30.0 } else { 40.0 };
        let ph = (time / period + k as f32 * 0.37).fract();
        let east = ys + std::f32::consts::FRAC_PI_2;
        if ph < 0.45 {
            let t = ph / 0.45;
            let (x, y, climb) = if t < 0.5 {
                (x0 + (x1 - x0) * (t / 0.5).powi(2), 0.0, false)
            } else {
                let u = (t - 0.5) / 0.5;
                let v = 2.0 * (x1 - x0);
                (x1 + v * u + 3.0 * len * u * u, 2.5 * len * u.powf(1.5), u > 0.03)
            };
            let mut p = at(x, d);
            p[1] += y;
            out.extend(plane(p, east, era, carriers[0], climb));
        } else if ph < 0.95 {
            let t = (ph - 0.5).max(0.0) / 0.45;
            let (x, y) = if t < 0.55 {
                let u = t / 0.55;
                (x0 - 10.0 * len + (10.0 * len + 0.2) * u, 2.4 * len * (1.0 - u))
            } else {
                let u = (t - 0.55) / 0.45;
                (x0 + 0.2 + (x1 - x0 - 0.6) * (1.0 - (1.0 - u).powi(2)), 0.0)
            };
            let mut p = at(x, d);
            p[1] += y;
            out.extend(plane(p, east, era, carriers[1 % carriers.len()], false));
        }
    }
    out
}

/// What moves at the power plants: smoke from the stacks of those
/// burning fuel, steam over a cooling tower, the wind farm's rotors.
/// How heavy a works' smoke is in year y (1: a coal-fired steam engine's
/// black plume), lighter with electric drive (a works on the power
/// lines) and, from the clean-air laws of around 1970, a thin white
/// vapour. A steel works stays heavy longer.
fn works_smoke(y: f32, powered: bool, steel: bool) -> (f32, f32) {
    let ramp = |y0: f32, y1: f32, a: f32, b: f32| a + (b - a) * ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
    let heavy = if steel {
        if y < 1950.0 { 1.0 } else if y < 1972.0 { ramp(1950.0, 1972.0, 1.0, 0.5) } else { ramp(1972.0, 1995.0, 0.5, 0.3) }
    } else if y < 1950.0 {
        ramp(1910.0, 1950.0, 1.0, 0.55)
    } else if y < 1972.0 {
        ramp(1950.0, 1972.0, 0.55, 0.25)
    } else {
        ramp(1972.0, 1995.0, 0.25, 0.12)
    } * if powered && !steel { 0.75 } else { 1.0 };
    // Grey: black coal smoke, greying, then white vapour.
    let grey = if y < 1950.0 { ramp(1890.0, 1950.0, 0.16, 0.4) } else { ramp(1950.0, 1975.0, 0.4, 0.88) };
    (heavy, grey)
}

/// The share of homes with a fire lit in month m (0 January) of year y:
/// coal and wood heat through the cold months until gas and oil take
/// over in the fifties, the kitchen range all year before 1930, an
/// open fire now and then after.
fn hearths(y: f32, m: f32) -> f32 {
    let cold: f32 = match m as u32 % 12 {
        11 | 0 | 1 => 1.0,
        10 | 2 => 0.7,
        9 | 3 => 0.35,
        _ => 0.0,
    };
    let range: f32 = if y < 1930.0 { 0.15 } else { 0.0 };
    let coal = 1.0 - ((y - 1940.0) / 25.0).clamp(0.0, 0.9);
    0.8 * cold.max(range) * coal
}

/// Smoke from a building's chimneys or stacks: a working mill's or
/// factory's heavy plume (`works_smoke`), or a wisp from a home's
/// chimney when its fire is lit (`hearths`). It drifts east on the wind
/// as it rises, as the power plants' does.
#[allow(clippy::too_many_arguments)]
fn chimney_smoke(g: &Game, p: &Plot, b: &era_world::plots::Building, m: Model, inst: &Instance, time: f32, k: usize, out: &mut Vec<Instance>) {
    let tops = crate::models::smoke_tops(m);
    if tops.is_empty() {
        return;
    }
    let y = g.year_f();
    let h = |q: usize| (((k * 7919 + q * 104729) % 1000) as f32) / 1000.0;
    let works = !b.loft && matches!(b.kind, BKind::Mill | BKind::Factory);
    let lit = hearths(y, g.season());
    let (n, rate, size, grey, alpha, rise, drift): (usize, f32, (f32, f32), f32, f32, f32, f32) = if works {
        let (heavy, grey) = works_smoke(y, p.st.power > 0.0, false);
        // The busier, the more of it.
        let busy = (b.occ as f32 / b.cap.max(1) as f32).clamp(0.6, 1.0);
        let heavy = heavy * busy;
        ((5.0 + 6.0 * heavy).round() as usize, 0.2, (1.2, 2.0 + 3.4 * heavy), grey, 0.5 + 0.45 * heavy, 0.7 + 0.6 * heavy, 1.0)
    } else if lit > 0.0 {
        // A grey wisp from each chimney with a fire lit (a row's or a
        // tenement's chimneys each a family's).
        (6, 0.2, (0.6, 1.7), 0.42 + 0.12 * h(2), 0.6, 0.32, 0.3)
    } else {
        return;
    };
    for (j, top) in tops.iter().enumerate().take(if works { 4 } else { 3 }) {
        if !works && h(10 + j) >= lit {
            continue;
        }
        let at = add3(inst.pos, rot_y([top[0] * inst.scale[0], top[1] * inst.scale[1], top[2] * inst.scale[2]], inst.yaw));
        for q in 0..n {
            let ph = (time * rate + q as f32 / n as f32 + h(3 + j)).fract();
            let mut i = Instance::new(Model::Smoke, [at[0] + ph * drift, at[1] + 0.02 + ph * rise, at[2] + ph * drift * 0.28], 0.0);
            i.scale = [size.0 + (size.1 - size.0) * ph; 3];
            let gr = grey + (1.0 - grey) * 0.3 * ph;
            i.tint = [gr, gr, gr * 0.98, alpha * (1.0 - ph) * (ph * 16.0).min(1.0)];
            out.push(i);
        }
    }
}

/// What moves at the plants and the steel works: smoke, steam, turbines.
/// `seen`: whether what's round a point is on screen.
pub fn plant_motion(g: &Game, time: f32, seen: impl Fn(P) -> bool) -> Vec<Instance> {
    use era_world::services::Service;
    let mut out = Vec::new();
    // A working steel works' stacks.
    for (k, s) in g.services.iter().enumerate().filter(|(_, s)| seen(s.centre())).filter(|(_, s)| s.kind == Service::SteelWorks && s.staff > 0) {
        let at = plant_frame(g, s);
        let (heavy, grey) = works_smoke(g.year_f(), false, true);
        let n = (6.0 + 6.0 * heavy).round() as usize;
        for (j, top) in crate::models::smoke_tops(Model::SteelWorks).iter().enumerate() {
            let p = at(top[0], top[1], top[2]);
            for q in 0..n {
                let ph = (time * 0.2 + q as f32 / n as f32 + (k * 3 + j) as f32 * 0.23).fract();
                let mut i = Instance::new(Model::Smoke, [p[0] + ph * 1.1, p[1] + 0.03 + ph * (0.8 + 0.6 * heavy), p[2] + ph * 0.3], 0.0);
                i.scale = [1.3 + ph * (1.6 + 3.2 * heavy); 3];
                let gr = grey + (1.0 - grey) * 0.3 * ph;
                i.tint = [gr * 1.02, gr, gr * 0.96, (0.5 + 0.45 * heavy) * (1.0 - ph) * (ph * 16.0).min(1.0)];
                out.push(i);
            }
        }
    }
    for (k, s) in g.services.iter().enumerate().filter(|(_, s)| seen(s.centre())).filter(|(_, s)| s.kind == Service::Power) {
        let at = plant_frame(g, s);
        let kind = s.tech.min(crate::models::PLANT_KINDS - 1);
        if kind == crate::models::PLANT_KINDS - 1 {
            // The rotors turn (faster when the plant is staffed and running).
            let speed = if s.staff > 0 { 1.6 } else { 0.25 };
            for (q, &(x, z)) in crate::models::TURBINES.iter().enumerate() {
                let step = ((time * speed + q as f32 * 0.37) * crate::models::ROTOR_STEPS as f32).floor() as i64;
                let p = at(x, crate::models::TURBINE_HUB, z + 0.04);
                let mut r = Instance::new(Model::Rotor(step.rem_euclid(crate::models::ROTOR_STEPS as i64) as u8), p, s.yaw());
                r.scale = [1.35; 3];
                out.push(r);
            }
            continue;
        }
        if s.staff == 0 {
            continue;
        }
        let (tops, steam) = crate::models::stacks(kind);
        for (j, &[x, y, z]) in tops.iter().enumerate() {
            let p = at(x, y, z);
            let n = if steam { 7 } else { 5 };
            for q in 0..n {
                let ph = (time * if steam { 0.12 } else { 0.22 } + q as f32 / n as f32 + (k * 3 + j) as f32 * 0.17).fract();
                // The smoke drifts east on the wind as it rises.
                let mut i = Instance::new(Model::Smoke, [p[0] + ph * 0.9, p[1] + 0.05 + ph * 1.1, p[2] + ph * 0.25], 0.0);
                let sz = if steam { 1.8 + ph * 4.5 } else { 0.7 + ph * 2.6 };
                i.scale = [sz; 3];
                let (gr, a) = if steam { (0.94, 0.75) } else if kind == 0 { (0.22 + 0.25 * ph, 0.8) } else { (0.55 + 0.2 * ph, 0.55) };
                i.tint = [gr, gr, gr, a * (1.0 - ph)];
                out.push(i);
            }
        }
    }
    // Active freight yards: a shunting switcher locomotive slowly rolling back
    // and forth along the yard's lead siding, puffing exhaust.
    let yard_era = crate::models::rail_yard_era(g.year(), rail_yard_active(g));
    if yard_era < 3 {
        let loco = Model::Locomotive(crate::models::loco_era(g.year()));
        for (k, s) in g.services.iter().enumerate().filter(|(_, s)| seen(s.centre())).filter(|(_, s)| s.kind == Service::RailYard) {
            let c = s.centre();
            let yaw = s.yaw() + std::f32::consts::PI;
            let mut ref_mi = Instance::new(Model::RailYard(yard_era), [c[0], ground_y(&g.map, c[0], c[1]), c[1]], yaw);
            ref_mi.scale = [s.kind.width(), 1.0, s.kind.depth()];
            stand_service(&mut ref_mi, g, s, &s.corners);
            // Smooth sinusoidal shunt with brief dwell at each end along lead track z = +0.26
            let ph = time * 0.22 + k as f32 * 1.7;
            let raw = ph.sin();
            let lx = (raw * 1.15).clamp(-0.92, 0.92);
            let lz = 0.26f32;
            let (sn, cs) = yaw.sin_cos();
            let wx = ref_mi.pos[0] + cs * lx + sn * lz;
            let wz = ref_mi.pos[2] - sn * lx + cs * lz;
            let wy = ref_mi.pos[1] + 0.036;
            let dir = if ph.cos() >= 0.0 { 1.0 } else { -1.0 };
            let loco_yaw = yaw + dir * std::f32::consts::FRAC_PI_2;
            let mut sw = Instance::new(loco, [wx, wy, wz], loco_yaw);
            sw.scale = [0.88; 3];
            sw.rolled = dir * lx / 0.88 + 100.0;
            out.push(sw);
            // Gentle steam/diesel exhaust puffs rising from the switcher stack
            if let Some(ex) = crate::models::exhaust(loco) {
                let p = add3([wx, wy, wz], rot_y([ex[0] * 0.88, ex[1] * 0.88, ex[2] * 0.88], loco_yaw));
                let steam = matches!(loco, Model::Locomotive(0 | 1));
                for q in 0..3 {
                    let sp = (time * 0.45 + q as f32 / 3.0 + k as f32 * 0.29).fract();
                    let mut puff = Instance::new(Model::Smoke, [p[0] + sp * 0.35, p[1] + 0.02 + sp * 0.35, p[2] + sp * 0.1], 0.0);
                    puff.scale = [0.45 + sp * if steam { 1.1 } else { 0.65 }; 3];
                    let gr = if steam { 0.86 } else { 0.38 };
                    puff.tint = [gr, gr, gr, (if steam { 0.55 } else { 0.32 }) * (1.0 - sp)];
                    out.push(puff);
                }
            }
        }
    }
    out
}

/// The power poles along the streets that carry power (those with a
/// powered plot on them), one side, a span apart, with wires between,
/// until the lines go underground (`era_world::power::LINES_BURIED`).
pub fn poles(g: &Game) -> Vec<Instance> {
    use era_world::net::Way;
    let mut out = Vec::new();
    if g.year() >= era_world::power::LINES_BURIED {
        return out;
    }
    let mut wired = vec![false; g.net.segs.len()];
    for p in g.plots.iter().filter(|p| p.st.power > 0.0 && p.building.is_some()) {
        let front = lerp(p.front[0], p.front[1], 0.5);
        if let Some((s, ..)) = g.net.nearest_on(front, 1.6, |sg| sg.way.is_road()) {
            wired[s] = true;
        }
    }
    const SPAN: f32 = 0.9;
    for (s, sg) in g.net.segs.iter().enumerate() {
        if !wired[s] || matches!(sg.way, Way::Expressway | Way::Rail) || g.net.raised(s) {
            continue;
        }
        let bz = g.net.bez(s);
        // Points an even length apart along it.
        const N: usize = 48;
        let pts: Vec<P> = (0..=N).map(|i| eval(&bz, i as f32 / N as f32)).collect();
        let mut run = vec![0.0f32];
        for w in pts.windows(2) {
            run.push(run.last().unwrap() + dist(w[0], w[1]));
        }
        let len = *run.last().unwrap();
        let n = (len / SPAN).round().max(1.0) as usize;
        let side = sg.way.half() + 0.1;
        let mut prev: Option<[f32; 3]> = None;
        for i in 0..n {
            let want = (i as f32 + 0.5) * len / n as f32;
            let j = run.iter().position(|&r| r >= want).unwrap_or(N).clamp(1, N);
            let t = (j - 1) as f32 / N as f32 + (want - run[j - 1]) / (run[j] - run[j - 1]).max(1e-5) / N as f32;
            let q = eval(&bz, t);
            let dir = norm(tangent(&bz, t));
            let at = add(q, mul(left(dir), side));
            if era_world::water::wet(&g.map.ground, at) {
                prev = None;
                continue;
            }
            let yaw = dir[0].atan2(dir[1]);
            let p = [at[0], ground_y(&g.map, at[0], at[1]), at[1]];
            out.push(Instance::new(Model::Pole, p, yaw));
            if let Some(a) = prev {
                let (dx, dz, dy) = (p[0] - a[0], p[2] - a[2], p[1] - a[1]);
                let l = (dx * dx + dz * dz).sqrt();
                if l > 0.05 {
                    let mid = [(a[0] + p[0]) / 2.0, (a[1] + p[1]) / 2.0, (a[2] + p[2]) / 2.0];
                    let mut w = Instance::new(Model::Wires, mid, dx.atan2(dz));
                    w.scale = [1.0, 1.0, l];
                    // Sheared to run from one pole's top to the other's.
                    let rise = dy / l;
                    w.ground = [dx / l * rise, dz / l * rise, mid[1], LAY];
                    out.push(w);
                }
            }
            prev = Some(p);
        }
    }
    out
}

/// The middle of a plot's outline.
pub fn poly_centre(poly: &[P]) -> P {
    let n = poly.len().max(1) as f32;
    let s = poly.iter().fold([0.0, 0.0], |a, q| add(a, *q));
    mul(s, 1.0 / n)
}

/// A farm field through the year (as the tile game): corn coming up and
/// ripening, wheat shocks after the harvest, cows on pasture, an orchard,
/// a plough team or tractor at work in the spring and at harvest.
fn field(g: &Game, k: usize, time: f32, out: &mut Vec<Instance>) {
    use era_world::farms::Crop;
    let p = &g.plots[k];
    let Some(b) = p.building else { return };
    if b.abandoned {
        return;
    }
    let h = |salt: u32| crate::terrain::hash01(k, salt);
    let c = poly_centre(&p.poly);
    let (w, d) = (dist(p.front[0], p.front[1]), 2.0 * dist(c, lerp(p.front[0], p.front[1], 0.5)));
    let yaw = p.yaw();
    let (sn, cs) = yaw.sin_cos();
    // Local (across the front, back from it) in units of the plot.
    let at = |lx: f32, lz: f32| {
        let (x, z) = (lx * w, lz * d);
        let q = [c[0] + cs * x + sn * z, c[1] - sn * x + cs * z];
        [q[0], ground_y(&g.map, q[0], q[1]), q[1]]
    };
    let month = g.season() + 6.0 / era_world::calendar::WEEKS as f32;
    let lost = p.st.crop_lost;
    let crop = g.crop(k);
    match crop {
        Crop::Corn if (4.6..9.9).contains(&month) && !lost => {
            let grow = ((month - 4.6) / 2.4).clamp(0.12, 1.0);
            let mut inst = Instance::new(Model::CropRows(if month > 8.4 { 1 } else { 0 }), at(0.0, 0.0), yaw);
            inst.scale = [w * 0.95, grow * 1.6, d * 0.95];
            out.push(inst);
        }
        Crop::Wheat if (6.9..9.0).contains(&month) && !lost => {
            for a in 0..4 {
                for bb in 0..5 {
                    let s = (a * 5 + bb) as u32;
                    let (lx, lz) = (-0.33 + 0.22 * a as f32 + 0.04 * h(510 + s), -0.4 + 0.2 * bb as f32 + 0.03 * h(520 + s));
                    out.push(Instance::new(Model::Sheaf, at(lx, lz), h(530 + s) * 6.0));
                }
            }
        }
        Crop::Pasture => {
            if (3.5..11.0).contains(&month) {
                for s in 0..3u32 {
                    let ph = h(540 + s) * 6.28;
                    let wander = (time * 0.03 + ph).sin() * 0.08;
                    let (lx, lz) = (-0.25 + 0.25 * s as f32 + wander, -0.3 + 0.6 * h(550 + s));
                    out.push(Instance::new(Model::Cow((h(560 + s) * 2.0) as u8 % 2), at(lx, lz), ph + (time * 0.02 + ph).sin() * 0.6));
                }
            }
            if !(3.0..7.6).contains(&month) {
                out.push(Instance::new(Model::Haystack, at(0.3, 0.35), 0.0));
            }
        }
        Crop::Orchard => {
            for a in 0..3 {
                for bb in 0..5 {
                    let mut inst = Instance::new(Model::FruitTree, at(-0.3 + 0.3 * a as f32, -0.4 + 0.2 * bb as f32), h(570 + a * 5 + bb) * 6.0);
                    inst.scale = [1.3, 1.3, 1.3];
                    out.push(inst);
                }
            }
        }
        _ => {}
    }
    let working = (3.0..4.3).contains(&month) || (crop == Crop::Wheat && (6.4..7.0).contains(&month)) || (crop == Crop::Corn && (9.0..9.8).contains(&month));
    if matches!(crop, Crop::Wheat | Crop::Corn) && working && h(580) < 0.34 {
        let ph = h(590) * 6.28;
        let s = (time * 0.12 + ph).sin();
        let heading = (time * 0.12 + ph).cos() >= 0.0;
        // A team's legs keep pace with it up and down the field: how far it
        // has walked, 0.4 of the field's depth times the integral of |cos|
        // (the sine's swing so far, whichever way).
        use std::f32::consts::{FRAC_PI_2, PI};
        let u = time * 0.12 + ph + FRAC_PI_2;
        let walked = 0.4 * d * (2.0 * (u / PI).floor() + 1.0 - u.rem_euclid(PI).cos());
        let team = if g.year() >= 1915 { crate::models::TRACTOR } else { crate::models::horse_frame(walked / crate::models::HORSE_STEP, true) };
        out.push(Instance::new(Model::FarmTeam(team), at(-0.3 + 0.6 * h(591), s * 0.4), yaw + if heading { 0.0 } else { std::f32::consts::PI }));
    }
}

/// Where things stand along the streets and the room each takes, by cells:
/// to keep them clear of each other.
#[derive(Default)]
struct Spots(HashMap<(i32, i32), Vec<(P, f32)>>);

/// Cells of `Spots`: wider than any two things are kept apart.
const SPOT_CELL: f32 = 2.0;

impl Spots {
    fn cell(p: P) -> (i32, i32) {
        ((p[0] / SPOT_CELL).floor() as i32, (p[1] / SPOT_CELL).floor() as i32)
    }
    fn push(&mut self, (p, r): (P, f32)) {
        self.0.entry(Spots::cell(p)).or_default().push((p, r));
    }
    /// Whether everything is at least its own room and `need` from p.
    fn clear(&self, p: P, need: f32) -> bool {
        let (x, y) = Spots::cell(p);
        (x - 1..=x + 1).all(|i| (y - 1..=y + 1).all(|j| self.0.get(&(i, j)).is_none_or(|v| v.iter().all(|&(q, r)| dist(p, q) >= r + need))))
    }
}

/// Street furniture & avenue trees along developed streets: motor-age traffic
/// lights at 3+ way paved intersections, bus stops, boulevard median trees,
/// avenue sidewalk trees (kept clear of bus stops and signals), fire hydrants,
/// and sidewalk benches.
pub fn street_props(g: &Game) -> Vec<Instance> {
    use crate::models::{PROP_BENCH, PROP_HYDRANT};
    use era_world::net::Way;
    let mut out = Vec::new();
    let mut occupied = Spots::default();
    let is_clear = |occ: &Spots, p: P, need: f32| occ.clear(p, need);
    let motor = g.year() >= 1925;
    let helper_segs: Vec<_> = g
        .net
        .segs
        .iter()
        .enumerate()
        .filter_map(|(s, sg)| {
            let w = sg.way.sidewalk();
            if w <= 0.0 || g.net.raised(s) {
                return None;
            }
            let bz = g.net.bez(s);
            const N: usize = 32;
            let pts: Vec<P> = (0..=N).map(|i| eval(&bz, i as f32 / N as f32)).collect();
            let mut run = vec![0.0f32];
            for p in pts.windows(2) {
                run.push(run.last().unwrap() + dist(p[0], p[1]));
            }
            let len = *run.last().unwrap();
            if len < 1.2 {
                return None;
            }
            Some((s, sg, w, bz, run, len))
        })
        .collect();
    let sample_at = |bz: &era_world::geom::Bez, run: &[f32], len: f32, want: f32| -> (P, P) {
        let n = run.len() - 1;
        let want = want.clamp(0.0, len);
        let j = run.iter().position(|&r| r >= want).unwrap_or(n).clamp(1, n);
        let t = (j - 1) as f32 / n as f32 + (want - run[j - 1]) / (run[j] - run[j - 1]).max(1e-5) / n as f32;
        (eval(bz, t), norm(tangent(bz, t)))
    };

    // 0. Keep street props clear of railroad level-crossing posts & gate arms.
    for ni in 0..g.net.nodes.len() {
        if let Some(x) = crate::ways::Crossing::at(&g.net, ni) {
            occupied.push((x.p, crate::ways::BED + x.half + 0.45));
        }
    }

    // 1. Motor-age traffic signals at 3+ way paved intersections.
    if motor {
        for (ni, node) in g.net.nodes.iter().enumerate() {
            if node.elev > 0.05 || !g.owns(node.p) || era_world::water::wet(&g.map.ground, node.p) {
                continue;
            }
            let ends = g.net.ends(ni);
            let road_ends: Vec<_> = ends.iter().filter(|e| g.net.segs[e.seg].way.is_road() && g.net.segs[e.seg].surface() >= 1 && g.net.segs[e.seg].way != Way::Expressway).collect();
            if road_ends.len() >= 3 {
                for e in road_ends.iter().step_by(2).take(2) {
                    let sg = &g.net.segs[e.seg];
                    let w = sg.way.sidewalk().max(0.06);
                    let bz = g.net.bez(e.seg);
                    let dir = if e.at_a { norm(tangent(&bz, 0.0)) } else { mul(norm(tangent(&bz, 1.0)), -1.0) };
                    let corner = add(add(node.p, mul(dir, sg.way.half() + 0.12)), mul(right(dir), sg.way.half() - w * 0.4));
                    if g.owns(corner) && !era_world::water::wet(&g.map.ground, corner) {
                        let face = mul(right(dir), -1.0);
                        out.push(Instance::new(Model::TrafficLight, [corner[0], ground_y(&g.map, corner[0], corner[1]), corner[1]], face[0].atan2(face[1])));
                        occupied.push((corner, 0.55));
                    }
                }
            }
        }
    }

    // 2. Bus stop signs / shelters along bus routes (reserve generous clearance).
    let shelter = if g.year() >= 1965 { 1 } else { 0 };
    for &(s, sg, w, ref bz, ref run, len) in &helper_segs {
        if !sg.bus {
            continue;
        }
        let stop_n = (len / 5.5).ceil().max(1.0) as usize;
        let _ = s;
        for i in 0..stop_n {
            let mut want = (i as f32 + 0.5) * len / stop_n as f32;
            if len >= 1.8 {
                want = want.clamp(0.85, len - 0.85);
            }
            let (q, dir) = sample_at(bz, run, len, want);
            let out_dir = right(dir);
            let at = add(q, mul(out_dir, sg.way.half() - w * 0.45));
            if g.owns(at) && !era_world::water::wet(&g.map.ground, at) && is_clear(&occupied, at, 0.40) {
                let face = mul(out_dir, -1.0);
                out.push(Instance::new(Model::BusStop(shelter), [at[0], ground_y(&g.map, at[0], at[1]) + 0.015, at[1]], face[0].atan2(face[1])));
                occupied.push((at, 0.55));
            }
        }
    }

    // 3. Boulevard median trees, avenue/boulevard sidewalk street trees, hydrants & benches.
    const ORNAMENTAL_TREES: [u8; 5] = [0, 1, 2, 5, 6];
    const SIDEWALK_TREES: [u8; 4] = [0, 1, 2, 5];
    for &(s, sg, w, ref bz, ref run, len) in &helper_segs {
        let pr = g.net.profile(&g.map, s);
        let on_ground_s = |want: f32| {
            let k = pr.partition_point(|q| q.s < want).min(pr.len().saturating_sub(1));
            pr.get(k).is_none_or(|q| q.bed == era_world::net::Bed::Ground)
        };
        // Boulevard planted median trees.
        if sg.way == Way::Boulevard {
            let n = (len / 1.8).floor() as usize;
            let mut last_median: Option<P> = None;
            for i in 0..n {
                let want = (i as f32 + 0.25) * len / n.max(1) as f32;
                if want < 0.75 || want > len - 0.75 || !on_ground_s(want) {
                    continue;
                }
                let (q, dir) = sample_at(bz, run, len, want);
                if !g.owns(q) || era_world::water::wet(&g.map.ground, q) || !is_clear(&occupied, q, 0.40) || last_median.is_some_and(|p| dist(p, q) < 1.8) {
                    continue;
                }
                let var = ORNAMENTAL_TREES[crate::terrain::hash(s * 31 + i, 701) as usize % ORNAMENTAL_TREES.len()];
                let mut tr = Instance::new(Model::Tree(var), [q[0], ground_y(&g.map, q[0], q[1]) + 0.015, q[1]], dir[0].atan2(dir[1]) + i as f32 * 1.1);
                tr.scale = [0.72, 0.78, 0.72];
                out.push(tr);
                occupied.push((q, 0.35));
                last_median = Some(q);
            }
        }
        // Avenue & Boulevard sidewalk street trees (kept well clear of bus stops and signals).
        if matches!(sg.way, Way::Avenue | Way::Boulevard) {
            let n = (len / 1.8).floor() as usize;
            let mut last_side = [None::<P>; 2];
            for i in 0..n {
                let want = (i as f32 + 0.30) * len / n.max(1) as f32;
                if want < 0.75 || want > len - 0.75 || !on_ground_s(want) {
                    continue;
                }
                let (q, dir) = sample_at(bz, run, len, want);
                for (si, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                    if (s + i) % 3 == 0 && side < 0.0 {
                        continue;
                    }
                    let out_dir = mul(right(dir), side);
                    let at = add(q, mul(out_dir, sg.way.half() - w * 0.35));
                    if !g.owns(at) || era_world::water::wet(&g.map.ground, at) || !is_clear(&occupied, at, 0.45) || last_side[si].is_some_and(|p| dist(p, at) < 2.2) {
                        continue;
                    }
                    let var = SIDEWALK_TREES[crate::terrain::hash(s * 17 + i, 709) as usize % SIDEWALK_TREES.len()];
                    let mut tr = Instance::new(Model::Tree(var), [at[0], ground_y(&g.map, at[0], at[1]), at[1]], (i as f32) * 1.7);
                    tr.scale = [0.62, 0.66, 0.62];
                    out.push(tr);
                    occupied.push((at, 0.35));
                    last_side[si] = Some(at);
                }
            }
        }
        // Fire hydrants & benches along developed sidewalks.
        let hyd_n = (len / 3.6).floor() as usize;
        for i in 0..hyd_n {
            let want = (i as f32 + 0.35) * len / hyd_n.max(1) as f32;
            if want < 0.65 || want > len - 0.65 || !on_ground_s(want) {
                continue;
            }
            let (q, dir) = sample_at(bz, run, len, want);
            let side = if (s + i) % 2 == 0 { 1.0 } else { -1.0 };
            let out_dir = mul(right(dir), side);
            let at = add(q, mul(out_dir, sg.way.half() - w + 0.032));
            if !g.owns(at) || era_world::water::wet(&g.map.ground, at) {
                continue;
            }
            let h = crate::terrain::hash(s * 43 + i, 715);
            if h % 3 == 0 {
                if is_clear(&occupied, at, 0.25) {
                    out.push(Instance::new(Model::Prop(PROP_HYDRANT), [at[0], ground_y(&g.map, at[0], at[1]) + 0.015, at[1]], out_dir[0].atan2(out_dir[1])));
                    occupied.push((at, 0.18));
                }
            } else if h % 5 == 0 {
                let b_at = add(q, mul(out_dir, sg.way.half() - w * 0.25));
                if is_clear(&occupied, b_at, 0.30) {
                    let face = mul(out_dir, -1.0);
                    out.push(Instance::new(Model::Prop(PROP_BENCH), [b_at[0], ground_y(&g.map, b_at[0], b_at[1]) + 0.015, b_at[1]], face[0].atan2(face[1])));
                    occupied.push((b_at, 0.25));
                }
            }
        }
    }
    out
}

/// Preview data for an open special offer (`era_world::events::Offer`):
/// - `instances`: the proposed landmark/service's exact model instances (drawn
///   translucent as a ghost in Godot), matching what `accept_offer` builds.
/// - `overlay`: terrain-draped footprint outline, highway corridor ribbon,
///   cleared/affected plots (red) and site-less offer highlights.
/// - `focus`: optional `(world_xz, camera_dist)` to glide the camera to frame the offer.
pub struct OfferPreview {
    pub instances: Vec<Instance>,
    pub overlay: Mesh,
    pub focus: Option<([f32; 2], f32)>,
}

/// Fill and outline a polygon on the ground slightly above the terrain surface.
fn overlay_poly(m: &mut Mesh, g: &Game, poly: &[P], fill: Rgba, border: Rgba, bw: f32) {
    if poly.len() < 3 {
        return;
    }
    let c = centroid(poly);
    let y = |q: P| ground_y(&g.map, q[0], q[1]) + 0.065;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        m.tri_out([c[0], y(c), c[1]], [a[0], y(a), a[1]], [b[0], y(b), b[1]], fill, [c[0], y(c) - 1.0, c[1]]);
        let n = left(norm(sub(b, a)));
        let q = |p: P, o: f32| [p[0] + n[0] * o, p[1] + n[1] * o];
        let (r0, r1, r2, r3) = (q(a, -bw), q(a, bw), q(b, bw), q(b, -bw));
        m.quad_out([r0[0], y(a) + 0.008, r0[1]], [r1[0], y(a) + 0.008, r1[1]], [r2[0], y(b) + 0.008, r2[1]], [r3[0], y(b) + 0.008, r3[1]], border, [a[0], y(a) - 1.0, a[1]]);
    }
}

/// Draw a terrain-following road ribbon along a bezier curve.
fn overlay_ribbon(m: &mut Mesh, g: &Game, bz: &Bez, half: f32, elev: (f32, f32), fill: Rgba, centre: Rgba) {
    let sm = era_world::geom::samples(bz);
    let y = |p: P, t: f32| {
        let e = elev.0 + (elev.1 - elev.0) * t;
        ground_y(&g.map, p[0], p[1]) + 0.065 + e
    };
    for w in sm.windows(2) {
        let (a, c) = (w[0].1, w[1].1);
        let n = left(norm(sub(c, a)));
        let q = |p: P, o: f32| [p[0] + n[0] * o, p[1] + n[1] * o];
        let (ya, yc) = (y(a, w[0].0), y(c, w[1].0));
        let (p0, p1, p2, p3) = (q(a, -half), q(a, half), q(c, half), q(c, -half));
        m.quad_out([p0[0], ya, p0[1]], [p1[0], ya, p1[1]], [p2[0], yc, p2[1]], [p3[0], yc, p3[1]], fill, [a[0], ya - 1.0, a[1]]);
        let (r0, r1, r2, r3) = (q(a, -0.05), q(a, 0.05), q(c, 0.05), q(c, -0.05));
        m.quad_out([r0[0], ya + 0.008, r0[1]], [r1[0], ya + 0.008, r1[1]], [r2[0], yc + 0.008, r2[1]], [r3[0], yc + 0.008, r3[1]], centre, [a[0], ya - 1.0, a[1]]);
    }
}

/// Distance from point `p` to line segment `a..b`.
fn dist_seg(p: P, a: P, b: P) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
    dist(p, add(a, mul(ab, t)))
}

/// Build the ghost instances, ground footprint/clearance overlay, and camera
/// focus target for an open special offer (`era_world::events::Offer`).
pub fn offer_preview(g: &Game, offer: &era_world::events::Offer) -> OfferPreview {
    use era_world::events::OfferKind;
    let mut instances = Vec::new();
    let mut overlay = Mesh::new();
    let mut focus: Option<([f32; 2], f32)> = None;

    if let Some(mut site) = offer.site.clone() {
        // Apply the exact site fields `Game::accept_offer` sets so the ghost
        // renders the exact model (e.g. coal plant for PowerFranchise).
        if offer.kind == OfferKind::PowerFranchise {
            site.private = true;
            site.tech = era_world::power::COAL;
        }
        instances = service_instances(g, &site);
        // World's fair is bright and active when first opened (before fair_until is set).
        if offer.kind == OfferKind::WorldsFair {
            for inst in &mut instances {
                if inst.model == Model::Fairground {
                    inst.tint = [1.0, 1.0, 1.0, 1.0];
                }
            }
        }
        // Yellow footprint outline & light fill for the proposed site.
        overlay_poly(&mut overlay, g, &site.corners, [1.0, 0.82, 0.18, 0.16], [1.0, 0.85, 0.16, 0.96], 0.065);
        // Highlight any plots that accepting the offer would clear/take over in red.
        for pl in &g.plots {
            if era_world::plots::shared(&pl.poly, &site.corners) > 0.05 {
                overlay_poly(&mut overlay, g, &pl.poly, [0.95, 0.20, 0.14, 0.28], [0.98, 0.22, 0.15, 0.95], 0.045);
            }
        }
        let (w, d) = site.kind.footprint(site.size);
        let span = w.max(d);
        focus = Some((site.centre(), (span * 3.6).clamp(8.5, 16.0)));
        return OfferPreview { instances, overlay, focus };
    }

    if let Some(line) = offer.line {
        // Highway offer: yellow boulevard corridor ribbon + red highlights on demolished plots.
        let bz = straight(line[0], line[1]);
        let half = era_world::net::Way::Boulevard.half();
        let elev = {
            let mut probe = g.clone();
            probe.own_all();
            probe.money = 1e12;
            probe.plan_way(&bz, era_world::net::Way::Boulevard, false).0.elev
        };
        overlay_ribbon(&mut overlay, g, &bz, half, elev, [1.0, 0.78, 0.16, 0.36], [1.0, 0.88, 0.22, 0.95]);
        let mut hit_xs: Vec<f32> = Vec::new();
        for pl in &g.plots {
            if pl.building.is_some() && dist_seg(pl.centre, line[0], line[1]) < half + 0.55 {
                overlay_poly(&mut overlay, g, &pl.poly, [0.95, 0.20, 0.14, 0.48], [0.98, 0.22, 0.15, 0.95], 0.045);
                hit_xs.push(pl.centre[0]);
            }
        }
        let cx = if !hit_xs.is_empty() {
            hit_xs.iter().sum::<f32>() / hit_xs.len() as f32
        } else {
            g.town_centre().map(|c| c[0]).unwrap_or(0.5 * (line[0][0] + line[1][0]))
        };
        focus = Some(([cx, 0.5 * (line[0][1] + line[1][1])], 22.0));
        return OfferPreview { instances, overlay, focus };
    }

    // Site-less offers: highlight affected buildings, historic plots, or transit routes.
    match offer.kind {
        OfferKind::UrbanRenewal => {
            let mut candidates: Vec<(f32, usize)> = g
                .plots
                .iter()
                .enumerate()
                .filter(|&(k, p)| !g.kept_as_built(k) && p.building.is_some_and(|b| !b.loft && b.age_weeks >= era_world::calendar::weeks_in(300) && (b.abandoned || b.condition < 0.45)))
                .map(|(k, p)| {
                    let b = p.building.unwrap();
                    (if b.abandoned { -1.0 } else { b.condition }, k)
                })
                .collect();
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut sum = [0.0f32; 2];
            let mut n = 0usize;
            for &(_, k) in candidates.iter().take(6) {
                let pl = &g.plots[k];
                overlay_poly(&mut overlay, g, &pl.poly, [0.95, 0.26, 0.16, 0.45], [1.0, 0.36, 0.18, 0.95], 0.05);
                sum[0] += pl.centre[0];
                sum[1] += pl.centre[1];
                n += 1;
            }
            if n > 0 {
                focus = Some(([sum[0] / n as f32, sum[1] / n as f32], 16.0));
            }
        }
        OfferKind::HistoricGrant => {
            let mut sum = [0.0f32; 2];
            let mut n = 0usize;
            for pl in g.plots.iter().filter(|p| p.historic) {
                overlay_poly(&mut overlay, g, &pl.poly, [0.76, 0.42, 0.88, 0.36], [0.96, 0.82, 0.30, 0.92], 0.045);
                sum[0] += pl.centre[0];
                sum[1] += pl.centre[1];
                n += 1;
            }
            if n > 0 {
                focus = Some(([sum[0] / n as f32, sum[1] / n as f32], 16.0));
            }
        }
        OfferKind::TransitRevival => {
            let mut sum = [0.0f32; 2];
            let mut n = 0usize;
            for (s, sg) in g.net.segs.iter().enumerate() {
                if sg.tram || sg.bus {
                    let bz = g.net.bez(s);
                    overlay_ribbon(&mut overlay, g, &bz, sg.way.half() * 0.75, (0.0, 0.0), [0.22, 0.82, 0.95, 0.36], [0.98, 0.88, 0.26, 0.92]);
                    let mid = eval(&bz, 0.5);
                    sum[0] += mid[0];
                    sum[1] += mid[1];
                    n += 1;
                }
            }
            if n > 0 {
                focus = Some(([sum[0] / n as f32, sum[1] / n as f32], 18.0));
            }
        }
        OfferKind::StreetcarFranchise => {
            let mut sum = [0.0f32; 2];
            let mut n = 0usize;
            for (s, sg) in g.net.segs.iter().enumerate() {
                if sg.way.is_road() && !matches!(sg.way, era_world::net::Way::Lane | era_world::net::Way::Expressway) && !sg.tram {
                    let bz = g.net.bez(s);
                    overlay_ribbon(&mut overlay, g, &bz, 0.14, (0.0, 0.0), [1.0, 0.78, 0.20, 0.30], [1.0, 0.88, 0.25, 0.88]);
                    let mid = eval(&bz, 0.5);
                    sum[0] += mid[0];
                    sum[1] += mid[1];
                    n += 1;
                }
            }
            if n > 0 {
                focus = Some(([sum[0] / n as f32, sum[1] / n as f32], 18.0));
            }
        }
        OfferKind::PublicWorks | OfferKind::OfficePark | OfferKind::AirportGrant => {}
        _ => {}
    }

    OfferPreview { instances, overlay, focus }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Overlay;
    use era_world::net::Way;
    use era_world::plots::Building;

    fn street() -> Game {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        g
    }

    /// The building on plot k, as drawn.
    fn drawn(out: &[Instance], g: &Game, k: usize) -> Instance {
        let c = g.plots[k].centre;
        *out.iter().find(|i| i.model != Model::Smoke && (i.pos[0] - c[0]).abs() < 1e-3 && (i.pos[2] - c[1]).abs() < 1e-3).unwrap()
    }

    #[test]
    fn a_park_is_drawn_as_its_era_has_it_with_its_main_layout_once() {
        // Kyle: "do we need parks? better parks?": parks look their era,
        // and a park over several plots isn't the same thing repeated.
        let mut g = street();
        let (a, b) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        g.build_way(&straight([a, b], [a + 10.0, b]), Way::Street, false);
        let row: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].left).take(5).collect();
        for &k in &row {
            g.make_green(k).unwrap();
        }
        assert_eq!(g.green_parks().len(), 1);
        let parks = |g: &Game| -> Vec<(u8, u8)> {
            let mut out = Vec::new();
            let layouts = park_layouts(g);
            g.plots.iter().enumerate().for_each(|(k, p)| settled_plot_instances(g, k, p, &layouts, &mut out));
            out.iter().filter_map(|i| if let Model::Park(l, v) = i.model { Some((l, v)) } else { None }).collect()
        };
        let drawn = parks(&g);
        assert_eq!(drawn.len(), 5);
        assert_eq!(drawn.iter().filter(|p| p.1 == 0).count(), 1, "{drawn:?}");
        assert!(drawn.iter().all(|p| p.0 == 0), "the town green in 1885: {drawn:?}");
        g.year_set(1975);
        assert!(parks(&g).iter().all(|p| p.0 == 3), "the pool's era");
        g.year_set(2005);
        assert!(parks(&g).iter().all(|p| p.0 == crate::models::PARK_LOOKS - 1));
    }

    #[test]
    fn plot_outlines_are_painted_so_snow_leaves_them_and_dark_in_snow() {
        // Kyle: "you cannot see plot lines in winter": snow lies on all
        // that faces the sky except paint (and glass, water, metal), and
        // a white outline is lost in it anyway.
        let mut g = street();
        let (a, b) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        g.build_way(&straight([a, b], [a + 10.0, b]), Way::Street, false);
        g.plots[0].zone = Some(Zone::Res);
        let paint = mat::alpha(mat::PAINT);
        let lum = |c: &Rgba| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        for (month, light) in [(6, true), (0, false)] {
            g.date_set(1900, month);
            let m = plots(&g, true);
            assert!(!m.colors.is_empty());
            // The outlines, zoned and bare, are painted (and nothing
            // light and flat goes unpainted).
            assert!(m.colors.contains(&with(zone_colour(Zone::Res), mat::PAINT)));
            assert!(!m.colors.iter().any(|c| c[3] != paint && lum(c) > 0.6), "month {month}");
            // The bare plots' outlines: white in summer, none in winter.
            assert_eq!(m.colors.iter().any(|c| lum(c) > 0.85), light, "month {month}");
        }
    }

    /// A frame of the town at a time, and what's drawn of it. (The front
    /// end counts the town's changes; here the week does.)
    fn frame(g: &Game, rise: &mut Rise, time: f32) -> Vec<Instance> {
        let ver = g.week as u64 * 100 + g.services.len() as u64 * 10 + rise.week.is_none() as u64;
        dynamic_buildings(g, time, Overlay::None, rise, &Default::default(), ver).instances
    }

    #[test]
    fn a_new_building_goes_up_behind_scaffolding_but_a_loaded_one_is_just_there() {
        // Kyle: "Buildings should get constructed, not just pop into
        // existence with some dust."
        let mut g = street();
        let (a, b) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        g.build_way(&straight([a, b], [a + 10.0, b]), Way::Street, false);
        assert!(g.plots.len() > 4, "{}", g.plots.len());
        g.plots[0].building = Some(Building::new(BKind::Cottage, 0));
        let mut rise = Rise::default();
        // As loaded: standing (so none of it changes).
        assert!(frame(&g, &mut rise, 0.0).is_empty());
        assert!(rise.sites.is_empty());
        // A week on, a new one goes up.
        g.week += 1;
        g.plots[2].building = Some(Building::new(BKind::Cottage, 0));
        let made = |out: &[Instance]| out.iter().filter(|i| matches!(i.model, Model::Site(_))).count();
        let cut = |out: &[Instance]| drawn(out, &g, 2).ground[3] % WEAR_STEP;
        let out = frame(&g, &mut rise, 10.0);
        assert!(out.iter().any(|i| i.model == Model::Smoke), "dust as the ground is broken");
        assert_eq!(rise.sites, vec![g.plots[2].centre]);
        let first = cut(&out);
        let takes = rise.seen[&plot_key(&g.plots[2])].takes;
        assert!((5.0..12.0).contains(&takes), "{takes}");
        // Part way: walls higher, and a frame and scaffolding about them.
        let out = frame(&g, &mut rise, 10.0 + 0.6 * takes);
        assert!(cut(&out) > first && first >= 0.99, "{first} {}", cut(&out));
        assert!(made(&out) > 30, "{}", made(&out));
        assert!(out.iter().any(|i| matches!(i.model, Model::Pedestrian(_))), "builders");
        // Paused, it stays as it is however long that is.
        rise.pace = 0.0;
        let still = frame(&g, &mut rise, 500.0);
        assert_eq!(cut(&still), cut(&out));
        assert!(rise.finished.is_empty());
        // Done: once, where it stands, whole.
        rise.pace = 1.0;
        let out = frame(&g, &mut rise, 500.0 + 0.5 * takes);
        assert_eq!(rise.finished, vec![g.plots[2].centre]);
        assert_eq!((made(&out), cut(&out) < 0.9), (0, true));
        frame(&g, &mut rise, 501.0 + 0.5 * takes);
        assert!(rise.finished.is_empty() && rise.sites.is_empty());
        // A jump in time (a load), or an undo, doesn't raise anything.
        g.week += 12;
        g.plots[4].building = Some(Building::new(BKind::Cottage, 0));
        g.plots[0].building.as_mut().unwrap().level = 2;
        frame(&g, &mut rise, 600.0);
        assert!(rise.sites.is_empty());
        g.plots[3].building = Some(Building::new(BKind::Cottage, 0));
        rise.settle();
        frame(&g, &mut rise, 601.0);
        assert!(rise.sites.is_empty());
    }

    #[test]
    fn a_service_goes_up_too_and_the_rest_are_drawn_without_it_meanwhile() {
        use era_world::services::Service;
        let mut g = street();
        let (a, b) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        g.build_way(&straight([a, b], [a + 12.0, b]), Way::Street, false);
        g.town.fire_unlocked = true;
        let mut rise = Rise::default();
        frame(&g, &mut rise, 0.0);
        g.build_service(Service::Fire, [a + 6.0, b - 1.0]).unwrap();
        let out = frame(&g, &mut rise, 1.0);
        assert_eq!(rise.raising, vec![0]);
        assert!(rise.is_raising(g.services[0].centre()));
        assert!(out.iter().any(|i| matches!(i.model, Model::FireStation(_)) && i.ground[3] % WEAR_STEP >= 1.0));
        assert!(services_but(&g, &rise.raising).is_empty());
        frame(&g, &mut rise, 40.0);
        assert!(rise.raising.is_empty() && rise.raising_key == 0);
        assert_eq!(rise.finished, vec![g.services[0].centre()]);
        assert!(services_but(&g, &rise.raising).iter().any(|i| matches!(i.model, Model::FireStation(_))));
    }
}

#[cfg(test)]
mod add_on_tests {
    use super::*;

    #[test]
    fn spruced_houses_find_room_for_porches_and_shops_for_awnings() {
        let mut porches = Vec::new();
        let mut awnings = Vec::new();
        for m in Model::all() {
            match m {
                Model::Cottage(..) | Model::Detached(..) | Model::House(..) | Model::Townhouse(..) | Model::MillHouse(..) => {
                    if !porch_spots(m).is_empty() {
                        porches.push(m);
                    }
                }
                Model::Shop(..) | Model::Store(..) | Model::Retail(..) => {
                    if awning_spot(m).is_some() {
                        awnings.push(m);
                    }
                }
                _ => {}
            }
        }
        eprintln!("porches: {} {:?}", porches.len(), &porches[..porches.len().min(12)]);
        eprintln!("awnings: {} {:?}", awnings.len(), &awnings[..awnings.len().min(12)]);
        assert!(porches.len() >= 10 && awnings.len() >= 5);
    }

    #[test]
    fn bus_stops_stay_clear_of_street_trees() {
        use era_world::net::Way;
        let mut g = Game::open(7);
        g.money = 1e6;
        g.own_all();
        g.year_set(1975);
        let a = g.map.road[1];
        let b = [a[0] + 14.0, a[1]];
        let plan = g.build_way(&era_world::geom::straight(a, b), Way::Boulevard, false);
        assert!(plan.problem.is_none(), "{:?}", plan.problem);
        let mid = [a[0] + 7.0, a[1]];
        let _ = g.pave(mid);
        g.toggle_bus(mid).unwrap();
        let props = street_props(&g);
        let stops: Vec<_> = props.iter().filter(|i| matches!(i.model, Model::BusStop(_))).collect();
        let trees: Vec<_> = props.iter().filter(|i| matches!(i.model, Model::Tree(_))).collect();
        assert!(!stops.is_empty(), "expected bus stops along boulevard");
        assert!(!trees.is_empty(), "expected boulevard street/median trees");
        for st in &stops {
            for tr in &trees {
                let d = ((st.pos[0] - tr.pos[0]).powi(2) + (st.pos[2] - tr.pos[2]).powi(2)).sqrt();
                assert!(d >= 0.9, "tree placed too close ({d:.2}) to bus stop at {:?}", st.pos);
            }
        }
    }

    #[test]
    fn fire_and_school_sit_above_front_slope_and_grounds_drape() {
        use era_world::net::Way;
        use era_world::services::Service;
        let mut g = Game::open(4);
        g.money = 1e6;
        g.own_all();
        g.town.fire_unlocked = true;
        g.year_set(1925);
        let a = [g.map.valley().0[0] + 14.0, g.map.valley().0[1] + 18.0];
        let b = [g.map.valley().0[0] + 28.0, g.map.valley().0[1] + 18.0];
        let p = g.build_way(&era_world::geom::straight(a, b), Way::Street, false);
        assert!(p.problem.is_none(), "{:?}", p.problem);
        // (Off the bank where the street cuts into the hill at 15.5 to 16.)
        g.build_service(Service::Fire, [g.map.valley().0[0] + 15.0, g.map.valley().0[1] + 17.0]).unwrap();
        g.build_service(Service::School, [g.map.valley().0[0] + 21.0, g.map.valley().0[1] + 17.0]).unwrap();

        let insts = services(&g);
        let fire = insts.iter().find(|i| matches!(i.model, Model::FireStation(_))).expect("fire station drawn");
        let school = insts.iter().find(|i| i.model == Model::School).expect("school drawn");
        let field = insts.iter().find(|i| i.model == Model::Grounds(crate::models::GROUNDS_FIELD)).expect("school field drawn");
        assert!((field.ground[3] - DRAPE).abs() < 1e-3, "playing field should drape over terrain, got {}", field.ground[3]);

        let fire_site = g.services.iter().find(|s| s.kind == Service::Fire).unwrap();
        let school_site = g.services.iter().find(|s| s.kind == Service::School).unwrap();
        let fire_front = lerp(fire_site.corners[0], fire_site.corners[1], 0.5);
        let school_front = lerp(school_site.corners[0], school_site.corners[1], 0.5);
        assert!(fire.pos[1] >= ground_y(&g.map, fire_front[0], fire_front[1]) - 0.01, "fire station sunk below street");
        assert!(school.pos[1] >= ground_y(&g.map, school_front[0], school_front[1]) - 0.01, "school sunk below street");
    }

    #[test]
    fn frontage_generates_paths_and_aprons_for_homes_shops_and_services() {
        use era_world::net::Way;
        use era_world::plots::Building;
        use era_world::services::Service;
        let mut g = Game::open(9);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.own_all();
        g.town.fire_unlocked = true;
        g.year_set(1930);
        let (a, b) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        g.build_way(&straight([a, b], [a + 14.0, b]), Way::Street, false);
        g.plots[0].building = Some(Building::new(BKind::Cottage, 0));
        g.plots[1].building = Some(Building::new(BKind::Shop, 0));
        g.plots[2].building = Some(Building::new(BKind::Mill, 0));
        g.build_service(Service::Fire, [a + 8.0, b + 1.2]).unwrap();
        g.build_service(Service::School, [a + 11.0, b + 1.2]).unwrap();

        let m = plots(&g, false);
        assert!(m.positions.len() > 200, "expected rich subdivided frontage geometry, got {} verts", m.positions.len());
        let lum = |c: &Rgba| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        let paint = mat::alpha(mat::PAINT);
        assert!(m.colors.iter().all(|c| c[3] == paint || lum(c) <= 0.6), "non-paint colors must stay darker than snow threshold");
    }

    #[test]
    fn offer_ghost_placement_matches_built_service() {
        use era_world::events::{Offer, OfferKind};
        use era_world::services::Service;
        let mut g = Game::open(9);
        g.money = 1e6;
        g.own_all();
        g.year_set(1905);
        // Place a street near the rail line so landmark_sites finds a valid RailYard & SteelWorks site.
        let rail_y = g.map.rail[0][1];
        let a = [g.map.valley().0[0] + 20.0, rail_y - 2.0];
        let b = [g.map.valley().0[0] + 36.0, rail_y - 2.0];
        let _ = g.build_way(&straight(a, b), era_world::net::Way::Street, false);
        let site = g
            .landmark_sites(Service::RailYard)
            .into_iter()
            .next()
            .or_else(|| g.landmark_sites(Service::Asylum).into_iter().next())
            .expect("expected a valid landmark site");
        let kind = if site.kind == Service::RailYard { OfferKind::RailYard } else { OfferKind::Asylum };
        let offer = Offer { kind, site: Some(site.clone()), line: None, week: g.week, cost: 0.0, detail: String::new() };
        let preview = offer_preview(&g, &offer);
        assert!(!preview.instances.is_empty(), "offer ghost must contain landmark instances");
        assert!(!preview.overlay.positions.is_empty(), "offer ghost must include footprint outline");
        assert!(preview.focus.is_some(), "site offer must provide a camera focus target");

        let ghost_main = preview
            .instances
            .iter()
            .find(|i| matches!(i.model, Model::RailYard(_) | Model::Asylum))
            .expect("main landmark ghost instance");

        // Now accept the offer and verify the built service matches the ghost's placement identically!
        g.offers.open = Some(offer);
        g.accept_offer();
        let built_site = g.services.last().expect("service placed after accept_offer");
        assert_eq!(built_site.corners, site.corners);
        assert!((built_site.yaw() - site.yaw()).abs() < 1e-5);
        let built = service_instances(&g, built_site);
        let built_main = built
            .iter()
            .find(|i| i.model == ghost_main.model)
            .expect("built landmark instance");
        assert_eq!(ghost_main.model, built_main.model);
        assert!((ghost_main.yaw - built_main.yaw).abs() < 1e-5, "ghost yaw {} != built yaw {}", ghost_main.yaw, built_main.yaw);
        for axis in 0..3 {
            assert!((ghost_main.pos[axis] - built_main.pos[axis]).abs() < 1e-4, "ghost pos {:?} != built pos {:?}", ghost_main.pos, built_main.pos);
            assert!((ghost_main.scale[axis] - built_main.scale[axis]).abs() < 1e-4, "ghost scale {:?} != built scale {:?}", ghost_main.scale, built_main.scale);
        }
    }

    #[test]
    fn rail_yard_spawns_real_rolling_stock_switcher_and_depot_riders() {
        use era_world::services::Service;
        let mut g = Game::open(9);
        g.money = 1e6;
        g.own_all();
        g.year_set(1920);
        let rail_y = g.map.rail[0][1];
        let a = [g.map.valley().0[0] + 18.0, rail_y - 2.2];
        let b = [g.map.valley().0[0] + 38.0, rail_y - 2.2];
        let _ = g.build_way(&straight(a, b), era_world::net::Way::Street, false);
        g.build_service(Service::Depot, [g.map.valley().0[0] + 22.0, rail_y - 0.8]).unwrap();
        let yard = g.landmark_sites(Service::RailYard).into_iter().next().expect("rail yard site");
        g.services.push(yard);

        let insts = services(&g);
        let boxcars = insts.iter().filter(|i| matches!(i.model, Model::Boxcar(_))).count();
        let riders = insts.iter().filter(|i| matches!(i.model, Model::Pedestrian(_))).count();
        assert!(boxcars >= 2, "rail yard should draw real Boxcar rolling stock, got {boxcars}");
        assert!(riders >= 2, "depot platform should show waiting riders, got {riders}");

        let motion = plant_motion(&g, 2.5, |_| true);
        assert!(motion.iter().any(|i| matches!(i.model, Model::Locomotive(_))), "active rail yard should animate a switcher locomotive");
    }

    #[test]
    fn port_and_expanding_docks_grow_deeper_with_varied_ships() {
        use era_world::net::Way;
        use era_world::plots::{BKind, Building, Zone};
        use era_world::services::Service;
        use std::collections::HashSet;

        // Flat terrain with a broad open waterfront bay (z >= 52 is deep open water).
        let mut g = Game::flat(42, [96.0, 96.0]);
        g.money = 1e6;
        g.year_set(1975);
        {
            let h = &mut g.map.ground.height;
            for j in 0..h.ny {
                for i in 0..h.nx {
                    if j as f32 * h.step >= 52.0 {
                        h.set(i, j, -1.4);
                    }
                }
            }
        }
        assert_eq!(g.build_way(&straight([20.0, 49.0], [76.0, 49.0]), Way::Street, false).problem, None);
        g.build_service(Service::Port, [48.0, 50.6]).expect("place 3x2 port on waterfront");
        let port_idx = g.services.iter().position(|s| s.kind == Service::Port).unwrap();
        g.services[port_idx].staff = g.services[port_idx].staff_needed();

        // Check initial enlarged 3x2 port & deep initial finger piers.
        let initial = service_instances(&g, &g.services[port_idx]);
        let main_port = initial.iter().find(|i| matches!(i.model, Model::Port(_))).expect("port model");
        assert!((main_port.scale[0] - 3.0).abs() < 0.05, "port should be 3u wide, got {}", main_port.scale[0]);
        let initial_pier = initial
            .iter()
            .filter(|i| matches!(i.model, Model::Jetty(_)))
            .map(|i| i.scale[2])
            .fold(0.0f32, f32::max);
        assert!(initial_pier >= 1.75, "initial finger pier should reach >= 1.75u into water, got {initial_pier}");

        // Load the port with waterfront industry and accept 3 growth offers (2 DockBerths + 1 DockWarehouse).
        for p in g.plots.iter_mut().filter(|p| dist(p.centre, [48.0, 50.6]) < 12.0).take(24) {
            let mut b = Building::new(BKind::Mill, 0);
            (b.cap, b.occ) = (80, 80);
            (p.building, p.zone) = (Some(b), Some(Zone::Ind));
        }
        for _ in 0..3 {
            g.week += 60;
            let offer = g.growth_offer_now().expect("port growth offer");
            g.offers.open = Some(offer);
            g.accept_offer();
            for s in &mut g.services {
                s.staff = s.staff_needed();
            }
        }
        let berth_count = g.services.iter().filter(|s| s.kind == Service::DockBerth).count();
        assert!(berth_count >= 2, "expected at least 2 DockBerth annexes, got {berth_count}");

        // Parent port piers grow deeper when annexes attach!
        let after_port = service_instances(&g, &g.services[port_idx]);
        let grown_pier = after_port
            .iter()
            .filter(|i| matches!(i.model, Model::Jetty(_)))
            .map(|i| i.scale[2])
            .fold(0.0f32, f32::max);
        assert!(grown_pier > initial_pier + 0.5, "port piers should grow deeper as annexes attach: {initial_pier} -> {grown_pier}");

        // Whole expanded harbor has deeper berth piers AND at least 3 distinct ship types!
        let all_insts = services(&g);
        let max_berth_pier = all_insts
            .iter()
            .filter(|i| matches!(i.model, Model::Jetty(_)))
            .map(|i| i.scale[2])
            .fold(0.0f32, f32::max);
        assert!(max_berth_pier >= grown_pier, "expanded dock berths should reach deep into the water: {max_berth_pier} vs {grown_pier}");

        let ship_kinds: HashSet<u8> = all_insts
            .iter()
            .filter_map(|i| match i.model {
                Model::Ship(k) => Some(k),
                _ => None,
            })
            .collect();
        assert!(ship_kinds.len() >= 3, "expanded modern harbor should display at least 3 distinct ship types (freight/tanker/container/tug), got {:?}", ship_kinds);
    }
}
