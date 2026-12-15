//! The ground drawn in chunks (`era_art::freeworld::CHUNK` units square):
//! each chunk its own mesh, in full detail near the camera and coarser
//! farther off (`freeworld::STRIDES`), made again only when its own ground
//! changes or the camera's distance calls for other detail. Chunks are
//! made on a thread of their own and swapped in when ready; the one shown
//! stays until then, so nothing goes missing in between. At the start,
//! and for screenshots, all are made at once.

use std::collections::HashMap;
use std::sync::{Arc, mpsc};

use era_art::freeworld::{chunk_key, chunks, terrain_chunk, CHUNK};
use era_art::mesh::Mesh as ArtMesh;
use era_world::Map;
use godot::classes::{Material, MeshInstance3D, MultiMeshInstance3D, Node3D};
use godot::prelude::*;

type ChunkId = (i32, i32);

/// Beyond these distances from the camera's target (plus half the camera's
/// own distance), a chunk is drawn at the next coarser detail.
const LOD_AT: [f32; 3] = [96.0, 192.0, 320.0];

/// How much farther than that a chunk has to be before it goes coarser
/// again (so one at the boundary isn't made over and over).
const LOD_SLACK: f32 = 12.0;

struct Req {
    gen_id: u64,
    chunk: ChunkId,
    want: (u64, usize),
    map: Arc<Map>,
}

struct Done {
    gen_id: u64,
    chunk: ChunkId,
    want: (u64, usize),
    mesh: ArtMesh,
}

struct Shown {
    node: Gd<MeshInstance3D>,
    /// The content key and detail drawn, and those being made.
    drawn: Option<(u64, usize)>,
    making: Option<(u64, usize)>,
}

pub struct GroundChunks {
    root: Option<Gd<Node3D>>,
    shown: HashMap<ChunkId, Shown>,
    /// The ground the keys were worked out for, the keys, and a copy of
    /// the map to make chunks from.
    ground: Option<u64>,
    keys: HashMap<ChunkId, u64>,
    map: Option<Arc<Map>>,
    gen_id: u64,
    tx: mpsc::Sender<Req>,
    rx: mpsc::Receiver<Done>,
}

/// The detail to draw a chunk `d` away at, given the detail it is drawn at.
fn lod_for(d: f32, now: Option<usize>) -> usize {
    let lod = LOD_AT.iter().filter(|&&t| d >= t).count();
    match now {
        Some(c) if lod > c && d < LOD_AT[c] + LOD_SLACK => c,
        _ => lod,
    }
}

impl GroundChunks {
    pub fn new() -> Self {
        let (tx, req_rx) = mpsc::channel::<Req>();
        let (done_tx, rx) = mpsc::channel::<Done>();
        let _ = std::thread::Builder::new().name("ground-chunks".into()).spawn(move || {
            while let Ok(req) = req_rx.recv() {
                // Only the latest asked for each chunk.
                let mut pending = vec![req];
                while let Ok(next) = req_rx.try_recv() {
                    match pending.iter_mut().find(|r| r.chunk == next.chunk) {
                        Some(slot) => *slot = next,
                        None => pending.push(next),
                    }
                }
                for r in pending {
                    let mesh = terrain_chunk(&r.map, r.chunk, r.want.1);
                    if done_tx.send(Done { gen_id: r.gen_id, chunk: r.chunk, want: r.want, mesh }).is_err() {
                        return;
                    }
                }
            }
        });
        GroundChunks { root: None, shown: HashMap::new(), ground: None, keys: HashMap::new(), map: None, gen_id: 1, tx, rx }
    }

    /// The node the chunks hang from (added to the scene once).
    pub fn make_root(&mut self) -> Gd<Node3D> {
        let mut root = Node3D::new_alloc();
        root.set_name("GroundChunks");
        self.root = Some(root.clone());
        root
    }

