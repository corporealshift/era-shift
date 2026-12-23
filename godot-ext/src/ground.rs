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

/// Once a tree this tall is under this many pixels it is drawn as a speck
/// (`Model::TreeSpeck`), a handful of triangles.
const SPECK: (f32, f32) = (1.3, 7.0);

/// How much farther (as a share) a chunk of specks has to come nearer
/// before it is far-off trees again.
const SPECK_SLACK: f32 = 0.08;

/// From this share of the reach out to its end the trees thin away to
/// none, and the ground takes on their colour (`tree_fade` in the surface
/// shader).
const FADE_FROM: f32 = 0.55;

/// How far from the camera's target the woods' trees begin to thin, and
/// where the last of them go, the camera this far from it.
pub fn tree_fade(cam_dist: f32) -> (f32, f32) {
    let reach = TREE_REACH + 0.5 * cam_dist;
    (FADE_FROM * reach, reach)
}

/// How many of trees whose turns to go are `turns` (last first) are still
/// there somewhere in a chunk whose nearest point is `d` from the target.
fn still_there(turns: &[f32], d: f32, (from, to): (f32, f32)) -> usize {
    let gone = (d - from) / (to - from);
    turns.partition_point(|&t| t > gone)
}

/// A tree's turn to go as the woods thin, from nearly 0 (the first) to 1.
fn turn_of(t: &era_art::Instance) -> f32 {
    let h = (t.pos[0].to_bits().wrapping_mul(0x9E37_79B1) ^ t.pos[2].to_bits().wrapping_mul(0x85EB_CA77)).wrapping_mul(0xC2B2_AE3D);
    0.01 + 0.99 * ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// One model's trees in a chunk, drawn from a fixed set.
struct Stand {
    node: Gd<MultiMeshInstance3D>,
    mm: Gd<godot::classes::MultiMesh>,
    /// The kind of tree (None: something else, which never goes).
    tree: Option<u8>,
    /// Its trees' turns to go, last first, as they are in the set.
    turns: Vec<f32>,
    shown: usize,
}

/// A chunk's fixed sets, for its trees' key, and whether as specks.
struct Fixed {
    key: u64,
    specks: bool,
    stands: Vec<Stand>,
}

/// How many chunks' fixed trees are made in a frame (all at once when
/// asked `now`).
const TREES_A_FRAME: usize = 6;

/// Trees are drawn only on screen (Kyle: "I think the trees should only
/// render on screen"): a chunk's trees show when its box comes within
/// this of the camera's view (for the shadows of trees just off it)...
const SHOW_MARGIN: f32 = 4.0;
/// ...the trees beyond a region are asked for this near it, to be ready
/// as the camera turns...
const ASK_MARGIN: f32 = 16.0;
/// ...and a chunk's drawn trees, and the trees made beyond a region, are
/// let go once it is this far out of view.
const KEEP_MARGIN: f32 = CHUNK;

/// How high a chunk's box reaches before its trees are made (the ground
/// rises to about 12).
const UNMADE_Y: [f32; 2] = [-1.0, 16.0];

/// What the camera sees: the planes of its frustum, each a unit normal
/// pointing out of it and its distance along that from the origin (as
/// Godot's `Camera3D::get_frustum` gives them). No planes: it sees all.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub planes: Vec<([f32; 3], f32)>,
}

impl View {
    /// Does the box lo..hi lie in view, or within `margin` of it?
    pub fn sees(&self, lo: [f32; 3], hi: [f32; 3], margin: f32) -> bool {
        self.planes.iter().all(|&(n, d)| {
            // The box's corner farthest in from the plane.
            let p = [if n[0] > 0.0 { lo[0] } else { hi[0] }, if n[1] > 0.0 { lo[1] } else { hi[1] }, if n[2] > 0.0 { lo[2] } else { hi[2] }];
            n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - d <= margin
        })
    }

    /// Does a chunk, its trees reaching from y[0] up to y[1], lie in view
    /// or within `margin` of it?
    fn sees_chunk(&self, c: ChunkId, y: [f32; 2], margin: f32) -> bool {
        let (x, z) = (c.0 as f32 * CHUNK, c.1 as f32 * CHUNK);
        self.sees([x, y[0], z], [x + CHUNK, y[1], z + CHUNK], margin)
    }
}

