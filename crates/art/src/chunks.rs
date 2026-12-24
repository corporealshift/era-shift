//! Per-chunk static building baking, far-chunk silhouette LOD, and world-space
//! overlay grid generation for city-scale rendering.
//!
//! Settled buildings (and their static add-ons, parking lots, and plot parks)
//! are baked on worker threads into one `BakedMesh` per `CHUNK_SIZE` square.
//! Actively changing buildings (rising or burning) stay out of the bake and
//! draw as temporary dynamic instances until they settle and hand off atomically.
//!
//! `BakedMesh` packs per-building shader inputs into vertex attributes so baked
//! chunks share the exact same `surface.gdshader` material as `MultiMesh`es:
//! - `uv  = [seed, base_y]` (per-window/building seed and floor elevation for
//!   hillside stone retaining skirts)
//! - `uv2 = [look, flag]` (`look` is wear tier `0..=4`; `flag` is `3.0` for
//!   structural buildings and `2.0` for non-building pads/parks, signalling
//!   baked-chunk mode via `UV2.y >= 1.5`).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use era_world::game::Game;
use era_world::geom::{P, add, dot, lerp, mul};
use era_world::plots::Plot;

use crate::freetown::{self, WEAR_STEP};
use crate::freeworld::ground_y;
use crate::mesh::{Mesh, Rgba, code_of, cross, mat, normalize, sub};
use crate::models::Model;
use crate::overlay::{Overlay, heat};
use crate::scene::Instance;

/// World-space width and depth of one static building chunk (units).
/// At 24 units, a 128-unit map is ~6x6 chunks and a 512-unit city is ~22x22,
/// keeping the near-camera full-detail ring tight, GPU memory bounded at city
/// scale, and single-chunk rebakes fast.
pub const CHUNK_SIZE: f32 = 12.0;

/// The blocks the ground's layers (lots and ways) and the things that stand
/// still are drawn in, this far across: they change less, and weigh less,
/// than buildings.
pub const LAND_SIZE: f32 = 24.0;

/// Detail level for a baked building chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChunkLod {
    /// Full architectural geometry, add-ons, fences, and shadows near the camera.
    Full,
    /// Lightweight colour-matched silhouette blocks + draped park/parking pads
    /// (~30-90x fewer vertices) for distant neighborhoods and zoomed-out views.
    Far,
}

/// How far from the camera itself a building chunk bakes at
/// `ChunkLod::Full`; beyond, `ChunkLod::Far`. Kyle chose full detail out
/// to about 100 units, so the usual view (the camera 70 units off) looks
/// as it did before chunks had blocks: the first rule (full within 36 of
/// the target, less half the camera's distance) left nearly every house a
/// plain box at that zoom.
pub const FULL_AT: f32 = 100.0;

/// Hysteresis margin before a `Full` chunk downgrades to `Far`, preventing
/// boundary thrashing during gentle camera movement.
pub const LOD_SLACK: f32 = 8.0;

/// Where the camera is for `chunk_lod_for`: over the ground at `[x, z]`,
/// `height` above its target, looking at `target` from `dist` away at
/// `yaw` and `pitch` (as the front end places it).
pub fn camera_eye(target: [f32; 2], yaw: f32, pitch: f32, dist: f32) -> ([f32; 2], f32) {
    let flat = dist * pitch.cos();
    ([target[0] + flat * yaw.sin(), target[1] + flat * yaw.cos()], dist * pitch.sin())
}

/// Pick `ChunkLod::Full` or `ChunkLod::Far` for `chunk` given where the
/// camera is (`camera_eye`: over `eye`, `height` above the ground) and the
/// chunk's currently displayed LOD (for hysteresis). (All of a block of
/// land, `LAND_SIZE`, changes together.)
#[inline]
pub fn chunk_lod_for(chunk: ChunkId, eye: [f32; 2], height: f32, shown: Option<ChunkLod>) -> ChunkLod {
    let land = land_of((chunk.0 as f32 + 0.5) * CHUNK_SIZE, (chunk.1 as f32 + 0.5) * CHUNK_SIZE);
    let (lo_x, lo_z) = (land.0 as f32 * LAND_SIZE, land.1 as f32 * LAND_SIZE);
    let dx = (lo_x - eye[0]).max(eye[0] - lo_x - LAND_SIZE).max(0.0);
    let dz = (lo_z - eye[1]).max(eye[1] - lo_z - LAND_SIZE).max(0.0);
    let d = (dx * dx + dz * dz + height.max(0.0) * height.max(0.0)).sqrt();
    if d < FULL_AT {
        ChunkLod::Full
    } else if shown == Some(ChunkLod::Full) && d < FULL_AT + LOD_SLACK {
        ChunkLod::Full
    } else {
        ChunkLod::Far
    }
}

/// Grid coordinate `(cx, cz)` of a chunk.
pub type ChunkId = (i32, i32);

/// Which chunk contains world point `(x, z)`.
#[inline]
pub fn chunk_of(x: f32, z: f32) -> ChunkId {
    ((x / CHUNK_SIZE).floor() as i32, (z / CHUNK_SIZE).floor() as i32)
}

/// The block of land (`LAND_SIZE`) a point lies in.
pub fn land_of(x: f32, z: f32) -> ChunkId {
    ((x / LAND_SIZE).floor() as i32, (z / LAND_SIZE).floor() as i32)
}