    /// Let go of every chunk (a new game or a loaded one).
    pub fn clear(&mut self) {
        self.gen_id = self.gen_id.wrapping_add(1);
        for (_, mut s) in self.shown.drain() {
            if let Some(root) = self.root.as_mut() {
                root.remove_child(&s.node);
            }
            s.node.queue_free();
        }
        self.ground = None;
        self.keys.clear();
        self.map = None;
    }

    /// Bring the chunks up to date with the ground (`ground_key` changes
    /// when it does) and the camera: its target and distance. `now` makes
    /// every chunk that needs it at once (screenshots); so does the first
    /// call after `clear`.
    pub fn update(&mut self, map: &Map, ground_key: u64, target: [f32; 2], cam_dist: f32, mat: &Gd<Material>, now: bool) {
        while let Ok(d) = self.rx.try_recv() {
            if d.gen_id != self.gen_id {
                continue;
            }
            if let Some(s) = self.shown.get_mut(&d.chunk) {
                s.node.set_mesh(&crate::to_array_mesh(&d.mesh));
                s.drawn = Some(d.want);
                if s.making == Some(d.want) {
                    s.making = None;
                }
            }
        }
        if self.ground != Some(ground_key) || self.map.is_none() {
            let (cx, cz) = chunks(map);
            self.keys = (0..cz).flat_map(|z| (0..cx).map(move |x| (x, z))).map(|c| (c, chunk_key(map, c))).collect();
            self.map = Some(Arc::new(map.clone()));
            self.ground = Some(ground_key);
        }
        let Some(snapshot) = self.map.clone() else { return };
        let all_now = now || self.shown.is_empty();
        let mut make_now: Vec<(ChunkId, (u64, usize))> = Vec::new();
        for (&c, &key) in &self.keys {
            let lo = [c.0 as f32 * CHUNK, c.1 as f32 * CHUNK];
            let dx = (lo[0] - target[0]).max(target[0] - lo[0] - CHUNK).max(0.0);
            let dz = (lo[1] - target[1]).max(target[1] - lo[1] - CHUNK).max(0.0);
            let d = dx.hypot(dz) + 0.5 * cam_dist;
            let s = self.shown.entry(c).or_insert_with(|| {
                let mut node = MeshInstance3D::new_alloc();
                node.set_name(&format!("Ground_{}_{}", c.0, c.1));
                node.set_material_override(mat);
                if let Some(root) = self.root.as_mut() {
                    root.add_child(&node);
                }
                Shown { node, drawn: None, making: None }
            });
            let want = (key, lod_for(d, s.drawn.map(|w| w.1)));
            if s.drawn == Some(want) || s.making == Some(want) {
                continue;
            }
            if all_now {
                make_now.push((c, want));
            } else {
                s.making = Some(want);
                let _ = self.tx.send(Req { gen_id: self.gen_id, chunk: c, want, map: snapshot.clone() });
            }
        }
        if make_now.is_empty() {
            return;
        }
        // All at once, across the cores.
        let made: Vec<(ChunkId, (u64, usize), ArtMesh)> = std::thread::scope(|sc| {
            let per = make_now.len().div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get()));
            let handles: Vec<_> = make_now
                .chunks(per.max(1))
                .map(|part| {
                    let m = &snapshot;
                    sc.spawn(move || part.iter().map(|&(c, w)| (c, w, terrain_chunk(m, c, w.1))).collect::<Vec<_>>())
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        for (c, want, mesh) in made {
            if let Some(s) = self.shown.get_mut(&c) {
                s.node.set_mesh(&crate::to_array_mesh(&mesh));
                s.drawn = Some(want);
                s.making = None;
            }
        }
    }
}

/// How far beyond the camera's target (plus half the camera's distance)
/// trees are drawn; farther off the woods show in the ground's colour.
const TREE_REACH: f32 = 160.0;

/// Beyond this (measured the same way) a tree is drawn as its far-off
/// model (`Model::TreeFar`), a few dozen triangles instead of hundreds.
const TREE_DETAIL: f32 = 36.0;

/// How many chunks' fixed trees are made in a frame (all at once when
/// asked `now`).
const TREES_A_FRAME: usize = 6;

/// The trees and scatter, by chunk. A chunk near the camera's target, where
/// some of its trees are in full detail, is sent to be drawn each frame
/// (`near`); one farther off is drawn from fixed instance sets of its own,
/// one a model, all its trees far-off, made when first needed and again
/// only when its trees change (`update`). Farther than `TREE_REACH` none.
/// Round a region, the woods beyond its edges (`era_art::beyond::trees`)
/// have trees too, in chunks made on threads of their own as they come
/// within reach and let go again when well out of it.
#[derive(Default)]
pub struct Trees {
    /// Each chunk's trees, and their key (what they're made from:
    /// `era_art::freeworld::TreesKept`).
    by_chunk: HashMap<ChunkId, (u64, Arc<Vec<era_art::Instance>>)>,
    /// Each chunk's fixed nodes and what they hold (its trees' key).
    fixed: HashMap<ChunkId, (u64, Vec<Gd<MultiMeshInstance3D>>)>,
    root: Option<Gd<Node3D>>,
    beyond: Beyond,
}

/// The trees beyond a region's edges: the map they're made from (None:
/// no land beyond), the region's chunks across and down, which making of
/// it they're for, and the chunks asked for and not yet made.
#[derive(Default)]
struct Beyond {
    map: Option<Arc<Map>>,
    inside: (i32, i32),
    gen_id: u64,
    asked: std::collections::HashSet<ChunkId>,
    tx: Option<mpsc::Sender<(u64, ChunkId, Arc<Map>)>>,
    rx: Option<mpsc::Receiver<(u64, ChunkId, Vec<era_art::Instance>)>>,
}

/// Threads making the trees beyond a region.
const BEYOND_THREADS: usize = 3;

impl Beyond {
    fn is_beyond(&self, c: ChunkId) -> bool {
        c.0 < 0 || c.1 < 0 || c.0 >= self.inside.0 || c.1 >= self.inside.1
    }

    /// Ask for a chunk's trees (starting the threads the first time).
    fn ask(&mut self, c: ChunkId, map: Arc<Map>) {
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel::<(u64, ChunkId, Arc<Map>)>();
            let (done_tx, done_rx) = mpsc::channel();
            let rx = Arc::new(std::sync::Mutex::new(rx));
            for k in 0..BEYOND_THREADS {
                let (rx, done_tx) = (rx.clone(), done_tx.clone());
                let _ = std::thread::Builder::new().name(format!("trees-beyond-{k}")).spawn(move || {
                    loop {
                        let next = rx.lock().map(|r| r.recv());
                        let Ok(Ok((gen_id, c, map))) = next else { return };
                        if done_tx.send((gen_id, c, era_art::beyond::trees(&map, c))).is_err() {
                            return;
                        }
                    }
                });
            }
            self.tx = Some(tx);
            self.rx = Some(done_rx);
        }
        if let Some(tx) = self.tx.as_ref()
            && tx.send((self.gen_id, c, map)).is_ok()
        {
            self.asked.insert(c);
        }
    }
}

/// How far a chunk's box lies from p.
fn box_dist(c: ChunkId, p: [f32; 2]) -> f32 {
    let lo = [c.0 as f32 * CHUNK, c.1 as f32 * CHUNK];
    let dx = (lo[0] - p[0]).max(p[0] - lo[0] - CHUNK).max(0.0);
    let dz = (lo[1] - p[1]).max(p[1] - lo[1] - CHUNK).max(0.0);
    dx.hypot(dz)
}

impl Trees {
    pub fn make_root(&mut self) -> Gd<Node3D> {
        let mut root = Node3D::new_alloc();
        root.set_name("TreeChunks");
        self.root = Some(root.clone());
        root
    }

