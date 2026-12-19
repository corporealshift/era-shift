//! Era Shift's free world (stage 3): continuous ground and water, and later
//! spline networks and polygon plots. Nothing here is a tile.

pub mod calendar;
pub mod era;
pub mod earth;
pub mod expand;
pub mod game;
pub mod geom;
pub mod ground;
pub mod growth;
pub mod hazards;
pub mod inspect;
pub mod kerb;
pub mod mapgen;
pub mod regiongen;
pub mod near;
pub mod net;
pub mod parks;
pub mod par;
pub mod plots;
pub mod power;
pub mod prof;
pub mod air;
pub mod annex;
pub mod farms;
pub mod finance;
pub mod records;
pub mod redraw;
pub mod events;
pub mod land;
pub mod loops;
pub mod civic;
pub mod county;
pub mod looks;
pub mod lots;
pub mod needs;
pub mod modern;
pub mod malls;
pub mod wear;
pub mod rail;
pub mod track;
pub mod utilities;
pub mod route;
pub mod save;
pub mod preview;
pub mod saves;
pub mod undo;
pub mod widen;
pub mod services;
pub mod sim;
pub mod sizes;
pub mod water;

use geom::P;


/// Distinct valley/region geography archetypes produced by map generation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ValleyKind {
    #[default]
    Coastal,
    Estuary,
    RiverBend,
    LakeDistrict,
    Highland,
    Peninsula,
    Island,
    Archipelago,
    Fjord,
    Delta,
    Prairie,
    MountainBasin,
}

impl ValleyKind {
    pub const ALL: [ValleyKind; 12] = [
        ValleyKind::Coastal,
        ValleyKind::Estuary,
        ValleyKind::RiverBend,
        ValleyKind::LakeDistrict,
        ValleyKind::Highland,
        ValleyKind::Peninsula,
        ValleyKind::Island,
        ValleyKind::Archipelago,
        ValleyKind::Fjord,
        ValleyKind::Delta,
        ValleyKind::Prairie,
        ValleyKind::MountainBasin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ValleyKind::Coastal => "Coastal bay",
            ValleyKind::Estuary => "River estuary",
            ValleyKind::RiverBend => "Inland river valley",
            ValleyKind::LakeDistrict => "Lake country",
            ValleyKind::Highland => "Highland gorge",
            ValleyKind::Peninsula => "Peninsula & sound",
            ValleyKind::Island => "Island & mainland",
            ValleyKind::Archipelago => "Archipelago",
            ValleyKind::Fjord => "Fjord",
            ValleyKind::Delta => "River delta",
            ValleyKind::Prairie => "Flatlands & prairie",
            ValleyKind::MountainBasin => "Mountain basin",
        }
    }
}

fn default_true() -> bool {
    true
}

/// What kind of valley a seed produced (for the welcome message).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapSummary {
    pub coast_north: bool,
    pub river: bool,
    pub lakes: u8,
    #[serde(default)]
    pub kind: ValleyKind,
    #[serde(default = "default_true")]
    pub has_sea: bool,
}

/// The land a game is played on.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Map {
    pub seed: u64,
    pub ground: ground::Ground,
    pub water: water::Water,
    /// Where the railway and the road in from the edge run (laid as
    /// networks from milestone B).
    pub rail: Vec<P>,
    pub road: Vec<P>,
    pub summary: MapSummary,
    /// The valley the town starts in: its corner and its extent.
    pub valley: (P, P),
    /// A region's land beyond its edges, drawn out to the horizon.
    pub beyond: Option<mapgen::Beyond>,
}

impl Map {
    /// The classic map for `seed`: the start square on its own, 128
    /// units a side (tests; the game plays on `region`).
    pub fn new(seed: u64) -> Map {
        mapgen::generate(seed)
    }

    /// The region for `seed`, 512 units a side (`mapgen::region`).
    pub fn region(seed: u64) -> Map {
        mapgen::region(seed)
    }

    /// The region for `seed` with player-chosen generation options (kind, terrain, water, woods).
    pub fn region_with(seed: u64, opts: mapgen::MapGenOptions) -> Map {
        mapgen::region_with(seed, opts)
    }

    /// Flat dry land `size` units across, with no water, railway or road
    /// in (tests, at any size).
    pub fn flat(seed: u64, size: P) -> Map {
        let mut ground = ground::Ground::flat(size);
        ground.height.v.iter_mut().for_each(|h| *h = water::SHORE);
        let valley = ([size[0] / 4.0, size[1] / 4.0], [size[0] / 2.0, size[1] / 2.0]);
        Map { seed, ground, water: Default::default(), rail: Vec::new(), road: Vec::new(), summary: MapSummary { coast_north: false, river: false, lakes: 0, kind: ValleyKind::default(), has_sea: false }, valley, beyond: None }
    }

    /// The map's extent, in world units (an old tile was one unit).
    pub fn size(&self) -> P {
        self.ground.size
    }

    /// The valley the town starts in: its corner and its extent.
    pub fn valley(&self) -> (P, P) {
        self.valley
    }

    /// The square the town starts in, which it owns from the start: the
    /// valley with half its width round it (the classic map's square, set
    /// in a region), on the map.
    pub fn start_square(&self) -> (P, P) {
        let (o, e) = self.valley();
        let s = self.size();
        let lo = [(o[0] - e[0] / 2.0).max(0.0), (o[1] - e[1] / 2.0).max(0.0)];
        let hi = [(o[0] + 1.5 * e[0]).min(s[0]), (o[1] + 1.5 * e[1]).min(s[1])];
        (lo, hi)
    }

    /// Is p in the valley the town started in?
    pub fn in_valley(&self, p: P) -> bool {
        let (o, e) = self.valley();
        (o[0]..o[0] + e[0]).contains(&p[0]) && (o[1]..o[1] + e[1]).contains(&p[1])
    }

    /// Is p on the map?
    pub fn on_map(&self, p: P) -> bool {
        let s = self.size();
        p[0] >= 0.0 && p[1] >= 0.0 && p[0] <= s[0] && p[1] <= s[1]
    }

    pub fn height(&self, p: P) -> f32 {
        self.ground.height(p)
    }

    pub fn wet(&self, p: P) -> bool {
        water::wet(&self.ground, p)
    }
}
