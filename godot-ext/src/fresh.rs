//! What drawing and the panels ask of the whole town, worked out once for
//! as long as it stays as it is (`EraCity::town_ver`). A tick's is worked
//! out on the tick's own thread, before it lands; an edit's at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use era_art::chunks::{Baking, ChunkId};
use era_art::freetown::{self, LotBlock};
use era_art::freeworld::{TreeChunk, TreesKept};
use era_world::game::Game;
use era_world::inspect::BuildingNeed;

use crate::lots::Layer;
use crate::ready::ReadyMesh;

pub struct Fresh {
    pub ver: u64,
    /// The town's key (`freetown::key`), bare lots left out.
    pub key: u64,
    /// A count of what the woods give way to.
    pub cleared: usize,
    /// The buildings missing something, and how many burn.
    pub needs: Vec<BuildingNeed>,
    pub fires: usize,
    /// The service buildings, to draw.
    pub services: Arc<Layer>,
    pub baking: Arc<Baking>,
    /// The minimap (a tick's only: an edit seldom changes it).
    pub minimap: Option<Vec<u8>>,
    /// The woods' trees, if what they give way to changed (a tick's only).
    pub trees: Option<Vec<TreeChunk>>,
    /// Until they're taken to be drawn.
    pub lots: Option<FreshLots>,
}

/// The lots' blocks, as drawn with bare lots (`all`) or without over this
/// `ground`, and those already made.
pub struct FreshLots {
    pub all: bool,
    pub ground: u64,
    pub blocks: Vec<LotBlock>,
    pub made: HashMap<Option<ChunkId>, (u64, ReadyMesh)>,
}

/// The woods' trees, as the town clears them.
pub fn trees(kept: &Mutex<TreesKept>, g: &Game) -> Vec<TreeChunk> {
    kept.lock().unwrap_or_else(|e| e.into_inner()).update(g)
}

impl FreshLots {
    pub fn new(g: &Game, all: bool, ground: u64) -> FreshLots {
        FreshLots { all, ground, blocks: freetown::lot_blocks(g, all, ground), made: HashMap::new() }
    }
}

impl Fresh {
    pub fn new(g: &Game, ver: u64, all: bool, ground: u64) -> Fresh {
        Fresh {
            ver,
            key: freetown::key(g, false),
            cleared: g.plots.iter().filter(|p| p.cleared()).count() + 1000 * g.services.len(),
            needs: g.building_needs(),
            fires: g.plots.iter().filter(|p| p.building.is_some_and(|b| b.fire > 0)).count(),
            services: Arc::new(Layer::new(&freetown::services(g))),
            baking: Arc::new(Baking::new(g)),
            minimap: None,
            trees: None,
            lots: Some(FreshLots::new(g, all, ground)),
        }
    }

    /// For the town a tick leaves: with the lots' blocks that aren't as
    /// `shown` made too.
    pub fn ahead(g: &Game, all: bool, ground: u64, shown: &HashMap<Option<ChunkId>, u64>) -> Fresh {
        let mut f = Fresh::new(g, 0, all, ground);
        if let Some(l) = f.lots.as_mut() {
            let due: Vec<&LotBlock> = l.blocks.iter().filter(|b| shown.get(&b.at) != Some(&b.key)).collect();
            l.made = era_world::par::map(due.len(), 1, |i| (due[i].at, (due[i].key, ReadyMesh::of(&due[i].mesh(g, all))))).into_iter().collect();
        }
        f.minimap = Some(crate::minimap_pixels(g));
        f
    }
}