/// How high a chunk's trees reach: from the lowest one's foot to the
/// highest one's top (a tree is under a unit tall at full scale).
fn tree_heights(v: &[era_art::Instance]) -> [f32; 2] {
    let lo = v.iter().map(|t| t.pos[1]).fold(f32::MAX, f32::min);
    let hi = v.iter().map(|t| t.pos[1] + 2.0 * t.scale[1].max(1.0)).fold(f32::MIN, f32::max);
    if v.is_empty() { [0.0, 0.0] } else { [lo - 0.5, hi] }
}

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
    fixed: HashMap<ChunkId, Fixed>,
    /// How high each chunk's trees reach, for its trees' key.
    heights: HashMap<ChunkId, (u64, [f32; 2])>,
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
    square_dist(c, CHUNK, p)
}

/// How far the square at `c`, of squares `size` across, lies from p.
pub fn square_dist(c: (i32, i32), size: f32, p: [f32; 2]) -> f32 {
    let lo = [c.0 as f32 * size, c.1 as f32 * size];
    let dx = (lo[0] - p[0]).max(p[0] - lo[0] - size).max(0.0);
    let dz = (lo[1] - p[1]).max(p[1] - lo[1] - size).max(0.0);
    dx.hypot(dz)
}

/// How far from the camera's target trees are drawn in full detail, the
/// camera this far from it.
pub fn tree_detail(cam_dist: f32) -> f32 {
    (TREE_DETAIL - 0.5 * cam_dist).max(0.0)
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
        let stale: Vec<ChunkId> = self.fixed.iter().filter(|(c, f)| by_chunk.get(c).is_none_or(|(k, _)| *k != f.key)).map(|(c, _)| *c).collect();
        for c in stale {
            self.drop_fixed(c);
        }
        self.heights.retain(|c, (k, _)| by_chunk.get(c).is_some_and(|v| v.0 == *k));
        for (c, (k, v)) in &by_chunk {
            self.heights.entry(*c).or_insert_with(|| (*k, tree_heights(v)));
        }
        self.by_chunk = by_chunk;
    }

    /// How high a chunk's trees reach (made or not).
    fn heights_of(&self, c: ChunkId) -> [f32; 2] {
        self.heights.get(&c).map_or(UNMADE_Y, |h| h.1)
    }

    /// Take in a chunk's trees made beyond the region.
    fn take_beyond(&mut self, c: ChunkId, trees: Vec<era_art::Instance>) {
        let gen_id = self.beyond.gen_id;
        self.heights.insert(c, (gen_id, tree_heights(&trees)));
        self.by_chunk.insert(c, (gen_id, Arc::new(trees)));
    }

    /// Let go of a chunk's trees made beyond the region.
    fn drop_beyond(&mut self, c: ChunkId) {
        self.drop_fixed(c);
        self.by_chunk.remove(&c);
        self.heights.remove(&c);
    }

    /// The land beyond the region now (`map`, None for the classic map):
    /// the trees beyond made for what was there before go.
    pub fn set_beyond(&mut self, map: Option<Arc<Map>>) {
        let gone: Vec<ChunkId> = self.by_chunk.keys().copied().filter(|c| self.beyond.map.is_some() && self.beyond.is_beyond(*c)).collect();
        for c in gone {
            self.drop_beyond(c);
        }
        self.beyond.gen_id = self.beyond.gen_id.wrapping_add(1);
        self.beyond.asked.clear();
        self.beyond.inside = map.as_ref().map_or((0, 0), |m| chunks(m));
        self.beyond.map = map.filter(|m| m.beyond.is_some());
    }

    /// Bring the trees beyond the region up to date with the camera: take
    /// in the chunks made, ask for those now within reach and in view (or
    /// make them at once, `now`), and let go of those well out of either.
    fn reach_beyond(&mut self, target: [f32; 2], reach: f32, view: &View, now: bool) {
        let Some(map) = self.beyond.map.clone() else { return };
        let mut made = Vec::new();
        if let Some(rx) = self.beyond.rx.as_ref() {
            while let Ok((gen_id, c, trees)) = rx.try_recv() {
                if gen_id == self.beyond.gen_id {
                    made.push((c, trees));
                }
            }
        }
        for (c, trees) in made {
            self.beyond.asked.remove(&c);
            self.take_beyond(c, trees);
        }
        let far: Vec<ChunkId> = self
            .by_chunk
            .keys()
            .copied()
            .filter(|&c| self.beyond.is_beyond(c) && (box_dist(c, target) > reach + 2.0 * CHUNK || !view.sees_chunk(c, self.heights_of(c), KEEP_MARGIN)))
            .collect();
        for c in far {
            self.drop_beyond(c);
        }
        let n = (reach / CHUNK).ceil() as i32 + 1;
        let (ti, tj) = ((target[0] / CHUNK).floor() as i32, (target[1] / CHUNK).floor() as i32);
        let mut want: Vec<(f32, ChunkId)> = Vec::new();
        for j in tj - n..=tj + n {
            for i in ti - n..=ti + n {
                let c = (i, j);
                let d = box_dist(c, target);
                if self.beyond.is_beyond(c) && d < reach && !self.by_chunk.contains_key(&c) && !self.beyond.asked.contains(&c) && view.sees_chunk(c, UNMADE_Y, ASK_MARGIN) {
                    want.push((d, c));
                }
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, c) in want {
            if now {
                self.take_beyond(c, era_art::beyond::trees(&map, c));
            } else {
                self.beyond.ask(c, map.clone());
            }
        }
    }

    fn drop_fixed(&mut self, c: ChunkId) {
        if let Some(f) = self.fixed.remove(&c) {
            for mut s in f.stands {
                if let Some(root) = self.root.as_mut() {
                    root.remove_child(&s.node);
                }
                s.node.queue_free();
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
        self.heights.clear();
        self.beyond.gen_id = self.beyond.gen_id.wrapping_add(1);
        self.beyond.asked.clear();
        self.beyond.map = None;
    }

    /// Is a chunk this far from the target near enough to be sent each
    /// frame (some of its trees in full detail)?
    fn is_near(d: f32, cam_dist: f32) -> bool {
        d < tree_detail(cam_dist) + 2.0
    }

    /// Show the fixed trees of the chunks within reach but not near and
    /// in view, making those not made yet (a few a frame, or all `now`);
    /// hide the rest, and let go of those well out of view. `meshes` gives
    /// each model's mesh, `mat` the trees' material; `eye` is where the
    /// camera is and how many pixels tall a unit is a unit from it.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, target: [f32; 2], cam_dist: f32, (eye, px): ([f32; 3], f32), view: &View, meshes: &HashMap<era_art::Model, Gd<godot::classes::MultiMesh>>, mat: &Gd<Material>, now: bool) {
        let reach = TREE_REACH + 0.5 * cam_dist;
        self.reach_beyond(target, reach, view, now);
        let unseen: Vec<ChunkId> = self.fixed.keys().copied().filter(|&c| !view.sees_chunk(c, self.heights_of(c), KEEP_MARGIN)).collect();
        for c in unseen {
            self.drop_fixed(c);
        }
        let fade = tree_fade(cam_dist);
        let speck_at = SPECK.0 * px / SPECK.1;
        let mut want: Vec<(f32, ChunkId)> = Vec::new();
        for &c in self.by_chunk.keys() {
            let d = box_dist(c, target);
            let show = d < reach && !Self::is_near(d, cam_dist) && view.sees_chunk(c, self.heights_of(c), SHOW_MARGIN);
            if let Some(f) = self.fixed.get_mut(&c) {
                let off = box_dist(c, [eye[0], eye[2]]).hypot(eye[1] - self.heights.get(&c).map_or(0.0, |h| h.1[1]));
                let specks = off > speck_at * if f.specks { 1.0 - SPECK_SLACK } else { 1.0 };
                let swap = show && specks != f.specks;
                for s in f.stands.iter_mut() {
                    let n = if show { still_there(&s.turns, d, fade) } else { 0 };
                    let see = if s.tree.is_some() { n > 0 } else { show };
                    if s.node.is_visible() != see {
                        s.node.set_visible(see);
                    }
                    let Some(k) = s.tree else { continue };
                    if see && n != s.shown {
                        s.mm.set_visible_instance_count(n as i32);
                        s.shown = n;
                    }
                    if swap && let Some(mesh) = meshes.get(&if specks { era_art::Model::TreeSpeck(k) } else { era_art::Model::TreeFar(k) }).and_then(|m| m.get_mesh()) {
                        s.mm.set_mesh(&mesh);
                    }
                }
                if swap {
                    f.specks = specks;
                }
            } else if show {
                want.push((d, c));
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = if now { want.len() } else { TREES_A_FRAME };
        for (_, c) in want.into_iter().take(n) {
            let (key, v) = &self.by_chunk[&c];
            let mut by_model: HashMap<era_art::Model, Vec<(f32, &era_art::Instance)>> = HashMap::new();
            for t in v.iter() {
                let m = match t.model {
                    era_art::Model::Tree(k) => era_art::Model::TreeFar(k),
                    m => m,
                };
                by_model.entry(m).or_default().push((turn_of(t), t));
            }
            let mut stands = Vec::new();
            for (model, mut list) in by_model {
                let tree = if let era_art::Model::TreeFar(k) = model { Some(k) } else { None };
                if tree.is_some() {
                    list.sort_by(|a, b| b.0.total_cmp(&a.0));
                }
                let mut buf: Vec<f32> = Vec::with_capacity(list.len() * 20);
                for (turn, t) in &list {
                    let mut f = crate::instance_floats(t);
                    if tree.is_some() {
                        // Its turn, for the shader (`tree_fade`).
                        f[16] = *turn;
                    }
                    buf.extend_from_slice(&f);
                }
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
                stands.push(Stand { node, mm, tree, turns: list.iter().map(|l| l.0).collect(), shown: list.len() });
            }
            self.fixed.insert(c, Fixed { key: *key, specks: false, stands });
        }
    }

    /// The trees of the chunks near the camera's target, to draw this
    /// frame: in full detail close to it, the farther ones as their far-off
    /// models.
    pub fn near<'a>(&'a self, target: [f32; 2], cam_dist: f32, view: &'a View) -> impl Iterator<Item = era_art::Instance> + 'a {
        let detail = tree_detail(cam_dist);
        self.by_chunk
            .iter()
            .filter(move |(c, _)| Self::is_near(box_dist(**c, target), cam_dist) && view.sees_chunk(**c, self.heights_of(**c), SHOW_MARGIN))
            .flat_map(|(_, (_, v))| v.iter())
            .map(move |&t| match t.model {
                era_art::Model::Tree(k) if (t.pos[0] - target[0]).hypot(t.pos[2] - target[1]) > detail => era_art::Instance { model: era_art::Model::TreeFar(k), ..t },
                _ => t,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_is_seen_when_its_box_is_in_the_view_or_near_it() {
        // Looking along -z from the origin, 90 degrees across each way, its
        // planes' normals pointing out of the view as Godot gives them.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let view = View { planes: vec![([s, 0.0, s], 0.0), ([-s, 0.0, s], 0.0), ([0.0, s, s], 0.0), ([0.0, -s, s], 0.0), ([0.0, 0.0, 1.0], -0.1)] };
        // Ahead of it, beside it, behind it.
        assert!(view.sees([-1.0, -1.0, -11.0], [1.0, 1.0, -9.0], 0.0));
        assert!(!view.sees([30.0, -1.0, -11.0], [32.0, 1.0, -9.0], 0.0));
        assert!(!view.sees([-1.0, -1.0, 9.0], [1.0, 1.0, 11.0], 0.0));
        // Just off to the side: seen only with a margin.
        assert!(!view.sees([12.0, -1.0, -10.0], [14.0, 1.0, -9.0], 0.0));
        assert!(view.sees([12.0, -1.0, -10.0], [14.0, 1.0, -9.0], 4.0));
        // A big box round the camera is seen.
        assert!(view.sees([-50.0, -50.0, -50.0], [50.0, 50.0, 50.0], 0.0));
        // No planes: all seen.
        assert!(View::default().sees([1e6, 0.0, 1e6], [1e6 + 1.0, 1.0, 1e6 + 1.0], 0.0));
        // Chunk (0, -1) lies ahead (z from -64 to 0); (0, 1) behind.
        assert!(view.sees_chunk((0, -1), [0.0, 1.0], 0.0));
        assert!(!view.sees_chunk((0, 1), [0.0, 1.0], 0.0));
    }

    #[test]
    fn the_woods_thin_evenly_to_none_at_the_end_of_their_reach() {
        let mut turns: Vec<f32> = (0..20_000)
            .map(|k| turn_of(&era_art::Instance::new(era_art::Model::TreeFar(0), [(k % 200) as f32 * 0.37, 0.0, (k / 200) as f32 * 0.41], 0.0)))
            .collect();
        assert!(turns.iter().all(|&t| t > 0.0 && t <= 1.0));
        turns.sort_by(|a, b| b.total_cmp(a));
        let fade = tree_fade(100.0);
        let left = |share: f32| still_there(&turns, fade.0 + (fade.1 - fade.0) * share, fade) as f32 / turns.len() as f32;
        assert_eq!(still_there(&turns, 0.0, fade), turns.len());
        assert_eq!(left(1.0), 0.0);
        for share in [0.25, 0.5, 0.75] {
            assert!((left(share) - (1.0 - share)).abs() < 0.03, "{} left at {share}", left(share));
        }
    }

    #[test]
    fn a_chunks_trees_reach_from_the_lowest_foot_to_the_highest_top() {
        let t = |y: f32| era_art::Instance { pos: [0.0, y, 0.0], scale: [1.0, 1.2, 1.0], ..era_art::Instance::new(era_art::Model::TreeFar(0), [0.0, 0.0, 0.0], 0.0) };
        assert_eq!(tree_heights(&[t(1.0), t(3.0)]), [0.5, 5.4]);
        assert_eq!(tree_heights(&[]), [0.0, 0.0]);
    }
}
