//! Worker-thread static building chunk renderer for Godot with distance LOD.
//!
//! Settled buildings are baked into one `ArrayMesh` per `CHUNK_SIZE` square on
//! a background thread (`era_art::chunks::bake_chunk_at`) and uploaded as a
//! single `MeshInstance3D` sharing the main `surface.gdshader` material.
//!
//! Chunks near the camera bake at `ChunkLod::Full` (full architectural detail
//! and shadows); distant chunks and zoomed-out views bake at `ChunkLod::Far`
//! (colour- and roof-matched 20-30 vertex silhouettes without shadow casting),
//! keeping vertex memory bounded even on 512x512 cities.
//!
//! Actively changing buildings (rising or burning) stay out of the bake and
//! draw via the dynamic `MultiMesh` pass. When one settles, it stays in
//! `handoff` until its chunk's updated `ArrayMesh` arrives from the worker
//! thread, then swaps atomically in the same frame (zero pop, zero double-draw).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};

use era_art::chunks::{
    BakedMesh, ChunkId, ChunkLod, OverlayGrid, bake_chunk_at, chunk_hashes, chunk_lod_for, chunk_of, overlay_grid,
};
use era_art::freetown::{DynamicSplit, Rise, dynamic_buildings};
use era_art::overlay::Overlay;
use era_world::game::Game;
use godot::builtin::{Color, PackedByteArray, PackedColorArray, PackedInt32Array, PackedVector2Array, PackedVector3Array, VarArray, Vector2, Vector3};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Image, ImageTexture, MeshInstance3D, Node3D, ShaderMaterial};
use godot::prelude::*;

type ChunkWant = (u64, ChunkLod);

struct BakeReq {
    gen_id: u64,
    chunk: ChunkId,
    want: ChunkWant,
    game: Arc<Game>,
    changing: Arc<HashSet<(u32, u32)>>,
}

struct BakeDone {
    gen_id: u64,
    chunk: ChunkId,
    want: ChunkWant,
    mesh: BakedMesh,
}

struct ChunkEntry {
    node: Gd<MeshInstance3D>,
    /// Content hash + LOD currently displayed on `node`.
    shown: Option<ChunkWant>,
    /// Content hash + LOD currently queued/baking on the worker thread (if any).
    in_flight: Option<ChunkWant>,
    /// Vertex count of the currently uploaded mesh (for diagnostics).
    verts: usize,
}

pub struct ChunkRenderer {
    root: Option<Gd<Node3D>>,
    chunks: HashMap<ChunkId, ChunkEntry>,
    /// Plots that finished rising/burning and stay in the dynamic pass until
    /// their chunk's worker bake lands.
    handoff: HashSet<(u32, u32)>,
    handoff_by_chunk: HashMap<ChunkId, Vec<(u32, u32)>>,
    /// Generation counter bumped on clear() so stale worker results are dropped.
    gen_id: u64,
    tx: mpsc::Sender<BakeReq>,
    rx: mpsc::Receiver<BakeDone>,
    /// Cached key for the world-space overlay texture.
    overlay_key: Option<(Overlay, u32, usize)>,
}

