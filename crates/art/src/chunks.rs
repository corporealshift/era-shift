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

use era_world::game::Game;
use era_world::geom::P;
use era_world::plots::Plot;

use crate::freetown::{self, WEAR_STEP};
use crate::freeworld::ground_y;
use crate::mesh::{Mesh, Rgba, code_of, mat, normalize};
use crate::models::Model;
use crate::overlay::{Overlay, heat};
use crate::scene::Instance;

/// World-space width and depth of one static building chunk (units).
/// At 64 units, today's 128-unit map is 2x2 chunks and a 512-unit city is 8x8.
pub const CHUNK_SIZE: f32 = 64.0;

/// Grid coordinate `(cx, cz)` of a chunk.
pub type ChunkId = (i32, i32);

/// Which chunk contains world point `(x, z)`.
#[inline]
pub fn chunk_of(x: f32, z: f32) -> ChunkId {
    ((x / CHUNK_SIZE).floor() as i32, (z / CHUNK_SIZE).floor() as i32)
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

/// Hash the static settled buildings in every chunk that has at least one
/// settled plot, excluding plots currently in `changing` (rising or burning).
/// A chunk's hash changes only when its settled buildings, park tech, or
/// underlying terrain (`ground_key`) change.
pub fn chunk_hashes(g: &Game, changing: &HashSet<(u32, u32)>, ground_key: u64) -> HashMap<ChunkId, u64> {
    let mut out: HashMap<ChunkId, u64> = HashMap::new();
    let year = g.year();
    let park_tech = g.tech_for(era_world::services::Service::Park) as u64;
    let parks = freetown::park_layouts(g);
    let base_seed = fnv(fnv(0xcbf2_9ce4_8422_2325, ground_key), (year >= era_world::era::SHIFT_YEAR) as u64 | (park_tech << 2));

    for (k, p) in g.plots.iter().enumerate() {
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
        let cid = chunk_of(p.centre[0], p.centre[1]);
        let entry = out.entry(cid).or_insert(base_seed);
        let mut h = *entry;
        h = fnv(h, p.centre[0].to_bits() as u64);
        h = fnv(h, p.centre[1].to_bits() as u64);
        h = fnv(h, p.face[0].to_bits() as u64);
        h = fnv(h, p.face[1].to_bits() as u64);
        h = fnv(h, p.parking as u64);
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
                | ((p.st.burn as u64) << 40);
            h = fnv(h, bits);
        }
        *entry = h;
    }
    out
}

/// Bake all settled plot buildings (plus their add-ons, parking lots and plot
/// parks) inside `chunk` into a single world-space `BakedMesh`.
/// Plots whose centre-bit key is in `changing` are skipped because they are
/// drawn dynamically while rising or burning.
pub fn bake_chunk(g: &Game, chunk: ChunkId, changing: &HashSet<(u32, u32)>) -> BakedMesh {
    let mut baked = BakedMesh::default();
    let parks = freetown::park_layouts(g);
    let mut cache: HashMap<Model, Mesh> = HashMap::new();
    let mut insts: Vec<Instance> = Vec::with_capacity(8);

    for (k, p) in g.plots.iter().enumerate() {
        if chunk_of(p.centre[0], p.centre[1]) != chunk {
            continue;
        }
        if !p.parking && !parks.contains_key(&k) && changing.contains(&freetown::plot_key(p)) {
            continue;
        }
        insts.clear();
        freetown::settled_plot_instances(g, k, p, &parks, &mut insts);
        for inst in &insts {
            let mesh = build_plot_mesh(g, k, inst, &mut cache);
            baked.append_instance(&g.map, mesh, inst);
        }
    }
    baked
}