/// World-space baked mesh ready to upload to a Godot `ArrayMesh` (with `UV` and `UV2`).
#[derive(Clone, Debug, Default)]
pub struct BakedMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<Rgba>,
    /// `[seed, base_y]`
    pub uv: Vec<[f32; 2]>,
    /// `[look, baked_flag]` (`2.0` = baked non-building, `3.0` = baked structural building)
    pub uv2: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl BakedMesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Transform `mesh` according to `inst`, perform CPU terrain skirt-drop /
    /// pad-draping matching `surface.gdshader`, and append into this baked mesh.
    pub fn append_instance(&mut self, map: &era_world::Map, mesh: &Mesh, inst: &Instance) {
        if mesh.indices.is_empty() {
            return;
        }
        let base_idx = self.positions.len() as u32;
        self.positions.reserve(mesh.positions.len());
        self.normals.reserve(mesh.normals.len());
        self.colors.reserve(mesh.colors.len());
        self.uv.reserve(mesh.positions.len());
        self.uv2.reserve(mesh.positions.len());
        self.indices.reserve(mesh.indices.len());

        // Match surface.gdshader's per-instance hash & reach/look unpacking.
        let mut reach = inst.ground[3];
        let mut look = 0.0f32;
        let mut is_bldg = false;
        if reach < 100.0 && reach >= 0.0 {
            look = (reach / WEAR_STEP).floor();
            reach -= look * WEAR_STEP;
            is_bldg = reach > 0.001;
        }
        let baked_flag = if is_bldg { 3.0 } else { 2.0 };

        let (sy_ang, cy_ang) = inst.yaw.sin_cos();
        let (sp, cp) = inst.pitch.sin_cos();
        let [sx, sy, sz] = inst.scale;
        let [px, py, pz] = inst.pos;

        // World basis columns matching Godot's MultiMesh matrix in lib.rs.
        let ax = [cy_ang, 0.0, -sy_ang];
        let ay = [-sy_ang * sp, cp, -cy_ang * sp];
        let az = [sy_ang * cp, sp, cy_ang * cp];

        let inv_sx = if sx.abs() > 1e-6 { 1.0 / sx } else { 1.0 };
        let inv_sy = if sy.abs() > 1e-6 { 1.0 / sy } else { 1.0 };
        let inv_sz = if sz.abs() > 1e-6 { 1.0 / sz } else { 1.0 };

        // Match surface.gdshader line 183: fract(sin(dot(floor(o * 8.0), vec2(12.9898, 78.233))) * 43758.5453)
        let ox = (px * 8.0).floor();
        let oz = (pz * 8.0).floor();
        let inst_hash = ((ox * 12.9898 + oz * 78.233).sin() * 43_758.5453).fract().rem_euclid(1.0);

        let tint = inst.tint;
        let mut run = 0u32;
        let mut prev_glass = false;

        for i in 0..mesh.positions.len() {
            let p = mesh.positions[i];
            let n = mesh.normals[i];
            let c = mesh.colors[i];

            let lx = p[0] * sx;
            let ly = p[1] * sy;
            let lz = p[2] * sz;
            let wx = px + ax[0] * lx + ay[0] * ly + az[0] * lz;
            let mut wy = py + ax[1] * lx + ay[1] * ly + az[1] * lz;
            let wz = pz + ax[2] * lx + ay[2] * ly + az[2] * lz;

            // CPU terrain seating / skirt-drop / full drape matching surface.gdshader lines 142-159.
            if reach > 0.0 && p[1] < reach {
                let g = ground_y(map, wx, wz);
                let mut shift = g - py;
                if reach < 100.0 {
                    if p[1] <= 0.002 {
                        shift = (shift - 0.10).min(-0.02);
                    } else if p[1] <= 0.0095 {
                        shift += 0.004;
                    } else {
                        shift = 0.0;
                    }
                }
                wy += shift;
            }

            // Transform normal with inverse-transpose scale.
            let nx0 = n[0] * inv_sx;
            let ny0 = n[1] * inv_sy;
            let nz0 = n[2] * inv_sz;
            let wn = normalize([
                ax[0] * nx0 + ay[0] * ny0 + az[0] * nz0,
                ax[1] * nx0 + ay[1] * ny0 + az[1] * nz0,
                ax[2] * nx0 + ay[2] * ny0 + az[2] * nz0,
            ]);

            // Match to_array_mesh per-pane glass run seed + shader fract(UV.x + inst).
            let glass = code_of(c) == mat::GLASS;
            if glass && !prev_glass {
                run += 1;
            }
            prev_glass = glass;
            let pane_seed = if glass { ((run as f32) * 0.618_034).fract() } else { 0.0 };
            let seed = (pane_seed + inst_hash).fract();

            // Apply per-instance tint (e.g. scorch darkening) while preserving material alpha code.
            let out_c = [
                (c[0] * tint[0]).clamp(0.0, 1.0),
                (c[1] * tint[1]).clamp(0.0, 1.0),
                (c[2] * tint[2]).clamp(0.0, 1.0),
                c[3],
            ];

            self.positions.push([wx, wy, wz]);
            self.normals.push(wn);
            self.colors.push(out_c);
            self.uv.push([seed, py]);
            self.uv2.push([look, baked_flag]);
        }

        for &idx in &mesh.indices {
            self.indices.push(base_idx + idx);
        }
    }
}

/// Extension hook for building geometry generation (`Plot -> Mesh`).
///
/// Currently delegates to `Model::build()` via a per-bake mesh cache so chunks
/// bake in milliseconds; when 5x seed-driven procedural buildings and modular
/// era skyscrapers are added, they plug in right here without changing chunk
/// baking or Godot rendering.
pub fn build_plot_mesh<'a>(
    _g: &Game,
    _plot_idx: usize,
    inst: &Instance,
    cache: &'a mut HashMap<Model, Mesh>,
) -> &'a Mesh {
    cache.entry(inst.model).or_insert_with(|| inst.model.build())
}

#[inline]
fn fnv(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x100_0000_01b3)
}

/// What every block's hash and bake ask of the whole town, worked out once
/// for as long as it stays as it is.
pub struct Baking {
    /// The plots laid out as parks, and their looks.
    parks: HashMap<usize, (u8, u8)>,
    /// Each block's plots with anything on them, in order.
    plots: HashMap<ChunkId, Vec<usize>>,
}

impl Baking {
    pub fn new(g: &Game) -> Baking {
        let parks = freetown::park_layouts(g);
        let mut plots: HashMap<ChunkId, Vec<usize>> = HashMap::new();
        for (k, p) in g.plots.iter().enumerate() {
            if p.parking || p.building.is_some() || parks.contains_key(&k) {
                plots.entry(chunk_of(p.centre[0], p.centre[1])).or_default().push(k);
            }
        }
        Baking { parks, plots }
    }

    fn plots(&self, chunk: ChunkId) -> &[usize] {
        self.plots.get(&chunk).map_or(&[], |v| v)
    }
}

