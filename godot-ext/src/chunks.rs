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
    Baking, ChunkId, ChunkLod, OverlayGrid, bake_chunk_at, chunk_hashes, chunk_lod_for, chunk_of, overlay_grid, CHUNK_SIZE,
};
use era_art::freetown::{DynamicSplit, Rise, dynamic_buildings};
use era_art::overlay::Overlay;
use era_world::game::Game;
use godot::builtin::{PackedByteArray, Vector2};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{Image, ImageTexture, MeshInstance3D, Node3D, ShaderMaterial};
use godot::prelude::*;

use crate::ready::ReadyMesh;

type ChunkWant = (u64, ChunkLod);

struct BakeReq {
    gen_id: u64,
    chunk: ChunkId,
    want: ChunkWant,
    game: Arc<Game>,
    baking: Arc<Baking>,
    changing: Arc<HashSet<(u32, u32)>>,
}

struct BakeDone {
    gen_id: u64,
    chunk: ChunkId,
    want: ChunkWant,
    mesh: ReadyMesh,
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
    /// The blocks' hashes, and what they were worked out for: the town
    /// (`ver`), its ground, and the buildings left out of them.
    wanted: Option<(u64, u64, HashSet<(u32, u32)>)>,
    hashes: HashMap<ChunkId, u64>,
}

/// How long a frame may spend taking finished blocks from the worker.
const TAKE_MS: f32 = 6.0;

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
                // Across the cores, each handed over as it's done.
                era_world::par::quietly(|| era_world::par::map(pending.len(), 1, |i| {
                    let job = &pending[i];
                    let mesh = ReadyMesh::baked(&bake_chunk_at(&job.game, &job.baking, job.chunk, job.want.1, &job.changing));
                    let _ = done_tx.send(BakeDone { gen_id: job.gen_id, chunk: job.chunk, want: job.want, mesh });
                }));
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
            wanted: None,
            hashes: HashMap::new(),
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
        self.wanted = None;
    }

    /// Return `(full_chunks, far_chunks, total_vertices)` currently uploaded.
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

    fn apply_mesh(entry: &mut ChunkEntry, want: ChunkWant, mesh: &ReadyMesh) {
        entry.node.set_mesh(&mesh.give());
        entry.node.set_cast_shadows_setting(match want.1 {
            ChunkLod::Full => ShadowCastingSetting::ON,
            ChunkLod::Far => ShadowCastingSetting::OFF,
        });
        entry.shown = Some(want);
        entry.verts = mesh.verts();
    }

    /// Update dynamic buildings, poll finished worker bakes, queue dirty or
    /// LOD-changed chunks, and sync the world-space overlay texture.
    ///
    /// `ver` changes whenever the town does, and `baking` with it; `town` is a copy of it for the
    /// worker.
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
        eye: ([f32; 2], f32),
        mat: &mut Gd<ShaderMaterial>,
        sync_bake: bool,
        ver: u64,
        baking: &Arc<Baking>,
        town: &mut dyn FnMut() -> Arc<Game>,
    ) -> DynamicSplit {
        // 1. Drain completed background chunk bakes and complete atomic handoffs.
        // (Not more than a frame has time for.)
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs_f32() * 1e3 < TAKE_MS
            && let Ok(done) = self.rx.try_recv()
        {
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
        let split = dynamic_buildings(game, time, overlay, rise, &self.handoff, ver);
        for &(plot_key, centre) in &split.newly_settled {
            if self.handoff.insert(plot_key) {
                let cid = chunk_of(centre[0], centre[1]);
                self.handoff_by_chunk.entry(cid).or_default().push(plot_key);
            }
        }

        // 3. Compute desired per-chunk hashes for settled buildings.
        if self.wanted.as_ref().is_none_or(|w| w.0 != ver || w.1 != ground_key || w.2 != split.changing) {
            self.hashes = chunk_hashes(game, baking, &split.changing, ground_key);
            self.wanted = Some((ver, ground_key, split.changing.clone()));
        }
        let wanted = &self.hashes;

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
        let mut asks: Vec<(f32, ChunkId, ChunkWant)> = Vec::new();
        let mut shared_snap: Option<(Arc<Game>, Arc<HashSet<(u32, u32)>>)> = None;

        for (&cid, &key) in wanted {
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
            let lod = chunk_lod_for(cid, eye.0, eye.1, entry.shown.map(|(_, l)| l));
            let want = (key, lod);
            if entry.shown == Some(want) || entry.in_flight == Some(want) {
                continue;
            }
            if immediate {
                sync_jobs.push((cid, want));
            } else {
                entry.in_flight = Some(want);
                asks.push((crate::ground::square_dist(cid, CHUNK_SIZE, eye.0), cid, want));
            }
        }
        // (Those nearest the camera first.)
        asks.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, chunk, want) in asks {
            let (game, changing) = shared_snap.get_or_insert_with(|| (town(), Arc::new(split.changing.clone())));
            let _ = self.tx.send(BakeReq { gen_id: self.gen_id, chunk, want, game: Arc::clone(game), baking: Arc::clone(baking), changing: Arc::clone(changing) });
        }

        if !sync_jobs.is_empty() {
            let changing = &split.changing;
            let baked = era_world::par::map(sync_jobs.len(), 1, |i| {
                let (cid, want) = sync_jobs[i];
                (cid, want, ReadyMesh::baked(&bake_chunk_at(game, baking, cid, want.1, changing)))
            });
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
