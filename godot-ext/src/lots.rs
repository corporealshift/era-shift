//! What's drawn of a town from one change to the next, made again only
//! where it changed: the roads and the lots' ground in blocks, the street furniture and
//! the map of night light (on a thread of their own), and the things that
//! don't move, kept as the MultiMeshes take them.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Instant;

use era_art::chunks::{ChunkId, LAND_SIZE, land_of};
use era_art::freetown::LotBlock;
use era_art::mesh::Mesh as ArtMesh;
use era_art::ways::WayBlock;
use era_art::{Instance, Model};
use era_world::game::Game;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{Material, MeshInstance3D, Node3D};
use godot::prelude::*;

use crate::ground::View;
use crate::ready::ReadyMesh;

/// How long a frame may spend making a layer's blocks (a tick in a big city
/// changes a few dozen of the lots', the zoning tool all of them).
const BLOCKS_A_FRAME_MS: f32 = 4.0;

/// How many blocks are made together, across the cores.
const BLOCKS_AT_ONCE: usize = 12;

/// A copy of the town for the threads that draw from it: one for as long
/// as it stays as it is (`EraCity::town_ver`).
#[derive(Default)]
pub struct Snapshot(Option<(u64, Arc<Game>)>);

impl Snapshot {
    pub fn get(&mut self, ver: u64, game: &Game) -> Arc<Game> {
        match &self.0 {
            Some((v, g)) if *v == ver => Arc::clone(g),
            _ => {
                let g = Arc::new(game.clone());
                self.0 = Some((ver, Arc::clone(&g)));
                g
            }
        }
    }

    /// Let go of a copy of the town as it no longer is.
    pub fn drop_old(&mut self, ver: u64) {
        if self.0.as_ref().is_some_and(|s| s.0 != ver) {
            self.0 = None;
        }
    }
}

/// A block of the map drawn as one mesh.
pub trait Block: Sync {
    /// Where it is (None: along the edges, or all over).
    fn at(&self) -> Option<ChunkId>;
    /// Changes when what's drawn of it does.
    fn key(&self) -> u64;
    /// Whether it casts shadows worth working out.
    fn casts(&self) -> bool;
}

impl Block for LotBlock {
    fn at(&self) -> Option<ChunkId> {
        self.at
    }
    fn key(&self) -> u64 {
        self.key
    }
    fn casts(&self) -> bool {
        self.casts
    }
}

impl Block for WayBlock {
    fn at(&self) -> Option<ChunkId> {
        self.at
    }
    fn key(&self) -> u64 {
        self.key
    }
    fn casts(&self) -> bool {
        self.casts
    }
}

/// A layer of the town drawn in blocks (the lots' ground, the roads), each
/// made again only as it changes.
pub struct Blocks<B> {
    root: Option<Gd<Node3D>>,
    /// Each block's mesh, and the key it was made for.
    shown: HashMap<Option<ChunkId>, (Gd<MeshInstance3D>, u64)>,
    /// The blocks to make again, nearest the camera first.
    due: VecDeque<B>,
    /// Those already made, with the key each is for.
    made: HashMap<Option<ChunkId>, (u64, ReadyMesh)>,
}

impl<B> Default for Blocks<B> {
    fn default() -> Self {
        Blocks { root: None, shown: HashMap::new(), due: VecDeque::new(), made: HashMap::new() }
    }
}

impl<B: Block> Blocks<B> {
    /// The node the blocks hang from (added to the scene once).
    pub fn make_root(&mut self, name: &str) -> Gd<Node3D> {
        let mut root = Node3D::new_alloc();
        root.set_name(name);
        self.root = Some(root.clone());
        root
    }

    fn let_go(&mut self, b: Option<ChunkId>) {
        if let Some((mut node, _)) = self.shown.remove(&b) {
            if let Some(root) = self.root.as_mut() {
                root.remove_child(&node);
            }
            node.queue_free();
        }
    }