/// Hash the static settled buildings in every chunk that has at least one
/// settled plot, excluding plots currently in `changing` (rising or burning).
/// A chunk's hash changes only when its settled buildings, park tech, or
/// underlying terrain (`ground_key`) change.
pub fn chunk_hashes(g: &Game, baking: &Baking, changing: &HashSet<(u32, u32)>, ground_key: u64) -> HashMap<ChunkId, u64> {
    let year = g.year();
    let park_tech = g.tech_for(era_world::services::Service::Park) as u64;
    let parks = &baking.parks;
    let base_seed = fnv(fnv(0xcbf2_9ce4_8422_2325, ground_key), (year >= era_world::era::SHIFT_YEAR) as u64 | (park_tech << 2));

    let by: Vec<(ChunkId, &[usize])> = baking.plots.iter().map(|(c, v)| (*c, v.as_slice())).collect();
    // (A block's plots in order, so its hash is the same each time.)
    let hash = |ks: &[usize]| {
        let mut out: Option<u64> = None;
        for &k in ks {
            let p = &g.plots[k];
            let has_settled = if p.parking || parks.contains_key(&k) {
                true
            } else if let Some(b) = p.building {
                if b.kind == era_world::plots::BKind::Farmstead && !b.ruin && g.crop(k) != era_world::farms::Crop::Farmstead {
                    false
                } else {
                    !changing.contains(&freetown::plot_key(p))
                }
            } else {
                false
            };
            if !has_settled {
                continue;
            }
            let mut h = out.unwrap_or(base_seed);
            h = fnv(h, p.centre[0].to_bits() as u64);
            h = fnv(h, p.centre[1].to_bits() as u64);
            h = fnv(h, p.face[0].to_bits() as u64);
            h = fnv(h, p.face[1].to_bits() as u64);
            h = fnv(h, (p.parking as u64) | (((p.corner as i64 as u64) & 0xff) << 2));
            for &fc in &p.foot {
                h = fnv(h, ((fc[0].to_bits() as u64) << 32) | (fc[1].to_bits() as u64));
            }
            if let Some(&(pl, pv)) = parks.get(&k) {
                h = fnv(h, ((pl as u64) << 8) | pv as u64);
            }
            if let Some(b) = p.building {
                let look = freetown::wear_look(p) as u64;
                let kept = era_world::civic::kept(p) as u64;
                let gar = freetown::model(p, year)
                    .and_then(|m| freetown::garage_drive(g, k, &b, m))
                    .is_some() as u64;
                let bits = (b.kind as u64)
                    | ((b.level as u64) << 5)
                    | ((b.wide as u64) << 9)
                    | ((b.variant as u64) << 13)
                    | ((b.style as u64) << 21)
                    | ((b.roomy_now() as u64) << 25)
                    | ((b.abandoned as u64) << 26)
                    | ((b.ruin as u64) << 27)
                    | ((b.loft as u64) << 28)
                    | ((b.rooming as u64) << 29)
                    | ((b.suburb as u64) << 30)
                    | ((b.setting as u64) << 31)
                    | (look << 34)
                    | (kept << 38)
                    | (gar << 39)
                    | ((p.st.burn as u64) << 40)
                    | ((b.floors as u64) << 48);
                h = fnv(h, bits);
            }
            out = Some(h);
        }
        out
    };
    era_world::par::map(by.len(), 4, |i| hash(by[i].1).map(|h| (by[i].0, h))).into_iter().flatten().collect()
}

/// Bake all settled plot buildings (plus their add-ons, parking lots and plot
/// parks) inside `chunk` into a single world-space `BakedMesh`.
/// Plots whose centre-bit key is in `changing` are skipped because they are
/// drawn dynamically while rising or burning.
pub fn bake_chunk(g: &Game, baking: &Baking, chunk: ChunkId, changing: &HashSet<(u32, u32)>) -> BakedMesh {
    let mut baked = BakedMesh::default();
    let parks = &baking.parks;
    let mut cache: HashMap<Model, Mesh> = HashMap::new();
    let mut insts: Vec<Instance> = Vec::with_capacity(8);

    for &k in baking.plots(chunk) {
        let p = &g.plots[k];
        if !p.parking && !parks.contains_key(&k) && changing.contains(&freetown::plot_key(p)) {
            continue;
        }
        insts.clear();
        freetown::settled_plot_instances(g, k, p, parks, &mut insts);
        for inst in &insts {
            let mesh = build_plot_mesh(g, k, inst, &mut cache);
            baked.append_instance(&g.map, mesh, inst);
        }
    }
    baked
}

/// Bake a chunk at the requested `ChunkLod` detail level.
pub fn bake_chunk_at(g: &Game, baking: &Baking, chunk: ChunkId, lod: ChunkLod, changing: &HashSet<(u32, u32)>) -> BakedMesh {
    match lod {
        ChunkLod::Full => bake_chunk(g, baking, chunk, changing),
        ChunkLod::Far => bake_chunk_lod(g, baking, chunk, changing),
    }
}

/// Cached per-model far-LOD geometry & appearance derived once from `Model::build()`.
#[derive(Clone, Copy, Debug)]
struct LodStyle {
    /// Tight structural wall footprint `[x0, x1, z0, z1, roof_h]` excluding yards,
    /// driveways, sidewalks, and foliage pads.
    bounds: [f32; 5],
    wall: Rgba,
    roof: Rgba,
    /// Wall eave height as a fraction of `roof_h` (1.0 for flat roofs).
    eave_frac: f32,
    pitched: bool,
    ridge_along_x: bool,
}

fn lod_mat_safe(code: u8, fallback: u8) -> f32 {
    // Avoid mapping an entire Far building wall to GLASS/CURTAIN/LAMP/NEON
    // (which would make a plain far block glow unnaturally at night).
    let safe = match code {
        mat::GLASS | mat::CURTAIN | mat::LAMP | mat::NEON | mat::FLOOD => fallback,
        _ => code,
    };
    mat::alpha(safe)
}

