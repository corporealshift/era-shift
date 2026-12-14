//! Era Shift's free world (stage 3): continuous ground and water, and later
//! spline networks and polygon plots. Nothing here is a tile.

pub mod calendar;
pub mod era;
pub mod earth;
pub mod game;
pub mod geom;
pub mod ground;
pub mod hazards;
pub mod inspect;
pub mod kerb;
pub mod mapgen;
pub mod near;
pub mod net;
pub mod plots;
pub mod power;
pub mod prof;
pub mod air;
pub mod farms;
pub mod finance;
pub mod records;
pub mod events;
pub mod land;
pub mod loops;
pub mod civic;
pub mod county;
pub mod looks;
pub mod modern;
pub mod malls;
pub mod wear;
pub mod rail;
pub mod utilities;
pub mod route;
pub mod save;
pub mod preview;
pub mod saves;
pub mod undo;
pub mod widen;
pub mod services;
pub mod sim;
pub mod water;

use geom::P;

/// The map's extent, in world units (an old tile was one unit).
pub const SIZE: P = [128.0, 128.0];
/// The valley in the middle of the map where a town starts, and its size.
pub const OX: f32 = 32.0;
pub const OY: f32 = 32.0;
pub const VW: f32 = 64.0;
pub const VH: f32 = 64.0;

/// Distinct valley geography archetypes produced by map generation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ValleyKind {
    #[default]
    Coastal,
    Estuary,
    RiverBend,
    LakeDistrict,
    Highland,
    Peninsula,
}

impl ValleyKind {
    pub const ALL: [ValleyKind; 6] = [
        ValleyKind::Coastal,
        ValleyKind::Estuary,
        ValleyKind::RiverBend,
        ValleyKind::LakeDistrict,
        ValleyKind::Highland,
        ValleyKind::Peninsula,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ValleyKind::Coastal => "Coastal bay",
            ValleyKind::Estuary => "River estuary",
            ValleyKind::RiverBend => "Inland river valley",
            ValleyKind::LakeDistrict => "Lake country",
            ValleyKind::Highland => "Highland gorge",
            ValleyKind::Peninsula => "Peninsula & sound",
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
}

impl Map {
    pub fn new(seed: u64) -> Map {
        mapgen::generate(seed)
    }

    pub fn height(&self, p: P) -> f32 {
        self.ground.height(p)
    }

    pub fn wet(&self, p: P) -> bool {
        water::wet(&self.ground, p)
    }
}