    pub fn clear(&mut self) {
        let all: Vec<_> = self.shown.keys().copied().collect();
        all.into_iter().for_each(|b| self.let_go(b));
        self.due.clear();
        self.made.clear();
    }

    /// What key each block shown was made for.
    pub fn keys(&self) -> HashMap<Option<ChunkId>, u64> {
        self.shown.iter().map(|(b, s)| (*b, s.1)).collect()
    }

    /// These are all the blocks now, some of them `made`: find those to make
    /// again. `near`: where the camera looks.
    pub fn changed(&mut self, blocks: Vec<B>, made: HashMap<Option<ChunkId>, (u64, ReadyMesh)>, near: [f32; 2]) {
        self.made = made;
        let there: HashSet<Option<ChunkId>> = blocks.iter().map(|b| b.at()).collect();
        let gone: Vec<_> = self.shown.keys().copied().filter(|b| !there.contains(b)).collect();
        gone.into_iter().for_each(|b| self.let_go(b));
        let mut due: Vec<B> = blocks.into_iter().filter(|b| self.shown.get(&b.at()).is_none_or(|s| s.1 != b.key())).collect();
        let far = |b: &B| b.at().map_or(0.0, |c| crate::ground::square_dist(c, LAND_SIZE, near));
        due.sort_by(|a, b| far(a).total_cmp(&far(b)));
        self.due = due.into();
    }

    /// `make` the blocks due, as many as a frame has time for (all of them
    /// `now`, and for a town just started).
    pub fn update(&mut self, make: impl Fn(&B) -> ArtMesh + Sync, mat: Option<&Gd<Material>>, now: bool) {
        let now = now || self.shown.is_empty();
        let t0 = Instant::now();
        while let Some(b) = self.due.front() {
            if self.made.get(&b.at()).is_none_or(|m| m.0 != b.key()) {
                // It and those after it, across the cores.
                let n = if now { self.due.len() } else { BLOCKS_AT_ONCE.min(self.due.len()) };
                let due = &self.due;
                let made = era_world::par::map(n, 1, |i| (due[i].at(), (due[i].key(), ReadyMesh::of(&make(&due[i])))));
                self.made.extend(made);
            }
            let Some(b) = self.due.pop_front() else { return };
            let Some((key, mesh)) = self.made.remove(&b.at()) else { continue };
            let root = &mut self.root;
            let shown = self.shown.entry(b.at()).or_insert_with(|| {
                let mut node = MeshInstance3D::new_alloc();
                if let Some(m) = mat {
                    node.set_material_override(m);
                }
                if let Some(root) = root.as_mut() {
                    root.add_child(&node);
                }
                (node, 0)
            });
            shown.0.set_mesh(&mesh.give());
            shown.0.set_cast_shadows_setting(if b.casts() { ShadowCastingSetting::ON } else { ShadowCastingSetting::OFF });
            shown.1 = key;
            if !now && t0.elapsed().as_secs_f32() * 1e3 > BLOCKS_A_FRAME_MS {
                return;
            }
        }
    }
}

/// What the street furniture was made for: the town's key, the year and
/// the ways.
pub type StreetKey = (u64, u32, usize);

/// The map of night light: its texels across and down, and their bytes.
pub type Glow = (usize, usize, Vec<u8>);

struct StreetMade {
    key: StreetKey,
    half_year: u32,
    /// None: as they were.
    things: Option<(Arc<Vec<Instance>>, Arc<Layer>)>,
    glow: Option<Glow>,
}

/// Poles and wires, street lamps and furniture, and the map of night light
/// they cast with the lit buildings.
#[derive(Default)]
pub struct Street {
    things: Arc<Vec<Instance>>,
    pub layer: Arc<Layer>,
    /// What they, and the map of night light, were last made for.
    made_for: Option<(StreetKey, u32)>,
    job: Option<JoinHandle<StreetMade>>,
}