fn compute_lod_style(m: Model) -> LodStyle {
    let mesh = m.build();
    let max_h = mesh.positions.iter().map(|p| p[1]).fold(0.0f32, f32::max);
    let mut wall_box = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    let mut roof_h = 0.0f32;
    let mut wall_rgb = [0.0f32; 3];
    let mut wall_w = 0.0f32;
    let mut wall_mat_w = [0.0f32; 64];

    let mut roof_rgb = [0.0f32; 3];
    let mut roof_w = 0.0f32;
    let mut roof_mat_w = [0.0f32; 64];

    let mut flat_area = 0.0f32;
    let mut sloped_area = 0.0f32;
    let mut slope_x_area = 0.0f32;
    let mut slope_z_area = 0.0f32;
    let mut sloped_min_y_sum = 0.0f32;

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (p0, p1, p2) = (mesh.positions[i0], mesh.positions[i1], mesh.positions[i2]);
        let cr = cross(sub(p1, p0), sub(p2, p0));
        let area = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
        if area < 1e-6 {
            continue;
        }
        let avg_y = (p0[1] + p1[1] + p2[1]) / 3.0;
        if avg_y <= 0.05 {
            continue;
        }
        let n = normalize([
            mesh.normals[i0][0] + mesh.normals[i1][0] + mesh.normals[i2][0],
            mesh.normals[i0][1] + mesh.normals[i1][1] + mesh.normals[i2][1],
            mesh.normals[i0][2] + mesh.normals[i1][2] + mesh.normals[i2][2],
        ]);
        let c = mesh.colors[i0];
        let code = code_of(c);
        // Ignore landscape/foliage/ground/fence details baked onto plots.
        if matches!(code, mat::GRASS | mat::DIRT | mat::ASPHALT | mat::PAVING | mat::FOLIAGE | mat::LEAVES | mat::BARK) {
            continue;
        }
        if n[1].abs() < 0.45 {
            // Only let substantial wall faces (above fence/porch-rail height) expand
            // the structural footprint so yards, steps, and low fences stay excluded.
            let tri_h = p0[1].max(p1[1]).max(p2[1]);
            if tri_h > (max_h * 0.28).max(0.18) {
                for p in [p0, p1, p2] {
                    wall_box[0] = wall_box[0].min(p[0]);
                    wall_box[1] = wall_box[1].max(p[0]);
                    wall_box[2] = wall_box[2].min(p[2]);
                    wall_box[3] = wall_box[3].max(p[2]);
                }
            }
            // Downweight pure glass slightly when picking wall colour unless the facade is mostly glass.
            let w = if code == mat::GLASS || code == mat::CURTAIN { area * 0.45 } else { area };
            wall_rgb[0] += c[0] * w;
            wall_rgb[1] += c[1] * w;
            wall_rgb[2] += c[2] * w;
            wall_w += w;
            if (code as usize) < 64 {
                wall_mat_w[code as usize] += w;
            }
        } else if n[1] > 0.25 && avg_y > max_h * 0.35 {
            let tri_top = p0[1].max(p1[1]).max(p2[1]);
            if area > 0.015 {
                roof_h = roof_h.max(tri_top);
            }
            roof_rgb[0] += c[0] * area;
            roof_rgb[1] += c[1] * area;
            roof_rgb[2] += c[2] * area;
            roof_w += area;
            if (code as usize) < 64 {
                roof_mat_w[code as usize] += area;
            }
            if n[1] >= 0.92 {
                flat_area += area;
            } else {
                sloped_area += area;
                slope_x_area += area * n[0].abs();
                slope_z_area += area * n[2].abs();
                sloped_min_y_sum += area * p0[1].min(p1[1]).min(p2[1]);
            }
        }
    }

    let fb = freetown::model_box(m);
    let bounds = if wall_box[1] > wall_box[0] + 0.02 && wall_box[3] > wall_box[2] + 0.02 {
        [wall_box[0], wall_box[1], wall_box[2], wall_box[3], if roof_h > 0.05 { roof_h } else { max_h }]
    } else {
        fb
    };
    let h_ref = bounds[4].max(1e-4);

    let best_code = |weights: &[f32; 64], fallback: u8| -> u8 {
        weights
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .filter(|(_, w)| **w > 0.0)
            .map_or(fallback, |(i, _)| i as u8)
    };

    let wall = if wall_w > 0.0 {
        let code = best_code(&wall_mat_w, mat::STUCCO);
        [
            (wall_rgb[0] / wall_w).clamp(0.0, 1.0),
            (wall_rgb[1] / wall_w).clamp(0.0, 1.0),
            (wall_rgb[2] / wall_w).clamp(0.0, 1.0),
            lod_mat_safe(code, mat::CONCRETE),
        ]
    } else {
        [0.64, 0.60, 0.54, mat::alpha(mat::STUCCO)]
    };

    let roof = if roof_w > 0.0 {
        let code = best_code(&roof_mat_w, mat::SLATE);
        [
            (roof_rgb[0] / roof_w).clamp(0.0, 1.0),
            (roof_rgb[1] / roof_w).clamp(0.0, 1.0),
            (roof_rgb[2] / roof_w).clamp(0.0, 1.0),
            lod_mat_safe(code, mat::SLATE),
        ]
    } else {
        [0.32, 0.34, 0.36, mat::alpha(mat::SLATE)]
    };

    let pitched = sloped_area > flat_area * 0.65 && h_ref > 0.25;
    let eave_frac = if pitched && sloped_area > 0.0 {
        ((sloped_min_y_sum / sloped_area) / h_ref).clamp(0.45, 0.82)
    } else {
        1.0
    };
    LodStyle {
        bounds,
        wall,
        roof,
        eave_frac,
        pitched,
        ridge_along_x: slope_z_area >= slope_x_area,
    }
}

fn model_lod_style(m: Model) -> LodStyle {
    static CACHE: OnceLock<Mutex<HashMap<Model, LodStyle>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(&s) = map.lock().unwrap().get(&m) {
        return s;
    }
    let s = compute_lod_style(m);
    map.lock().unwrap().insert(m, s);
    s
}

/// The box a model's walls stand in (its fifth the roof's height), how high
/// its eaves are, whether its roof is pitched, and its ridge along x.
pub(crate) fn roof_shape(m: Model) -> ([f32; 5], f32, bool, bool) {
    let s = model_lod_style(m);
    (s.bounds, s.bounds[4] * if s.pitched { s.eave_frac } else { 1.0 }, s.pitched, s.ridge_along_x)
}

/// Emit a flat-roofed (20 verts, 10 tris) or pitched-roof (30 verts, 14 tris)
/// silhouette block into `mesh` without a hidden bottom face.
fn build_lod_block(mesh: &mut Mesh, x0: f32, x1: f32, z0: f32, z1: f32, h: f32, style: LodStyle) {
    let eave = if style.pitched { (h * style.eave_frac).max(0.06) } else { h };
    let cx = 0.5 * (x0 + x1);
    let cz = 0.5 * (z0 + z1);
    let inside = [cx, eave * 0.5, cz];

    // 4 exterior walls from y=0.0 (so append_instance drops hillside skirts) to y=eave.
    let b00 = [x0, 0.0, z0];
    let b10 = [x1, 0.0, z0];
    let b11 = [x1, 0.0, z1];
    let b01 = [x0, 0.0, z1];
    let t00 = [x0, eave, z0];
    let t10 = [x1, eave, z0];
    let t11 = [x1, eave, z1];
    let t01 = [x0, eave, z1];

    mesh.quad_out(b00, b10, t10, t00, style.wall, inside);
    mesh.quad_out(b10, b11, t11, t10, style.wall, inside);
    mesh.quad_out(b11, b01, t01, t11, style.wall, inside);
    mesh.quad_out(b01, b00, t00, t01, style.wall, inside);

    if style.pitched && h > eave + 0.03 {
        let roof_in = [cx, eave * 0.5, cz];
        if style.ridge_along_x {
            let r0 = [x0, h, cz];
            let r1 = [x1, h, cz];
            // Gable wall ends at x0 and x1
            mesh.tri_out(t01, t00, r0, style.wall, roof_in);
            mesh.tri_out(t10, t11, r1, style.wall, roof_in);
            // Two roof slopes
            mesh.quad_out(t00, t10, r1, r0, style.roof, roof_in);
            mesh.quad_out(t11, t01, r0, r1, style.roof, roof_in);
        } else {
            let r0 = [cx, h, z0];
            let r1 = [cx, h, z1];
            // Gable wall ends at z0 and z1
            mesh.tri_out(t00, t10, r0, style.wall, roof_in);
            mesh.tri_out(t11, t01, r1, style.wall, roof_in);
            // Two roof slopes
            mesh.quad_out(t10, t11, r1, r0, style.roof, roof_in);
            mesh.quad_out(t01, t00, r0, r1, style.roof, roof_in);
        }
    } else {
        mesh.quad_out(t00, t10, t11, t01, style.roof, inside);
    }
}

