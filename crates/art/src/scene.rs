//! Places models on the map: buildings facing their street, trees, parked
//! cars, smoke from working mills, flames on burning lots. Keeps a little
//! state so new buildings rise out of the ground.

use crate::mesh::*;
use crate::models::{BUILDING_VARIANTS, Model, WORKS_VARIANTS};
use crate::overlay::{self, Overlay};
use crate::terrain::{hash, hash01};
use era_sim::traffic::neighbors;
use era_sim::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub model: Model,
    pub pos: V3,
    pub yaw: f32,
    pub scale: V3,
    pub tint: Rgba,
}

impl Instance {
    pub fn new(model: Model, pos: V3, yaw: f32) -> Self {
        Instance {
            model,
            pos,
            yaw,
            scale: [1.0; 3],
            tint: [1.0; 4],
        }
    }
}

/// Seconds a new building takes to rise.
pub const BUILD_SECONDS: f32 = 1.5;
/// How long the dust from a new building hangs about.
pub const DUST_SECONDS: f32 = BUILD_SECONDS + 1.3;

pub fn tile_centre(i: usize) -> V3 {
    [(i % W) as f32 + 0.5, 0.0, (i / W) as f32 + 0.5]
}

/// Yaw that turns a model's +Z front toward neighbour tile j.
pub fn yaw_toward(i: usize, j: usize) -> f32 {
    let dx = (j % W) as f32 - (i % W) as f32;
    let dz = (j / W) as f32 - (i / W) as f32;
    dx.atan2(dz)
}

fn variant(i: usize) -> u8 {
    (hash(i, 7) % BUILDING_VARIANTS as u32) as u8
}

/// Which way a building merged across two lots faces: the street both
/// lots front, else across the pair.
fn wide_yaw(w: &World, a: usize) -> f32 {
    let Some(p) = w.tiles[a].building.as_ref().and_then(|b| b.partner(a)) else { return 0.0 };
    let (dx, dz) = w.shared_front(a, p).unwrap_or(if p == a + 1 { (0, 1) } else { (1, 0) });
    (dx as f32).atan2(dz as f32)
}

/// Which way a building on a block of four lots (anchor a, the north-west
/// one) faces: a side with a street, south, east, north or west first.
fn block_yaw(w: &World, a: usize) -> f32 {
    let (x, y) = ((a % W) as i32, (a / W) as i32);
    let road = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H && w.tiles[idx(x as usize, y as usize)].kind.is_road();
    for ((dx, dz), cells) in [((0, 1), [(x, y + 2), (x + 1, y + 2)]), ((1, 0), [(x + 2, y), (x + 2, y + 1)]), ((0, -1), [(x, y - 1), (x + 1, y - 1)]), ((-1, 0), [(x - 1, y), (x - 1, y + 1)])] {
        if cells.iter().any(|&(cx, cy)| road(cx, cy)) {
            return (dx as f32).atan2(dz as f32);
        }
    }
    0.0
}

/// The lot (see `era_sim::lots`) a building on tile i stands on, when it
/// isn't simply the tile: a lot on a curve or at an angled corner.
pub fn odd_parcel(w: &World, i: usize) -> Option<&era_sim::lots::Parcel> {
    if !matches!(w.tiles[i].kind, Kind::Lot(_)) {
        return None;
    }
    let p = w.parcel_at(i)?;
    let (x0, z0) = ((i % W) as f32, (i / W) as f32);
    let square = p.poly.len() == 4
        && p.poly.iter().all(|v| {
            let (fx, fz) = (v[0] - x0, v[1] - z0);
            (fx.abs() < 0.02 || (fx - 1.0).abs() < 0.02) && (fz.abs() < 0.02 || (fz - 1.0).abs() < 0.02)
        });
    (!square).then_some(p)
}

/// The model that represents tile i's structure, if any, and which way it faces.
pub fn structure(w: &World, i: usize) -> Option<(Model, f32)> {
    let t = &w.tiles[i];
    let face = |pred: &dyn Fn(&Tile) -> bool| -> f32 {
        // Prefer south, east, north, west so rows line up.
        let order = [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)];
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        for (dx, dy) in order {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                continue;
            }
            let j = ny as usize * W + nx as usize;
            if pred(&w.tiles[j]) {
                return yaw_toward(i, j);
            }
        }
        0.0
    };
    let road = |t: &Tile| t.kind.is_road();
    let model = match (&t.building, t.kind) {
        (Some(b), _) if b.ruin => {
            let k = match b.kind {
                BKind::Tenement | BKind::Apartment | BKind::Garden | BKind::Tower | BKind::Office => 1,
                BKind::Mill | BKind::Factory => 2,
                _ => 0,
            };
            Model::Ruin(k)
        }
        (Some(b), _) if b.wide > 0 && !era_sim::merge::big(b.kind) => {
            let k = match b.kind {
                BKind::Shop => 0,
                BKind::Store => 1,
                BKind::Mill => 2,
                BKind::Factory => 3,
                BKind::Rowhouse | BKind::Tenement | BKind::Townhouse => 4,
                BKind::Apartment | BKind::Garden => 5,
                BKind::Cottage => 6,
                _ => 7,
            };
            return Some((Model::Wide(k, variant(i) % crate::models::WIDE_VARIANTS, b.level.clamp(1, 3)), wide_yaw(w, i)));
        }
        (Some(b), _) if b.style >= 2 && matches!(b.kind, BKind::Detached | BKind::Apartment | BKind::Store | BKind::Factory) => {
            let (st, l) = ((b.style - 2).min(crate::models::LATER_STYLES - 1), b.level.clamp(1, 3));
            let k = variant(i) % crate::models::LATER_VARIANTS;
            match b.kind {
                BKind::Detached => Model::House(st, k, l),
                BKind::Apartment => Model::Block(st, k, l),
                BKind::Store => Model::Retail(st, k, l),
                _ => Model::Works(st, k, l),
            }
        }
        (Some(b), _) => {
            let l = b.level.clamp(1, 3);
            let k3 = variant(i) % crate::models::LATER_VARIANTS;
            // A tower or office on two lots side by side has its own long model.
            let long = era_sim::merge::big(b.kind) && b.wide > 0 && !b.block();
            match b.kind {
                BKind::Rowhouse => Model::Rowhouse(variant(i), l),
                BKind::Tenement => Model::Tenement(variant(i), l),
                BKind::Detached => Model::Detached(variant(i), l),
                BKind::Cottage if b.suburb => Model::Suburban(variant(i), l),
                BKind::Cottage => Model::Cottage(variant(i), l),
                BKind::Apartment => Model::Apartment(variant(i), l),
                BKind::Townhouse => Model::Townhouse(b.style.saturating_sub(1).min(crate::models::TOWNHOUSE_STYLES - 1), k3, l),
                // Garden apartments: the brick and the stucco garden courts.
                BKind::Garden => Model::Block(if b.style >= 4 { 2 } else { 0 }, k3, l),
                BKind::Tower => Model::Tower(b.style.saturating_sub(3).min(crate::models::HIGHRISE_STYLES - 1), k3, if long { l + 3 } else { l }),
                BKind::Office => Model::Office(b.style.saturating_sub(3).min(crate::models::HIGHRISE_STYLES - 1), k3, if long { l + 3 } else { l }),
                BKind::Mill => Model::Mill(variant(i) % WORKS_VARIANTS, l),
                BKind::Factory => Model::Factory(variant(i) % WORKS_VARIANTS, l),
                BKind::Shop => Model::Shop(variant(i), l),
                BKind::Store => Model::Store(variant(i), l),
                BKind::Farm => match era_sim::farms::crop_of(i) {
                    era_sim::farms::Crop::Farmstead => Model::Farmstead(farm_era(w.year()), (hash(i, 600) % 4) as u8),
                    _ => return None, // fields: see `farm_instances`
                },
            }
        }
        (None, Kind::Depot) => {
            return Some((
                Model::Depot,
                face(&|t: &Tile| t.kind == Kind::Rail || t.kind == Kind::Crossing),
            ));
        }
        (None, Kind::Service(s)) => {
            let m = match s {
                SKind::Police => Model::Police,
                SKind::Fire => Model::FireStation,
                SKind::School if t.tech >= 3 => Model::SchoolGen((t.tech - 3).min(2)),
                SKind::School => Model::School,
                SKind::College => Model::College,
                SKind::Port => return Some((Model::Port, face(&|t: &Tile| t.kind == Kind::Water))),
                SKind::Park => Model::Park,
                SKind::Hospital => Model::Hospital,
                SKind::Waterworks => Model::Waterworks(t.tech.min(2)),
                SKind::SewageWorks => Model::SewageWorks,
                SKind::GrainElevator => Model::GrainElevator((t.tech >= 2) as u8),
                SKind::SteelWorks => Model::SteelWorks,
                SKind::RailYard => {
                    return Some((
                        Model::RailYard,
                        face(&|t: &Tile| t.kind == Kind::Rail || t.kind == Kind::Crossing),
                    ));
                }
                SKind::Fairground => Model::Fairground,
                SKind::Asylum => Model::Asylum,
                SKind::Mall => Model::Mall(w.mall_dead() as u8),
                SKind::TownCentre => Model::TownCentre,
            };
            m
        }
        _ => return None,
    };
    Some((model, face(&road)))
}