impl Street {
    /// Bring them up to date, on a thread of their own (or `now`, as for a
    /// town just started): the map of night light, if it was made again (as
    /// the lamps change, and every six months as buildings fill, empty and
    /// get power).
    pub fn update(&mut self, key: StreetKey, half_year: u32, now: bool, town: impl FnOnce() -> Arc<Game>) -> Option<Glow> {
        let now = now || self.made_for.is_none();
        let mut glow = None;
        if self.job.as_ref().is_some_and(|j| now || j.is_finished())
            && let Some(made) = self.job.take().and_then(|j| j.join().ok())
        {
            glow = self.take(made);
        }
        if self.job.is_none() && self.made_for != Some((key, half_year)) {
            let game = town();
            let was = Arc::clone(&self.things);
            let last = self.made_for;
            let make = move || {
                let mut v = era_art::freetown::poles(&game);
                v.extend(era_art::lamplight::street_lamps(&game));
                v.extend(era_art::freetown::street_props(&game));
                let same = last.is_some() && v == *was;
                let glow = (!same || last.is_none_or(|l| l.1 != half_year)).then(|| era_art::lamplight::glow(&game, &v));
                let things = (!same).then(|| {
                    let layer = Arc::new(Layer::new(&v));
                    (Arc::new(v), layer)
                });
                StreetMade { key, half_year, things, glow }
            };
            if now {
                glow = self.take(make()).or(glow);
            } else {
                self.job = std::thread::Builder::new().name("street".into()).spawn(|| era_world::par::quietly(make)).ok();
            }
        }
        glow
    }

    fn take(&mut self, made: StreetMade) -> Option<Glow> {
        if let Some((things, layer)) = made.things {
            self.things = things;
            self.layer = layer;
        }
        self.made_for = Some((made.key, made.half_year));
        made.glow
    }
}

/// Things smaller than this many pixels on screen aren't drawn.
const LEAST_PX: f32 = 2.5;

/// Things this near the view's edge are drawn too, for their shadows.
const SHOW_MARGIN: f32 = 4.0;

/// Where the camera is, what it sees, and how many pixels something a unit
/// across takes up a unit away.
pub struct Eye {
    pub at: [f32; 3],
    pub view: View,
    pub px: f32,
}

impl Eye {
    /// How far the nearest point of a box is.
    fn far(&self, lo: [f32; 3], hi: [f32; 3]) -> f32 {
        (0..3).map(|k| (lo[k] - self.at[k]).max(self.at[k] - hi[k]).max(0.0).powi(2)).sum::<f32>().sqrt()
    }
    /// How far off something reaching `reach` from its middle still shows.
    fn shows_to(&self, reach: f32) -> f32 {
        2.0 * reach * self.px / LEAST_PX
    }
}

/// A box round nothing yet.
const NOWHERE: ([f32; 3], [f32; 3]) = ([f32::MAX; 3], [f32::MIN; 3]);

/// The box `b` grown to take in lo..hi.
fn grown(b: ([f32; 3], [f32; 3]), lo: [f32; 3], hi: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    (std::array::from_fn(|k| b.0[k].min(lo[k])), std::array::from_fn(|k| b.1[k].max(hi[k])))
}

/// One model's still things in a block of the map.
struct Group {
    model: Model,
    /// How far the biggest of them reaches, and the box round them all.
    reach: f32,
    around: ([f32; 3], [f32; 3]),
    floats: Vec<f32>,
}

#[derive(Default)]
struct StillBlock {
    groups: Vec<Group>,
    /// Street trees, also in `groups` as their far-off models.
    trees: Vec<Instance>,
}

/// Things that stand still, by blocks of the map, as the MultiMeshes take
/// them.
#[derive(Default)]
pub struct Layer {
    /// No two layers made have the same.
    id: u64,
    blocks: Vec<(ChunkId, StillBlock)>,
    /// Those with headlamps lit at night.
    pub lit: Vec<Instance>,
}