/// Emit one silhouette stage of a multi-tier skyscraper into `mesh` (supports
/// setbacks, bundled tubes, tapered supertall shafts, and pyramidal caps).
fn build_lod_tier(mesh: &mut Mesh, t: crate::models::LodTier) {
    let cx = 0.5 * (t.x0 + t.x1);
    let cz = 0.5 * (t.z0 + t.z1);
    let sc = t.top_scale.clamp(0.2, 1.0);
    let tx0 = cx + (t.x0 - cx) * sc;
    let tx1 = cx + (t.x1 - cx) * sc;
    let tz0 = cz + (t.z0 - cz) * sc;
    let tz1 = cz + (t.z1 - cz) * sc;
    let inside = [cx, 0.5 * (t.y0 + t.y1), cz];

    let b00 = [t.x0, t.y0, t.z0];
    let b10 = [t.x1, t.y0, t.z0];
    let b11 = [t.x1, t.y0, t.z1];
    let b01 = [t.x0, t.y0, t.z1];
    let t00 = [tx0, t.y1, tz0];
    let t10 = [tx1, t.y1, tz0];
    let t11 = [tx1, t.y1, tz1];
    let t01 = [tx0, t.y1, tz1];

    mesh.quad_out(b00, b10, t10, t00, t.wall, inside);
    mesh.quad_out(b10, b11, t11, t10, t.wall, inside);
    mesh.quad_out(b11, b01, t01, t11, t.wall, inside);
    mesh.quad_out(b01, b00, t00, t01, t.wall, inside);

    if t.cap_h > 0.03 {
        let apex = [cx, t.y1 + t.cap_h, cz];
        let cap_in = [cx, t.y1 - 0.1, cz];
        mesh.tri_out(t00, t10, apex, t.roof, cap_in);
        mesh.tri_out(t10, t11, apex, t.roof, cap_in);
        mesh.tri_out(t11, t01, apex, t.roof, cap_in);
        mesh.tri_out(t01, t00, apex, t.roof, cap_in);
    } else {
        mesh.quad_out(t00, t10, t11, t01, t.roof, inside);
    }
}

/// Emit a single 4-vertex / 2-triangle draped pad quad for far parking lots or parks.
fn build_lod_pad(mesh: &mut Mesh, half: f32, col: Rgba) {
    let y = 0.015;
    mesh.quad_out(
        [-half, y, -half],
        [half, y, -half],
        [half, y, half],
        [-half, y, half],
        col,
        [0.0, -1.0, 0.0],
    );
}

/// Lightweight far-distance silhouette LOD baker for a chunk: emits one
/// colour- and roof-matched block per settled building (20-30 verts, 10-14 tris)
/// plus 2-triangle draped pads for parking lots and plot parks, cutting vertex
/// memory ~40-80x for distant city skylines on 512x512 maps.
pub fn bake_chunk_lod(g: &Game, baking: &Baking, chunk: ChunkId, changing: &HashSet<(u32, u32)>) -> BakedMesh {
    let mut baked = BakedMesh::default();
    let year = g.year();
    let parks = &baking.parks;
    let mut scratch = Mesh::new();

    for &k in baking.plots(chunk) {
        let p = &g.plots[k];
        if p.parking {
            scratch.positions.clear();
            scratch.normals.clear();
            scratch.colors.clear();
            scratch.indices.clear();
            build_lod_pad(&mut scratch, 0.46, [0.27, 0.28, 0.30, mat::alpha(mat::ASPHALT)]);
            let mut lot = Instance::new(Model::Grounds(crate::models::GROUNDS_PARKING), [p.centre[0], 0.0, p.centre[1]], p.yaw());
            freetown::drape(&mut lot, g);
            baked.append_instance(&g.map, &scratch, &lot);
            continue;
        }
        if let Some(&(look, var)) = parks.get(&k) {
            scratch.positions.clear();
            scratch.normals.clear();
            scratch.colors.clear();
            scratch.indices.clear();
            build_lod_pad(&mut scratch, 0.48, [0.33, 0.50, 0.25, mat::alpha(mat::GRASS)]);
            let mut park = Instance::new(Model::Park(look, var), [p.centre[0], 0.0, p.centre[1]], p.yaw());
            freetown::drape(&mut park, g);
            baked.append_instance(&g.map, &scratch, &park);
            let back = mul(p.face, -1.0);
            for j in 1..3 {
                let sh = mul(back, j as f32);
                let foot = p.foot.map(|q| add(q, sh));
                let c = add(p.centre, sh);
                if !foot.iter().all(|&q| era_world::plots::inside(&p.poly, lerp(q, c, 0.08))) {
                    break;
                }
                let mut more = Instance::new(Model::Park(look, var), [c[0], 0.0, c[1]], p.yaw());
                freetown::drape(&mut more, g);
                baked.append_instance(&g.map, &scratch, &more);
            }
            continue;
        }
        if changing.contains(&freetown::plot_key(p)) {
            continue;
        }
        let Some(m) = freetown::model(p, year) else { continue };
        let b = p.building.unwrap();
        if b.kind == era_world::plots::BKind::Farmstead && !b.ruin && g.crop(k) != era_world::farms::Crop::Farmstead {
            continue;
        }
        scratch.positions.clear();
        scratch.normals.clear();
        scratch.colors.clear();
        scratch.indices.clear();
        if let Model::Skyscraper(spec) = m {
            for tier in spec.lod_tiers() {
                build_lod_tier(&mut scratch, tier);
            }
        } else {
            let style = model_lod_style(m);
            let [x0, x1, z0, z1, h] = style.bounds;
            if h <= 0.02 {
                continue;
            }
            build_lod_block(&mut scratch, x0, x1, z0, z1, h, style);
        }

        let deep = if b.roomy_now() { freetown::ROOMY_DEPTH } else { 1.0 };
        let c = add(p.centre, mul(p.face, -0.5 * (deep - 1.0)));
        let mut inst = Instance::new(m, [c[0], 0.0, c[1]], p.yaw());
        if freetown::stretch_roomy(m) {
            inst.scale[2] *= deep;
        }
        if deep > 1.0 {
            let front = p.foot.iter().map(|&q| dot(q, p.face)).fold(f32::MIN, f32::max);
            let foot = p.foot.map(|q| add(q, mul(p.face, (dot(q, p.face) - front) * (deep - 1.0))));
            freetown::stand(&mut inst, g, &foot);
        } else {
            freetown::stand(&mut inst, g, &p.foot);
        }
        let look = freetown::wear_look(p);
        let look = if look <= 1 && !b.abandoned && b.condition >= 0.55 && era_world::civic::kept(p) { 4 } else { look };
        inst.ground[3] += WEAR_STEP * look as f32;
        let burn = p.st.burn;
        if !b.ruin && burn > 0 {
            let k_dark = (1.0 - 0.04 * burn as f32).clamp(0.2, 1.0);
            inst.tint = [inst.tint[0] * k_dark, inst.tint[1] * k_dark, inst.tint[2] * k_dark, inst.tint[3]];
        } else if b.abandoned && !b.ruin {
            inst.scale[1] *= 0.92;
            inst.pitch = if k % 2 == 0 { 0.035 } else { -0.035 };
        }
        baked.append_instance(&g.map, &scratch, &inst);
    }
    baked
}