impl ChunkRenderer {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<BakeReq>();
        let (done_tx, done_rx) = mpsc::channel::<BakeDone>();
        let _ = std::thread::Builder::new().name("chunk-baker".into()).spawn(move || {
            while let Ok(req) = req_rx.recv() {
                // Coalesce burst updates for the same chunk if newer requests are already queued.
                let mut pending = vec![req];
                while let Ok(next) = req_rx.try_recv() {
                    if let Some(slot) = pending.iter_mut().find(|r| r.chunk == next.chunk) {
                        *slot = next;
                    } else {
                        pending.push(next);
                    }
                }
                for job in pending {
                    let mesh = bake_chunk_at(&job.game, job.chunk, job.want.1, &job.changing);
                    if done_tx
                        .send(BakeDone {
                            gen_id: job.gen_id,
                            chunk: job.chunk,
                            want: job.want,
                            mesh,
                        })
                        .is_err()
                    {
                        return;
                    }
                }
            }
        });
        ChunkRenderer {
            root: None,
            chunks: HashMap::new(),
            handoff: HashSet::new(),
            handoff_by_chunk: HashMap::new(),
            gen_id: 1,
            tx: req_tx,
            rx: done_rx,
            overlay_key: None,
        }
    }

    /// Create and store the container `Node3D` to be added to the scene tree in `_ready`.
    pub fn make_root(&mut self) -> Gd<Node3D> {
        let mut root = Node3D::new_alloc();
        root.set_name("BuildingChunks");
        self.root = Some(root.clone());
        root
    }

    /// Remove all chunk meshes and invalidate any in-flight worker jobs
    /// (called on new game / load save).
    pub fn clear(&mut self) {
        self.gen_id = self.gen_id.wrapping_add(1);
        for (_, mut entry) in self.chunks.drain() {
            if let Some(root) = self.root.as_mut() {
                root.remove_child(&entry.node);
            }
            entry.node.queue_free();
        }
        self.handoff.clear();
        self.handoff_by_chunk.clear();
        self.overlay_key = None;
    }

    /// Return `(full_chunks, far_chunks, total_vertices)` currently uploaded.
    #[allow(dead_code)]
    pub fn stats(&self) -> (usize, usize, usize) {
        let mut full = 0;
        let mut far = 0;
        let mut verts = 0;
        for entry in self.chunks.values() {
            match entry.shown.map(|(_, lod)| lod) {
                Some(ChunkLod::Full) => full += 1,
                Some(ChunkLod::Far) => far += 1,
                None => {}
            }
            verts += entry.verts;
        }
        (full, far, verts)
    }

    fn apply_mesh(entry: &mut ChunkEntry, want: ChunkWant, mesh: &BakedMesh) {
        entry.node.set_mesh(&baked_to_array_mesh(mesh));
        entry.node.set_cast_shadows_setting(match want.1 {
            ChunkLod::Full => ShadowCastingSetting::ON,
            ChunkLod::Far => ShadowCastingSetting::OFF,
        });
        entry.shown = Some(want);
        entry.verts = mesh.positions.len();
    }

    /// Update dynamic buildings, poll finished worker bakes, queue dirty or
    /// LOD-changed chunks, and sync the world-space overlay texture.
    ///
    /// When `sync_bake` is true (e.g. scripted `--shot` or initial town load),
    /// dirty chunks bake immediately across worker threads so frame 1 is never
    /// missing buildings.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        game: &Game,
        time: f32,
        overlay: Overlay,
        rise: &mut Rise,
        ground_key: u64,
        cam_target: [f32; 2],
        cam_dist: f32,
        mat: &mut Gd<ShaderMaterial>,
        sync_bake: bool,
    ) -> DynamicSplit {
        // 1. Drain completed background chunk bakes and complete atomic handoffs.
        while let Ok(done) = self.rx.try_recv() {
            if done.gen_id != self.gen_id {
                continue;
            }
            if let Some(entry) = self.chunks.get_mut(&done.chunk) {
                let is_latest_content = entry.in_flight.is_none_or(|w| w.0 == done.want.0);
                if is_latest_content || entry.shown.is_none() {
                    Self::apply_mesh(entry, done.want, &done.mesh);
                }
                if entry.in_flight == Some(done.want) {
                    entry.in_flight = None;
                }
                if is_latest_content
                    && let Some(keys) = self.handoff_by_chunk.remove(&done.chunk)
                {
                    for k in keys {
                        self.handoff.remove(&k);
                    }
                }
            }
        }

        // 2. Partition dynamic (rising/burning/handoff) buildings and collect
        //    any plots that just settled this frame.
        let split = dynamic_buildings(game, time, overlay, rise, &self.handoff);
        for &(plot_key, centre) in &split.newly_settled {
            if self.handoff.insert(plot_key) {
                let cid = chunk_of(centre[0], centre[1]);
                self.handoff_by_chunk.entry(cid).or_default().push(plot_key);
            }
        }

        // 3. Compute desired per-chunk hashes for settled buildings.
        let wanted = chunk_hashes(game, &split.changing, ground_key);

        // Remove chunks that no longer have any settled buildings.
        let stale: Vec<ChunkId> = self.chunks.keys().copied().filter(|c| !wanted.contains_key(c)).collect();
        for cid in stale {
            if let Some(mut entry) = self.chunks.remove(&cid) {
                if let Some(root) = self.root.as_mut() {
                    root.remove_child(&entry.node);
                }
                entry.node.queue_free();
            }
            if let Some(keys) = self.handoff_by_chunk.remove(&cid) {
                for k in keys {
                    self.handoff.remove(&k);
                }
            }
        }

        // Queue or synchronously bake any dirty / LOD-changed chunks.
        let first_load = self.chunks.is_empty() && !wanted.is_empty();
        let immediate = sync_bake || first_load;
        let mut sync_jobs: Vec<(ChunkId, ChunkWant)> = Vec::new();
        let mut shared_snap: Option<(Arc<Game>, Arc<HashSet<(u32, u32)>>)> = None;

        for (cid, key) in wanted {
            let entry = self.chunks.entry(cid).or_insert_with(|| {
                let mut node = MeshInstance3D::new_alloc();
                node.set_name(&format!("Chunk_{}_{}", cid.0, cid.1));
                node.set_material_override(&*mat);
                if let Some(root) = self.root.as_mut() {
                    root.add_child(&node);
                }
                ChunkEntry {
                    node,
                    shown: None,
                    in_flight: None,
                    verts: 0,
                }
            });
            let lod = chunk_lod_for(cid, cam_target, cam_dist, entry.shown.map(|(_, l)| l));
            let want = (key, lod);
            if entry.shown == Some(want) || entry.in_flight == Some(want) {
                continue;
            }
            if immediate {
                sync_jobs.push((cid, want));
            } else {
                let (game_arc, changing_arc) = shared_snap
                    .get_or_insert_with(|| (Arc::new(game.clone()), Arc::new(split.changing.clone())));
                entry.in_flight = Some(want);
                let _ = self.tx.send(BakeReq {
                    gen_id: self.gen_id,
                    chunk: cid,
                    want,
                    game: Arc::clone(game_arc),
                    changing: Arc::clone(changing_arc),
                });
            }
        }

        if !sync_jobs.is_empty() {
            let changing = &split.changing;
            let baked: Vec<(ChunkId, ChunkWant, BakedMesh)> = if sync_jobs.len() <= 2 {
                sync_jobs
                    .into_iter()
                    .map(|(cid, want)| (cid, want, bake_chunk_at(game, cid, want.1, changing)))
                    .collect()
            } else {
                std::thread::scope(|sc| {
                    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
                    let per = sync_jobs.len().div_ceil(threads).max(1);
                    let handles: Vec<_> = sync_jobs
                        .chunks(per)
                        .map(|part| {
                            sc.spawn(move || {
                                part.iter()
                                    .map(|&(cid, want)| (cid, want, bake_chunk_at(game, cid, want.1, changing)))
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
                })
            };
            for (cid, want, mesh) in baked {
                if let Some(entry) = self.chunks.get_mut(&cid) {
                    Self::apply_mesh(entry, want, &mesh);
                    entry.in_flight = None;
                }
                if let Some(keys) = self.handoff_by_chunk.remove(&cid) {
                    for k in keys {
                        self.handoff.remove(&k);
                    }
                }
            }
        }

        // 4. Keep world-space overlay texture synced (0 ms instant overlay toggles!).
        self.sync_overlay(game, overlay, mat);

        split
    }

    fn sync_overlay(&mut self, game: &Game, overlay: Overlay, mat: &mut Gd<ShaderMaterial>) {
        if overlay == Overlay::None {
            if self.overlay_key != Some((Overlay::None, 0, 0)) {
                mat.set_shader_parameter("overlay_on", &false.to_variant());
                self.overlay_key = Some((Overlay::None, 0, 0));
            }
            return;
        }
        let ok = (overlay, game.week, game.plots.len());
        if self.overlay_key == Some(ok) {
            return;
        }
        let grid: OverlayGrid = overlay_grid(game, overlay);
        if let Some(img) = Image::create_from_data(
            grid.width as i32,
            grid.height as i32,
            false,
            godot::classes::image::Format::RGBA8,
            &PackedByteArray::from(grid.data.as_slice()),
        ) && let Some(tex) = ImageTexture::create_from_image(&img)
        {
            mat.set_shader_parameter("overlay_map", &tex.to_variant());
            mat.set_shader_parameter("overlay_origin", &Vector2::new(grid.origin[0], grid.origin[1]).to_variant());
            mat.set_shader_parameter("overlay_size", &Vector2::new(grid.size[0], grid.size[1]).to_variant());
            mat.set_shader_parameter("overlay_on", &true.to_variant());
            self.overlay_key = Some(ok);
        }
    }
}

/// Convert a world-space `BakedMesh` into a Godot `ArrayMesh` carrying
/// `TEX_UV = [seed, base_y]` and `TEX_UV2 = [look, baked_flag]`.
pub fn baked_to_array_mesh(m: &BakedMesh) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    if m.indices.is_empty() {
        return mesh;
    }
    let verts: PackedVector3Array = m.positions.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
    let normals: PackedVector3Array = m.normals.iter().map(|n| Vector3::new(n[0], n[1], n[2])).collect();
    let colors: PackedColorArray = m.colors.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect();
    let uvs: PackedVector2Array = m.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let uv2s: PackedVector2Array = m.uv2.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let mut idx: Vec<i32> = Vec::with_capacity(m.indices.len());
    for t in m.indices.chunks(3) {
        idx.extend_from_slice(&[t[0] as i32, t[2] as i32, t[1] as i32]);
    }
    let indices = PackedInt32Array::from(idx.as_slice());
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &normals.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &indices.to_variant());
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays.upcast_any_array());
    mesh
}