/// How far a thing reaches from where it stands (`reach`: its model's, as
/// they're asked for).
fn reach_of(reach: &mut HashMap<Model, f32>, i: &Instance) -> f32 {
    let r = *reach.entry(i.model).or_insert_with(|| era_art::freetown::model_reach(i.model));
    r * i.scale[0].max(i.scale[1]).max(i.scale[2])
}

impl Layer {
    pub fn new(things: &[Instance]) -> Layer {
        static IDS: AtomicU64 = AtomicU64::new(1);
        let mut out = Layer { id: IDS.fetch_add(1, Ordering::Relaxed), ..Default::default() };
        let mut reach = HashMap::new();
        let mut at: HashMap<ChunkId, usize> = HashMap::new();
        let mut group: HashMap<(usize, Model), usize> = HashMap::new();
        for i in things {
            if has_headlamps(i.model) {
                out.lit.push(*i);
            }
            let id = land_of(i.pos[0], i.pos[2]);
            let b = *at.entry(id).or_insert_with(|| {
                out.blocks.push((id, StillBlock::default()));
                out.blocks.len() - 1
            });
            let block = &mut out.blocks[b].1;
            let model = match i.model {
                Model::Tree(k) => {
                    block.trees.push(*i);
                    Model::TreeFar(k)
                }
                m => m,
            };
            let r = reach_of(&mut reach, i);
            let g = *group.entry((b, model)).or_insert_with(|| {
                block.groups.push(Group { model, reach: 0.0, around: NOWHERE, floats: Vec::new() });
                block.groups.len() - 1
            });
            let g = &mut block.groups[g];
            g.reach = g.reach.max(r);
            g.around = grown(g.around, i.pos.map(|v| v - r), i.pos.map(|v| v + r));
            g.floats.extend_from_slice(&crate::instance_floats(i));
        }
        out
    }
}

/// What a model's MultiMesh is to hold: every instance, and the box round
/// them.
pub struct Holds {
    pub floats: Vec<f32>,
    pub around: ([f32; 3], [f32; 3]),
}

/// One of a layer's groups: the layer's id, the block and the group.
type Shown = (u64, usize, usize);

/// What's drawn in the MultiMeshes: the layers of things that stand still,
/// those on screen, in buffers made again only as they or what's on screen
/// change; and the things that move.
#[derive(Default)]
pub struct Still {
    /// The services, the settled shops' signs, and the street furniture.
    layers: [Arc<Layer>; 3],
    signs_for: Option<(u64, usize)>,
    /// The signs' layer being made.
    signs_job: Option<JoinHandle<Layer>>,
    /// The groups to draw this frame, by model.
    show: HashMap<Model, Vec<Shown>>,
    /// What each model's MultiMesh holds: its still things, and whether
    /// there were moving ones with them.
    holds: HashMap<Model, (Vec<Shown>, bool)>,
    moving: HashMap<Model, Holds>,
    reach: HashMap<Model, f32>,
}

/// Whether a thing lights a pool of ground ahead of it at night
/// (`EraCity::light_pools`).
pub fn has_headlamps(m: Model) -> bool {
    matches!(
        m,
        Model::Car(_) | Model::Truck(_) | Model::FireEngine | Model::FireEngineModern | Model::FireEngineAerial | Model::PoliceCar(_) | Model::Streetcar | Model::Locomotive(_)
    )
}

impl Still {
    /// The layers now. `signs` are only added to while the town (`ver`)
    /// stays as it is; their layer is made on a thread of its own (or
    /// `now`).
    pub fn set(&mut self, services: &Arc<Layer>, street: &Arc<Layer>, signs: &[Instance], ver: u64, now: bool) {
        self.layers[0] = Arc::clone(services);
        if self.signs_job.as_ref().is_some_and(|j| now || j.is_finished())
            && let Some(layer) = self.signs_job.take().and_then(|j| j.join().ok())
        {
            self.layers[1] = Arc::new(layer);
        }
        if self.signs_job.is_none() && self.signs_for != Some((ver, signs.len())) {
            let now = now || self.signs_for.is_none();
            self.signs_for = Some((ver, signs.len()));
            let signs = signs.to_vec();
            if now {
                self.layers[1] = Arc::new(Layer::new(&signs));
            } else {
                self.signs_job = std::thread::Builder::new().name("signs".into()).spawn(move || Layer::new(&signs)).ok();
            }
        }
        self.layers[2] = Arc::clone(street);
    }