/// World-space `RGBA8` overlay texture sampled in `surface.gdshader` at `wp.xz`
/// so toggling any overlay tints baked chunk buildings instantaneously (0 ms)
/// with zero chunk rebaking.
#[derive(Clone, Debug)]
pub struct OverlayGrid {
    pub width: u32,
    pub height: u32,
    pub origin: [f32; 2],
    pub size: [f32; 2],
    /// Tightly packed `width * height * 4` RGBA8 bytes: RGB is overlay colour
    /// (or black for unshaded dim), A is blend weight (`0.65` for valued plots,
    /// `0.40` for dimmed non-matching areas, `0.0` when `Overlay::None`).
    pub data: Vec<u8>,
}

/// Point-in-polygon check for rasterizing plot footprints onto the overlay grid.
fn plot_contains(poly: &[P], q: P) -> bool {
    era_world::plots::inside(poly, q)
}

/// Build the world-space overlay texture for `overlay` matching the map's
/// ground bounds (works automatically at 128, 512, or any future map size).
pub fn overlay_grid(g: &Game, overlay: Overlay) -> OverlayGrid {
    let f = g.map.ground.drawn();
    let world_w = (f.nx.saturating_sub(1) as f32 * f.step).max(1.0);
    let world_h = (f.ny.saturating_sub(1) as f32 * f.step).max(1.0);
    let step = 1.0f32;
    let width = (world_w / step).ceil().max(1.0) as u32;
    let height = (world_h / step).ceil().max(1.0) as u32;
    let total = (width * height * 4) as usize;
    if overlay == Overlay::None {
        return OverlayGrid {
            width,
            height,
            origin: [0.0, 0.0],
            size: [width as f32 * step, height as f32 * step],
            data: vec![0; total],
        };
    }
    // Non-valued plots/areas dim by 0.6x (mix toward black by 0.40), matching freeoverlay::tint.
    let mut data = vec![0u8; total];
    let dim_a = (0.40 * 255.0_f32).round() as u8;
    for px in data.chunks_exact_mut(4) {
        px[3] = dim_a;
    }

    let blend_a = (0.65 * 255.0_f32).round() as u8;
    for (k, p) in g.plots.iter().enumerate() {
        let Some(v) = crate::freeoverlay::plot_value(g, k, overlay) else { continue };
        let col = heat(v);
        let rgba = [
            (col[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (col[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (col[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            blend_a,
        ];
        let (mut min_x, mut max_x, mut min_z, mut max_z) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for &pt in &p.poly {
            min_x = min_x.min(pt[0]);
            max_x = max_x.max(pt[0]);
            min_z = min_z.min(pt[1]);
            max_z = max_z.max(pt[1]);
        }
        let ix0 = (min_x / step).floor().max(0.0) as u32;
        let ix1 = ((max_x / step).ceil().max(0.0) as u32).min(width.saturating_sub(1));
        let iz0 = (min_z / step).floor().max(0.0) as u32;
        let iz1 = ((max_z / step).ceil().max(0.0) as u32).min(height.saturating_sub(1));
        let mut wrote = false;
        for iz in iz0..=iz1 {
            let wz = (iz as f32 + 0.5) * step;
            for ix in ix0..=ix1 {
                let wx = (ix as f32 + 0.5) * step;
                if plot_contains(&p.poly, [wx, wz]) {
                    let off = ((iz * width + ix) * 4) as usize;
                    data[off..off + 4].copy_from_slice(&rgba);
                    wrote = true;
                }
            }
        }
        // Guarantee even sub-unit slivers write their centre texel.
        if !wrote {
            let ix = ((p.centre[0] / step).floor() as i32).clamp(0, width as i32 - 1) as u32;
            let iz = ((p.centre[1] / step).floor() as i32).clamp(0, height as i32 - 1) as u32;
            let off = ((iz * width + ix) * 4) as usize;
            data[off..off + 4].copy_from_slice(&rgba);
        }
    }

    OverlayGrid {
        width,
        height,
        origin: [0.0, 0.0],
        size: [width as f32 * step, height as f32 * step],
        data,
    }
}

/// Quick helper to find a plot's chunk from its `Plot`.
#[inline]
pub fn plot_chunk(p: &Plot) -> ChunkId {
    chunk_of(p.centre[0], p.centre[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use era_world::geom::straight;
    use era_world::net::Way;
    use era_world::plots::{BKind, Building};

    fn test_town() -> Game {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.own_all();
        g.year_set(1930);
        let v0 = g.map.valley().0;
        let a = [v0[0] + 18.0, v0[1] + 18.0];
        let b = [v0[0] + 36.0, v0[1] + 18.0];
        let _ = g.build_way(&straight(a, b), Way::Street, false);
        for (i, p) in g.plots.iter_mut().enumerate().take(6) {
            let mut bld = Building::new(if i % 2 == 0 { BKind::Cottage } else { BKind::Shop }, i as u8);
            bld.age_weeks = 10;
            bld.occ = bld.cap;
            p.building = Some(bld);
            p.st.desir = 0.75;
            p.st.land_value = 0.6;
        }
        g
    }

    #[test]
    fn settled_buildings_bake_per_chunk_and_exclude_changing_plots() {
        let mut g = test_town();
        let burning_key = freetown::plot_key(&g.plots[0]);
        g.plots[0].building.as_mut().unwrap().fire = 2;

        let mut rise = freetown::Rise::default();
        let split = freetown::dynamic_buildings(&g, 1.0, Overlay::None, &mut rise, &HashSet::new(), 0);
        assert!(split.changing.contains(&burning_key), "burning plot must be marked changing");
        assert!(
            split.instances.iter().any(|i| i.model == Model::Flame),
            "burning plot should emit dynamic flames"
        );

        let hashes = chunk_hashes(&g, &Baking::new(&g), &split.changing, 42);
        assert!(!hashes.is_empty(), "settled buildings must produce chunk hashes");

        let cid = plot_chunk(&g.plots[1]);
        let baked_with_excl = bake_chunk(&g, &Baking::new(&g), cid, &split.changing);
        let baked_all = bake_chunk(&g, &Baking::new(&g), cid, &HashSet::new());
        assert!(!baked_with_excl.is_empty());
        assert!(
            baked_with_excl.triangle_count() < baked_all.triangle_count(),
            "excluding the burning plot must reduce baked chunk triangles ({} vs {})",
            baked_with_excl.triangle_count(),
            baked_all.triangle_count()
        );
        // Every baked vertex carries baked-mode UV2.y >= 2.0 and valid base_y in UV.y.
        assert!(baked_with_excl.uv2.iter().all(|u| u[1] >= 1.9));
        assert!(baked_with_excl.uv2.iter().any(|u| u[1] > 2.5), "structural buildings must set UV2.y = 3.0");
    }

    #[test]
    fn dirty_chunk_hash_tracks_building_and_terrain_changes() {
        let mut g = test_town();
        let empty = HashSet::new();
        let h1 = chunk_hashes(&g, &Baking::new(&g), &empty, 100);
        let h_ground = chunk_hashes(&g, &Baking::new(&g), &empty, 101);
        let cid = plot_chunk(&g.plots[1]);
        assert_ne!(h1[&cid], h_ground[&cid], "terrain change must dirty the chunk hash");

        g.plots[1].building.as_mut().unwrap().level = 3;
        let h_lvl = chunk_hashes(&g, &Baking::new(&g), &empty, 100);
        assert_ne!(h1[&cid], h_lvl[&cid], "building level-up must dirty the chunk hash");
    }

    #[test]
    fn lod_bake_is_much_lighter_than_full_chunk_bake() {
        let mut g = test_town();
        // Also turn one plot into a parking lot to verify far LOD keeps it.
        if g.plots.len() > 6 {
            g.plots[6].parking = true;
        }
        let cid = plot_chunk(&g.plots[1]);
        let full = bake_chunk(&g, &Baking::new(&g), cid, &HashSet::new());
        let lod = bake_chunk_lod(&g, &Baking::new(&g), cid, &HashSet::new());
        assert!(!lod.is_empty());
        assert!(
            lod.positions.len() * 15 < full.positions.len(),
            "LOD should cut vertices by >15x ({} vs {} verts)",
            lod.positions.len(),
            full.positions.len()
        );
        // Verify pitched roofs are detected for cottages and never emit glowing glass walls.
        let cottage_style = model_lod_style(Model::Cottage(0, 1));
        assert!(cottage_style.pitched, "cottage should have a pitched far-LOD roof");
        assert_ne!(code_of(cottage_style.wall), mat::GLASS);
        let office_style = model_lod_style(Model::Office(1, 0, 3));
        assert_ne!(code_of(office_style.wall), mat::GLASS, "far-LOD glass towers must not emit glowing window material");
    }

    #[test]
    fn bake_chunk_at_dispatches_full_and_far() {
        let g = test_town();
        let cid = plot_chunk(&g.plots[1]);
        let full = bake_chunk_at(&g, &Baking::new(&g), cid, ChunkLod::Full, &HashSet::new());
        let far = bake_chunk_at(&g, &Baking::new(&g), cid, ChunkLod::Far, &HashSet::new());
        assert!(far.positions.len() < full.positions.len());
    }

    #[test]
    fn chunk_lod_for_respects_distance_zoom_and_hysteresis() {
        let cid = (2, 2); // world [48..72, 48..72]
        let cx = (cid.0 as f32 + 0.5) * CHUNK_SIZE;
        let cz = (cid.1 as f32 + 0.5) * CHUNK_SIZE;
        let hi_x = (land_of(cx, cz).0 + 1) as f32 * LAND_SIZE;
        // Close to chunk at normal zoom -> Full.
        assert_eq!(chunk_lod_for(cid, [cx, cz], 24.0, None), ChunkLod::Full);
        // Far away from chunk -> Far.
        assert_eq!(chunk_lod_for(cid, [cx + 120.0, cz + 120.0], 24.0, None), ChunkLod::Far);
        // Zoomed way out even right over the chunk -> Far.
        assert_eq!(chunk_lod_for(cid, [cx, cz], FULL_AT + 4.0, None), ChunkLod::Far);
        // The usual view (70 off, pitch 0.85) of a chunk at the target -> Full.
        let (eye, h) = camera_eye([cx, cz], 0.6, 0.85, 70.0);
        assert_eq!(chunk_lod_for(cid, eye, h, None), ChunkLod::Full);
        // In the hysteresis band [FULL_AT, FULL_AT + LOD_SLACK):
        // previously Far stays Far, previously Full stays Full.
        let edge_x = hi_x + FULL_AT + 4.0;
        assert_eq!(chunk_lod_for(cid, [edge_x, cz], 0.0, Some(ChunkLod::Far)), ChunkLod::Far);
        assert_eq!(chunk_lod_for(cid, [edge_x, cz], 0.0, Some(ChunkLod::Full)), ChunkLod::Full);
        // Beyond FULL_AT + LOD_SLACK -> downgrades to Far even if previously Full.
        let far_x = hi_x + FULL_AT + LOD_SLACK;
        assert_eq!(chunk_lod_for(cid, [far_x, cz], 0.0, Some(ChunkLod::Full)), ChunkLod::Far);
    }

    #[test]
    #[ignore]
    fn city_scale_lod_memory_report() {
        let map: f32 = std::env::var("MAP").ok().and_then(|s| s.parse().ok()).unwrap_or(512.0);
        let side: f32 = std::env::var("SIDE").ok().and_then(|s| s.parse().ok()).unwrap_or(112.0);
        let mut g = Game::flat(9, [map, map]);
        g.money = 1e12;
        g.year_set(1990);
        let gap = 4.0;
        let c = [map / 2.0, map / 2.0];
        let lo = [c[0] - side / 2.0, c[1] - side / 2.0];
        let n = (side / gap).round() as i32;
        let hi = [lo[0] + n as f32 * gap, lo[1] + n as f32 * gap];
        for i in 0..=n {
            let x = lo[0] + i as f32 * gap;
            let _ = g.build_way(&straight([x, lo[1]], [x, hi[1]]), Way::Street, false);
        }
        for j in 0..=n {
            let y = lo[1] + j as f32 * gap;
            let _ = g.build_way(&straight([lo[0], y], [hi[0], y]), Way::Street, false);
        }
        let mut h = 0u64;
        for p in g.plots.iter_mut() {
            h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r = (h >> 33) % 100;
            let kind = if r < 65 { BKind::Apartment } else if r < 85 { BKind::Store } else { BKind::Factory };
            let mut b = Building::new(kind, ((h >> 17) % 8) as u8);
            b.age_weeks = 20;
            b.occ = b.cap;
            p.building = Some(b);
        }
        let empty = HashSet::new();
        let hashes = chunk_hashes(&g, &Baking::new(&g), &empty, 0);
        let cids: Vec<ChunkId> = hashes.keys().copied().collect();

        // Approximate Godot ArrayMesh buffer bytes per vertex:
        // pos(12) + norm(12) + color(16) + uv(8) + uv2(8) = 56 bytes/vert + indices(4 bytes/idx).
        let bytes_of = |m: &BakedMesh| m.positions.len() * 56 + m.indices.len() * 4;

        let t_all = std::time::Instant::now();
        let mut full_verts = 0usize;
        let mut full_bytes = 0usize;
        let mut per_chunk_full: HashMap<ChunkId, (usize, usize)> = HashMap::new();
        for &cid in &cids {
            let m = bake_chunk(&g, &Baking::new(&g), cid, &empty);
            let v = m.positions.len();
            let b = bytes_of(&m);
            full_verts += v;
            full_bytes += b;
            per_chunk_full.insert(cid, (v, b));
        }
        let full_ms = t_all.elapsed().as_secs_f64() * 1e3;

        let t_far = std::time::Instant::now();
        let mut far_verts = 0usize;
        let mut far_bytes = 0usize;
        let mut per_chunk_far: HashMap<ChunkId, (usize, usize)> = HashMap::new();
        for &cid in &cids {
            let m = bake_chunk_lod(&g, &Baking::new(&g), cid, &empty);
            let v = m.positions.len();
            let b = bytes_of(&m);
            far_verts += v;
            far_bytes += b;
            per_chunk_far.insert(cid, (v, b));
        }
        let far_ms = t_far.elapsed().as_secs_f64() * 1e3;

        println!(
            "CITY map={map} side={side} plots={} chunks={} | ALL-FULL: {:.2}M verts ({:.1} MB) in {full_ms:.0} ms | ALL-FAR: {:.2}M verts ({:.1} MB) in {far_ms:.0} ms ({:.1}x smaller)",
            g.plots.len(),
            cids.len(),
            full_verts as f64 / 1e6,
            full_bytes as f64 / (1024.0 * 1024.0),
            far_verts as f64 / 1e6,
            far_bytes as f64 / (1024.0 * 1024.0),
            full_verts as f64 / far_verts.max(1) as f64,
        );

        for cam_dist in [25.0f32, 45.0, 75.0, 140.0] {
            let mut n_full = 0usize;
            let mut n_far = 0usize;
            let mut verts = 0usize;
            let mut bytes = 0usize;
            for &cid in &cids {
                let (eye, h) = camera_eye(c, 0.6, 0.85, cam_dist);
                match chunk_lod_for(cid, eye, h, None) {
                    ChunkLod::Full => {
                        n_full += 1;
                        let (v, b) = per_chunk_full[&cid];
                        verts += v;
                        bytes += b;
                    }
                    ChunkLod::Far => {
                        n_far += 1;
                        let (v, b) = per_chunk_far[&cid];
                        verts += v;
                        bytes += b;
                    }
                }
            }
            println!(
                "  cam_dist={cam_dist:5.1}: {n_full:3} Full + {n_far:3} Far chunks -> {:.2}M verts ({:.1} MB, {:.1}x smaller than all-Full)",
                verts as f64 / 1e6,
                bytes as f64 / (1024.0 * 1024.0),
                full_verts as f64 / verts.max(1) as f64,
            );
        }
    }

    #[test]
    fn overlay_grid_colours_valued_plots_and_dims_rest() {
        let g = test_town();
        let none = overlay_grid(&g, Overlay::None);
        assert!(none.data.iter().all(|&b| b == 0));

        let grid = overlay_grid(&g, Overlay::Desirability);
        assert_eq!(grid.data.len(), (grid.width * grid.height * 4) as usize);
        let p = &g.plots[1];
        let ix = p.centre[0].floor() as u32;
        let iz = p.centre[1].floor() as u32;
        let off = ((iz * grid.width + ix) * 4) as usize;
        // Valued plot has blend alpha ~0.65 (166), non-zero heat RGB.
        assert!(grid.data[off + 3] > 150, "valued plot texel should carry overlay blend alpha");
        assert!(
            grid.data[off] > 0 || grid.data[off + 1] > 0 || grid.data[off + 2] > 0,
            "valued plot texel should carry heat colour"
        );
    }

    #[test]
    fn standing_buildings_never_change_height_with_land_value_and_respect_footprint_caps() {
        let g = test_town();
        let mut p = g.plots[0].clone();
        // Make a 2x1 merged footprint explicitly.
        p.foot = [
            [p.centre[0] - 1.0, p.centre[1] + 0.5],
            [p.centre[0] + 1.0, p.centre[1] + 0.5],
            [p.centre[0] + 1.0, p.centre[1] - 0.5],
            [p.centre[0] - 1.0, p.centre[1] - 0.5],
        ];
        p.face = [0.0, 1.0];

        // 1. Standing towers & offices must be invariant to live land_value and respect 2-plot caps.
        for (style, max_floors) in [(0u8, 8u8), (1, 12), (2, 12), (3, 15), (4, 15), (5, 20)] {
            for kind in [BKind::Tower, BKind::Office] {
                for level in 1..=3u8 {
                    let mut b = Building::new(kind, 17);
                    b.style = style;
                    b.level = level;
                    b.wide = 2;
                    b.floors = b.usual_floors() + level - 1;
                    p.building = Some(b);
                    p.st.land_value = 0.10;
                    let m_lo = freetown::model(&p, 2010).unwrap();
                    p.st.land_value = 0.98;
                    let m_hi = freetown::model(&p, 2010).unwrap();
                    assert_eq!(m_lo, m_hi, "standing {kind:?} changed model with land_value");
                    match m_hi {
                        Model::Skyscraper(spec) => {
                            assert_eq!(spec.floors, b.floors, "drawn with the floors it has");
                            assert!(
                                spec.floors <= max_floors,
                                "2-plot style {style} {kind:?} drew {} floors > design cap {max_floors}",
                                spec.floors
                            );
                        }
                        other => panic!("expected Skyscraper for {kind:?}, got {other:?}"),
                    }
                }
            }
        }

        // 2. Merged 1895/1930 shops must never jump into skyscrapers when land value crosses 0.72.
        let mut shop = Building::new(BKind::Shop, 5);
        shop.style = 0;
        shop.level = 3;
        shop.wide = 2;
        p.building = Some(shop);
        p.st.land_value = 0.40;
        let m_lo = freetown::model(&p, 1930).unwrap();
        p.st.land_value = 0.95;
        let m_hi = freetown::model(&p, 1930).unwrap();
        assert_eq!(m_lo, m_hi, "merged shop jumped model when land_value rose");
        assert!(!matches!(m_hi, Model::Skyscraper(_)), "merged shop should not turn into a skyscraper: {m_hi:?}");

        // 3. Hilltop mansions and waterside cabins must keep their setting models on roomy deep plots.
        let mut deep_p = g.plots[1].clone();
        let mut hill = Building::new(BKind::Detached, 11);
        hill.style = 1;
        hill.level = 2;
        hill.roomy = true;
        hill.setting = era_world::looks::HILLTOP;
        deep_p.building = Some(hill);
        assert!(
            matches!(freetown::model(&deep_p, 1935), Some(Model::Mansion(..))),
            "hilltop roomy home must stay Model::Mansion, got {:?}",
            freetown::model(&deep_p, 1935)
        );

        let mut water = Building::new(BKind::Cottage, 7);
        water.style = 0;
        water.level = 2;
        water.roomy = true;
        water.setting = era_world::looks::WATERSIDE;
        deep_p.building = Some(water);
        assert!(
            matches!(freetown::model(&deep_p, 1910), Some(Model::Cabin(..))),
            "waterside roomy home must stay Model::Cabin, got {:?}",
            freetown::model(&deep_p, 1910)
        );
    }
}