    /// The woods' trees now (as the town clears them): chunks whose trees
    /// changed let their fixed nodes go, to be made again. (The trees
    /// beyond a region's edges stay.)
    pub fn set(&mut self, list: Vec<era_art::freeworld::TreeChunk>) {
        let mut by_chunk: HashMap<ChunkId, (u64, Arc<Vec<era_art::Instance>>)> = list.into_iter().map(|(c, k, v)| (c, (k, v))).collect();
        for (c, v) in &self.by_chunk {
            if self.beyond.is_beyond(*c) && self.beyond.map.is_some() {
                by_chunk.insert(*c, v.clone());
            }
        }
        let stale: Vec<ChunkId> = self.fixed.iter().filter(|(c, (h, _))| by_chunk.get(c).is_none_or(|(k, _)| k != h)).map(|(c, _)| *c).collect();
        for c in stale {
            self.drop_fixed(c);
        }
        self.by_chunk = by_chunk;
    }

    /// The land beyond the region now (`map`, None for the classic map):
    /// the trees beyond made for what was there before go.
    pub fn set_beyond(&mut self, map: Option<Arc<Map>>) {
        let gone: Vec<ChunkId> = self.by_chunk.keys().copied().filter(|c| self.beyond.map.is_some() && self.beyond.is_beyond(*c)).collect();
        for c in gone {
            self.drop_fixed(c);
            self.by_chunk.remove(&c);
        }
        self.beyond.gen_id = self.beyond.gen_id.wrapping_add(1);
        self.beyond.asked.clear();
        self.beyond.inside = map.as_ref().map_or((0, 0), |m| chunks(m));
        self.beyond.map = map.filter(|m| m.beyond.is_some());
    }