    /// Those with headlamps lit at night.
    pub fn lit(&self) -> impl Iterator<Item = &Instance> {
        self.layers.iter().flat_map(|l| l.lit.iter())
    }

    /// Choose what's drawn this frame: of the still things those on screen
    /// (street trees nearer the camera's target than `detail` in full, the
    /// rest as the woods' far-off ones), and of the `moving` ones likewise.
    pub fn choose(&mut self, eye: &Eye, target: [f32; 2], detail: f32, moving: impl Iterator<Item = Instance>) {
        self.show.values_mut().for_each(Vec::clear);
        self.moving.clear();
        let mut close: Vec<Instance> = Vec::new();
        for layer in &self.layers {
            for (b, (id, block)) in layer.blocks.iter().enumerate() {
                let near = !block.trees.is_empty() && crate::ground::square_dist(*id, LAND_SIZE, target) < detail;
                if near {
                    close.extend(block.trees.iter().map(|&t| match t.model {
                        Model::Tree(k) if (t.pos[0] - target[0]).hypot(t.pos[2] - target[1]) > detail => Instance { model: Model::TreeFar(k), ..t },
                        _ => t,
                    }));
                }
                for (k, g) in block.groups.iter().enumerate() {
                    if near && matches!(g.model, Model::TreeFar(_)) {
                        continue;
                    }
                    let (lo, hi) = g.around;
                    if eye.view.sees(lo, hi, SHOW_MARGIN) && eye.far(lo, hi) < eye.shows_to(g.reach) {
                        self.show.entry(g.model).or_default().push((layer.id, b, k));
                    }
                }
            }
        }
        for i in moving.chain(close) {
            let r = reach_of(&mut self.reach, &i);
            let (lo, hi) = (i.pos.map(|v| v - r), i.pos.map(|v| v + r));
            if !eye.view.sees(lo, hi, SHOW_MARGIN) || eye.far(lo, hi) > eye.shows_to(r) {
                continue;
            }
            let h = self.moving.entry(i.model).or_insert_with(|| Holds { floats: Vec::new(), around: NOWHERE });
            h.floats.extend_from_slice(&crate::instance_floats(&i));
            h.around = grown(h.around, lo, hi);
        }
    }

    /// The models with anything to draw this frame.
    pub fn models(&self) -> impl Iterator<Item = Model> + '_ {
        self.show.iter().filter(|(_, v)| !v.is_empty()).map(|(m, _)| *m).chain(self.moving.keys().copied())
    }

    /// What model m's MultiMesh should hold this frame (None: as it
    /// already does).
    pub fn holds(&mut self, m: Model) -> Option<Holds> {
        let moving = self.moving.remove(&m);
        let show = self.show.get(&m).map_or(&[][..], |v| v);
        let fresh = !self.holds.contains_key(&m);
        let was = self.holds.entry(m).or_default();
        if !fresh && moving.is_none() && !was.1 && was.0 == show {
            return None;
        }
        was.0.clear();
        was.0.extend_from_slice(show);
        was.1 = moving.is_some();
        let mut h = moving.unwrap_or(Holds { floats: Vec::new(), around: NOWHERE });
        for &(id, b, k) in show {
            let Some(layer) = self.layers.iter().find(|l| l.id == id) else { continue };
            let g = &layer.blocks[b].1.groups[k];
            h.floats.extend_from_slice(&g.floats);
            h.around = grown(h.around, g.around.0, g.around.1);
        }
        Some(h)
    }
}