/// How a multi-tile building is laid out on its footprint.
pub struct Layout {
    /// Where the main model stands, how big (in tiles) and which way it faces.
    pub centre: V3,
    pub size: f32,
    /// How many times longer than `size` it runs along its front (a tower
    /// on two lots side by side).
    pub long: f32,
    pub yaw: f32,
    /// The rest of the footprint: model, tile centre, yaw.
    pub extras: Vec<(Model, V3, f32)>,
}

/// The layout of the building anchored at a, if it covers more than a tile.
pub fn layout(w: &World, a: usize, model: Model, yaw: f32) -> Option<Layout> {
    use crate::models::*;
    // A tower or office on a block of four stands in its middle, twice
    // the size; on two lots side by side, twice as long down the street.
    if let Some(b) = w.tiles[a].building.as_ref()
        && era_sim::merge::big(b.kind)
        && b.wide > 0
        && matches!(model, Model::Tower(..) | Model::Office(..) | Model::Ruin(_))
    {
        let lots: Vec<usize> = std::iter::once(a).chain(b.partners(a)).collect();
        let centre = scale(lots.iter().fold([0.0; 3], |acc, &j| add(acc, tile_centre(j))), 1.0 / lots.len() as f32);
        return Some(if b.block() {
            Layout { centre, size: 2.0, long: 1.0, yaw: block_yaw(w, a), extras: Vec::new() }
        } else {
            Layout { centre, size: 1.0, long: 2.0, yaw: wide_yaw(w, a), extras: Vec::new() }
        });
    }
    // A building merged across two lots stands between them.
    if let Some(p) = w.tiles[a].building.as_ref().and_then(|b| b.partner(a))
        && matches!(model, Model::Wide(..))
    {
        let (ca, cp) = (tile_centre(a), tile_centre(p));
        return Some(Layout { centre: scale(add(ca, cp), 0.5), size: 1.0, long: 1.0, yaw, extras: Vec::new() });
    }
    let Kind::Service(s) = w.tiles[a].kind else { return None };
    let site = w.site_of(a);
    if site.w * site.h <= 1 {
        return None;
    }
    let tiles: Vec<usize> = site.tiles().collect();
    let inside = |x: i32, z: i32| {
        x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H && tiles.contains(&idx(x as usize, z as usize))
    };
    let at = |x: i32, z: i32| -> Option<&Tile> {
        (x >= 0 && z >= 0 && (x as usize) < W && (z as usize) < H).then(|| &w.tiles[idx(x as usize, z as usize)])
    };
    // Quays and sidings: the same model down the whole frontage, each
    // facing the water or the line.
    if matches!(s, SKind::Port | SKind::RailYard) {
        let feat = |t: &Tile| if s == SKind::Port { t.kind == Kind::Water } else { t.kind.is_rail() };
        let mut extras = Vec::new();
        for &j in &tiles[1..] {
            let (x, z) = ((j % W) as i32, (j / W) as i32);
            let face = [(0, 1), (1, 0), (0, -1), (-1, 0)]
                .into_iter()
                .find(|&(dx, dz)| !inside(x + dx, z + dz) && at(x + dx, z + dz).is_some_and(feat))
                .map(|(dx, dz)| (dx as f32).atan2(dz as f32))
                .unwrap_or(yaw);
            extras.push((model, tile_centre(j), face));
        }
        return Some(Layout { centre: tile_centre(a), size: 1.0, long: 1.0, yaw, extras });
    }
    let (sw, sh) = (site.w as i32, site.h as i32);
    let sq = sw.min(sh);
    let (ax, az) = ((a % W) as i32, (a / W) as i32);
    let road = |x: i32, z: i32| !inside(x, z) && at(x, z).is_some_and(|t| t.kind.is_road());
    // Road tiles along each side of a square (x0, z0, size n): S, E, N, W.
    let sides = |x0: i32, z0: i32, n: i32| -> [usize; 4] {
        let c = |f: &dyn Fn(i32) -> (i32, i32)| (0..n).filter(|&k| { let (x, z) = f(k); road(x, z) }).count();
        [c(&|k| (x0 + k, z0 + n)), c(&|k| (x0 + n, z0 + k)), c(&|k| (x0 + k, z0 - 1)), c(&|k| (x0 - 1, z0 + k))]
    };
    // The main building's square sits where it gets the most street.
    let slots: Vec<(i32, i32)> = (0..=(sw - sq)).flat_map(|ox| (0..=(sh - sq)).map(move |oz| (ax + ox, az + oz))).collect();
    let (mx, mz) = slots.iter().copied().max_by_key(|&(x, z)| (sides(x, z, sq).iter().sum::<usize>(), -(x - ax) - (z - az))).unwrap_or((ax, az));
    let ss = sides(mx, mz, sq);
    let dirs = [(0.0f32, 1.0f32), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
    let face = if ss.iter().any(|&n| n > 0) {
        let k = (0..4).max_by_key(|&k| (ss[k], 4 - k)).unwrap();
        dirs[k].0.atan2(dirs[k].1)
    } else {
        // Only the grounds reach the street: face across them.
        let all = sides(ax, az, sw.max(sh));
        let k = (0..4).max_by_key(|&k| (all[k], 4 - k)).unwrap();
        dirs[k].0.atan2(dirs[k].1)
    };
    let n = sq as f32;
    let centre = [mx as f32 + 0.5 * n, 0.0, mz as f32 + 0.5 * n];
    let era2 = w.era2();
    let g = match model {
        Model::School | Model::SchoolGen(_) => GROUNDS_FIELD,
        Model::Hospital if era2 => GROUNDS_PARKING,
        Model::Waterworks(_) | Model::SewageWorks => GROUNDS_RESERVOIR,
        Model::SteelWorks => GROUNDS_YARD,
        Model::Fairground => GROUNDS_FAIR,
        Model::Mall(0) => GROUNDS_PARKING,
        Model::Mall(_) => GROUNDS_DEAD_LOT,
        Model::TownCentre => GROUNDS_PLAZA,
        _ => GROUNDS_GREEN,
    };
    let extras = tiles
        .iter()
        .filter(|&&j| {
            let (x, z) = ((j % W) as i32, (j / W) as i32);
            !(x >= mx && x < mx + sq && z >= mz && z < mz + sq)
        })
        .map(|&j| (Model::Grounds(g), tile_centre(j), face))
        .collect();
    Some(Layout { centre, size: n, long: 1.0, yaw: face, extras })
}

/// Grime and age: condition 1 is fresh, 0 is derelict.
pub fn weathered(condition: f32, abandoned: bool, empty: bool) -> Rgba {
    if abandoned {
        return [0.42, 0.38, 0.35, 1.0];
    }
    let c = mix([1.0; 4], [0.62, 0.58, 0.50, 1.0], (1.0 - condition) * 0.8);
    if empty { darken(c, 0.88) } else { c }
}

/// Rough roof height of a building model, for placing flames.
pub fn building_height(k: BKind, level: u8) -> f32 {
    let l = level as f32;
    match k {
        BKind::Rowhouse => 0.3 + 0.1 * l,
        BKind::Tenement => 0.45 + 0.15 * l,
        BKind::Detached => 0.25 + 0.08 * l,
        BKind::Cottage => 0.22 + 0.03 * l,
        BKind::Apartment => 0.45 + 0.2 * l,
        BKind::Mill | BKind::Factory => 0.35 + 0.1 * l,
        BKind::Shop | BKind::Store => 0.25 + 0.1 * l,
        BKind::Farm => 0.3,
        BKind::Townhouse => 0.27 + 0.15 * l.min(2.0),
        BKind::Garden => 0.17 + 0.17 * l,
        BKind::Tower => 1.5 + 0.45 * l,
        BKind::Office => 0.96 + 0.48 * l,
    }
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[derive(Default)]
pub struct SceneState {
    /// Per tile: the structure last seen and when it appeared (seconds).
    seen: Vec<Option<(Model, f32)>>,
    /// How far the sim is into the current month (0..1), so fire crews
    /// move smoothly between monthly ticks.
    pub month_frac: f32,
    /// Buildings that finished going up in the last `instances` call.
    pub finished: Vec<usize>,
    /// The clock at the last `instances` call.
    last: f32,
}

impl SceneState {
    pub fn new() -> Self {
        SceneState {
            seen: Vec::new(),
            month_frac: 0.0,
            finished: Vec::new(),
            last: 0.0,
        }
    }

    /// Put up again (from the ground, dust and all) the building nearest
    /// (x, z), and say which tile it stands on: a test aid for screenshots.
    pub fn rebuild_near(&mut self, w: &World, x: f32, z: f32, time: f32) -> Option<usize> {
        let near = (0..N)
            .filter(|&i| w.tiles[i].building.is_some() && self.seen.get(i).is_some_and(|s| s.is_some()))
            .min_by(|&a, &b| {
                let d = |i: usize| (tile_centre(i)[0] - x).hypot(tile_centre(i)[2] - z);
                d(a).total_cmp(&d(b))
            })?;
        if let Some(s) = self.seen[near].as_mut() {
            s.1 = time;
        }
        Some(near)
    }

    /// Everything to draw this frame. `time` is a running clock in seconds.
    pub fn instances(&mut self, w: &World, ov: Overlay, time: f32) -> Vec<Instance> {
        let first = self.seen.is_empty();
        if first {
            self.seen = vec![None; N];
        }
        let era2 = w.era2();
        let mut out = Vec::new();
        self.finished.clear();
        for i in 0..N {
            let t = &w.tiles[i];
            let c = tile_centre(i);
            let s = structure(w, i);
            // Construction: track when each structure appeared.
            let born = match (self.seen[i], s) {
                (Some((m0, t0)), Some((m1, _))) if m0 == m1 => t0,
                (_, Some((m1, _))) => {
                    let t0 = if first { -100.0 } else { time };
                    self.seen[i] = Some((m1, t0));
                    t0
                }
                (_, None) => {
                    self.seen[i] = None;
                    0.0
                }
            };
            if let Some((model, yaw)) = s {
                let grow = smoothstep((time - born) / BUILD_SECONDS).max(0.02);
                let lay = layout(w, i, model, yaw);
                let (c, yaw, size, long) = match &lay {
                    Some(l) => (l.centre, l.yaw, l.size, l.long),
                    None => match odd_parcel(w, i) {
                        Some(p) => ([p.centre[0], 0.0, p.centre[1]], p.yaw(), 1.0, 1.0),
                        None => (c, yaw, 1.0, 1.0),
                    },
                };
                let mut inst = Instance::new(model, c, yaw);
                // A building on a bigger footprint is drawn bigger, but
                // not as much taller.
                // (Long models are built long already.)
                let sx = if matches!(model, Model::Tower(_, _, 4..) | Model::Office(_, _, 4..)) { size } else { size * long };
                inst.scale = [sx, grow * (1.0 + 0.35 * (size * long - 1.0)), size];
                // Building-site dust: low puffs rolling out round the base
                // while it goes up, settling just after it's done (not for
                // what was already standing when the town was loaded).
                let age = time - born;
                if t.building.is_some() && born > -50.0 && self.last - born < BUILD_SECONDS && age >= BUILD_SECONDS {
                    self.finished.push(i);
                }
                if born > -50.0 && age >= 0.0 && age < DUST_SECONDS && model != Model::Smoke {
                    let ph = age / DUST_SECONDS;
                    let fade = (1.0 - ph) * (age * 5.0).min(1.0);
                    for k in 0..12 {
                        let a = k as f32 / 12.0 * std::f32::consts::TAU + hash01(i, 40 + k) * 0.6;
                        let r = (0.28 + 0.3 * ph + 0.06 * hash01(i, 50 + k)) * size;
                        let mut d = Instance::new(Model::Smoke, [c[0] + r * a.cos(), c[1] + 0.05 + 0.12 * ph, c[2] + r * a.sin()], 0.0);
                        let sz = (1.6 + 2.4 * ph) * size.sqrt();
                        d.scale = [sz * 1.3, sz * 0.8, sz * 1.3];
                        let g = 0.85 + 0.1 * hash01(i, 60 + k);
                        d.tint = [0.95 * g, 0.88 * g, 0.74 * g, fade];
                        out.push(d);
                    }
                }
                if let Some(b) = &t.building {
                    inst.tint = weathered(b.condition, b.abandoned && b.fire == 0, b.occ == 0);
                    // No two neighbours quite alike: a little brightness and warmth.
                    let j = 0.92 + 0.12 * hash01(i, 301);
                    let warm = 0.04 * (hash01(i, 302) - 0.5);
                    inst.tint = [
                        inst.tint[0] * j * (1.0 + warm),
                        inst.tint[1] * j,
                        inst.tint[2] * j * (1.0 - warm),
                        inst.tint[3],
                    ];
                    // ... and a little taller or squatter (homes and shops).
                    if matches!(b.kind.zone(), Zone::Res | Zone::Com) && b.wide == 0 {
                        inst.scale[1] *= 0.94 + 0.12 * hash01(i, 303);
                    }
                    if b.abandoned && !b.ruin && b.fire == 0 {
                        inst.scale[1] *= 0.92;
                    }
                    if b.fire > 0 {
                        // Glowing and blackening as it burns.
                        let flick = 0.5 + 0.5 * (time * 7.0 + i as f32).sin();
                        let char = (b.fire as f32 * 0.25).min(0.7);
                        inst.tint = mix(
                            darken(inst.tint, 1.0 - char),
                            [1.0, 0.45, 0.15, 1.0],
                            0.25 + 0.15 * flick,
                        );
                    } else if !b.ruin && t.burn > 0 {
                        inst.tint = darken(inst.tint, 1.0 - 0.04 * t.burn as f32); // scorched
                    }
                }
                if let (Overlay::None | Overlay::Traffic, _) = (ov, ()) {
                } else if let Some(v) = overlay::value(w, i, ov) {
                    inst.tint = mix(inst.tint, overlay::heat(v), 0.65);
                } else {
                    inst.tint = darken(inst.tint, 0.6);
                }
                if model == Model::Fairground && w.fair_until.is_none() {
                    inst.tint = [0.55, 0.5, 0.45, 1.0]; // closed and decaying
                }
                out.push(inst);
                if lay.is_none() && grow > 0.99 && ov == Overlay::None {
                    if let Some((si, em, _)) = shop_sign_at(w, i, model, c, yaw) {
                        out.push(si);
                        out.extend(em);
                    }
                }
                if let Some(l) = &lay {
                    for &(m, p, y) in &l.extras {
                        let mut e = Instance::new(m, p, y);
                        e.scale = [1.0, grow, 1.0];
                        e.tint = inst.tint;
                        out.push(e);
                    }
                }
                if model == Model::SteelWorks && t.staff > 0 && grow > 0.99 {
                    for (k, st) in crate::models::STEEL_STACKS.iter().enumerate() {
                        let base = add(c, rot_y([st[0] * size, 0.0, st[2] * size], yaw));
                        let st = [st[0], st[1] * (1.0 + 0.35 * (size - 1.0)), st[2]];
                        for q in 0..3 {
                            let ph = (time * 0.3 + q as f32 / 3.0 + k as f32 * 0.21).fract();
                            let mut p = Instance::new(
                                Model::Smoke,
                                [base[0] + ph * 0.4, st[1] + ph * 0.8, base[2] + ph * 0.15],
                                0.0,
                            );
                            let sz = 0.7 + ph * 2.0;
                            p.scale = [sz, sz, sz];
                            let g = 0.45 + 0.3 * ph;
                            p.tint = [g, g * 0.95, g * 0.9, 0.9 * (1.0 - ph)];
                            out.push(p);
                        }
                    }
                }
                // A steamer that calls at a working port: moored, out to sea, back.
                if model == Model::Port
                    && t.staff >= era_sim::services::PORT_MIN_STAFF
                    && let Some((i, wj)) = w.site_of(i).tiles().flat_map(|p| neighbors(p).map(move |j| (p, j))).find(|&(_, j)| w.tiles[j].kind == Kind::Water)
                {
                    let c = tile_centre(i);
                    let d = sub(tile_centre(wj), c);
                    // Open water ahead: run out until land, then on past the map edge.
                    let (mut x, mut y) = ((wj % W) as i32, (wj / W) as i32);
                    let (sx, sy) = (d[0].round() as i32, d[2].round() as i32);
                    let mut run = 1.0f32;
                    while x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                        let u = &w.tiles[y as usize * W + x as usize];
                        if u.kind != Kind::Water && !u.bridge {
                            break;
                        }
                        x += sx;
                        y += sy;
                        run += 1.0;
                    }
                    let open_sea = !(x >= 0 && y >= 0 && x < W as i32 && y < H as i32);
                    let far = if open_sea {
                        run + 14.0
                    } else {
                        (run - 2.0).max(0.0)
                    };
                    let period = 70.0;
                    let ph = ((time + hash01(i, 13) * period) % period) / period;
                    // 0-0.25 moored, 0.25-0.55 out, 0.55-0.7 away, 0.7-1 back in
                    let (along, outbound) = if ph < 0.25 {
                        (0.0, true)
                    } else if ph < 0.55 {
                        (smoothstep((ph - 0.25) / 0.3) * far, true)
                    } else if ph < 0.7 {
                        (far, true)
                    } else {
                        ((1.0 - smoothstep((ph - 0.7) / 0.3)) * far, false)
                    };
                    let hidden = ph >= 0.55 && ph < 0.7 && open_sea;
                    if !hidden {
                        // Alongside the pier (which runs out along d), then straight out.
                        let side = [d[2] * 0.45, 0.0, -d[0] * 0.45];
                        let pos = add(add(c, scale(d, 1.25 + along)), side);
                        let yaw = if outbound {
                            yaw_toward(i, wj)
                        } else {
                            yaw_toward(wj, i)
                        };
                        let bob = 0.008 * (time * 1.3 + i as f32).sin();
                        out.push(Instance::new(
                            Model::Ship,
                            [pos[0], crate::terrain::WATER_Y + 0.05 + bob, pos[2]],
                            yaw,
                        ));
                        let f = add(pos, rot_y(crate::models::SHIP_FUNNEL, yaw));
                        for k in 0..3 {
                            let q = (time * 0.4 + k as f32 / 3.0).fract();
                            let mut p = Instance::new(
                                Model::Smoke,
                                [
                                    f[0] - d[0] * q * 0.3,
                                    crate::terrain::WATER_Y + 0.5 + q * 0.7,
                                    f[2] - d[2] * q * 0.3,
                                ],
                                0.0,
                            );
                            let sz = 0.4 + q * 1.2;
                            p.scale = [sz, sz, sz];
                            p.tint = [0.3, 0.3, 0.3, 0.8 * (1.0 - q)];
                            out.push(p);
                        }
                    }
                }
                // Smoke from working mills and factories
                if let Some(b) = &t.building
                    && b.occ > 0
                    && matches!(b.kind, BKind::Mill | BKind::Factory)
                    && grow > 0.99
                {
                    let (stack, top) = crate::models::stack_top(b.kind == BKind::Mill, b.level);
                    let base = add(c, rot_y(stack, yaw));
                    for k in 0..4 {
                        let ph = (time * 0.25 + k as f32 / 4.0 + hash01(i, 3)).fract();
                        let mut p = Instance::new(
                            Model::Smoke,
                            [base[0] + ph * 0.35, top + ph * 0.7, base[2] + ph * 0.12],
                            0.0,
                        );
                        let sz = 0.5 + ph * 1.4;
                        p.scale = [sz, sz, sz];
                        let grey = if b.kind == BKind::Mill {
                            0.72 + 0.22 * ph
                        } else {
                            0.85 + 0.1 * ph
                        };
                        p.tint = [grey, grey, grey, 0.85 * (1.0 - ph)];
                        out.push(p);
                    }
                }
            }
            // A building on fire: flames from the roof and windows, a column of black smoke.
            if let Some(b) = &t.building
                && b.fire > 0
            {
                let h = building_height(b.kind, b.level);
                let n = 3 + b.fire.min(3) as usize;
                for k in 0..n {
                    let a = k as f32 * 2.399 + i as f32;
                    let r = 0.12 + 0.12 * hash01(i, 200 + k as u32);
                    let y = h * (0.45 + 0.55 * ((k % 3) as f32 / 2.0));
                    let f = 0.8 + 0.3 * (time * (8.0 + k as f32) + a).sin();
                    let mut fl = Instance::new(
                        Model::Flame,
                        [c[0] + r * a.cos(), y, c[2] + r * a.sin()],
                        time * 0.9 + a,
                    );
                    let sz = f * (1.4 + 0.3 * b.fire.min(3) as f32);
                    fl.scale = [sz, sz * 1.3, sz];
                    out.push(fl);
                }
                for k in 0..6 {
                    let ph = (time * 0.35 + k as f32 / 6.0 + hash01(i, 7)).fract();
                    let mut p = Instance::new(
                        Model::Smoke,
                        [c[0] + ph * 0.5, h + 0.1 + ph * 2.2, c[2] + ph * 0.2],
                        0.0,
                    );
                    let sz = 1.2 + ph * 3.5;
                    p.scale = [sz, sz, sz];
                    let g = 0.12 + 0.2 * ph;
                    p.tint = [g, g, g, 0.95 * (1.0 - ph)];
                    out.push(p);
                }
            }
            // The fire crew: drives from its station along the roads, fights
            // the fire at the kerb, then goes home.
            if let Some(b) = &t.building
                && let Some((st, eta)) = b.crew
            {
                let frac = self.month_frac.clamp(0.0, 1.0);
                let eta = eta.max(1) as f32;
                // Progress along the route: 0 at the station, 1 at the fire.
                let (prog, fighting) = if b.fire > 0 {
                    let p = ((b.fire as f32 - 1.0 + frac) / eta).min(1.0);
                    (p, p >= 1.0)
                } else {
                    let base = if b.ruin { 24 } else { 12 };
                    let since = base as i32 - t.burn.min(base) as i32; // months since it ended
                    match since {
                        0 => (1.0, false),
                        1 | 2 => (1.0 - ((since - 1) as f32 + frac) / 2.0, false),
                        _ => (-1.0, false),
                    }
                };
                if prog >= 0.0
                    && let Some(route) = crew_route(w, st as usize, i)
                {
                    // Only a motorised station sends a motor engine.
                    let model = if w.motorised(st as usize) {
                        Model::FireEngine
                    } else {
                        Model::FireWagon
                    };
                    let pts: Vec<V3> = route.iter().map(|&r| tile_centre(r)).collect();
                    let kerb = *pts.last().unwrap();
                    let park = add(kerb, scale(sub(c, kerb), 0.25));
                    let mut path = pts.clone();
                    path.push(park);
                    let segs = (path.len() - 1) as f32;
                    let f = prog * segs;
                    let k = (f.floor() as usize).min(path.len() - 2);
                    let u = f - k as f32;
                    let (a, bb) = (path[k], path[k + 1]);
                    let pos = add(a, scale(sub(bb, a), u));
                    let dir = sub(bb, a);
                    let yaw = if prog >= 1.0 {
                        yaw_toward(*route.last().unwrap(), i) + std::f32::consts::FRAC_PI_2
                    } else {
                        dir[0].atan2(dir[2])
                    };
                    let mut eng = Instance::new(model, [pos[0], 0.006, pos[2]], yaw);
                    eng.scale = [1.4; 3]; // a touch large, so it reads at town scale
                    out.push(eng);
                    if fighting {
                        // Hose streams arcing onto the building.
                        let h = building_height(b.kind, b.level).max(0.4);
                        let across = [-(c[2] - pos[2]) * 0.35, 0.0, (c[0] - pos[0]) * 0.35];
                        for hose in [-1.0f32, 1.0] {
                            for q in 0..10 {
                                let ph = (time * 1.4 + q as f32 / 10.0 + 0.37 * hose).fract();
                                let aim = add(c, scale(across, hose));
                                let p0 = add(pos, scale(sub(aim, pos), ph));
                                let y = 0.2 + (h * 0.95) * (ph * (2.0 - ph));
                                let mut wtr = Instance::new(Model::Smoke, [p0[0], y, p0[2]], 0.0);
                                let sz = 0.45 + 1.1 * ph;
                                wtr.scale = [sz, sz, sz];
                                wtr.tint = [0.82, 0.92, 1.0, 0.9 - 0.4 * ph];
                                out.push(wtr);
                            }
                        }
                        // Steam where the water meets the fire.
                        for q in 0..3 {
                            let ph = (time * 0.6 + q as f32 / 3.0).fract();
                            let mut st = Instance::new(
                                Model::Smoke,
                                [c[0] - 0.1 + ph * 0.3, h + ph * 1.2, c[2]],
                                0.0,
                            );
                            let sz = 1.0 + ph * 2.5;
                            st.scale = [sz, sz, sz];
                            st.tint = [0.95, 0.95, 0.95, 0.7 * (1.0 - ph)];
                            out.push(st);
                        }
                    }
                }
            }
            // A smouldering shell for a few months after it burns out.
            if let Some(b) = &t.building
                && b.ruin
                && t.burn > 18
            {
                for k in 0..3 {
                    let ph = (time * 0.25 + k as f32 / 3.0 + hash01(i, 9)).fract();
                    let mut p =
                        Instance::new(Model::Smoke, [c[0] + ph * 0.3, 0.2 + ph * 1.2, c[2]], 0.0);
                    let sz = 0.6 + ph * 1.6;
                    p.scale = [sz, sz, sz];
                    let g = 0.35 + 0.25 * ph;
                    p.tint = [g, g, g, 0.7 * (1.0 - ph)];
                    out.push(p);
                }
            }
            // Flames on freshly burned lots
            if t.building.is_none() && t.burn > 12 {
                let f = 0.8 + 0.25 * (time * 9.0 + i as f32).sin() + 0.1 * (time * 23.0).sin();
                let mut fl = Instance::new(Model::Flame, c, time * 0.7);
                fl.scale = [f * 2.4, f * 2.8, f * 2.4];
                out.push(fl);
                for k in 0..3 {
                    let ph = (time * 0.4 + k as f32 / 3.0).fract();
                    let mut p =
                        Instance::new(Model::Smoke, [c[0] + ph * 0.2, 0.4 + ph * 1.2, c[2]], 0.0);
                    let sz = 1.0 + ph * 2.0;
                    p.scale = [sz, sz, sz];
                    p.tint = [0.25, 0.24, 0.24, 0.9 * (1.0 - ph * 0.8)];
                    out.push(p);
                }
            }
            // Street furniture along built-up streets, poles along the line.
            if ov == Overlay::None {
                props(w, i, &mut out, era2);
            }
            farm_instances(w, i, (w.month % 12) as f32 + self.month_frac, time, &mut out);
            // Trees on open land and verges
            let tree_p = match t.kind {
                Kind::Empty => 0.13f32.max(t.forest * 1.2),
                Kind::Verge => 0.5,
                Kind::Lot(_) if !w.built(i) && t.burn == 0 => 0.06,
                _ => 0.0,
            };
            if tree_p > 0.0 && hash01(i, 11) < tree_p {
                // Woods are dense, mostly conifers on the hills.
                let n = 1 + (hash(i, 12) % 3) as usize + (t.forest * 5.0) as usize;
                for k in 0..n {
                    let jx = hash01(i, 20 + k as u32) * 0.84 - 0.42;
                    let jz = hash01(i, 30 + k as u32) * 0.84 - 0.42;
                    let (px, pz) = (c[0] + jx, c[2] + jz);
                    let y = 0.0; // set on the ground by `lift`
                    let variety =
                        if t.forest > 0.3 && (t.elev > 0.6 || hash01(i, 80 + k as u32) < 0.4) {
                            crate::models::CONIFERS[(hash(i, 90 + k as u32) % 2) as usize] as u32
                        } else if t.kind == Kind::Verge && hash01(i, 85) < 0.6 {
                            7 // poplars line the widened roads
                        } else {
                            hash(i, 40 + k as u32) % crate::models::TREE_VARIANTS as u32
                        };
                    let mut tr = Instance::new(
                        Model::Tree(variety as u8),
                        [px, y, pz],
                        hash01(i, 50 + k as u32) * 6.0,
                    );
                    let s = 0.8 + 0.6 * hash01(i, 60 + k as u32) + 0.3 * t.forest;
                    tr.scale = [s, s, s];
                    if ov != Overlay::None {
                        tr.tint = darken(tr.tint, 0.6);
                    }
                    out.push(tr);
                }
            }
            // Parked cars once there are cars
            if t.kind == Kind::Parking && era2 {
                let filled = (w.car_share() / 0.7 * 10.0) as usize;
                for k in 0..filled.min(10) {
                    let row = k / 5;
                    let col = k % 5;
                    if hash01(i, 70 + k as u32) > 0.8 {
                        continue;
                    }
                    let x = c[0] - 0.4 + 0.2 * col as f32;
                    let z = c[2] + if row == 0 { -0.27 } else { 0.27 };
                    out.push(Instance::new(
                        Model::ParkedCar((hash(i, 80 + k as u32) % 4) as u8),
                        [x, 0.0, z],
                        0.0,
                    ));
                }
            }
            // A motorcar in some detached-house driveways
            if let Some(b) = &t.building
                && b.kind == BKind::Detached
                && b.occ > 0
                && hash01(i, 90) < w.car_share() / 0.7
                && let Some((_, yaw)) = s
            {
                let (c, yaw) = match odd_parcel(w, i) {
                    Some(p) => ([p.centre[0], 0.0, p.centre[1]], p.yaw()),
                    None => (c, yaw),
                };
                let p = add(c, rot_y([0.31, 0.0, 0.36], yaw));
                out.push(Instance::new(Model::ParkedCar(variant(i)), p, yaw));
            }
        }
        let _ = neighbors(0);
        self.last = time;
        out
    }
}

/// Road route from fire station `st` to the kerb of lot `lot` (tile list,
/// first next to the station, last next to the lot).
fn crew_route(w: &World, st: usize, lot: usize) -> Option<Vec<usize>> {
    let road = |i: usize| w.tiles[i].kind.is_road() && w.tiles[i].connected;
    let mut prev = vec![usize::MAX; N];
    let mut q = std::collections::VecDeque::new();
    for j in neighbors(st) {
        if road(j) {
            prev[j] = j;
            q.push_back(j);
        }
    }
    while let Some(i) = q.pop_front() {
        if neighbors(lot).any(|k| k == i) {
            let mut out = vec![i];
            let mut c = i;
            while prev[c] != c {
                c = prev[c];
                out.push(c);
            }
            out.reverse();
            return Some(out);
        }
        for j in neighbors(i) {
            if road(j) && prev[j] == usize::MAX {
                prev[j] = i;
                q.push_back(j);
            }
        }
    }
    None
}

/// Which farmstead buildings a farm has this year (see `Model::Farmstead`).
pub fn farm_era(year: i32) -> u8 {
    if year < 1900 {
        0
    } else if year < 1915 {
        1
    } else {
        2
    }
}

/// What's growing or grazing on a farm tile this month (`month` 0..12 from
/// January): corn coming up and ripening, wheat shocks after the harvest,
/// cows on pasture and their fences, orchards, a plough team or tractor in
/// the spring and harvest months.
fn farm_instances(w: &World, i: usize, month: f32, time: f32, out: &mut Vec<Instance>) {
    use crate::models::PROP_FENCE;
    use era_sim::farms::{Crop, crop_of};
    let t = &w.tiles[i];
    let Some(b) = &t.building else { return };
    if b.kind != BKind::Farm || b.abandoned || b.ruin {
        return;
    }
    let c = tile_centre(i);
    let crop = crop_of(i);
    let rows_yaw = if hash(i, 500) % 2 == 0 { 0.0 } else { std::f32::consts::FRAC_PI_2 };
    let at = |dx: f32, dz: f32| [c[0] + dx, 0.0, c[2] + dz];
    let lost = t.crop_lost;
    match crop {
        Crop::Corn if (4.6..9.9).contains(&month) && !lost => {
            let grow = ((month - 4.6) / 2.4).clamp(0.12, 1.0);
            let mut inst = Instance::new(Model::CropRows(if month > 8.4 { 1 } else { 0 }), at(0.0, 0.0), rows_yaw);
            inst.scale = [1.0, grow * 1.6, 1.0];
            out.push(inst);
        }
        Crop::Wheat if (6.9..9.0).contains(&month) && !lost => {
            for a in 0..4 {
                for bb in 0..3 {
                    let k = (a * 3 + bb) as u32;
                    let (dx, dz) = (-0.33 + 0.22 * a as f32 + 0.04 * hash01(i, 510 + k), -0.3 + 0.3 * bb as f32 + 0.04 * hash01(i, 520 + k));
                    out.push(Instance::new(Model::Sheaf, at(dx, dz), hash01(i, 530 + k) * 6.0));
                }
            }
        }
        Crop::Pasture => {
            if (3.5..11.0).contains(&month) {
                for k in 0..3u32 {
                    let ph = hash01(i, 540 + k) * 6.28;
                    let wander = (time * 0.03 + ph).sin() * 0.08;
                    let (dx, dz) = (-0.25 + 0.25 * k as f32 + wander, -0.2 + 0.4 * hash01(i, 550 + k));
                    let yaw = ph + (time * 0.02 + ph).sin() * 0.6;
                    out.push(Instance::new(Model::Cow((hash(i, 560 + k) % 2) as u8), at(dx, dz), yaw));
                }
            }
            if !(3.0..7.6).contains(&month) {
                out.push(Instance::new(Model::Haystack, at(0.32, 0.32), 0.0));
            }
            // Fences where the pasture meets anything else.
            for (j, dx, dz, yaw) in [(i + 1, 0.48, 0.0, std::f32::consts::FRAC_PI_2), (i.wrapping_sub(1), -0.48, 0.0, std::f32::consts::FRAC_PI_2), (i + W, 0.0, 0.48, 0.0), (i.wrapping_sub(W), 0.0, -0.48, 0.0)] {
                let same = j < N && w.tiles[j].building.as_ref().is_some_and(|b| b.kind == BKind::Farm) && crop_of(j) == Crop::Pasture;
                if !same {
                    out.push(Instance::new(Model::Prop(PROP_FENCE), at(dx, dz), yaw));
                }
            }
        }
        Crop::Orchard => {
            for a in 0..3 {
                for bb in 0..3 {
                    let mut inst = Instance::new(Model::FruitTree, at(-0.3 + 0.3 * a as f32, -0.3 + 0.3 * bb as f32), hash01(i, 570 + a * 3 + bb) * 6.0);
                    inst.scale = [1.3, 1.3, 1.3];
                    out.push(inst);
                }
            }
        }
        Crop::Farmstead => {
            if !(3.0..7.6).contains(&month) {
                out.push(Instance::new(Model::Haystack, at(0.3, 0.32), 0.0));
            }
        }
        _ => {}
    }
    // Field work: ploughing in April, the harvest in August and September.
    let working = (3.0..4.3).contains(&month) || (crop == Crop::Wheat && (6.4..7.0).contains(&month)) || (crop == Crop::Corn && (9.0..9.8).contains(&month));
    if matches!(crop, Crop::Wheat | Crop::Corn) && working && hash(i, 580) % 3 == 0 {
        let ph = hash01(i, 590) * 6.28;
        let s = (time * 0.12 + ph).sin();
        let heading = (time * 0.12 + ph).cos() >= 0.0;
        let (dx, dz) = if rows_yaw == 0.0 { (-0.3 + 0.6 * hash01(i, 591), s * 0.38) } else { (s * 0.38, -0.3 + 0.6 * hash01(i, 591)) };
        let yaw = rows_yaw + if heading { 0.0 } else { std::f32::consts::PI };
        let team = if w.year() >= 1915 { 1 } else { 0 };
        out.push(Instance::new(Model::FarmTeam(team), at(dx, dz), yaw));
    }
}

/// Lamps, hydrants and benches on streets with buildings beside them;
/// telegraph poles along the railway; bushes, flowers and rocks in the
/// country.
fn props(w: &World, i: usize, out: &mut Vec<Instance>, era2: bool) {
    use crate::models::*;
    let t = &w.tiles[i];
    let c = tile_centre(i);
    // Street furniture is for town streets, not country roads past farms.
    let built = |j: usize| {
        w.tiles[j].building.as_ref().is_some_and(|b| b.kind != BKind::Farm) || matches!(w.tiles[j].kind, Kind::Service(_))
    };
    if t.kind == Kind::Road && !t.bridge {
        if let Some(j) = neighbors(i).find(|&j| built(j)) {
            let mut c = c;
            let mut d = sub(tile_centre(j), c);
            // On the graph's roads, the sidewalk of the curve itself (and
            // none where the curve only clips the tile's corner).
            if w.road_cover.get(i).copied().unwrap_or(false) {
                match w.road_near.get(i).copied().flatten() {
                    Some((q, dir)) if era_sim::roads::dist(q, [c[0], c[2]]) < 0.45 => {
                        let n = era_sim::roads::left(dir);
                        let sgn = if n[0] * d[0] + n[1] * d[2] >= 0.0 { 1.0 } else { -1.0 };
                        c = [q[0], 0.0, q[1]];
                        d = [n[0] * sgn, 0.0, n[1] * sgn];
                    }
                    _ => return,
                }
            }
            let side = [d[2], 0.0, -d[0]];
            let kerb = add(c, scale(d, 0.42));
            // A lamp on every other tile, a hydrant or a bench now and then.
            if (i % W + i / W) % 2 == 0 {
                let (k, yaw) = if era2 {
                    (PROP_STREET_LIGHT, d[0].atan2(d[2]) + std::f32::consts::PI)
                } else {
                    (PROP_GAS_LAMP, 0.0)
                };
                out.push(Instance::new(
                    Model::Prop(k),
                    add(kerb, scale(side, 0.38)),
                    yaw,
                ));
            }
            let r = hash01(i, 310);
            if r < 0.3 && t.water > 0.2 {
                out.push(Instance::new(
                    Model::Prop(PROP_HYDRANT),
                    add(kerb, scale(side, -0.3)),
                    0.0,
                ));
            } else if r > 0.88 {
                // At the back of the pavement, its back to the building,
                // looking out over the street.
                let yaw = d[0].atan2(d[2]) + std::f32::consts::PI;
                out.push(Instance::new(
                    Model::Prop(PROP_BENCH),
                    add(add(c, scale(d, 0.47)), scale(side, -0.1)),
                    yaw,
                ));
            }
        }
    }
    // A hand pump over the well of homes without piped water.
    if let Some(b) = &t.building
        && b.kind.zone() == Zone::Res
        && !b.ruin
        && t.water < 0.25
        && !matches!(b.kind, BKind::Apartment | BKind::Garden | BKind::Tower | BKind::Office)
    {
        let front = match odd_parcel(w, i) {
            Some(p) => Some(([p.centre[0], 0.0, p.centre[1]], [p.face[0], 0.0, p.face[1]])),
            None => neighbors(i).find(|&j| w.tiles[j].kind.is_road()).map(|j| (c, sub(tile_centre(j), c))),
        };
        if let Some((c, d)) = front {
            let side = [d[2], 0.0, -d[0]];
            let s = if hash01(i, 390) < 0.5 { 1.0 } else { -1.0 };
            // At the front corner of the lot, clear of the house.
            let p = add(add(c, scale(d, 0.43)), scale(side, 0.42 * s));
            out.push(Instance::new(Model::Prop(PROP_PUMP), p, hash01(i, 391) * 6.0));
        }
    }
    if t.kind == Kind::Rail && (i % W) % 2 == 0 {
        // Poles along the north side of the line.
        let side = if neighbors(i).any(|j| w.tiles[j].kind == Kind::Rail && (j / W) != (i / W)) {
            [0.42, 0.0, 0.0]
        } else {
            [0.0, 0.0, -0.42]
        };
        out.push(Instance::new(
            Model::Prop(PROP_POLE),
            add(c, side),
            if side[0] != 0.0 {
                0.0
            } else {
                std::f32::consts::FRAC_PI_2
            },
        ));
    }
    if t.kind == Kind::Empty {
        for k in 0..3u32 {
            let r = hash01(i, 320 + k);
            let (kind, p) = if t.elev > 0.8 {
                (PROP_ROCK, 0.25)
            } else if t.forest > 0.2 {
                (PROP_BUSH, 0.4)
            } else {
                (
                    [PROP_BUSH, PROP_FLOWERS, PROP_ROCK][(hash(i, 330 + k) % 3) as usize],
                    0.18,
                )
            };
            // Wild flowers bloom from April to September.
            if kind == PROP_FLOWERS && !(3..9).contains(&(w.month % 12)) {
                continue;
            }
            if r < p {
                let (px, pz) = (
                    c[0] + hash01(i, 340 + k) * 0.9 - 0.45,
                    c[2] + hash01(i, 350 + k) * 0.9 - 0.45,
                );
                let mut inst =
                    Instance::new(Model::Prop(kind), [px, 0.0, pz], hash01(i, 360 + k) * 6.0);
                let s = 0.8 + 0.8 * hash01(i, 370 + k);
                inst.scale = [s, s, s];
                out.push(inst);
            }
        }
    }
}

#[cfg(test)]
mod prop_tests {
    use super::*;

    #[test]
    fn built_streets_get_lamps_and_the_country_gets_props() {
        let mut w = World::new(4);
        demo_town(&mut w);
        for _ in 0..60 {
            w.tick();
        }
        let mut sc = SceneState::new();
        let list = sc.instances(&w, Overlay::None, 0.0);
        let count = |k: u8| list.iter().filter(|i| i.model == Model::Prop(k)).count();
        let lamps = count(crate::models::PROP_GAS_LAMP);
        let poles = count(crate::models::PROP_POLE);
        let country = count(crate::models::PROP_BUSH)
            + count(crate::models::PROP_ROCK)
            + count(crate::models::PROP_FLOWERS);
        assert!(lamps > 20, "lamps {lamps}");
        assert!(poles > 20, "poles {poles}");
        assert!(country > 100, "country props {country}");
    }
}

/// Set everything on the land: buildings (and their smoke and flames) on a
/// level pad at their lot's highest corner with a stone plinth showing on
/// the downhill side; vehicles, people's things and trees on the ground or
/// on a raised road's deck. Call once on the full list each frame.
pub fn lift(w: &World, list: &mut Vec<Instance>) {
    use crate::terrain::{surface_y, tile_corners};
    let mut plinths = Vec::new();
    let mut footed: Vec<usize> = Vec::new();
    for inst in list.iter_mut() {
        let (x, z) = (inst.pos[0], inst.pos[2]);
        if x < 0.0 || z < 0.0 || x >= W as f32 || z >= H as f32 {
            continue;
        }
        let i = (z as usize) * W + x as usize;
        let t = &w.tiles[i];
        let on_lot = w.built(i) || matches!(t.kind, Kind::Service(_) | Kind::Annex(_) | Kind::Depot);
        let pad_model = inst.model.is_structure()
            || (on_lot && matches!(inst.model, Model::Smoke | Model::Flame));
        // A building merged across two lots (or a block of four) stands
        // level on all of them.
        let la = w.lot_anchor(i);
        let lots: Vec<usize> = w.tiles[la].building.as_ref().map(|b| b.partners(la)).unwrap_or_default();
        if pad_model && !lots.is_empty() {
            let lots: Vec<usize> = std::iter::once(la).chain(lots).collect();
            let (hi, lo) = lots.iter().map(|&j| tile_corners(w, j)).fold((f32::MIN, f32::MAX), |(h, l), (a, b)| (h.max(a), l.min(b)));
            inst.pos[1] += hi;
            if inst.model.is_structure() && hi - lo > 0.02 && !footed.contains(&la) {
                footed.push(la);
                let n = lots.len() as f32;
                let c = scale(lots.iter().fold([0.0; 3], |acc, &j| add(acc, tile_centre(j))), 1.0 / n);
                let xs = (lots.iter().map(|&j| j % W).max().unwrap() - la % W + 1) as f32;
                let zs = (lots.iter().map(|&j| j / W).max().unwrap() - la / W + 1) as f32;
                let mut pl = Instance::new(Model::Plinth, [c[0], lo, c[2]], 0.0);
                pl.scale = [xs, hi - lo, zs];
                plinths.push(pl);
            }
            continue;
        }
        // A multi-tile building stands level across its whole footprint,
        // on one plinth.
        let a = w.anchor(i);
        let site = w.site_of(a);
        if pad_model && matches!(t.kind, Kind::Service(_) | Kind::Annex(_)) && site.w * site.h > 1 {
            let (hi, lo) = site.tiles().map(|j| tile_corners(w, j)).fold((f32::MIN, f32::MAX), |(h, l), (a, b)| (h.max(a), l.min(b)));
            inst.pos[1] += hi;
            if inst.model.is_structure() && hi - lo > 0.02 && !footed.contains(&a) {
                footed.push(a);
                let (x0, z0) = ((a % W) as f32, (a / W) as f32);
                let mut p = Instance::new(Model::Plinth, [x0 + 0.5 * site.w as f32, lo, z0 + 0.5 * site.h as f32], 0.0);
                p.scale = [site.w as f32, hi - lo, site.h as f32];
                plinths.push(p);
            }
            continue;
        }
        if pad_model && !t.kind.is_road() {
            let (hi, lo) = tile_corners(w, i);
            inst.pos[1] += hi;
            if inst.model.is_structure() && hi - lo > 0.02 {
                let c = tile_centre(i);
                let mut p = Instance::new(Model::Plinth, [c[0], lo, c[2]], 0.0);
                p.scale = [1.0, hi - lo, 1.0];
                plinths.push(p);
            }
        } else if matches!(inst.model, Model::Locomotive | Model::Boxcar(_)) {
            inst.pos[1] += crate::terrain::rail_surface_y(w, x, z);
        } else if inst.model != Model::Ship {
            inst.pos[1] += surface_y(w, x, z);
        }
    }
    list.extend(plinths);
}

/// The sign by the street for a shop on tile `i` (one-lot shops still
/// trading): the sign instance and what it says.
pub fn shop_sign_at(w: &World, i: usize, model: Model, c: V3, yaw: f32) -> Option<(Instance, Option<Instance>, crate::shops::ShopSign)> {
    let b = w.tiles[i].building.as_ref()?;
    if b.abandoned || b.ruin || b.fire > 0 || b.wide > 0 {
        return None;
    }
    let sign = crate::shops::shop_sign(i, model)?;
    // Signs stand end-on to the street, so passing traffic reads them: the
    // board's +X runs out from the shop towards the road.
    let turn = yaw - std::f32::consts::FRAC_PI_2;
    if crate::shops::wall_mounted(sign.style) {
        // A bracket off the front wall near the right-hand corner, above
        // the shop window; the barber's pole by the other corner.
        let (front, top) = crate::shops::shopfront(model);
        let hy = (top - 0.05).min(0.36).max(0.22);
        let p = add(c, rot_y([0.36, hy, front], yaw));
        let emblem = crate::shops::emblem(sign.kind).map(|k| {
            if k == 0 {
                Instance::new(Model::Emblem(0), add(c, rot_y([-0.36, hy - 0.02, front], yaw)), turn)
            } else {
                // Hung under the middle of the board.
                let (f, _, h) = crate::shops::sign_face(sign.style);
                let hook = add(p, rot_y([f[0], f[1] - h / 2.0 - 0.012, 0.0], turn));
                Instance::new(Model::Emblem(k), hook, turn)
            }
        });
        return Some((Instance::new(Model::Sign(sign.style, sign.colour), p, turn), emblem, sign));
    }
    // Post signs stand at the front corner (the later strip shops already
    // have a pylon on the right, so theirs goes on the left).
    let sx = if matches!(model, Model::Retail(..)) { -0.40 } else { 0.40 };
    let p = add(c, rot_y([sx, 0.0, 0.40], yaw));
    Some((Instance::new(Model::Sign(sign.style, sign.colour), p, turn), None, sign))
}

/// Lettering for shop signs near (x, z): where it goes, which way it faces,
/// the face's width and height, the name, ink colour and sign style.
pub struct SignLabel {
    pub pos: V3,
    pub yaw: f32,
    pub width: f32,
    pub height: f32,
    pub name: String,
    pub ink: Rgba,
    pub style: u8,
}

pub fn shop_labels(w: &World, x: f32, z: f32, reach: f32, max: usize) -> Vec<SignLabel> {
    let mut out: Vec<(f32, SignLabel)> = Vec::new();
    for i in 0..N {
        let c = tile_centre(i);
        let d2 = (c[0] - x).powi(2) + (c[2] - z).powi(2);
        if d2 > reach * reach || w.tiles[i].building.is_none() {
            continue;
        }
        let Some((model, yaw)) = structure(w, i) else { continue };
        if layout(w, i, model, yaw).is_some() {
            continue;
        }
        let Some((inst, _, sign)) = shop_sign_at(w, i, model, c, yaw) else { continue };
        let mut one = vec![inst];
        lift(w, &mut one);
        let inst = one[0];
        let (f, width, height) = crate::shops::sign_face(sign.style);
        let ink = crate::shops::ink(sign.style, sign.colour);
        // Lettered on both faces.
        for (dz, turn) in [(f[2] + 0.003, 0.0), (-(f[2] + 0.003), std::f32::consts::PI)] {
            let pos = add(inst.pos, rot_y([f[0], f[1], dz], inst.yaw));
            out.push((d2, SignLabel { pos, yaw: inst.yaw + turn, width, height, name: sign.name.clone(), ink, style: sign.style }));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().take(max).map(|p| p.1).collect()
}