/// Lightweight far-distance silhouette LOD baker for a chunk: emits one plain
/// extruded block per settled building (~12 triangles each) for distant city
/// skylines on 512x512 maps.
pub fn bake_chunk_lod(g: &Game, chunk: ChunkId, changing: &HashSet<(u32, u32)>) -> BakedMesh {
    let mut baked = BakedMesh::default();
    let year = g.year();
    let mut scratch = Mesh::new();

    for (k, p) in g.plots.iter().enumerate() {
        if chunk_of(p.centre[0], p.centre[1]) != chunk {
            continue;
        }
        if p.parking || changing.contains(&freetown::plot_key(p)) {
            continue;
        }
        let Some(m) = freetown::model(p, year) else { continue };
        let b = p.building.unwrap();
        if b.kind == era_world::plots::BKind::Farmstead && !b.ruin && g.crop(k) != era_world::farms::Crop::Farmstead {
            continue;
        }
        let [x0, x1, z0, z1, h] = freetown::model_box(m);
        if h <= 0.02 {
            continue;
        }
        let wall = match b.zone() {
            era_world::plots::Zone::Res => [0.68, 0.62, 0.54, mat::alpha(mat::STUCCO)],
            era_world::plots::Zone::Com => [0.58, 0.60, 0.64, mat::alpha(mat::CONCRETE)],
            era_world::plots::Zone::Ind => [0.52, 0.36, 0.28, mat::alpha(mat::BRICK)],
            era_world::plots::Zone::Farm => [0.58, 0.30, 0.22, mat::alpha(mat::SIDING)],
        };
        let roof = [0.30, 0.32, 0.34, mat::alpha(mat::SLATE)];
        scratch.positions.clear();
        scratch.normals.clear();
        scratch.colors.clear();
        scratch.indices.clear();
        scratch.cuboid([x0, 0.0, z0], [x1, h, z1], wall, roof);

        let deep = if b.roomy_now() { freetown::ROOMY_DEPTH } else { 1.0 };
        let c = [p.centre[0] - p.face[0] * 0.5 * (deep - 1.0), p.centre[1] - p.face[1] * 0.5 * (deep - 1.0)];
        let mut inst = Instance::new(m, [c[0], ground_y(&g.map, c[0], c[1]), c[1]], p.yaw());
        inst.scale[2] *= deep;
        inst.ground[3] = 0.05 + WEAR_STEP * freetown::wear_look(p) as f32;
        if b.abandoned && !b.ruin {
            inst.scale[1] *= 0.92;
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
        let split = freetown::dynamic_buildings(&g, 1.0, Overlay::None, &mut rise, &HashSet::new());
        assert!(split.changing.contains(&burning_key), "burning plot must be marked changing");
        assert!(
            split.instances.iter().any(|i| i.model == Model::Flame),
            "burning plot should emit dynamic flames"
        );

        let hashes = chunk_hashes(&g, &split.changing, 42);
        assert!(!hashes.is_empty(), "settled buildings must produce chunk hashes");

        let cid = plot_chunk(&g.plots[1]);
        let baked_with_excl = bake_chunk(&g, cid, &split.changing);
        let baked_all = bake_chunk(&g, cid, &HashSet::new());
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
        let h1 = chunk_hashes(&g, &empty, 100);
        let h_ground = chunk_hashes(&g, &empty, 101);
        let cid = plot_chunk(&g.plots[1]);
        assert_ne!(h1[&cid], h_ground[&cid], "terrain change must dirty the chunk hash");

        g.plots[1].building.as_mut().unwrap().level = 3;
        let h_lvl = chunk_hashes(&g, &empty, 100);
        assert_ne!(h1[&cid], h_lvl[&cid], "building level-up must dirty the chunk hash");
    }

    #[test]
    fn lod_bake_is_much_lighter_than_full_chunk_bake() {
        let g = test_town();
        let cid = plot_chunk(&g.plots[1]);
        let full = bake_chunk(&g, cid, &HashSet::new());
        let lod = bake_chunk_lod(&g, cid, &HashSet::new());
        assert!(!lod.is_empty());
        assert!(
            lod.triangle_count() * 4 < full.triangle_count(),
            "LOD should be far lighter than full chunk ({} vs {} tris)",
            lod.triangle_count(),
            full.triangle_count()
        );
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
}