    /// Bring the trees beyond the region up to date with the camera: take
    /// in the chunks made, ask for those now within reach (or make them at
    /// once, `now`), and let go of those well out of it.
    fn reach_beyond(&mut self, target: [f32; 2], reach: f32, now: bool) {
        let Some(map) = self.beyond.map.clone() else { return };
        if let Some(rx) = self.beyond.rx.as_ref() {
            while let Ok((gen_id, c, trees)) = rx.try_recv() {
                if gen_id == self.beyond.gen_id {
                    self.beyond.asked.remove(&c);
                    self.by_chunk.insert(c, (gen_id, Arc::new(trees)));
                }
            }
        }
        let far: Vec<ChunkId> = self.by_chunk.keys().copied().filter(|&c| self.beyond.is_beyond(c) && box_dist(c, target) > reach + 2.0 * CHUNK).collect();
        for c in far {
            self.drop_fixed(c);
            self.by_chunk.remove(&c);
        }
        let n = (reach / CHUNK).ceil() as i32 + 1;
        let (ti, tj) = ((target[0] / CHUNK).floor() as i32, (target[1] / CHUNK).floor() as i32);
        let mut want: Vec<(f32, ChunkId)> = Vec::new();
        for j in tj - n..=tj + n {
            for i in ti - n..=ti + n {
                let c = (i, j);
                let d = box_dist(c, target);
                if self.beyond.is_beyond(c) && d < reach && !self.by_chunk.contains_key(&c) && !self.beyond.asked.contains(&c) {
                    want.push((d, c));
                }
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, c) in want {
            if now {
                self.by_chunk.insert(c, (self.beyond.gen_id, Arc::new(era_art::beyond::trees(&map, c))));
            } else {
                self.beyond.ask(c, map.clone());
            }
        }
    }

    fn drop_fixed(&mut self, c: ChunkId) {
        if let Some((_, nodes)) = self.fixed.remove(&c) {
            for mut n in nodes {
                if let Some(root) = self.root.as_mut() {
                    root.remove_child(&n);
                }
                n.queue_free();
            }
        }
    }

    /// Let go of every chunk (a new game or a loaded one).
    pub fn clear(&mut self) {
        let all: Vec<ChunkId> = self.fixed.keys().copied().collect();
        for c in all {
            self.drop_fixed(c);
        }
        self.by_chunk.clear();
        self.beyond.gen_id = self.beyond.gen_id.wrapping_add(1);
        self.beyond.asked.clear();
        self.beyond.map = None;
    }

    /// Is a chunk this far from the target near enough to be sent each
    /// frame (some of its trees in full detail)?
    fn is_near(d: f32, cam_dist: f32) -> bool {
        d < (TREE_DETAIL - 0.5 * cam_dist).max(0.0) + 2.0
    }

    /// Show the fixed trees of the chunks within reach but not near, making
    /// those not made yet (a few a frame, or all `now`); hide the rest.
    /// `meshes` gives each model's mesh, `mat` the trees' material.
    pub fn update(&mut self, target: [f32; 2], cam_dist: f32, meshes: &HashMap<era_art::Model, Gd<godot::classes::MultiMesh>>, mat: &Gd<Material>, now: bool) {
        let reach = TREE_REACH + 0.5 * cam_dist;
        self.reach_beyond(target, reach, now);
        let mut want: Vec<(f32, ChunkId)> = Vec::new();
        for &c in self.by_chunk.keys() {
            let d = box_dist(c, target);
            let show = d < reach && !Self::is_near(d, cam_dist);
            if let Some((_, nodes)) = self.fixed.get_mut(&c) {
                for n in nodes.iter_mut() {
                    if n.is_visible() != show {
                        n.set_visible(show);
                    }
                }
            } else if show {
                want.push((d, c));
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = if now { want.len() } else { TREES_A_FRAME };
        for (_, c) in want.into_iter().take(n) {
            let (key, v) = &self.by_chunk[&c];
            let mut by_model: HashMap<era_art::Model, Vec<f32>> = HashMap::new();
            for t in v.iter() {
                let m = match t.model {
                    era_art::Model::Tree(k) => era_art::Model::TreeFar(k),
                    m => m,
                };
                by_model.entry(m).or_default().extend_from_slice(&crate::instance_floats(t));
            }
            let mut nodes = Vec::new();
            for (model, buf) in by_model {
                let Some(mesh) = meshes.get(&model).and_then(|m| m.get_mesh()) else { continue };
                let mut mm = godot::classes::MultiMesh::new_gd();
                mm.set_transform_format(godot::classes::multi_mesh::TransformFormat::TRANSFORM_3D);
                mm.set_use_colors(true);
                mm.set_use_custom_data(true);
                mm.set_mesh(&mesh);
                mm.set_instance_count((buf.len() / 20) as i32);
                mm.set_buffer(&PackedFloat32Array::from(buf.as_slice()));
                let mut node = MultiMeshInstance3D::new_alloc();
                node.set_multimesh(&mm);
                node.set_material_override(mat);
                if let Some(root) = self.root.as_mut() {
                    root.add_child(&node);
                }
                nodes.push(node);
            }
            self.fixed.insert(c, (*key, nodes));
        }
    }

    /// The trees of the chunks near the camera's target, to draw this
    /// frame: in full detail close to it, the farther ones as their far-off
    /// models.
    pub fn near(&self, target: [f32; 2], cam_dist: f32) -> impl Iterator<Item = era_art::Instance> + '_ {
        let detail = (TREE_DETAIL - 0.5 * cam_dist).max(0.0);
        self.by_chunk
            .iter()
            .filter(move |(c, _)| Self::is_near(box_dist(**c, target), cam_dist))
            .flat_map(|(_, (_, v))| v.iter())
            .map(move |&t| match t.model {
                era_art::Model::Tree(k) if (t.pos[0] - target[0]).hypot(t.pos[2] - target[1]) > detail => era_art::Instance { model: era_art::Model::TreeFar(k), ..t },
                _ => t,
            })
    }
}
