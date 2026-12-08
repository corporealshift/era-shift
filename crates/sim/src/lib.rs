//! Era Shift simulation core (crate `era-sim`).
//! No rendering here: everything is headless and
//! unit-testable. One `step()` is the front end's unit of play; a calendar
//! month takes `STEPS_PER_MONTH` steps, and `tick()` advances a whole month.

pub mod mapgen;
pub mod services;
pub mod traffic;

pub use services::SKind;
pub mod events;
pub mod floods;
pub mod water;
pub mod farms;
pub mod density;
pub mod modern;
pub mod finance;
pub mod land;
pub mod malls;
pub mod wear;
pub mod footprint;
pub mod reports;
pub mod sewers;
pub mod merge;
pub mod saves;
pub mod undo;
pub mod roads;
pub mod lots;
use traffic::*;

/// Set by `World::redirect_saves`.
static SAVE_DIR: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

pub const W: usize = 128;
/// Taking up a tile of streetcar track.
pub const TRAM_LIFT_COST: f64 = 10.0;
pub const H: usize = 128;
pub const N: usize = W * H;
/// The valley a town starts in: the middle 64x64 of the map. The demo
/// town, the starting land and the map generator are laid out in valley
/// coordinates (see `at`); the rest is country to buy into.
pub const VW: usize = 64;
pub const VH: usize = 64;
pub const OX: usize = (W - VW) / 2;
pub const OY: usize = (H - VH) / 2;

pub const START_YEAR: i32 = 1885;
pub const WARN_YEAR: i32 = 1911;
/// The stock market crash (October 1929) starts the Depression.
pub const CRASH_YEAR: f32 = 1929.75;
/// Expressways: the federal highway act.
pub const FREEWAY_YEAR: i32 = 1956;
/// Building an expressway, a tile, on top of its viaduct.
pub const FREEWAY_COST: f64 = 250.0;
/// Keeping one up, a tile a month.
pub const FREEWAY_UPKEEP: f64 = 4.0;
/// Residents federal relief can employ, and for how long (months).
pub const RELIEF_JOBS: u16 = 150;
pub const RELIEF_MONTHS: u32 = 36;
/// Federal money paid to the town each month while relief runs.
pub const RELIEF_GRANT: f64 = 150.0;
/// Property tax: the normal rate and the range the council can set (%).
pub const BASE_TAX_PCT: f32 = 10.0;
pub const MIN_TAX_PCT: f32 = 5.0;
/// Desirability at which a town draws newcomers at its era's full rate.
pub const APPEAL_NORM: f32 = 0.55;
pub const MAX_TAX_PCT: f32 = 16.0;
/// Desirability lost per tax point above normal (gained below).
pub const TAX_DESIRABILITY: f32 = 0.03;
/// Cost of a road bridge, per water tile.
pub const BRIDGE_COST: f64 = 350.0;
pub const SHIFT_YEAR: i32 = 1915;
/// The postwar boom and the modern city: new eras after the Depression.
pub const POSTWAR_YEAR: i32 = 1945;
pub const MODERN_YEAR: i32 = 1970;
/// Malls and office parks; then online shopping and the return to town.
pub const EDGE_YEAR: i32 = 1985;
pub const RETURN_YEAR: i32 = 2000;
/// The game runs to the end of this year.
pub const END_YEAR: i32 = 2019;
/// Maximum one-way commute, minutes.
pub const COMMUTE_BUDGET: f32 = 40.0;
/// Extra minutes for a car commuter whose job has no parking nearby (era 2).
pub const PARKING_PENALTY: f32 = 8.0;
/// Minutes a car loses at a level crossing once trains and cars share it.
pub const CROSSING_DELAY: f32 = 1.5;
pub const START_MONEY: f64 = 15_000.0;
/// Steps in a calendar month. Settlers arrive and homes go up every step,
/// so the town grows at the pace of play while the seasons turn slowly;
/// the books, upkeep, wear, fires and the calendar's events are monthly.
pub const STEPS_PER_MONTH: u32 = 3;
pub const INSOLVENT_AT: f64 = -5_000.0;
/// Zoning a lot for homes, mills or shops.
pub const ZONE_COST: f64 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Zone {
    Res,
    Ind,
    Com,
    /// Farmland: settled by farm families, feeds the town.
    Farm,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum BKind {
    Rowhouse,
    Tenement,
    Detached,
    /// Motor-age apartment block: the dense housing that replaces tenements.
    Apartment,
    Mill,
    Factory,
    Shop,
    Store,
    /// A farm: farmstead or fields (see `farms::crop_of`).
    Farm,
    /// A small house on a big lot: how a young town lives (see `density`).
    Cottage,
    /// Terraced townhouses: what old rowhouse streets renew into.
    Townhouse,
    /// Postwar garden apartments: walk-up blocks set in lawns and parking.
    Garden,
    /// A modern apartment tower, on the dearest land.
    Tower,
    /// A modern office building: dense jobs on commercial land.
    Office,
}

impl BKind {
    pub fn zone(self) -> Zone {
        match self {
            BKind::Rowhouse | BKind::Tenement | BKind::Detached | BKind::Apartment | BKind::Cottage => Zone::Res,
            BKind::Townhouse | BKind::Garden | BKind::Tower => Zone::Res,
            BKind::Mill | BKind::Factory => Zone::Ind,
            BKind::Shop | BKind::Store | BKind::Office => Zone::Com,
            BKind::Farm => Zone::Farm,
        }
    }
    pub fn capacity(self) -> u16 {
        match self {
            BKind::Rowhouse => 16,
            BKind::Tenement => 32,
            BKind::Detached => 6,
            BKind::Apartment => 28,
            BKind::Mill => 40,
            BKind::Factory => 50,
            BKind::Shop => 10,
            BKind::Store => 16,
            BKind::Farm => 8,
            BKind::Cottage => 6,
            BKind::Townhouse => 20,
            BKind::Garden => 44,
            BKind::Tower => 160,
            BKind::Office => 120,
        }
    }
    /// The era whose style this building is built in.
    pub fn era(self) -> Era {
        match self {
            BKind::Rowhouse | BKind::Tenement | BKind::Mill | BKind::Shop | BKind::Farm | BKind::Cottage => Era::Rail,
            BKind::Detached | BKind::Apartment | BKind::Factory | BKind::Store | BKind::Townhouse => Era::Motor,
            BKind::Garden => Era::Postwar,
            BKind::Tower | BKind::Office => Era::Modern,
        }
    }
    /// What this building becomes when its lot is redeveloped in the next era.
    pub fn successor(self) -> Option<BKind> {
        match self {
            BKind::Rowhouse => Some(BKind::Townhouse),
            BKind::Cottage => Some(BKind::Detached),
            BKind::Tenement => Some(BKind::Apartment),
            BKind::Mill => Some(BKind::Factory),
            BKind::Shop => Some(BKind::Store),
            _ => None,
        }
    }
    /// Rail-era building that suffers once people own cars and want parking.
    pub fn car_obsolete(self) -> bool {
        matches!(self, BKind::Rowhouse | BKind::Tenement | BKind::Shop)
    }
    pub fn name(self) -> &'static str {
        match self {
            BKind::Rowhouse => "Rowhouse",
            BKind::Tenement => "Tenement",
            BKind::Detached => "Detached house",
            BKind::Apartment => "Apartment block",
            BKind::Mill => "Mill",
            BKind::Factory => "Factory",
            BKind::Shop => "Shop",
            BKind::Store => "Store",
            BKind::Farm => "Farm",
            BKind::Cottage => "Cottage",
            BKind::Townhouse => "Townhouse",
            BKind::Garden => "Garden apartments",
            BKind::Tower => "Apartment tower",
            BKind::Office => "Office building",
        }
    }
    /// A shop or store: its jobs come from shoppers. Offices aren't.
    pub fn is_shop(self) -> bool {
        matches!(self, BKind::Shop | BKind::Store)
    }
}

/// Architectural era. Each building keeps the era it was built in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Era {
    Rail,
    Motor,
    Postwar,
    Modern,
    Edge,
    Return,
}

impl Era {
    pub fn name(self) -> &'static str {
        match self {
            Era::Rail => "rail era",
            Era::Motor => "motor age",
            Era::Postwar => "postwar boom",
            Era::Modern => "modern city",
            Era::Edge => "edge city",
            Era::Return => "return to town",
        }
    }
}

/// Highest building level.
pub const MAX_LEVEL: u8 = 3;
/// Months of meeting the requirements needed to reach level 2 and level 3.
pub const LEVEL_MONTHS: [u32; 2] = [8, 14];

/// Capacity of a building of this kind at this level.
pub fn level_capacity(kind: BKind, level: u8) -> u16 {
    let m = [1.0, 1.3, 1.6][(level.clamp(1, MAX_LEVEL) - 1) as usize];
    (kind.capacity() as f32 * m).round() as u16
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Building {
    pub kind: BKind,
    /// 1..=MAX_LEVEL. Levels rise within an era; see `World::levels`.
    pub level: u8,
    /// Consecutive months the next level's requirements were met.
    pub streak: u32,
    pub cap: u16,
    /// Residents (housing) or filled jobs (workplaces).
    pub occ: u16,
    pub condition: f32,
    pub age_months: u32,
    pub abandoned: bool,
    /// Months this building has been on fire (0 = not burning).
    #[serde(default)]
    pub fire: u8,
    /// Burned out: a roofless shell, cleared after a while or by bulldozing.
    #[serde(default)]
    pub ruin: bool,
    /// The fire station whose crew answered the last fire here, and the
    /// months it took them to arrive (see `World::dispatch`).
    #[serde(default)]
    pub crew: Option<(u32, u8)>,
    /// The decade style it was built in (see `World::style_now`): 0 for
    /// the kind's own era, 2.. for the later looks of the motor-age kinds.
    #[serde(default)]
    pub style: u8,
    /// A streetcar-suburb house: see `density::suburb_site`.
    #[serde(default)]
    pub suburb: bool,
    /// Merged across two lots (see `merge`): 1 the lot to the east, 2 the
    /// lot to the south; 0 a one-lot building.
    #[serde(default)]
    pub wide: u8,
}

impl Building {
    pub fn new(kind: BKind) -> Self {
        Building { kind, level: 1, streak: 0, cap: kind.capacity(), occ: 0, condition: 1.0, age_months: 0, abandoned: false, fire: 0, ruin: false, crew: None, style: 0, suburb: false, wide: 0 }
    }
    /// Capacity at its level (a suburb house is roomier than a cottage).
    pub fn level_cap(&self) -> u16 {
        let c = level_capacity(self.kind, self.level);
        if merge::big(self.kind) {
            // As much a lot as a one-lot tower held, on each of its lots.
            c * self.lots()
        } else if self.wide > 0 && merge::wealthy(self.kind) {
            (c as f32 * merge::VILLA_CAP).round() as u16
        } else if self.suburb {
            (c as f32 * density::SUBURB_CAP as f32 / self.kind.capacity() as f32).round() as u16
        } else if self.wide > 0 {
            (c as f32 * 2.0 * merge::MERGE_BONUS).round() as u16
        } else {
            c
        }
    }
    pub fn occupancy(&self) -> f32 {
        if self.abandoned || self.cap == 0 { 0.0 } else { self.occ as f32 / self.cap as f32 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Empty,
    Road,
    Rail,
    /// Road over rail (level crossing).
    Crossing,
    Depot,
    Lot(Zone),
    Parking,
    /// Land taken by a road widening.
    Verge,
    Service(SKind),
    Water,
    /// Covered by the multi-tile building anchored at this tile (see
    /// `footprint`).
    Annex(u16),
}

impl Kind {
    pub fn is_road(self) -> bool {
        matches!(self, Kind::Road | Kind::Crossing | Kind::Depot)
    }
    pub fn is_rail(self) -> bool {
        matches!(self, Kind::Rail | Kind::Crossing | Kind::Depot)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tile {
    pub kind: Kind,
    pub wide: bool,
    pub streetcar: bool,
    /// A road carried over water; bulldozing it leaves water again.
    #[serde(default)]
    pub bridge: bool,
    /// Height of a raised road deck (viaduct, overpass or high bridge),
    /// in world units; None for roads on the ground.
    #[serde(default)]
    pub deck: Option<f32>,
    /// Expressway: 0 none, 1 limited access, 2 interchange (`traffic::FW_*`).
    #[serde(default)]
    pub freeway: u8,
    /// How a raised deck was built (by the era it went up in): see `DeckStyle`.
    #[serde(default)]
    pub deck_style: u8,
    /// Month the deck was built (timber trestles wear out).
    #[serde(default)]
    pub deck_built: u32,
    /// A river channel (spring floods come from here).
    #[serde(default)]
    pub river: bool,
    /// An earthen levee on open land: floodwater can't pass it.
    #[serde(default)]
    pub levee: bool,
    /// On a railway: the height of the track where it runs on a viaduct
    /// (raised rail); a road beneath crosses with no level crossing.
    #[serde(default)]
    pub rail_deck: Option<f32>,
    /// The far lot of a merged building: the anchor lot it stands on (see
    /// `merge`).
    #[serde(default)]
    pub joined: Option<u16>,
    /// On a street: a sewer runs under it (see `sewers`).
    #[serde(default)]
    pub sewer: bool,
    /// On a lot: drained by a working sewer.
    #[serde(default)]
    pub sewered: bool,
    /// Months a flood still lies on this tile.
    #[serde(default)]
    pub flooded: u8,
    /// Months a well here stays fouled by floodwater (or, on a waterworks,
    /// its reservoir).
    #[serde(default)]
    pub fouled: u8,
    /// A flood ruined this season's crop here.
    #[serde(default)]
    pub crop_lost: bool,
    /// What the land is worth to build on (see `density`).
    #[serde(default)]
    pub land_value: f32,
    /// Piped water supply (0..1) and how safe it is (0..1); on roads, the
    /// mains.
    #[serde(default)]
    pub water: f32,
    #[serde(default)]
    pub water_q: f32,
    /// On a service: the technology it was built or last modernised to
    /// (see `modern`, and `water::WATER_TECH_NAMES` for waterworks).
    #[serde(default, alias = "water_tech")]
    pub tech: u8,
    /// On a road: its surface (`modern::DIRT`, `SETTS`, `ASPHALT`).
    #[serde(default)]
    pub paved: u8,
    /// On a road or service: wear not yet repaired (0 new .. 1 worn out).
    #[serde(default)]
    pub wear: f32,
    /// On a service's anchor: the size it was built at, in tiles (0 = 1).
    #[serde(default)]
    pub foot: [u8; 2],
    pub building: Option<Building>,
    // --- per-lot numbers (0..1) ---
    pub access: f32,
    pub desir: f32,
    pub pollution: f32,
    pub congestion: f32,
    /// Crime experienced here (neighbourhood average of crime levels).
    pub crime: f32,
    /// Crime based at this building: a stock that builds up and decays.
    pub crime_level: f32,
    // --- service coverage (0..1) ---
    pub police: f32,
    pub fire_cov: f32,
    pub school: f32,
    pub college: f32,
    /// Park nearby (0..1).
    #[serde(default)]
    pub park: f32,
    /// Hospital coverage (0..1).
    #[serde(default)]
    pub health: f32,
    /// Desirability added (or, if negative, taken) by nearby landmarks.
    #[serde(default)]
    pub landmark: f32,
    /// Months an epidemic district stays stigmatised.
    #[serde(default)]
    pub sick: u8,
    /// Months a burned-out lot stays charred.
    pub burn: u8,
    /// Staff working at a service building.
    pub staff: u16,
    // --- residential commute results ---
    pub employed: u16,
    pub commute: f32,
    pub car_commuters: u16,
    // --- workplaces ---
    pub eff_jobs: u16,
    pub freight: f32,
    // --- network ---
    pub connected: bool,
    /// Hill height on undeveloped land (world units); building levels it.
    #[serde(default)]
    pub elev: f32,
    /// Natural woodland density 0..1 on undeveloped land; building clears it.
    #[serde(default)]
    pub forest: f32,
    /// Smoothed car-equivalent volume (roads) or freight tonnage (rail).
    pub vol: f32,
    pub riders: f32,
    /// People walking along this street to work each month (and to and
    /// from the streetcar).
    #[serde(default)]
    pub walkers: f32,
}

impl Tile {
    fn new(kind: Kind) -> Self {
        Tile {
            kind,
            wide: false,
            streetcar: false,
            bridge: false,
            deck: None,
            freeway: 0,
            deck_style: 0,
            deck_built: 0,
            river: false,
            levee: false,
            sewer: false,
            sewered: false,
            rail_deck: None,
            joined: None,
            flooded: 0,
            fouled: 0,
            crop_lost: false,
            land_value: 0.0,
            water: 0.0,
            water_q: 0.0,
            tech: 0,
            paved: 0,
            wear: 0.0,
            foot: [0, 0],
            building: None,
            access: 0.0,
            desir: 0.0,
            pollution: 0.0,
            congestion: 0.0,
            crime: 0.0,
            crime_level: 0.0,
            police: 0.0,
            fire_cov: 0.0,
            school: 0.0,
            college: 0.0,
            park: 0.0,
            health: 0.0,
            landmark: 0.0,
            sick: 0,
            burn: 0,
            staff: 0,
            employed: 0,
            commute: 0.0,
            car_commuters: 0,
            eff_jobs: 0,
            freight: 0.0,
            connected: false,
            elev: 0.0,
            forest: 0.0,
            vol: 0.0,
            riders: 0.0,
            walkers: 0.0,
        }
    }
    pub fn capacity(&self) -> f32 {
        if self.freeway > 0 {
            CAP_FREEWAY
        } else if self.wide {
            CAP_WIDE
        } else {
            CAP_NARROW
        }
    }
    pub fn congestion_factor(&self) -> f32 {
        congestion_factor(self.vol, self.capacity())
    }
    pub fn zone(&self) -> Option<Zone> {
        if let Kind::Lot(z) = self.kind { Some(z) } else { None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Tool {
    Road,
    Rail,
    Depot,
    Streetcar,
    Zone(Zone),
    Bulldoze,
    Widen,
    Parking,
    RemoveRail,
    Service(SKind),
    /// A road raised on a deck from one end of the drag to the other: a
    /// viaduct across a valley, an overpass over the railway, a high bridge.
    ElevatedRoad,
    /// Earthen levees along a river: spring floods can't pass them.
    Levee,
    /// Buy an adjoining parcel of land.
    BuyLand,
    /// Lay sewers under streets.
    Sewer,
    /// Railway raised on a viaduct (Rail tool with Page Up).
    ElevatedRail,
    /// A limited-access expressway on a viaduct (from 1956): cars get on
    /// and off at its ends and where it crosses a wide road.
    Expressway,
}


impl Tool {
    pub const ALL: [Tool; 27] = [
        Tool::Road,
        Tool::Rail,
        Tool::Depot,
        Tool::Streetcar,
        Tool::Zone(Zone::Res),
        Tool::Zone(Zone::Ind),
        Tool::Zone(Zone::Com),
        Tool::Bulldoze,
        Tool::Widen,
        Tool::Parking,
        Tool::RemoveRail,
        Tool::Service(SKind::Police),
        Tool::Service(SKind::Fire),
        Tool::Service(SKind::School),
        Tool::Service(SKind::College),
        Tool::Service(SKind::Port),
        Tool::Service(SKind::Park),
        Tool::Service(SKind::Hospital),
        Tool::Levee,
        Tool::Service(SKind::Waterworks),
        Tool::Zone(Zone::Farm),
        Tool::BuyLand,
        Tool::Service(SKind::Mall),
        Tool::Sewer,
        Tool::Service(SKind::SewageWorks),
        Tool::Service(SKind::GrainElevator),
        Tool::Expressway,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Tool::Road => "Road",
            Tool::Rail => "Rail",
            Tool::Depot => "Depot",
            Tool::Streetcar => "Streetcar",
            Tool::Zone(Zone::Res) => "Residential",
            Tool::Zone(Zone::Ind) => "Industry",
            Tool::Zone(Zone::Com) => "Commercial",
            Tool::Zone(Zone::Farm) => "Farmland",
            Tool::Bulldoze => "Bulldoze",
            Tool::Widen => "Widen road",
            Tool::Parking => "Parking lot",
            Tool::RemoveRail => "Remove track",
            Tool::Service(s) => s.name(),
            Tool::ElevatedRoad => "Elevated road",
            Tool::Levee => "Levee",
            Tool::BuyLand => "Buy land",
            Tool::Sewer => "Sewer",
            Tool::ElevatedRail => "Raised rail",
            Tool::Expressway => "Expressway",
        }
    }
    pub fn era2_only(self) -> bool {
        matches!(self, Tool::Widen | Tool::Parking | Tool::RemoveRail)
    }
    /// Line tools are dragged as an L; the rest as rectangles (Depot: single).
    pub fn is_line(self) -> bool {
        matches!(self, Tool::Road | Tool::Rail | Tool::Streetcar | Tool::Widen | Tool::RemoveRail | Tool::ElevatedRoad | Tool::Levee | Tool::Sewer | Tool::ElevatedRail | Tool::Expressway)
    }
    /// Single-tile tools.
    pub fn is_single(self) -> bool {
        matches!(self, Tool::Depot | Tool::Service(_) | Tool::BuyLand)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Op {
    Demolish(usize),
    Set(usize, Kind),
    Streetcar(usize),
    /// Take the streetcar track up from a street.
    LiftTram(usize),
    Widen(usize),
    /// Carry a road over a water tile.
    Bridge(usize),
    /// Raise a road on a deck at this height (making the tile a road, a
    /// bridge over water, or an overpass over rail).
    Deck(usize, f32),
    /// Raise an earthen levee on open land.
    Levee(usize),
    /// Lay a sewer under a street.
    Sewer(usize),
    /// Raise the railway on a viaduct to this height.
    RailDeck(usize, f32),
    /// Bring a service up to this year's technology.
    Modernise(usize),
    /// Pave a road to a surface.
    Pave(usize, u8),
    /// Buy a parcel of land.
    Buy(usize),
    /// Make a road an expressway tile (`traffic::FW_*`).
    Freeway(usize, u8),
}

/// Bridge and viaduct construction, by era: timber trestles in the early
/// rail era, iron trusses from 1900, reinforced concrete in the motor age.
pub struct DeckStyle;
impl DeckStyle {
    pub const TIMBER: u8 = 0;
    pub const IRON: u8 = 1;
    pub const CONCRETE: u8 = 2;
}

/// Clearance a raised road climbs to, and how fast its ramps climb per tile.
pub const DECK_CLEARANCE: f32 = 0.7;
pub const DECK_RAMP: f32 = 0.35;
/// Below this height above the ground a deck is just a road on the ground.
pub const DECK_MIN: f32 = 0.15;
/// Rise per tile of a railway ramp, and a viaduct tile's cost before height.
pub const RAIL_RAMP: f32 = 0.2;
pub const RAIL_DECK_COST: f64 = 90.0;
/// Ground steeper than this (height change to a neighbour) can't be built on.
pub const MAX_BUILD_SLOPE: f32 = 0.9;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Plan {
    pub ops: Vec<Op>,
    pub cost: f64,
    /// Residents who would lose their homes.
    pub displaced: u32,
    /// Jobs that would be lost.
    pub jobs_lost: u32,
    pub note: Option<String>,
    /// What it adds to the monthly upkeep (negative: saves).
    #[serde(default)]
    pub upkeep: f64,
    /// For a service: the footprint it would take.
    #[serde(skip)]
    pub site: Option<footprint::Site>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    pub month: u32,
    pub pop: u32,
    pub housing: u32,
    pub jobs: u32,
    pub employed: u32,
    pub vacancy: f32,
    pub unemployment: f32,
    pub income: f64,
    pub expenses: f64,
    pub walk_trips: u32,
    pub transit_trips: u32,
    pub car_trips: u32,
    pub avg_commute: f32,
    pub abandoned: u32,
    /// Average crime experienced by residents (0..1).
    pub crime: f32,
    pub fires: u32,
    pub burned: u32,
    pub service_upkeep: f64,
    pub arrivals: u32,
    pub departures: u32,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct World {
    pub tiles: Vec<Tile>,
    /// The player has turned the next service's footprint (UI state).
    #[serde(skip)]
    pub turn: bool,
    /// Months since January 1885.
    pub month: u32,
    /// Steps taken in this month after the month began (0 when the next
    /// step starts a new month); see `STEPS_PER_MONTH`.
    #[serde(default)]
    pub substep: u32,
    pub money: f64,
    /// Which town this is (set when a game starts), so the save list can
    /// tell this town's slots from another's. 0 in saves from before slots.
    #[serde(default)]
    pub town_id: u64,
    /// People who left between month ends (displaced and found no home),
    /// counted into the next month's departures.
    #[serde(default)]
    pub left_between: u32,
    /// The player's recent builds, for Ctrl+Z (not saved).
    #[serde(skip)]
    pub undo: Vec<undo::UndoStep>,
    pub log: Vec<String>,
    pub stats: Stats,
    pub history: Vec<Stats>,
    pub peak_pop: u32,
    pub collapsed: Option<String>,
    /// Would-be residents with nowhere to live (drives residential growth).
    pub housing_demand: f32,
    /// The town has formed a fire department (fire stations can be built).
    pub fire_unlocked: bool,
    /// A benefactor has endowed a college (see `services::COLLEGE_*`).
    pub college_unlocked: bool,
    /// Consecutive months the town has met the college conditions.
    pub college_streak: u32,
    /// Fires since 1885 and buildings lost to them.
    pub fires_total: u32,
    pub burned_total: u32,
    pub levelups_total: u32,
    #[serde(default)]
    pub epidemics_total: u32,
    /// Of those, typhoid and cholera (bad water).
    #[serde(default)]
    pub epidemics_water: u32,
    /// Bodies of water and which are the sea (see `sewers`).
    #[serde(skip)]
    pub bodies: (Vec<u32>, Vec<bool>),
    /// Where the sewers empty, this month.
    #[serde(skip)]
    pub discharges: Vec<sewers::Discharge>,
    /// Farms the bank has taken (see `farms::farm_crisis`).
    #[serde(default)]
    pub farms_foreclosed: u32,
    /// The first streetcar suburb has been announced.
    #[serde(default)]
    pub suburb_said: bool,
    /// The town has been told its waterworks drinks its sewage.
    #[serde(default)]
    pub sewage_warned: bool,
    /// Farmhands machines replaced, who went to town.
    #[serde(default)]
    pub farm_released: u32,
    /// Last month's produce sales (paid in `budget`).
    #[serde(default)]
    pub food_income: f64,
    /// Homes replaced by denser ones.
    #[serde(default)]
    pub infill_total: u32,
    /// Pairs of lots merged into one building (see `merge`).
    #[serde(default)]
    pub merged_total: u32,
    /// A special offer waiting for the player's answer.
    #[serde(default)]
    pub offer: Option<events::Offer>,
    /// Offers already made (each comes once).
    #[serde(default)]
    pub offers_made: Vec<events::OfferKind>,
    /// Offers the player accepted.
    #[serde(default)]
    pub offers_taken: Vec<events::OfferKind>,
    /// A private company runs (and keeps the fares of) the streetcars.
    #[serde(default)]
    pub franchise: bool,
    /// Month the world's fair closes, while it's open.
    #[serde(default)]
    pub fair_until: Option<u32>,
    /// Property tax rate in percent (see `BASE_TAX_PCT`).
    #[serde(default = "default_tax")]
    pub tax: f32,
    /// Month federal relief jobs end, if the town took them.
    #[serde(default)]
    pub relief_until: Option<u32>,
    /// Buildings rebuilt in a newer era's style.
    pub renewed_total: u32,
    /// Spring floods so far, and buildings they damaged.
    #[serde(default)]
    pub floods_total: u32,
    #[serde(default)]
    pub flood_damage_total: u32,
    /// Month the town was founded (0: 1885); a new town gets ten years
    /// before it can be called a ghost town.
    #[serde(default)]
    pub founded: u32,
    /// The road graph: nodes and curved segments (see `roads`).
    #[serde(default)]
    pub roads: roads::RoadNet,
    /// Tiles the road graph passes through (see `roads::World::roads_sync`).
    #[serde(skip)]
    pub road_cover: Vec<bool>,
    /// On a tile the graph covers: the nearest point of a road's centre
    /// line to the tile's centre, and the road's direction there.
    #[serde(skip)]
    pub road_near: Vec<Option<([f32; 2], [f32; 2])>>,
    /// Lots along the roads (see `lots`), the one on each tile, and what
    /// they were laid out from.
    #[serde(skip)]
    pub parcels: Vec<lots::Parcel>,
    #[serde(skip)]
    pub parcel_of: Vec<Option<u32>>,
    #[serde(skip)]
    pub parcels_key: u64,
    /// Tiles covered by the lot of another tile (not to be zoned).
    #[serde(skip)]
    pub parcel_cover: Vec<bool>,
    /// Parcels of land the town owns (see `land`); it builds only there.
    #[serde(default = "land::all_owned")]
    pub owned: Vec<bool>,
    /// Parcels bought so far.
    #[serde(default)]
    pub land_bought: u32,
    /// Last month's accounts, line by line.
    #[serde(default)]
    pub ledger: finance::Ledger,
    /// The tax rate as residents feel it (follows `tax` over about a year).
    #[serde(default = "default_tax")]
    pub tax_felt: f32,
    /// Municipal bonds still being paid off.
    #[serde(default)]
    pub bonds: Vec<finance::Bond>,
    /// Share of full funding for police, fire, schools and hospitals.
    #[serde(default = "full_budget")]
    pub service_budget: f32,
    /// The change in money each recent month (up to a year).
    #[serde(default)]
    pub net_history: Vec<f64>,
    /// Every month's numbers since the game began (see `reports`).
    #[serde(default)]
    pub records: Vec<reports::Record>,
    /// A picture of the town as each decade begins (see `reports::Snapshot`).
    #[serde(default)]
    pub timeline: Vec<reports::Snapshot>,
    /// Each year's accounts, summed, from 1885.
    #[serde(default)]
    pub books: Vec<finance::Ledger>,
    /// While the creditors' notice runs: the month they take over.
    #[serde(default)]
    pub notice_until: Option<u32>,
    /// The worst money warning already given (so each is said once).
    #[serde(default)]
    pub alarm_said: finance::Alarm,
    rng: u64,
    #[serde(skip, default = "Search::new")]
    search: Search,
    #[serde(skip, default = "Net::new")]
    net: Net,
}

pub fn idx(x: usize, y: usize) -> usize {
    y * W + x
}

/// The tile at valley coordinates (x, y).
pub fn at(x: usize, y: usize) -> usize {
    idx(x + OX, y + OY)
}

pub fn on_edge(i: usize) -> bool {
    let (x, y) = (i % W, i / W);
    x == 0 || y == 0 || x == W - 1 || y == H - 1
}

pub fn manhattan(a: usize, b: usize) -> usize {
    let (ax, ay) = ((a % W) as i32, (a / W) as i32);
    let (bx, by) = ((b % W) as i32, (b / W) as i32);
    ((ax - bx).abs() + (ay - by).abs()) as usize
}

pub fn within(i: usize, r: i32) -> impl Iterator<Item = (usize, i32)> {
    let (x, y) = ((i % W) as i32, (i / W) as i32);
    (-r..=r).flat_map(move |dy| {
        (-r..=r).filter_map(move |dx| {
            let (nx, ny) = (x + dx, y + dy);
            let d = dx.abs() + dy.abs();
            if d <= r && nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32 {
                Some((ny as usize * W + nx as usize, d))
            } else {
                None
            }
        })
    })
}

impl World {
    /// Fresh 1885 map: a mainline railway crosses the valley and a country
    /// road arrives from the west.
    pub fn new(seed: u64) -> Self {
        let mut tiles: Vec<Tile> = (0..N).map(|_| Tile::new(Kind::Empty)).collect();
        for x in 0..W {
            tiles[idx(x, OY + 26)].kind = Kind::Rail;
        }
        for x in 0..OX + 14 {
            tiles[idx(x, OY + 34)].kind = Kind::Road;
        }
        // South coast with a harbour inlet, and the sea beyond.
        for x in 0..W {
            let vx = x as i32 - OX as i32;
            let shore = (57.0 + 1.5 * (vx as f32 / 5.0).sin()).round() as usize;
            let top = if (49..=55).contains(&vx) { 47 } else { shore };
            for y in OY + top..H {
                tiles[idx(x, y)].kind = Kind::Water;
            }
        }
        let mut w = World {
            turn: false,
            tiles,
            month: 0,
            substep: 0,
            money: START_MONEY,
            town_id: 0,
            left_between: 0,
            undo: Vec::new(),
            log: Vec::new(),
            stats: Stats::default(),
            history: Vec::new(),
            peak_pop: 0,
            collapsed: None,
            housing_demand: 0.0,
            fire_unlocked: false,
            college_unlocked: false,
            college_streak: 0,
            fires_total: 0,
            burned_total: 0,
            levelups_total: 0,
            epidemics_total: 0,
            epidemics_water: 0,
            bodies: (Vec::new(), Vec::new()),
            discharges: Vec::new(),
            sewage_warned: false,
            suburb_said: false,
            farms_foreclosed: 0,
            farm_released: 0,
            food_income: 0.0,
            infill_total: 0,
            merged_total: 0,
            offer: None,
            offers_made: Vec::new(),
            offers_taken: Vec::new(),
            franchise: false,
            fair_until: None,
            relief_until: None,
            tax: BASE_TAX_PCT,
            renewed_total: 0,
            floods_total: 0,
            flood_damage_total: 0,
            ledger: finance::Ledger::default(),
            roads: roads::RoadNet::default(),
            road_cover: vec![false; N],
            road_near: Vec::new(),
            parcels: Vec::new(),
            parcel_of: Vec::new(),
            parcels_key: 0,
            parcel_cover: Vec::new(),
            owned: land::valley_owned(),
            founded: 0,
            land_bought: 0,
            tax_felt: BASE_TAX_PCT,
            bonds: Vec::new(),
            service_budget: 1.0,
            net_history: Vec::new(),
            records: Vec::new(),
            timeline: Vec::new(),
            books: Vec::new(),
            notice_until: None,
            alarm_said: finance::Alarm::Fine,
            rng: {
                // splitmix64 so small seeds still give well-mixed streams
                let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                (z ^ (z >> 31)).max(1)
            },
            search: Search::new(),
            net: Net::new(),
        };
        w.refresh_network();
        w.say("Spring 1885. The railway has come to the valley. Build a depot, streets and mills.");
        w
    }

    /// A new game on a freshly generated valley (see `mapgen`).
    pub fn generated(seed: u64) -> Self {
        let mut w = World::new(seed);
        let m = mapgen::generate(&mut w, seed);
        w.own_middle();
        w.log.clear();
        let coast = if m.coast_north { "north" } else { "south" };
        let river = if m.river { ", a river winding through it" } else { "" };
        let lakes = match m.lakes {
            0 => String::new(),
            1 => ", a lake".into(),
            n => format!(", {n} lakes"),
        };
        w.say(&format!("Spring 1885. The railway has come to a new valley: sea to the {coast}{river}{lakes}, hills and woods. Build a depot, streets and mills."));
        w
    }

    pub fn year_f(&self) -> f32 {
        START_YEAR as f32 + self.month as f32 / 12.0
    }
    pub fn year(&self) -> i32 {
        START_YEAR + (self.month / 12) as i32
    }
    pub fn tax_pct(&self) -> f32 {
        self.tax.clamp(MIN_TAX_PCT, MAX_TAX_PCT)
    }

    /// Raise or lower the tax rate by one point.
    pub fn adjust_tax(&mut self, delta: f32) {
        self.tax = (self.tax_pct() + delta).clamp(MIN_TAX_PCT, MAX_TAX_PCT);
    }

    /// How hard the economy is running: 1 normally; after the 1929 crash it
    /// falls to 0.62 by 1933 and recovers to 0.92 by 1940.
    pub fn economy(&self) -> f32 {
        let y = self.year_f();
        if y < CRASH_YEAR {
            1.0
        } else if y < 1933.0 {
            1.0 - 0.38 * (y - CRASH_YEAR) / (1933.0 - CRASH_YEAR)
        } else if y < POSTWAR_YEAR as f32 {
            (0.62 + 0.3 * (y - 1933.0) / 7.0).min(0.92)
        } else if y < MODERN_YEAR as f32 {
            // The postwar boom.
            (0.92 + 0.2 * (y - POSTWAR_YEAR as f32) / 3.0).min(1.12)
        } else if y < EDGE_YEAR as f32 {
            // Stagflation: the boom cools.
            (1.12 - 0.15 * (y - MODERN_YEAR as f32) / 5.0).max(0.97)
        } else if y < 2008.0 {
            // The long boom of the 1980s and 1990s.
            (0.97 + 0.11 * (y - EDGE_YEAR as f32) / 8.0).min(1.08)
        } else if y < 2010.0 {
            // The 2008 crash.
            1.08 - 0.16 * (y - 2008.0) / 2.0
        } else {
            (0.92 + 0.12 * (y - 2010.0) / 5.0).min(1.04)
        }
    }

    /// How fast a town grows each year from its own size (natural increase
    /// and the newcomers a growing town draws), by era: steady in the rail
    /// era, slow through the Depression and the war, fast in the postwar
    /// boom, slower after.
    pub fn town_growth_rate(&self) -> f32 {
        let y = self.year_f();
        if y < SHIFT_YEAR as f32 {
            0.02
        } else if y < CRASH_YEAR {
            0.018
        } else if y < POSTWAR_YEAR as f32 {
            0.006
        } else if y < 1965.0 {
            0.035
        } else if y < EDGE_YEAR as f32 {
            0.018
        } else if y < 2008.0 {
            0.022
        } else {
            0.014
        }
    }

    /// Extra families arriving each step in the postwar baby boom: 5 from
    /// 1946, fading out by 1965.
    pub fn baby_boom(&self) -> f32 {
        let y = self.year_f() - (POSTWAR_YEAR + 1) as f32;
        if y < 0.0 { 0.0 } else { 5.0 * (1.0 - y / 19.0).max(0.0) }
    }

    /// A new decade has begun (January of a year ending in 0) and the
    /// timeline has no picture of it yet.
    pub fn wants_snapshot(&self) -> bool {
        self.month % 12 == 0 && self.year() % 10 == 0 && self.timeline.last().is_none_or(|s| s.month != self.month)
    }

    /// Name of the era for the HUD.
    pub fn era_name(&self) -> &'static str {
        era_name_at(self.month)
    }

    pub fn era2(&self) -> bool {
        self.year() >= SHIFT_YEAR
    }
    /// Share of households that own a car.
    pub fn car_share(&self) -> f32 {
        let early = ((self.year_f() - SHIFT_YEAR as f32) / 15.0).clamp(0.0, 1.0) * 0.7;
        // After the war nearly every household gets a car.
        early + ((self.year_f() - POSTWAR_YEAR as f32) / 15.0).clamp(0.0, 1.0) * 0.22
    }
    /// Share of freight that moves by truck rather than rail.
    pub fn truck_share(&self) -> f32 {
        ((self.year_f() - SHIFT_YEAR as f32) / 14.0).clamp(0.0, 1.0) * 0.85
    }

    pub fn date_string(&self) -> String {
        const M: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        format!("{} {}", M[(self.month % 12) as usize], self.year())
    }

    pub fn say(&mut self, msg: &str) {
        let line = format!("{}: {}", self.date_string(), msg);
        self.log.push(line);
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Round a fractional count stochastically (keeps small rates meaningful).
    fn sround(&mut self, x: f32) -> u32 {
        let f = x.max(0.0);
        let base = f.floor();
        base as u32 + u32::from(self.rand() < f - base)
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.rand() * (i + 1) as f32) as usize;
            v.swap(i, j.min(i));
        }
    }

    pub fn population(&self) -> u32 {
        self.tiles
            .iter()
            .filter_map(|t| t.building.as_ref())
            .filter(|b| b.kind.zone() == Zone::Res)
            .map(|b| b.occ as u32)
            .sum()
    }

    /// Road tiles adjacent to a lot, which give it access.
    /// (For a multi-tile service: round its whole footprint.)
    pub fn frontage(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let big = matches!(self.tiles[i].kind, Kind::Service(_)) && self.tiles[i].foot.iter().any(|&f| f > 1);
        let round = if big { self.around(i) } else { Vec::new() };
        let small = if big { None } else { Some(neighbors(i)) };
        small.into_iter().flatten().chain(round).filter(move |&j| self.tiles[j].kind.is_road() && !self.raised(j))
    }

    fn has_parking_near(&self, i: usize) -> bool {
        within(i, 3).any(|(j, _)| self.tiles[j].kind == Kind::Parking)
            || self.frontage(i).any(|j| self.tiles[j].wide)
    }

    // ------------------------------------------------------------------
    // Tools
    // ------------------------------------------------------------------

    fn demolish_cost(&self, i: usize) -> (f64, u32, u32) {
        match &self.tiles[i].building {
            Some(b) if b.abandoned => (40.0, 0, 0),
            Some(b) if b.kind.zone() == Zone::Res => (60.0 + 25.0 * b.occ as f64, b.occ as u32, 0),
            Some(b) => (60.0 + 8.0 * b.occ as f64, 0, b.occ as u32),
            None => (10.0, 0, 0),
        }
    }

    /// Ground height of a tile (water is at 0).
    pub fn ground(&self, i: usize) -> f32 {
        if self.tiles[i].kind == Kind::Water { 0.0 } else { self.tiles[i].elev }
    }

    /// Height a traveller is at on tile i: its deck if raised, else the ground.
    pub fn surface(&self, i: usize) -> f32 {
        self.tiles[i].deck.unwrap_or_else(|| self.ground(i))
    }

    /// Steepest climb to a road neighbour, for travel costs.
    pub fn grade(&self, i: usize) -> f32 {
        let h = self.surface(i);
        neighbors(i).filter(|&j| self.tiles[j].kind.is_road()).map(|j| (self.surface(j) - h).abs()).fold(0.0, f32::max)
    }

    /// Steepest ground slope to any land neighbour (for building).
    pub fn slope(&self, i: usize) -> f32 {
        let h = self.ground(i);
        neighbors(i).filter(|&j| self.tiles[j].kind != Kind::Water).map(|j| (self.ground(j) - h).abs()).fold(0.0, f32::max)
    }

    /// Whether a road tile is raised well above the ground (no lots front it).
    pub fn raised(&self, i: usize) -> bool {
        self.tiles[i].deck.is_some_and(|d| d - self.ground(i) > 0.3)
    }

    /// The deck style a bridge built now would get.
    pub fn deck_style_now(&self) -> u8 {
        if self.era2() {
            DeckStyle::CONCRETE
        } else if self.year() >= 1900 {
            DeckStyle::IRON
        } else {
            DeckStyle::TIMBER
        }
    }

    fn empty_land(&self, i: usize) -> bool {
        let t = &self.tiles[i];
        matches!(t.kind, Kind::Empty | Kind::Verge) || (matches!(t.kind, Kind::Lot(_)) && t.building.is_none() && t.joined.is_none())
    }

    /// Why a tool can't be used yet, if it can't.
    pub fn tool_locked(&self, tool: Tool) -> Option<String> {
        match tool {
            t if t.era2_only() && !self.era2() => Some(format!("{} unlocks in {}", t.name(), SHIFT_YEAR)),
            Tool::Expressway if self.year() < FREEWAY_YEAR => Some(format!("Expressways come in {FREEWAY_YEAR}")),
            Tool::Service(s) => self.service_locked(s),
            _ => None,
        }
    }

    /// Work out what a tool would do over `cells` without changing anything.
    /// What dragging `tool` over `cells` would do, cost and add to upkeep.
    pub fn plan(&self, tool: Tool, cells: &[usize]) -> Plan {
        let mut p = self.plan_ops(tool, cells);
        p.upkeep = self.plan_upkeep(&p.ops);
        p
    }

    fn plan_ops(&self, tool: Tool, cells: &[usize]) -> Plan {
        let mut p = Plan::default();
        if tool == Tool::BuyLand {
            if let Some(&i) = cells.first() {
                let parcel = land::parcel_of(i);
                match self.land_refused(parcel) {
                    Some(why) => p.note = Some(why),
                    None => {
                        p.ops.push(Op::Buy(parcel));
                        p.cost = self.land_cost();
                        p.note = Some(match self.land_left() {
                            Some(n) => format!("{n} purchase(s) left this era"),
                            None => "No limit but the price".into(),
                        });
                    }
                }
            }
            return p;
        }
        // Only on the town's own land.
        let mine: Vec<usize> = cells.iter().copied().filter(|&i| self.owns(i)).collect();
        if mine.len() < cells.len() {
            let mut p = if mine.is_empty() { Plan::default() } else { self.plan_ops(tool, &mine) };
            if p.ops.is_empty() {
                p.note = Some("The town doesn't own this land: buy it first (J)".into());
            } else if p.note.is_none() {
                p.note = Some("Skips land the town doesn't own (J buys it)".into());
            }
            return p;
        }
        if let Some(why) = self.tool_locked(tool) {
            p.note = Some(why);
            return p;
        }
        let mut seen = std::collections::HashSet::new();
        let cells: Vec<usize> = cells.iter().copied().filter(|c| seen.insert(*c)).collect();
        let demolish = |p: &mut Plan, i: usize| {
            // Half a merged building comes down with the rest of it.
            let i = self.lot_anchor(i);
            if p.ops.contains(&Op::Demolish(i)) {
                return;
            }
            let (c, d, j) = self.demolish_cost(i);
            p.ops.push(Op::Demolish(i));
            p.cost += c;
            p.displaced += d;
            p.jobs_lost += j;
        };
        match tool {
            Tool::BuyLand => {} // planned above
            Tool::Road | Tool::Rail => {
                for &i in &cells {
                    let k = self.tiles[i].kind;
                    let road = tool == Tool::Road;
                    if self.empty_land(i) {
                        p.ops.push(Op::Set(i, if road { Kind::Road } else { Kind::Rail }));
                        p.cost += if road { 40.0 } else { 80.0 };
                    } else if k == Kind::Water {
                        if road {
                            p.ops.push(Op::Bridge(i));
                            p.cost += BRIDGE_COST;
                        } else {
                            p.note = Some("The railway can't bridge water here; build a road bridge".into());
                        }
                    } else if road && k.is_road() && k != Kind::Depot && self.road_surface(i) < self.surface_now() {
                        // Dragging a road over a street paves it.
                        let to = self.surface_now();
                        p.ops.push(Op::Pave(i, to));
                        p.cost += modern::PAVE_COST[to as usize];
                    } else if (road && k == Kind::Rail) || (!road && k == Kind::Road && !self.tiles[i].bridge) {
                        p.ops.push(Op::Set(i, Kind::Crossing));
                        p.cost += 60.0;
                    } else if matches!(k, Kind::Lot(_)) && self.built(i) {
                        p.note = Some("Buildings in the way: bulldoze first".into());
                    }
                }
            }
            Tool::Sewer => {
                for &i in &cells {
                    let t = &self.tiles[i];
                    if t.kind.is_road() && t.kind != Kind::Depot && !t.sewer {
                        p.ops.push(Op::Sewer(i));
                        p.cost += sewers::SEWER_COST;
                    }
                }
                if p.ops.is_empty() {
                    p.note = Some("Sewers go under streets: drag along them".into());
                } else if !cells.iter().any(|&i| self.tiles[i].kind.is_road() && neighbors(i).any(|j| self.tiles[j].kind == Kind::Water || self.tiles[j].bridge))
                    && !cells.iter().any(|&i| self.has_sewer(i))
                {
                    p.note = Some("A sewer drains nowhere until it reaches water (an outfall) or a sewage works".into());
                }
            }
            Tool::Levee => {
                for &i in &cells {
                    let t = &self.tiles[i];
                    if matches!(t.kind, Kind::Empty | Kind::Verge) && !t.levee {
                        p.ops.push(Op::Levee(i));
                        p.cost += floods::LEVEE_COST;
                    }
                }
                if p.ops.is_empty() {
                    p.note = Some("Levees go on open land, usually along the riverbank".into());
                }
            }
            Tool::ElevatedRoad => {
                let n = cells.len();
                if n < 2 {
                    p.note = Some("Drag an elevated road from one end to the other".into());
                    return p;
                }
                let (ha, hb) = (self.surface(cells[0]), self.surface(cells[n - 1]));
                for (k, &i) in cells.iter().enumerate() {
                    let t = &self.tiles[i];
                    let along = k as f32 / (n - 1) as f32;
                    let ramp = (k.min(n - 1 - k) as f32 * DECK_RAMP).min(DECK_CLEARANCE);
                    let g = self.ground(i);
                    let deck = (ha + (hb - ha) * along + ramp).max(g + if k == 0 || k == n - 1 { 0.0 } else { 0.2 });
                    let raised = deck - g >= DECK_MIN || t.kind == Kind::Water;
                    let ok_kind = matches!(t.kind, Kind::Water | Kind::Road | Kind::Rail | Kind::Crossing) || self.empty_land(i);
                    if matches!(t.kind, Kind::Lot(_)) && self.built(i) || matches!(t.kind, Kind::Service(_) | Kind::Annex(_) | Kind::Depot | Kind::Parking) {
                        p.note = Some("Something in the way: bulldoze it first".into());
                        continue;
                    }
                    if !ok_kind {
                        continue;
                    }
                    if raised {
                        p.ops.push(Op::Deck(i, deck.max(if t.kind == Kind::Water { 0.3 } else { 0.0 })));
                        p.cost += 40.0 + 300.0 * (deck - g).max(0.0) as f64 + if t.kind == Kind::Water { BRIDGE_COST } else { 0.0 };
                    } else if self.empty_land(i) {
                        p.ops.push(Op::Set(i, Kind::Road));
                        p.cost += 40.0;
                    } else if t.kind == Kind::Rail {
                        p.ops.push(Op::Set(i, Kind::Crossing));
                        p.cost += 60.0;
                    }
                }
            }
            Tool::Expressway => {
                let n = cells.len();
                if n < 4 {
                    p.note = Some("Drag an expressway from one end to the other (4 tiles or more)".into());
                    return p;
                }
                let deck = self.plan_ops(Tool::ElevatedRoad, &cells);
                if deck.note.as_deref().is_some_and(|s| s.contains("in the way")) {
                    p.note = Some("Something in the way: an expressway needs a clear path (bulldoze first)".into());
                    return p;
                }
                let decked: std::collections::HashSet<usize> = deck.ops.iter().filter_map(|o| if let Op::Deck(i, _) | Op::Set(i, _) = *o { Some(i) } else { None }).collect();
                p.ops = deck.ops;
                p.cost = deck.cost;
                for (k, &i) in cells.iter().enumerate() {
                    if !(self.tiles[i].kind.is_road() || decked.contains(&i)) {
                        continue;
                    }
                    // Interchanges: both ends, and where a wide road crosses.
                    let along: Vec<usize> = [k.checked_sub(1), Some(k + 1)].into_iter().flatten().filter_map(|m| cells.get(m).copied()).collect();
                    let crossing = neighbors(i).any(|j| !along.contains(&j) && self.tiles[j].wide && self.tiles[j].freeway == 0);
                    let ramp = k == 0 || k == n - 1 || crossing;
                    p.ops.push(Op::Freeway(i, if ramp { traffic::FW_RAMP } else { traffic::FW_LIMITED }));
                    p.cost += FREEWAY_COST;
                }
            }
            Tool::ElevatedRail => {
                let n = cells.len();
                if n < 2 {
                    p.note = Some("Drag the raised railway from one end to the other".into());
                    return p;
                }
                let (ha, hb) = (self.ground(cells[0]), self.ground(cells[n - 1]));
                for (k, &i) in cells.iter().enumerate() {
                    let t = &self.tiles[i];
                    let along = k as f32 / (n - 1) as f32;
                    // Trains climb gently: longer ramps than a road's.
                    let ramp = (k.min(n - 1 - k) as f32 * RAIL_RAMP).min(DECK_CLEARANCE);
                    let g = self.ground(i);
                    let deck = (ha + (hb - ha) * along + ramp).max(g + if k == 0 || k == n - 1 { 0.0 } else { 0.2 });
                    let raised = deck - g >= DECK_MIN || t.kind == Kind::Water;
                    if matches!(t.kind, Kind::Lot(_)) && self.built(i) || matches!(t.kind, Kind::Service(_) | Kind::Annex(_) | Kind::Depot | Kind::Parking) {
                        p.note = Some("Something in the way: bulldoze it first".into());
                        continue;
                    }
                    if t.deck.is_some() || (t.bridge && t.kind != Kind::Rail) {
                        p.note = Some("A raised road is in the way".into());
                        continue;
                    }
                    let ok_kind = matches!(t.kind, Kind::Water | Kind::Road | Kind::Rail | Kind::Crossing) || self.empty_land(i);
                    if !ok_kind {
                        continue;
                    }
                    if raised {
                        if t.rail_deck.is_some_and(|d| (d - deck).abs() < 0.05) {
                            continue;
                        }
                        p.ops.push(Op::RailDeck(i, deck.max(if t.kind == Kind::Water { 0.4 } else { 0.0 })));
                        p.cost += RAIL_DECK_COST + 400.0 * (deck - g).max(0.0) as f64 + if t.kind == Kind::Water { BRIDGE_COST } else { 0.0 };
                    } else if self.empty_land(i) {
                        p.ops.push(Op::Set(i, Kind::Rail));
                        p.cost += 50.0;
                    } else if t.kind == Kind::Road {
                        p.ops.push(Op::Set(i, Kind::Crossing));
                        p.cost += 60.0;
                    }
                }
            }
            Tool::Depot => {
                if let Some(&i) = cells.first() {
                    if !self.empty_land(i) {
                        p.note = Some("Depot needs clear land".into());
                    } else if !neighbors(i).any(|j| self.tiles[j].kind.is_rail()) {
                        p.note = Some("Depot must touch the railway".into());
                    } else {
                        p.ops.push(Op::Set(i, Kind::Depot));
                        p.cost += 800.0;
                    }
                }
            }
            Tool::Service(SKind::Mall) if cells.first().is_some_and(|&i| self.service_at(i) == Some(SKind::Mall)) => {
                let i = self.anchor(cells[0]);
                if self.mall_dead() {
                    p.ops.push(Op::Set(i, Kind::Service(SKind::TownCentre)));
                    p.cost += malls::REDEVELOP_COST;
                    p.note = Some("Redevelop the dead mall: flats over shops round a square".into());
                } else {
                    p.note = Some("The mall is still trading".into());
                }
            }
            Tool::Service(s) if cells.first().is_some_and(|&i| self.service_at(i) == Some(s)) && (modern::modernises(s) || s == SKind::Waterworks) => {
                let i = self.anchor(cells[0]);
                let cost = self.modernise_cost(i);
                if cost > 0.0 {
                    p.ops.push(Op::Modernise(i));
                    p.cost += cost;
                } else {
                    p.note = Some(format!("Already up to date: {}", modern::tech_name(s, self.tiles[i].tech)));
                }
            }
            Tool::Service(s) => {
                if let Some(&i) = cells.first() {
                    match self.service_site(s, i, self.turn) {
                        Err(why) => p.note = Some(why),
                        Ok(site) => {
                            p.ops.extend(World::place_ops(s, site));
                            p.cost += s.build_cost();
                            p.site = Some(site);
                        }
                    }
                }
            }
            Tool::Streetcar => {
                for &i in &cells {
                    let t = &self.tiles[i];
                    if matches!(t.kind, Kind::Road | Kind::Crossing) && !t.streetcar {
                        p.ops.push(Op::Streetcar(i));
                        p.cost += 60.0;
                    }
                }
                if p.ops.is_empty() {
                    p.note = Some("Streetcar track goes on existing roads".into());
                }
            }
            Tool::Zone(z) => {
                for &i in &cells {
                    let t = &self.tiles[i];
                    let ok = t.kind == Kind::Empty
                        || (matches!(t.kind, Kind::Lot(zz) if zz != z) && !self.built(i));
                    // A tile under another tile's lot (beside a curve, at an
                    // angled corner) stays part of that lot.
                    let free = self.parcel_of.is_empty() || self.parcel_of[i].is_some() || !self.parcel_cover[i];
                    if ok && !free {
                        continue;
                    }
                    if ok && self.slope(i) > MAX_BUILD_SLOPE {
                        p.note = Some("Too steep to build on".into());
                        continue;
                    }
                    if ok {
                        p.ops.push(Op::Set(i, Kind::Lot(z)));
                        p.cost += if z == Zone::Farm { farms::FARM_ZONE_COST } else { ZONE_COST };
                    }
                }
            }
            Tool::Bulldoze => {
                let mut cleared = Vec::new();
                for &i in &cells {
                    let t = &self.tiles[i];
                    if matches!(t.kind, Kind::Service(_) | Kind::Annex(_)) {
                        let a = self.anchor(i);
                        if !cleared.contains(&a) {
                            cleared.push(a);
                            let ops = self.clear_ops(a);
                            p.cost += 10.0 * ops.len() as f64;
                            p.ops.extend(ops);
                        }
                    } else if self.built(i) {
                        demolish(&mut p, i); // lot keeps its zoning
                    } else if t.bridge {
                        p.ops.push(Op::Set(i, Kind::Water));
                        p.cost += 60.0;
                    } else if t.kind != Kind::Empty && t.kind != Kind::Water {
                        p.ops.push(Op::Set(i, Kind::Empty));
                        p.cost += 10.0;
                    }
                }
            }
            Tool::Parking => {
                for &i in &cells {
                    let t = &self.tiles[i];
                    if t.kind == Kind::Parking || t.kind.is_road() || t.kind.is_rail() || matches!(t.kind, Kind::Service(_) | Kind::Annex(_)) {
                        continue;
                    }
                    if self.built(i) {
                        demolish(&mut p, i);
                    }
                    p.ops.push(Op::Set(i, Kind::Parking));
                    p.cost += 250.0;
                }
            }
            Tool::RemoveRail => {
                for &i in &cells {
                    match self.tiles[i].kind {
                        Kind::Rail => {
                            p.ops.push(Op::Set(i, Kind::Empty));
                            p.cost += 30.0;
                        }
                        Kind::Crossing => {
                            p.ops.push(Op::Set(i, Kind::Road));
                            p.cost += 30.0;
                        }
                        Kind::Depot => {
                            p.ops.push(Op::Set(i, Kind::Empty));
                            p.cost += 100.0;
                        }
                        // On a street it takes up the streetcar track: the
                        // street stays, the line and its upkeep go.
                        Kind::Road if self.tiles[i].streetcar => {
                            p.ops.push(Op::LiftTram(i));
                            p.cost += TRAM_LIFT_COST;
                        }
                        _ => {}
                    }
                }
            }
            Tool::Widen => {
                let roads: Vec<usize> = cells
                    .iter()
                    .copied()
                    .filter(|&i| matches!(self.tiles[i].kind, Kind::Road | Kind::Crossing) && !self.tiles[i].wide)
                    .collect();
                if roads.is_empty() {
                    p.note = Some("Drag along a narrow road".into());
                    return p;
                }
                // Street orientation decides which sides are frontage.
                let horizontal = if roads.len() > 1 {
                    let (x0, x1) = roads.iter().fold((W, 0), |(a, b), &i| (a.min(i % W), b.max(i % W)));
                    let (y0, y1) = roads.iter().fold((H, 0), |(a, b), &i| (a.min(i / W), b.max(i / W)));
                    x1 - x0 >= y1 - y0
                } else {
                    let i = roads[0];
                    let x = i % W;
                    (x > 0 && self.tiles[i - 1].kind.is_road()) || (x + 1 < W && self.tiles[i + 1].kind.is_road())
                };
                let side_of = |i: usize, s: i32| -> Option<usize> {
                    let (x, y) = ((i % W) as i32, (i / W) as i32);
                    let (nx, ny) = if horizontal { (x, y + s) } else { (x + s, y) };
                    (nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32).then(|| ny as usize * W + nx as usize)
                };
                // Cost of taking one side's frontage for the whole drag.
                let side_cost = |s: i32| -> f64 {
                    roads
                        .iter()
                        .map(|&i| match side_of(i, s) {
                            None => f64::INFINITY,
                            Some(j) => {
                                let k = self.tiles[j].kind;
                                if k.is_road() || k == Kind::Verge {
                                    0.0
                                } else if k.is_rail() {
                                    f64::INFINITY
                                } else {
                                    let (c, d, _) = self.demolish_cost(j);
                                    c + d as f64 * 10.0 // prefer displacing fewer people
                                }
                            }
                        })
                        .sum()
                };
                let s = if side_cost(-1) <= side_cost(1) { -1 } else { 1 };
                for &i in &roads {
                    let Some(j) = side_of(i, s) else { continue };
                    let k = self.tiles[j].kind;
                    // Widening goes round the railway and public buildings.
                    if k.is_rail() || matches!(k, Kind::Service(_) | Kind::Annex(_)) {
                        continue;
                    }
                    if !(k.is_road() || k == Kind::Verge) {
                        if self.built(j) {
                            demolish(&mut p, j);
                        }
                        p.ops.push(Op::Set(j, Kind::Verge));
                    }
                    p.ops.push(Op::Widen(i));
                    p.cost += 150.0;
                }
            }
        }
        if p.ops.is_empty() && p.note.is_none() {
            p.note = Some("Nothing to do here".into());
        }
        p
    }

    /// Apply a tool. Returns the executed plan (with a note on failure).
    pub fn apply(&mut self, tool: Tool, cells: &[usize]) -> Plan {
        let mut p = self.plan(tool, cells);
        if p.ops.is_empty() {
            return p;
        }
        if p.cost > self.money.max(0.0) {
            p.note = Some(format!("Can't afford ${:.0}", p.cost));
            p.ops.clear();
            return p;
        }
        self.money -= p.cost;
        let mut left = 0;
        for op in p.ops.clone() {
            match op {
                Op::Demolish(i) => left += self.demolish(i),
                Op::Set(i, k) => {
                    let tech = if let Kind::Service(s) = k { self.tech_for(s) } else { 0 };
                    let t = &mut self.tiles[i];
                    t.tech = tech;
                    t.wear = 0.0;
                    if k.is_road() && !t.kind.is_road() {
                        t.paved = modern::DIRT;
                    }
                    let was_road = t.kind.is_road();
                    let was_service = matches!(t.kind, Kind::Service(_));
                    t.kind = k;
                    if !was_service {
                        t.foot = [0, 0];
                    }
                    t.levee = false;
                    if !k.is_road() {
                        t.bridge = false;
                        t.deck = None;
                        t.freeway = 0;
                    }
                    if !k.is_rail() {
                        t.rail_deck = None;
                    }
                    t.building = None;
                    t.eff_jobs = 0;
                    t.staff = 0;
                    if !k.is_road() || (k == Kind::Depot && !was_road) {
                        t.wide = false;
                        t.streetcar = false;
                        t.sewer = false;
                        t.vol = 0.0;
                    }
                    self.grow_foot(i, k);
                }
                Op::Streetcar(i) => self.tiles[i].streetcar = true,
                Op::LiftTram(i) => self.tiles[i].streetcar = false,
                Op::Modernise(i) => {
                    if let Kind::Service(s) = self.tiles[i].kind {
                        self.tiles[i].tech = self.tech_for(s);
                        self.tiles[i].wear = 0.0; // refitted as new
                    }
                }
                Op::Buy(parcel) => {
                    self.owned[parcel] = true;
                    self.land_bought += 1;
                    let (px, py) = (parcel % land::PW, parcel / land::PW);
                    self.say(&format!(
                        "The town buys the land around ({},{}) for ${:.0}. The next parcel will cost ${:.0}.",
                        px * land::PARCEL + land::PARCEL / 2,
                        py * land::PARCEL + land::PARCEL / 2,
                        p.cost,
                        self.land_cost()
                    ));
                }
                Op::Pave(i, to) => {
                    self.tiles[i].paved = to;
                    self.tiles[i].wear = 0.0; // a new surface
                }
                Op::Sewer(i) => self.tiles[i].sewer = true,
                Op::RailDeck(i, h) => {
                    let style = self.deck_style_now();
                    let month = self.month;
                    let t = &mut self.tiles[i];
                    match t.kind {
                        Kind::Water => {
                            t.kind = Kind::Rail;
                            t.bridge = true;
                        }
                        Kind::Road => t.kind = Kind::Crossing,
                        Kind::Rail | Kind::Crossing => {}
                        _ => {
                            t.kind = Kind::Rail;
                            t.building = None;
                            t.forest = 0.0;
                        }
                    }
                    if t.rail_deck.is_none() || t.deck.is_none() {
                        t.deck_style = style;
                        t.deck_built = month;
                    }
                    t.rail_deck = Some(h);
                }
                Op::Levee(i) => {
                    self.tiles[i].levee = true;
                    self.tiles[i].forest = 0.0;
                }
                Op::Widen(i) => {
                    self.tiles[i].wide = true;
                    self.tiles[i].paved = modern::ASPHALT;
                }
                Op::Freeway(i, f) => {
                    self.tiles[i].freeway = f;
                    self.tiles[i].paved = modern::ASPHALT;
                    self.tiles[i].streetcar = false;
                }
                Op::Bridge(i) => {
                    let t = &mut self.tiles[i];
                    t.kind = Kind::Road;
                    t.bridge = true;
                }
                Op::Deck(i, h) => {
                    let style = self.deck_style_now();
                    let t = &mut self.tiles[i];
                    match t.kind {
                        Kind::Water => {
                            t.kind = Kind::Road;
                            t.bridge = true;
                        }
                        Kind::Rail => t.kind = Kind::Crossing,
                        Kind::Road | Kind::Crossing => {}
                        _ => {
                            t.kind = Kind::Road;
                            t.building = None;
                        }
                    }
                    t.deck = Some(h);
                    t.deck_style = style;
                    t.deck_built = self.month;
                }
            }
        }
        if p.displaced > 0 {
            self.say(&format!(
                "{} displaced {} residents ({} left town); ${:.0} incl. compensation",
                tool.name(),
                p.displaced,
                left,
                p.cost
            ));
        }
        self.fix_joins();
        self.refresh_network();
        p
    }

    /// Tear down a building; residents try to move elsewhere in town.
    /// Returns how many left town.
    fn demolish(&mut self, i: usize) -> u32 {
        let Some(b) = self.tiles[i].building.take() else { return 0 };
        let t = &mut self.tiles[i];
        t.employed = 0;
        t.car_commuters = 0;
        t.eff_jobs = 0;
        if b.kind.zone() != Zone::Res || b.abandoned {
            return 0;
        }
        let mut movers = b.occ as u32;
        let mut vac = self.vacancies(0.15);
        for (j, _) in vac.iter_mut() {
            if movers == 0 {
                break;
            }
            let bj = self.tiles[*j].building.as_mut().unwrap();
            let room = (bj.cap - bj.occ) as u32;
            let k = room.min(movers);
            bj.occ += k as u16;
            movers -= k;
        }
        self.left_between += movers;
        movers
    }

    /// Residential buildings with free units and desirability >= `min`,
    /// most desirable first.
    fn vacancies(&self, min: f32) -> Vec<(usize, f32)> {
        let mut v: Vec<(usize, f32)> = self
            .tiles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let b = t.building.as_ref()?;
                (b.kind.zone() == Zone::Res && !b.abandoned && b.occ < b.cap && t.connected && t.desir >= min)
                    .then_some((i, t.desir))
            })
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    // ------------------------------------------------------------------
    // Network
    // ------------------------------------------------------------------

    /// Recompute which tiles are connected to the outside world.
    pub fn refresh_network(&mut self) {
        self.roads_sync();
        // Building on land clears the woods for good (the hills stay).
        for t in self.tiles.iter_mut() {
            if t.kind != Kind::Empty {
                t.forest = 0.0;
            }
        }
        let rail = self.rail_reach();
        // Road entrances: roads on the map edge, plus depots on a live railway.
        let mut seen = vec![false; N];
        let mut q: Vec<usize> = (0..N)
            .filter(|&i| {
                let k = self.tiles[i].kind;
                (k.is_road() && on_edge(i))
                    || (k == Kind::Depot && rail[i].is_some())
                    || (k.is_road() && neighbors(i).any(|j| self.service_at(j) == Some(SKind::Port)))
            })
            .collect();
        for &i in &q {
            seen[i] = true;
        }
        while let Some(i) = q.pop() {
            for j in neighbors(i) {
                if !seen[j] && self.tiles[j].kind.is_road() {
                    seen[j] = true;
                    q.push(j);
                }
            }
        }
        for i in 0..N {
            let c = if self.tiles[i].kind.is_road() {
                seen[i]
            } else if matches!(self.tiles[i].kind, Kind::Service(_)) {
                self.around(i).into_iter().any(|j| seen[j])
            } else if matches!(self.tiles[i].kind, Kind::Lot(_)) {
                neighbors(i).any(|j| seen[j])
            } else {
                false
            };
            self.tiles[i].connected = c;
        }
        for i in 0..N {
            if let Kind::Annex(a) = self.tiles[i].kind {
                if matches!(self.tiles[a as usize].kind, Kind::Service(_)) {
                    self.tiles[i].connected = self.tiles[a as usize].connected;
                } else {
                    // Its building has gone (a flood took the anchor, say).
                    self.tiles[i] = Tile::new(Kind::Empty);
                }
            }
        }
        // Back fields are worked from the farm in front: farmland links
        // through neighbouring farmland up to three fields from the road.
        for _ in 0..2 {
            let back: Vec<usize> = (0..N)
                .filter(|&i| self.tiles[i].kind == Kind::Lot(Zone::Farm) && !self.tiles[i].connected)
                .filter(|&i| neighbors(i).any(|j| self.tiles[j].kind == Kind::Lot(Zone::Farm) && self.tiles[j].connected))
                .collect();
            for i in back {
                self.tiles[i].connected = true;
            }
        }
    }

    /// BFS over rail from edge tiles; returns the next tile toward the edge
    /// (`Some(self)` for edge tiles) for every rail tile reachable.
    fn rail_reach(&self) -> Vec<Option<usize>> {
        let mut next = vec![None; N];
        let mut q = std::collections::VecDeque::new();
        for i in 0..N {
            if self.tiles[i].kind.is_rail() && on_edge(i) {
                next[i] = Some(i);
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            for j in neighbors(i) {
                if next[j].is_none() && self.tiles[j].kind.is_rail() {
                    next[j] = Some(i);
                    q.push_back(j);
                }
            }
        }
        next
    }

    fn build_net(&mut self) {
        let era2 = self.era2();
        let cs = self.car_share();
        for i in 0..N {
            let t = &self.tiles[i];
            self.net.road[i] = t.kind.is_road() && t.connected;
            self.net.tram[i] = self.net.road[i] && t.streetcar;
            self.net.freeway[i] = if t.kind.is_road() { t.freeway } else { 0 };
            let surf = if t.wide || t.deck.is_some() { modern::ASPHALT } else { t.paved } as usize;
            let worn = 1.0 - wear::WORN_CAPACITY * t.wear;
            let (f, rough) = if era2 && t.kind.is_road() {
                (congestion_factor(t.vol, t.capacity() * modern::SURFACE_CAPACITY[surf] * worn), modern::SURFACE_CAR_COST[surf])
            } else {
                (congestion_factor(t.vol, t.capacity() * worn), 1.0)
            };
            let rough = rough * (1.0 + wear::WORN_CAR_COST * t.wear);
            let level_crossing = t.kind == Kind::Crossing && t.deck.is_none() && t.rail_deck.is_none();
            let crossing = if level_crossing && era2 { CROSSING_DELAY * (cs / 0.7) } else { 0.0 };
            // Hills slow traffic: a steep street costs up to twice the time.
            let climb = 1.0 + (self.grade(i) * 1.4).min(1.0);
            let fast = if t.freeway > 0 && t.kind.is_road() { FREEWAY_SPEED } else { 1.0 };
            self.net.car_cost[i] = CAR_MIN * f * climb * rough * fast + crossing;
            // Streetcars share the lane with cars; they jam with the traffic.
            self.net.ride_cost[i] = RIDE_MIN * f.min(4.0);
        }
    }

    // ------------------------------------------------------------------
    // Monthly simulation
    // ------------------------------------------------------------------

    /// Advance a whole calendar month (every step of it).
    pub fn tick(&mut self) {
        loop {
            self.step();
            if self.substep == 0 || self.collapsed.is_some() {
                break;
            }
        }
    }

    /// One step of play: a new month (everything) when the last one is
    /// done, otherwise settlers and building only.
    pub fn step(&mut self) {
        if self.collapsed.is_some() {
            return;
        }
        if self.substep == 0 {
            self.month_tick();
        } else {
            self.growth_step();
        }
        self.substep = (self.substep + 1) % STEPS_PER_MONTH;
    }

    /// How far through the month play is, 0..1 (before the next step).
    pub fn month_progress(&self) -> f32 {
        ((self.substep + STEPS_PER_MONTH - 1) % STEPS_PER_MONTH) as f32 / STEPS_PER_MONTH as f32
    }

    /// Between months: newcomers move into empty homes and builders put up
    /// what the town needs.
    fn growth_step(&mut self) {
        let mut st = Stats::default();
        self.arrivals(&mut st);
        self.growth();
        self.stats.arrivals += st.arrivals;
        let (mut pop, mut housing) = (0u32, 0u32);
        for t in &self.tiles {
            if let Some(b) = &t.building
                && !b.abandoned
                && matches!(b.kind.zone(), Zone::Res | Zone::Farm)
            {
                pop += b.occ as u32;
                housing += if b.kind.zone() == Zone::Res { b.cap as u32 } else { b.occ as u32 };
            }
        }
        self.stats.pop = pop;
        self.stats.housing = housing;
    }

    fn month_tick(&mut self) {
        self.month += 1;
        // The town as a new decade begins, for the timeline.
        if self.wants_snapshot() {
            let snap = reports::Snapshot::new(self.month, self.population(), VW as u16, &reports::valley_pixels(self));
            self.timeline.push(snap);
        }
        self.era_events();
        self.refresh_network();
        self.build_net();
        let mut st = Stats { month: self.month, ..Stats::default() };
        st.departures = std::mem::take(&mut self.left_between);

        self.update_workplaces();
        self.commute(&mut st);
        self.freight();
        self.compute_services();
        self.compute_sewers();
        self.compute_water();
        self.lot_numbers();
        self.compute_land_value();
        self.migration(&mut st);
        self.growth();
        self.farm_month(&mut st);
        self.farm_crisis();
        self.aging();
        self.levels();
        self.renewal();
        self.densify();
        self.fix_joins();
        self.merge_lots();
        self.spread_blocks();
        self.fires(&mut st);
        self.floods();
        self.water_month();
        self.sewage_month();
        self.modern_month();
        self.bridges_age();
        self.wear_month();
        self.epidemics(&mut st);
        self.budget(&mut st);
        self.finance_month();
        self.offers();
        self.finish_stats(&mut st);
        self.record_month();
        self.check_collapse();
    }

    fn era_events(&mut self) {
        let (y, m) = (self.year(), self.month % 12);
        if m == 0 && y == WARN_YEAR {
            self.say("Motorcars are coming. By 1915 they'll crowd narrow streets and trucks will take freight from the railway.");
        }
        if m == 0 && y == SHIFT_YEAR - 1 {
            self.say("One year until the motor age. Think about which streets can be widened.");
        }
        if m == 0 && y == POSTWAR_YEAR {
            self.say("1945: the postwar boom. Families want houses, cars and wide roads; radio dispatch, school buses and antibiotics make every service of 1915 look old. More land can be annexed.");
        }
        if m == 0 && y == FREEWAY_YEAR {
            self.say("1956: the highway act. New tool: Expressway (=), a limited-access road on a viaduct that carries ten times a wide street. Cars get on and off only at its ends and where it crosses a wide road; elsewhere it cuts the streets it crosses. Dear to build and keep up.");
        }
        if m == 0 && y == MODERN_YEAR {
            self.say("1970: the modern city. Computer dispatch, paramedics, open-plan schools and municipal pools; whatever the town hasn't kept up is a generation further behind.");
        }
        if m == 0 && y == EDGE_YEAR {
            self.say("1985: the edge city. Malls and office parks on the bypass; magnet schools with computer labs, regional medical centres and sports complexes. Main street empties if a mall opens nearby.");
        }
        if m == 0 && y == RETURN_YEAR {
            self.say("2000: the return to town. Online shopping hollows out the malls; people want walkable centres, greenways and STEM schools. Dead malls can be redeveloped (use the Mall tool on one). No limit on annexing land but the price.");
        }
        if m == 0 && y == 2008 {
            self.say("2008: the banks fail again. A deep recession: jobs and taxes fall for two years.");
        }
        if m == 0 && y == SHIFT_YEAR {
            self.say("1915: the motor age. Car ownership climbs; trucks replace rail freight. New tools: Widen road, Parking lot, Remove rail.");
        }
        if m == 0 && y == SHIFT_YEAR + 5 {
            self.say("Households want detached houses and somewhere to park. Old rowhouses and shops without parking are losing tenants.");
        }
    }

    /// Effective jobs at each workplace: mills need freight, shops need customers.
    fn update_workplaces(&mut self) {
        let econ = self.economy();
        let ts = self.truck_share();
        let rail = self.rail_reach();
        let depots: Vec<usize> =
            (0..N).filter(|&i| self.tiles[i].kind == Kind::Depot && rail[i].is_some() && self.tiles[i].connected).collect();
        let ports = self.ports();
        // Truck exits: road tiles connected to a road on the map edge.
        let mut edge_road = vec![false; N];
        let mut q: Vec<usize> = (0..N).filter(|&i| self.tiles[i].kind.is_road() && on_edge(i)).collect();
        for &i in &q {
            edge_road[i] = true;
        }
        while let Some(i) = q.pop() {
            for j in neighbors(i) {
                if !edge_road[j] && self.tiles[j].kind.is_road() {
                    edge_road[j] = true;
                    q.push(j);
                }
            }
        }
        for i in 0..N {
            if let Kind::Service(s) = self.tiles[i].kind {
                let jobs = if s == SKind::Mall { self.mall_jobs() } else { s.staff() };
                self.tiles[i].eff_jobs = if self.tiles[i].connected { jobs } else { 0 };
                continue;
            }
            let Some(b) = &self.tiles[i].building else {
                self.tiles[i].eff_jobs = 0;
                continue;
            };
            if b.abandoned {
                self.tiles[i].eff_jobs = 0;
                continue;
            }
            match b.kind.zone() {
                Zone::Ind => {
                    let connected = self.tiles[i].connected;
                    let rail_ok = connected && depots.iter().any(|&d| manhattan(d, i) <= 6);
                    let port_ok = connected && ports.iter().any(|&d| manhattan(d, i) <= 6);
                    let road_ok = connected && self.frontage(i).any(|j| edge_road[j]);
                    // Shipping holds up better than rail freight once trucks arrive.
                    let f = (if rail_ok { 1.0 - 0.5 * ts } else { 0.0 })
                        .max(if port_ok { 1.0 - 0.2 * ts } else { 0.0 })
                        .max(if road_ok { ts } else { 0.0 });
                    let b = self.tiles[i].building.as_ref().unwrap();
                    let jobs = b.cap as f32 * f * (0.5 + 0.5 * b.condition) * econ;
                    self.tiles[i].freight = f;
                    self.tiles[i].eff_jobs = jobs.round() as u16;
                }
                Zone::Com => {
                    let (mut people, mut shops) = (0.0f32, 0.0f32);
                    for (j, _) in within(i, 8) {
                        if let Some(bj) = &self.tiles[j].building {
                            match bj.kind.zone() {
                                Zone::Res => people += bj.occ as f32,
                                Zone::Com if !bj.abandoned && bj.kind.is_shop() => shops += bj.cap as f32,
                                _ => {}
                            }
                        }
                    }
                    if ports.iter().any(|&d| manhattan(d, i) <= 8) {
                        people += 150.0; // sailors, travellers and trade
                    }
                    // Market day: farm families come to town to shop.
                    people += self.farm_shoppers(i);
                    let b = self.tiles[i].building.as_ref().unwrap();
                    if b.kind == BKind::Office {
                        // Offices serve the region, not the street.
                        let jobs = if self.tiles[i].connected { b.cap as f32 * (0.5 + 0.5 * b.condition) * econ } else { 0.0 };
                        self.tiles[i].eff_jobs = jobs.round() as u16;
                        continue;
                    }
                    let demand = (people / (shops * 5.0).max(1.0)).min(1.0) * econ;
                    let appeal = (0.4 + self.tiles[i].desir).clamp(0.0, 1.0);
                    let jobs = if self.tiles[i].connected { b.cap as f32 * demand * appeal } else { 0.0 };
                    self.tiles[i].eff_jobs = jobs.round() as u16;
                }
                Zone::Res => {}
                // Farm families work their own land.
                Zone::Farm => self.tiles[i].eff_jobs = 0,
            }
        }
    }

    /// Match residents to jobs over the network and load the links.
    fn commute(&mut self, st: &mut Stats) {
        let era2 = self.era2();
        let cs = self.car_share();
        let mut open: Vec<u16> = self.tiles.iter().map(|t| t.eff_jobs).collect();
        let parking: Vec<bool> = (0..N)
            .map(|i| era2 && self.tiles[i].eff_jobs > 0 && self.has_parking_near(i))
            .collect();
        let mut homes: Vec<usize> = (0..N)
            .filter(|&i| {
                let t = &self.tiles[i];
                t.connected && t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res && b.occ > 0)
            })
            .collect();
        self.shuffle(&mut homes);
        let mut new_vol = vec![0.0f32; N];
        let mut riders = vec![0.0f32; N];
        let mut walkers = vec![0.0f32; N];
        let mut commute_total = 0.0f32;

        for &h in &homes {
            let workers = self.tiles[h].building.as_ref().unwrap().occ as u32;
            let owners = self.sround(workers as f32 * cs).min(workers);
            let mut rem = [workers - owners, owners]; // [no car, car owners]
            let mut seeds = Vec::new();
            for j in neighbors(h) {
                if self.net.road[j] {
                    seeds.push((j, WALK, 0.5));
                    if owners > 0 {
                        seeds.push((j, CAR, 0.5));
                    }
                }
            }
            // (state, count, minutes, used car)
            let mut got: Vec<(usize, u32, f32, bool)> = Vec::new();
            self.search.run(&self.net, &seeds, COMMUTE_BUDGET, |tile, mode, t| {
                for j in neighbors(tile) {
                    let j = if let Kind::Annex(a) = self.tiles[j].kind { a as usize } else { j };
                    if open[j] == 0 {
                        continue; // homes have no open jobs
                    }
                    if mode == CAR {
                        let tt = t + if parking[j] || !era2 { 0.0 } else { PARKING_PENALTY };
                        if tt > COMMUTE_BUDGET || rem[1] == 0 {
                            continue;
                        }
                        let k = rem[1].min(open[j] as u32);
                        rem[1] -= k;
                        open[j] -= k as u16;
                        got.push((tile * MODES + mode, k, tt, true));
                    } else {
                        for c in 0..2 {
                            let k = rem[c].min(open[j] as u32);
                            if k > 0 {
                                rem[c] -= k;
                                open[j] -= k as u16;
                                got.push((tile * MODES + mode, k, t, false));
                            }
                        }
                    }
                }
                rem[0] + rem[1] > 0
            });
            let (mut employed, mut cars, mut minutes) = (0u32, 0u32, 0.0f32);
            for &(s, k, t, car) in &got {
                employed += k;
                minutes += t * k as f32;
                let mut rode = false;
                self.search.trace(s, |tile, mode| match mode {
                    CAR => new_vol[tile] += k as f32,
                    RIDE => {
                        riders[tile] += k as f32;
                        rode = true;
                    }
                    _ => {
                        new_vol[tile] += k as f32 * 0.02;
                        walkers[tile] += k as f32;
                    }
                });
                if car {
                    cars += k;
                    st.car_trips += k;
                } else if rode {
                    st.transit_trips += k;
                } else {
                    st.walk_trips += k;
                }
            }
            commute_total += minutes;
            let t = &mut self.tiles[h];
            t.employed = employed as u16;
            t.car_commuters = cars as u16;
            t.commute = if employed > 0 { minutes / employed as f32 } else { 0.0 };
        }
        for i in 0..N {
            let t = &mut self.tiles[i];
            if t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res) && !homes.contains(&i) {
                t.employed = 0;
                t.car_commuters = 0;
                t.commute = 0.0;
            }
            if let Some(b) = t.building.as_mut()
                && !matches!(b.kind.zone(), Zone::Res | Zone::Farm)
            {
                b.occ = t.eff_jobs - open[i];
            }
            if matches!(t.kind, Kind::Service(_)) {
                t.staff = t.eff_jobs - open[i];
            }
        }
        // Federal relief: public-works jobs for the unemployed.
        if self.relief_until.is_some_and(|m| self.month < m) {
            let mut left = RELIEF_JOBS;
            for &h in &homes {
                if left == 0 {
                    break;
                }
                let t = &mut self.tiles[h];
                let occ = t.building.as_ref().map(|b| b.occ).unwrap_or(0);
                let k = occ.saturating_sub(t.employed).min(left);
                t.employed += k;
                left -= k;
            }
        }
        // Landmark employers pay better: they hire away from ordinary mills
        // and shops nearby until they're staffed.
        for l in 0..N {
            let Kind::Service(s) = self.tiles[l].kind else { continue };
            if !s.landmark() || !self.tiles[l].connected {
                continue;
            }
            let mut want = self.tiles[l].eff_jobs.saturating_sub(self.tiles[l].staff);
            if want == 0 {
                continue;
            }
            let mut from: Vec<usize> = within(l, 15)
                .map(|(j, _)| j)
                .filter(|&j| self.tiles[j].building.as_ref().is_some_and(|b| !matches!(b.kind.zone(), Zone::Res | Zone::Farm) && b.occ > 0))
                .collect();
            from.sort_by_key(|&j| manhattan(j, l));
            for j in from {
                if want == 0 {
                    break;
                }
                let b = self.tiles[j].building.as_mut().unwrap();
                let k = b.occ.min(want);
                b.occ -= k;
                want -= k;
                self.tiles[l].staff += k;
            }
        }
        // Trucks: workplaces ship freight by road to the map edge.
        let ts = self.truck_share();
        if ts > 0.0 {
            let seeds: Vec<(usize, usize, f32)> =
                (0..N).filter(|&i| on_edge(i) && self.net.road[i]).map(|i| (i, CAR, 0.0)).collect();
            self.search.run(&self.net, &seeds, 1e6, |_, _, _| true);
            for i in 0..N {
                let Some(b) = &self.tiles[i].building else { continue };
                if b.kind.zone() == Zone::Res || b.occ == 0 {
                    continue;
                }
                let trucks = b.occ as f32 * if b.kind.zone() == Zone::Ind { 0.2 } else { 0.06 } * ts;
                let best = neighbors(i)
                    .map(|j| j * MODES + CAR)
                    .min_by(|&a, &b| self.search.dist(a).total_cmp(&self.search.dist(b)));
                if let Some(s) = best
                    && self.search.dist(s).is_finite()
                {
                    self.search.trace(s, |tile, _| new_vol[tile] += trucks * 1.5);
                }
            }
        }
        for i in 0..N {
            let t = &mut self.tiles[i];
            if t.kind.is_road() {
                t.vol = 0.5 * t.vol + 0.5 * new_vol[i];
                t.riders = riders[i];
                t.walkers = walkers[i];
            } else if t.kind != Kind::Rail {
                t.vol = 0.0;
                t.riders = 0.0;
                t.walkers = 0.0;
            }
        }
        let emp: u32 = homes.iter().map(|&h| self.tiles[h].employed as u32).sum();
        st.avg_commute = if emp > 0 { commute_total / emp as f32 } else { 0.0 };
    }

    /// Rail freight from mills to the edge (for the traffic overlay and soot).
    fn freight(&mut self) {
        let rail = self.rail_reach();
        let ts = self.truck_share();
        for t in self.tiles.iter_mut().filter(|t| t.kind == Kind::Rail) {
            t.vol *= 0.5;
        }
        let depots: Vec<usize> = (0..N)
            .filter(|&i| (self.tiles[i].kind == Kind::Depot && rail[i].is_some()) || self.tiles[i].kind == Kind::Service(SKind::RailYard))
            .collect();
        for i in 0..N {
            let Some(b) = &self.tiles[i].building else { continue };
            if b.kind.zone() != Zone::Ind || b.occ == 0 {
                continue;
            }
            let tons = b.occ as f32 * (1.0 - ts) * 0.5;
            let Some(&d) = depots.iter().filter(|&&d| manhattan(d, i) <= 6).min_by_key(|&&d| manhattan(d, i)) else {
                continue;
            };
            let mut c = d;
            let mut guard = 0;
            while let Some(n) = rail[c] {
                if self.tiles[c].kind == Kind::Rail {
                    self.tiles[c].vol += tons * 0.5;
                }
                if n == c || guard > N {
                    break;
                }
                c = n;
                guard += 1;
            }
        }
    }

    /// Access, pollution, congestion, crime and desirability for every lot.
    fn lot_numbers(&mut self) {
        let (_, food_share, food_matters) = self.food();
        let backward = self.backwardness();
        let tax_pts = self.tax_felt();
        let mall_list = self.malls();
        let era2 = self.era2();
        let cs = self.car_share();
        // Access field: time from any home to the nearest workplace and back.
        let job_seeds: Vec<(usize, usize, f32)> = (0..N)
            .filter(|&i| self.tiles[i].eff_jobs > 0)
            .flat_map(|i| neighbors(i).filter(|&j| self.net.road[j]).collect::<Vec<_>>())
            .flat_map(|j| [(j, WALK, 0.5), (j, CAR, 0.5)])
            .collect();
        let home_seeds: Vec<(usize, usize, f32)> = (0..N)
            .filter(|&i| self.tiles[i].building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res && b.occ > 0))
            .flat_map(|i| neighbors(i).filter(|&j| self.net.road[j]).collect::<Vec<_>>())
            .flat_map(|j| [(j, WALK, 0.5), (j, CAR, 0.5)])
            .collect();
        let mut to_jobs = vec![f32::INFINITY; N];
        let mut to_homes = vec![f32::INFINITY; N];
        for (seeds, out) in [(&job_seeds, &mut to_jobs), (&home_seeds, &mut to_homes)] {
            if seeds.is_empty() {
                continue;
            }
            self.search.run(&self.net, seeds, COMMUTE_BUDGET, |_, _, _| true);
            for (i, o) in out.iter_mut().enumerate() {
                if !self.net.road[i] {
                    continue;
                }
                let tt = self.search.transit_dist(i);
                let tc = self.search.dist(i * MODES + CAR);
                *o = if cs > 0.0 { (1.0 - cs) * tt.min(1e3) + cs * tt.min(tc).min(1e3) } else { tt };
            }
        }

        // Pollution from mills, rail freight and (era 2) motor traffic.
        let mut poll = vec![0.0f32; N];
        for i in 0..N {
            let t = &self.tiles[i];
            if let Some(b) = &t.building
                && b.kind.zone() == Zone::Ind
                && b.occ > 0
            {
                let s = b.occ as f32 / 40.0 * 0.35;
                for (j, d) in within(i, 5) {
                    poll[j] += s * (1.0 - d as f32 / 6.0);
                }
            }
            if t.kind == Kind::Service(SKind::SteelWorks) && t.staff > 0 {
                let s = 1.1 * (0.4 + 0.6 * t.staff as f32 / SKind::SteelWorks.staff() as f32); // furnaces run regardless
                for (j, d) in within(i, 7) {
                    poll[j] += s * (1.0 - d as f32 / 8.0);
                }
            }
            if t.kind == Kind::Rail && t.vol > 0.5 {
                for j in neighbors(i) {
                    poll[j] += 0.05;
                }
            }
            if era2 && t.kind.is_road() && t.vol > 1.0 {
                let s = 0.12 * (t.vol / t.capacity()).min(2.0);
                for j in neighbors(i) {
                    poll[j] += s;
                }
            }
        }

        self.update_crime();
        // Low land the river reaches in an ordinary spring flood.
        let plain = self.floodplain(floods::FLOOD_REACH, 0.0);
        let near_water: Vec<bool> = (0..N).map(|i| within(i, 2).any(|(j, _)| self.tiles[j].kind == Kind::Water && !self.tiles[j].bridge)).collect();

        for i in 0..N {
            let Some(zone) = self.tiles[i].zone() else {
                let t = &mut self.tiles[i];
                t.pollution = poll[i].min(1.0);
                continue;
            };
            let connected = self.tiles[i].connected;
            let front: Vec<usize> = self.frontage(i).collect();
            let t_best = match zone {
                Zone::Res => front.iter().map(|&j| to_jobs[j]).fold(f32::INFINITY, f32::min),
                _ => front.iter().map(|&j| to_homes[j]).fold(f32::INFINITY, f32::min),
            };
            let mut access = if connected { (1.0 - t_best / COMMUTE_BUDGET).clamp(0.0, 1.0) } else { 0.0 };
            let worst_jam = front.iter().map(|&j| self.tiles[j].congestion_factor()).fold(1.0, f32::max);
            let congestion = ((worst_jam - 1.0) / 3.0).clamp(0.0, 1.0) * 0.3;
            let tram = front.iter().any(|&j| self.tiles[j].streetcar);
            let parking = self.has_parking_near(i);
            let (mut w, mut c) = (0.0f32, 0.0f32);
            for (j, d) in within(i, 3) {
                if self.tiles[j].building.is_some() {
                    let wt = 1.0 / (1.0 + d as f32);
                    w += wt;
                    c += wt * self.tiles[j].crime_level;
                }
            }
            let crime = if w > 0.0 { c / w } else { 0.0 };

            let t = &self.tiles[i];
            let (cond, occ_emp) = match &t.building {
                Some(b) => {
                    let emp = if zone == Zone::Res && b.occ > 0 { t.employed as f32 / b.occ as f32 } else { 1.0 };
                    (b.condition, emp)
                }
                None => (1.0, 1.0),
            };
            if zone == Zone::Res && t.building.as_ref().is_some_and(|b| b.occ > 0) {
                access = 0.5 * access + 0.5 * occ_emp * (connected as u8 as f32);
            }
            if zone == Zone::Ind {
                access *= 0.3 + 0.7 * t.freight;
            }
            let pollution = poll[i].min(1.0);
            let mut d = 0.2 + 0.35 * access + 0.25 * cond - 0.6 * pollution - congestion - 0.6 * crime;
            // Services: safety, fire protection, schools (once families expect them), a college nearby.
            // From the war on, families choose where to live by the schools.
            let school_matters = ((self.year_f() - services::SCHOOL_YEAR as f32) / 15.0).clamp(0.0, 1.0)
                * (1.0 + 0.6 * ((self.year_f() - POSTWAR_YEAR as f32) / 40.0).clamp(0.0, 1.0));
            d += 0.05 * t.police + 0.03 * t.fire_cov + 0.08 * t.college;
            d += 0.12 * t.park + t.landmark + 0.03 * t.health;
            d -= TAX_DESIRABILITY * (tax_pts - BASE_TAX_PCT); // high taxes drive people off (as they're felt)
            if t.sick > 0 {
                d -= 0.15;
            }
            if zone == Zone::Res {
                d += 0.10 * school_matters * t.school;
                if t.building.as_ref().is_some_and(|b| b.kind == BKind::Detached) && t.school < 0.3 {
                    d -= 0.06 * school_matters;
                }
            }
            if tram && !era2 {
                d += 0.08;
            }
            // The street out front: paved streets are cleaner in the horse
            // age; in the motor age dirt and setts are a nuisance.
            // Potholes and ruts out front.
            d -= wear::WORN_DESIR * self.frontage_wear(i);
            // Malls drain main street; dead ones blight; town centres lift.
            if !mall_list.is_empty() {
                d += self.mall_desir(i, &mall_list);
            }
            if let Some(surf) = self.frontage_surface(i) {
                if era2 {
                    d -= modern::SURFACE_DESIR[surf as usize] * (cs / 0.7).min(1.0);
                } else if surf >= modern::SETTS {
                    d += 0.02;
                }
            }
            if era2 {
                let strength = cs / 0.7;
                match t.building.as_ref().map(|b| b.kind) {
                    Some(k) if k.car_obsolete() => d -= strength * if parking { 0.04 } else { 0.22 },
                    Some(BKind::Detached) => d += 0.05,
                    Some(BKind::Cottage) => d += 0.03, // a yard with room for the car
                    Some(BKind::Store) if !parking => d -= 0.1 * strength,
                    _ => {}
                }
            }
            if zone == Zone::Ind {
                d += 0.5 * pollution; // mills don't mind each other's smoke
            }
            if zone == Zone::Res {
                // A view: homes up the hillside or by the water are sought after.
                d += floods::VIEW_HILL * (self.ground(i) / 2.0).min(1.0);
                if near_water[i] {
                    d += floods::VIEW_WATER;
                }
            }
            // A town that has fallen behind the times loses families and trade.
            if matches!(zone, Zone::Res | Zone::Com) {
                d -= modern::BACKWARD_DESIR * backward;
            }
            // Food brought in dear by rail while the farms can't feed the town.
            if zone == Zone::Res {
                d -= farms::FOOD_PENALTY * (1.0 - food_share) * food_matters;
            }
            // Piped water sells a house; by the motor age people expect it.
            d += 0.05 * t.water;
            if era2 && zone == Zone::Res {
                d -= 0.05 * (1.0 - t.water);
            }
            if plain[i] > 0 && self.floods_total > 0 {
                // Once the river has risen, people remember where it went.
                d -= floods::FLOODPLAIN_PENALTY;
            }
            let t = &mut self.tiles[i];
            t.access = access;
            t.pollution = pollution;
            t.congestion = congestion;
            t.crime = crime;
            t.desir = d.clamp(0.0, 1.0);
        }
    }

    /// People leave, move within town, and arrive.
    fn migration(&mut self, st: &mut Stats) {
        // Departures: unemployment, undesirable homes, high taxes.
        let tax_leave = self.tax_leave();
        for i in 0..N {
            let t = &self.tiles[i];
            let Some(b) = &t.building else { continue };
            if b.kind.zone() != Zone::Res || b.occ == 0 {
                continue;
            }
            let unemployed = (b.occ - t.employed.min(b.occ)) as f32;
            let leave_rate = if t.desir < 0.3 { (0.3 - t.desir) * 0.5 } else { 0.0 };
            let x = unemployed * 0.06 + b.occ as f32 * (leave_rate + tax_leave);
            let occ = b.occ;
            let k = self.sround(x).min(occ as u32) as u16;
            self.tiles[i].building.as_mut().unwrap().occ -= k;
            st.departures += k as u32;
        }
        // Moves within town: residents of poor buildings take better vacancies.
        let mut vac = self.vacancies(0.3);
        if let Some(&(_, top)) = vac.first() {
            for i in 0..N {
                let d = self.tiles[i].desir;
                let Some(b) = &self.tiles[i].building else { continue };
                if b.kind.zone() != Zone::Res || b.occ == 0 || d > top - 0.2 {
                    continue;
                }
                let occ = b.occ;
                let mut k = self.sround(occ as f32 * 0.05) as u16;
                for (j, dj) in vac.iter_mut() {
                    if k == 0 || *dj < d + 0.2 {
                        break;
                    }
                    if *j == i {
                        continue;
                    }
                    let bj = self.tiles[*j].building.as_mut().unwrap();
                    let m = (bj.cap - bj.occ).min(k);
                    bj.occ += m;
                    k -= m;
                    self.tiles[i].building.as_mut().unwrap().occ -= m;
                }
            }
        }
        self.arrivals(st);
    }

    /// Settlers plus people drawn by open jobs take the best vacancies; the
    /// rest become demand for new housing.
    fn arrivals(&mut self, st: &mut Stats) {
        let vac = self.vacancies(0.3);
        let pop = self.population() as f32;
        let jobs: f32 = self.tiles.iter().map(|t| t.eff_jobs as f32).sum();
        let employed: f32 = self.tiles.iter().map(|t| t.employed as f32).sum();
        let open = jobs - employed;
        let unemployed = pop - employed;
        let pull = ((open - unemployed) * 0.15).max(0.0);
        let colleges = self
            .tiles
            .iter()
            .filter(|t| t.kind == Kind::Service(SKind::College) && t.staff > 0)
            .count() as f32;
        let base = (if self.year() < 1895 { 8.0 } else { 3.0 } + self.baby_boom() + 3.0 * colleges) * self.economy();
        // A town grows in proportion to its size: children grow up and
        // stay, relatives follow, and a pleasant town draws more. The rate
        // is the era's (see `town_growth_rate`), scaled by how much people
        // like their homes here.
        let (mut desir, mut homes) = (0.0f32, 0.0f32);
        for t in &self.tiles {
            if let Some(b) = &t.building
                && b.kind.zone() == Zone::Res
                && b.occ > 0
            {
                desir += t.desir * b.occ as f32;
                homes += b.occ as f32;
            }
        }
        let appeal = if homes > 0.0 { (desir / homes / APPEAL_NORM).clamp(0.3, 1.5) } else { 1.0 };
        let scaled = pop * self.town_growth_rate() * appeal * self.economy() / (12.0 * (STEPS_PER_MONTH - 1) as f32);
        let mut arrivals = self.sround((base + scaled + pull) * self.tax_draw());
        st.arrivals += arrivals;
        for (j, _) in vac {
            if arrivals == 0 {
                break;
            }
            let b = self.tiles[j].building.as_mut().unwrap();
            let m = (b.cap - b.occ).min(arrivals as u16);
            b.occ += m;
            arrivals -= m as u32;
        }
        // Unhoused arrivals become demand for new housing.
        self.housing_demand = self.housing_demand * 0.7 + arrivals as f32;
    }

    /// Empty zoned lots sprout buildings when reachable and in demand.
    fn growth(&mut self) {
        // New buildings take up the motor-age style gradually after 1913.
        let motor_p = ((self.year_f() - 1913.0) / 7.0).clamp(0.0, 1.0);
        let mut lots: Vec<usize> = (0..N)
            .filter(|&i| {
                let t = &self.tiles[i];
                matches!(t.kind, Kind::Lot(_)) && t.building.is_none() && t.joined.is_none() && t.connected && t.burn == 0
            })
            .collect();
        if lots.is_empty() {
            return;
        }
        self.shuffle(&mut lots);
        let pop = self.population() as f32;
        let employed: f32 = self.tiles.iter().map(|t| t.employed as f32).sum();
        let jobs: f32 = self.tiles.iter().map(|t| t.eff_jobs as f32).sum();
        let ind_jobs: f32 = self
            .tiles
            .iter()
            .filter(|t| t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Ind))
            .map(|t| t.eff_jobs as f32)
            .sum();
        let com_cap: f32 = self
            .tiles
            .iter()
            .filter_map(|t| t.building.as_ref())
            .filter(|b| b.kind.is_shop() && !b.abandoned)
            .map(|b| b.cap as f32)
            .sum();
        let open = jobs - employed;
        let mut res_n = (self.housing_demand / 5.0).ceil() as i32;
        let mut ind_n = (((pop - employed) + 20.0 + pop * 0.05 - open) / 40.0).ceil() as i32;
        if ind_jobs > pop * 1.3 + 40.0 {
            ind_n = 0;
        }
        let mut com_n = ((pop * 0.12 - com_cap) / 10.0).ceil() as i32;
        let mut off_n = (self.office_need() / merge::BIG_CAP).ceil() as i32;
        let ts = self.truck_share();
        let rail = self.rail_reach();
        let depots: Vec<usize> = (0..N)
            .filter(|&i| (self.tiles[i].kind == Kind::Depot && rail[i].is_some()) || self.tiles[i].kind == Kind::Service(SKind::RailYard))
            .collect();
        let ports = self.ports();

        for i in lots {
            // Taken this month by a tower or office block.
            if self.tiles[i].building.is_some() || self.tiles[i].joined.is_some() {
                continue;
            }
            let zone = self.tiles[i].zone().unwrap();
            if self.rand() > 0.35 {
                continue;
            }
            let era2 = self.rand() < motor_p;
            let kind = match zone {
                Zone::Res if res_n > 0 => {
                    res_n -= 1;
                    // No density zoning: the land's value decides.
                    self.home_for(i, era2)
                }
                Zone::Ind if ind_n > 0 => {
                    let rail_ok = depots.iter().chain(ports.iter()).any(|&d| manhattan(d, i) <= 6);
                    if !rail_ok && ts < 0.3 {
                        continue; // mills need the railway
                    }
                    ind_n -= 1;
                    if era2 { BKind::Factory } else { BKind::Mill }
                }
                Zone::Com if off_n > 0 && self.tiles[i].land_value >= density::LV_OFFICE => {
                    off_n -= 1;
                    BKind::Office
                }
                Zone::Com if com_n > 0 => {
                    com_n -= 1;
                    if era2 { BKind::Store } else { BKind::Shop }
                }
                // Settlers take up farmland along the roads; fewer once the
                // tractor makes farming a business of few hands.
                Zone::Farm => {
                    if self.rand() > if self.year() < 1915 { 0.6 } else { 0.3 } {
                        continue;
                    }
                    BKind::Farm
                }
                _ => continue,
            };
            // Towers and offices need a block of four lots; with none to
            // be had, something that fits one lot goes up instead.
            let mut kind = kind;
            if merge::big(kind) {
                if self.build_block(i, kind) {
                    continue;
                }
                kind = if kind == BKind::Office {
                    BKind::Store
                } else if self.era() >= Era::Postwar {
                    BKind::Garden
                } else {
                    BKind::Apartment
                };
            }
            if zone == Zone::Res {
                self.housing_demand = (self.housing_demand - kind.capacity() as f32).max(0.0);
            }
            let mut b = Building::new(kind);
            b.style = self.style_now();
            if kind == BKind::Cottage && self.suburb_site(i) {
                b.suburb = true;
                b.cap = density::SUBURB_CAP;
                if !self.suburb_said {
                    self.suburb_said = true;
                    let (x, y) = (i % W, i / W);
                    self.say(&format!(
                        "A streetcar suburb is starting at ({x},{y}): clerks and their families build roomy houses on quiet lots out along the line and ride the cars in to work."
                    ));
                }
            }
            if kind == BKind::Farm {
                b.occ = 1; // hands come month by month
            }
            self.tiles[i].building = Some(b);
        }
    }

    /// Condition: age wears buildings down, rents pay for upkeep, empty
    /// buildings rot.
    fn aging(&mut self) {
        let era2 = self.era2();
        let mut abandoned = 0;
        for t in self.tiles.iter_mut() {
            let desir = t.desir;
            let crime = t.crime_level;
            let Some(b) = t.building.as_mut() else { continue };
            if b.abandoned {
                continue;
            }
            b.age_months += 1;
            let occ = b.occupancy();
            let mut dc = -0.0012 + 0.0016 * occ * (0.4 + desir) - 0.003 * crime; // vandalism
            if era2 && b.kind.era() == Era::Rail {
                dc -= 0.0006; // old fabric: costlier to keep up, and fewer want to
            }
            if b.occ == 0 && b.age_months > 6 {
                dc -= 0.006;
            }
            b.condition = (b.condition + dc).clamp(0.0, 1.0);
            if b.condition < 0.08 && b.occ == 0 {
                b.abandoned = true;
                abandoned += 1;
            }
        }
        if abandoned > 0 {
            self.say(&format!("{abandoned} building(s) abandoned and boarded up"));
        }
    }

    /// The world's current era: the motor age from 1915.
    pub fn era(&self) -> Era {
        match self.year() {
            y if y >= RETURN_YEAR => Era::Return,
            y if y >= EDGE_YEAR => Era::Edge,
            y if y >= MODERN_YEAR => Era::Modern,
            y if y >= POSTWAR_YEAR => Era::Postwar,
            y if y >= SHIFT_YEAR => Era::Motor,
            _ => Era::Rail,
        }
    }

    /// A lot that works in the motor age: it fronts a wide road or has a
    /// parking lot within three tiles.
    pub fn car_ready(&self, i: usize) -> bool {
        self.frontage(i).any(|j| self.tiles[j].wide)
            || within(i, 3).any(|(j, _)| self.tiles[j].kind == Kind::Parking)
    }

    /// Send every save and load in this process to `dir` instead of the
    /// player's folder. Scripted runs (the selftest, screenshots, videos)
    /// call this so they never touch a real save.
    pub fn redirect_saves(dir: std::path::PathBuf) {
        *SAVE_DIR.lock().unwrap() = Some(dir);
    }

    /// The folder saves live in: the redirect if there is one, else
    /// `$ERA_SHIFT_SAVE_DIR`, else `$XDG_DATA_HOME/era-shift` (or
    /// `~/.local/share/era-shift`).
    pub fn save_dir() -> std::path::PathBuf {
        if let Some(d) = SAVE_DIR.lock().unwrap().clone() {
            return d;
        }
        if let Some(d) = std::env::var_os("ERA_SHIFT_SAVE_DIR") {
            return d.into();
        }
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        base.join("era-shift")
    }

    /// Save the whole town as JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("world serialises")
    }

    /// Load a town saved with `to_json`.
    pub fn from_json(s: &str) -> Result<World, String> {
        let mut w: World = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if w.tiles.len() == VW * VH {
            w.widen_old_map();
        } else if w.tiles.len() != N {
            return Err(format!("a map of {} tiles isn't one this game knows", w.tiles.len()));
        }
        w.refresh_network();
        w.build_net();
        w.bodies = w.water_bodies();
        let sewered: Vec<bool> = w.tiles.iter().map(|t| t.sewered).collect();
        w.compute_sewers();
        for (t, s) in w.tiles.iter_mut().zip(sewered) {
            t.sewered = s;
        }
        Ok(w)
    }

    /// A save from the 64x64 map: its valley becomes the middle of the
    /// bigger map. Sea, rivers, the railway and roads that ran off the old
    /// edge run on to the new one; the hills and woods at the old edge carry
    /// on outward.
    fn widen_old_map(&mut self) {
        let old = std::mem::take(&mut self.tiles);
        let vat = |x: usize, y: usize| y * VW + x;
        let remap = |i: usize| idx(i % VW + OX, i / VW + OY);
        let mut tiles: Vec<Tile> = (0..N).map(|_| Tile::new(Kind::Empty)).collect();
        for y in 0..H {
            for x in 0..W {
                let (vx, vy) = (x as i32 - OX as i32, y as i32 - OY as i32);
                let inside_x = (0..VW as i32).contains(&vx);
                let inside_y = (0..VH as i32).contains(&vy);
                let (cx, cy) = (vx.clamp(0, VW as i32 - 1) as usize, vy.clamp(0, VH as i32 - 1) as usize);
                let src = &old[vat(cx, cy)];
                let t = &mut tiles[idx(x, y)];
                if inside_x && inside_y {
                    *t = src.clone();
                    if let Some(b) = t.building.as_mut()
                        && let Some((st, m)) = b.crew
                    {
                        b.crew = Some((remap(st as usize) as u32, m));
                    }
                    if let Kind::Annex(a) = t.kind {
                        t.kind = Kind::Annex(remap(a as usize) as u16);
                    }
                    continue;
                }
                // Lines carry straight on; corners take only water.
                let straight = inside_x || inside_y;
                t.kind = match src.kind {
                    Kind::Water => Kind::Water,
                    Kind::Rail | Kind::Crossing | Kind::Depot if straight && src.kind != Kind::Depot => Kind::Rail,
                    k if straight && k.is_road() && k != Kind::Depot => Kind::Road,
                    _ => Kind::Empty,
                };
                t.river = src.river && t.kind == Kind::Water;
                if t.kind == Kind::Empty {
                    t.elev = src.elev;
                    t.forest = src.forest.max(0.3 * (1.0 - src.elev / 4.0));
                }
            }
        }
        self.tiles = tiles;
        if let Some(o) = self.offer.as_mut() {
            o.site = remap(o.site);
        }
        // Parcels: the old 4x4 sit in the middle of the new grid.
        let old_owned = std::mem::take(&mut self.owned);
        let (opw, oph) = (VW / land::PARCEL, VH / land::PARCEL);
        self.owned = vec![false; land::PW * land::PH];
        for py in 0..oph {
            for px in 0..opw {
                let own = old_owned.get(py * opw + px).copied().unwrap_or(true);
                self.owned[(py + OY / land::PARCEL) * land::PW + px + OX / land::PARCEL] = own;
            }
        }
    }

    /// One line on a building's era and level, and what it's waiting for.
    pub fn level_line(&self, i: usize) -> Option<String> {
        let b = self.tiles[i].building.as_ref()?;
        let stars = "*".repeat(b.level as usize);
        let mut s = format!("Level {} {stars} ({} style)", b.level, b.kind.era().name());
        if let Some(why) = self.level_blocker(i) {
            if why != "top level" && why != "abandoned" && b.kind.era() >= self.era() {
                s += &format!("\nNext level: {why}");
            }
        } else if b.level < MAX_LEVEL {
            s += &format!("\nImproving: {}/{} months", b.streak, LEVEL_MONTHS[(b.level - 1) as usize]);
        }
        if b.kind.era() < self.era() {
            match self.renewal_blocker(i) {
                None => s += "\nDue to be rebuilt in the new style",
                Some(why) => s += &format!("\nOld style. Not rebuilt: {why}"),
            }
        }
        Some(s)
    }

    /// Why building i can't reach its next level, or None if it can.
    pub fn level_blocker(&self, i: usize) -> Option<&'static str> {
        let t = &self.tiles[i];
        let b = t.building.as_ref()?;
        if b.abandoned {
            return Some("abandoned");
        }
        if b.kind == BKind::Farm {
            return Some("farms grow by machinery, not levels");
        }
        if b.level >= MAX_LEVEL {
            return Some("top level");
        }
        if b.kind.era() < self.era() {
            return Some("old style: can't improve until it's rebuilt for the new era");
        }
        let occ = b.occupancy();
        let next = b.level + 1;
        let zone = b.kind.zone();
        if occ < if next == 2 { 0.8 } else { 0.9 } {
            return Some(if zone == Zone::Res { "needs more residents" } else { "needs more workers" });
        }
        if b.condition < if next == 2 { 0.6 } else { 0.75 } {
            return Some("needs better upkeep (condition)");
        }
        if t.crime_level > if next == 2 { 0.12 } else { 0.09 } {
            return Some("too much crime");
        }
        if t.police < 0.2 {
            return Some("needs police coverage");
        }
        match (zone, next) {
            (Zone::Res, 2) if t.desir < 0.45 => Some("needs higher desirability"),
            (Zone::Com, 2) if t.desir < 0.4 => Some("needs higher desirability"),
            (Zone::Ind, 2) if t.access < 0.5 => Some("needs better access"),
            (Zone::Res, 3) if t.desir < 0.6 => Some("needs higher desirability"),
            (Zone::Res, 3) if t.school < 0.3 => Some("needs a school nearby"),
            (Zone::Res, 3) if t.pollution > 0.35 => Some("too polluted"),
            (Zone::Com, 3) if t.desir < 0.55 || t.access < 0.6 => Some("needs more desirability and access"),
            (Zone::Ind, 3) if t.school < 0.25 => Some("needs schooled workers (school coverage)"),
            (_, 3) if self.fire_unlocked && t.fire_cov < 0.2 => Some("needs fire coverage"),
            _ => None,
        }
    }

    /// Buildings improve within their era when they keep meeting the next
    /// level's requirements, and slip back a level when they run down.
    pub(crate) fn levels(&mut self) {
        let mut ups = 0;
        for i in 0..N {
            let ok = self.level_blocker(i).is_none();
            let t = &mut self.tiles[i];
            let Some(b) = t.building.as_mut() else { continue };
            if b.abandoned || b.kind == BKind::Farm {
                continue;
            }
            if b.level > 1 && b.condition < 0.3 {
                b.level -= 1;
                b.streak = 0;
                b.cap = b.level_cap();
                let lost = b.occ.saturating_sub(b.cap);
                b.occ = b.occ.min(b.cap);
                if b.kind.zone() == Zone::Res {
                    self.housing_demand += lost as f32 * 0.5;
                }
                continue;
            }
            if !ok {
                b.streak = 0;
                continue;
            }
            b.streak += 1;
            if b.streak >= LEVEL_MONTHS[(b.level - 1) as usize] {
                b.level += 1;
                b.streak = 0;
                b.cap = b.level_cap();
                b.condition = (b.condition + 0.1).min(1.0);
                ups += 1;
            }
        }
        self.levelups_total += ups;
        if ups >= 3 {
            self.say(&format!("{ups} buildings improved to a higher level"));
        }
    }

    /// Why an older-era building isn't being rebuilt in the new style, or None.
    pub fn renewal_blocker(&self, i: usize) -> Option<&'static str> {
        let t = &self.tiles[i];
        let b = t.building.as_ref()?;
        if b.fire > 0 || b.ruin {
            return Some("fire damage");
        }
        if b.kind.era() >= self.era() || b.kind.successor().is_none() {
            return Some("current style");
        }
        if self.year_f() < SHIFT_YEAR as f32 + 2.0 {
            return Some("builders are still learning the new style");
        }
        let suits = match b.kind.zone() {
            Zone::Ind => {
                within(i, 2).any(|(j, _)| self.tiles[j].wide)
                    || within(i, 6).any(|(j, _)| self.tiles[j].kind == Kind::Service(SKind::Port))
            }
            _ => self.car_ready(i),
        };
        if !suits {
            return Some(match b.kind.zone() {
                Zone::Ind => "lot doesn't suit trucks: needs a wide road within 2 tiles (or a port)",
                _ => "lot doesn't suit cars: needs a wide road in front or parking within 3 tiles",
            });
        }
        if !b.abandoned && b.condition >= 0.55 && b.occupancy() >= 0.6 {
            return Some("still in good use");
        }
        if t.desir < 0.35 {
            return Some("land isn't valuable enough to rebuild");
        }
        None
    }

    /// Older-era buildings on lots that suit the new era get torn down and
    /// rebuilt in the new style, a few at a time, once they're worn or empty.
    /// The look new buildings go up in: 0 before 1945 (each kind's own
    /// era), then 2 for the 1940s-50s, 3 the 1960s-70s, 4 the 1980s-90s and
    /// 5 the 2000s-10s.
    pub fn style_now(&self) -> u8 {
        match self.year() {
            y if y >= 2000 => 5,
            y if y >= 1980 => 4,
            y if y >= 1960 => 3,
            y if y >= POSTWAR_YEAR => 2,
            _ => 0,
        }
    }

    /// Old motor-age buildings (two decade-styles behind) that are run down
    /// or empty, on land still worth building on, are rebuilt in the
    /// current look.
    fn restyle(&mut self) {
        let now = self.style_now();
        if now < 3 {
            return;
        }
        let mut n = 0;
        for i in 0..N {
            let desir = self.tiles[i].desir;
            let Some(b) = &self.tiles[i].building else { continue };
            if b.kind.successor().is_some() || b.kind == BKind::Farm || b.fire > 0 || b.ruin {
                continue;
            }
            let style = b.style.max(1);
            let tired = b.abandoned || b.condition < 0.45 || b.occupancy() < 0.5;
            if style + 2 > now || !tired || desir < 0.35 || self.rand() > 0.04 {
                continue;
            }
            let old = self.tiles[i].building.take().unwrap();
            let mut nb = Building::new(old.kind);
            nb.style = now;
            nb.wide = old.wide;
            nb.cap = nb.level_cap();
            nb.occ = old.occ.min(nb.cap);
            self.tiles[i].building = Some(nb);
            n += 1;
        }
        self.renewed_total += n;
        if n > 0 {
            let look = ["", "", "postwar", "sixties", "eighties", "twenty-first-century"][now as usize];
            self.say(&format!("{n} tired building(s) torn down and rebuilt in the {look} style"));
        }
    }

    pub(crate) fn renewal(&mut self) {
        self.restyle();
        let mut n = 0;
        let cands: Vec<usize> = (0..N).filter(|&i| self.tiles[i].building.is_some() && self.renewal_blocker(i).is_none()).collect();
        let style = self.style_now();
        for i in cands {
            if self.rand() > 0.06 {
                continue;
            }
            let t = &mut self.tiles[i];
            let old = t.building.take().unwrap();
            let kind = old.kind.successor().unwrap();
            let mut nb = Building::new(kind);
            nb.style = style;
            nb.wide = old.wide;
            nb.cap = nb.level_cap();
            nb.occ = old.occ.min(nb.cap);
            if kind.zone() == Zone::Res {
                self.housing_demand += old.occ.saturating_sub(nb.occ) as f32;
            }
            t.building = Some(nb);
            n += 1;
        }
        self.renewed_total += n;
        if n > 0 {
            self.say(&format!("{n} old building(s) rebuilt in the motor-age style"));
        }
    }

    fn finish_stats(&mut self, st: &mut Stats) {
        for t in &self.tiles {
            let Some(b) = &t.building else { continue };
            if b.abandoned {
                st.abandoned += 1;
                continue;
            }
            match b.kind.zone() {
                Zone::Res => {
                    st.pop += b.occ as u32;
                    st.housing += b.cap as u32;
                    st.employed += t.employed as u32;
                }
                // Farm folk live and work on the land.
                Zone::Farm => {
                    st.pop += b.occ as u32;
                    st.housing += b.occ as u32;
                    st.employed += b.occ as u32;
                    st.jobs += b.occ as u32;
                }
                _ => st.jobs += t.eff_jobs as u32,
            }
        }
        let (mut cw, mut cs) = (0.0f32, 0.0f32);
        for t in &self.tiles {
            if let Some(b) = &t.building
                && b.kind.zone() == Zone::Res
            {
                cw += b.occ as f32;
                cs += b.occ as f32 * t.crime;
            }
        }
        st.crime = if cw > 0.0 { cs / cw } else { 0.0 };
        st.vacancy = if st.housing > 0 { 1.0 - st.pop as f32 / st.housing as f32 } else { 0.0 };
        st.unemployment = if st.pop > 0 { 1.0 - st.employed as f32 / st.pop as f32 } else { 0.0 };
        self.peak_pop = self.peak_pop.max(st.pop);
        self.college_progress(st);
        self.stats = st.clone();
        if self.month % 12 == 0 {
            self.history.push(st.clone());
        }
    }

    fn check_collapse(&mut self) {
        let pop = self.stats.pop;
        let reason = if self.money < finance::RUIN_AT {
            Some(format!("Ruined: the town owes ${:.0}. The creditors take over at once.", -self.money))
        } else if self.notice_until.is_some_and(|m| self.month >= m) && self.money < INSOLVENT_AT {
            Some(format!("Insolvent: the creditors' notice ran out with the town owing ${:.0}. They take over.", -self.money))
        } else if self.peak_pop >= 400 && (pop as f32) < self.peak_pop as f32 * 0.3 {
            Some(format!("Collapse: population fell to {pop} from a peak of {}.", self.peak_pop))
        } else if self.month >= self.founded + 120 && pop < 50 {
            Some(format!("Ghost town: only {pop} residents in {}.", self.year()))
        } else {
            None
        };
        if let Some(r) = reason {
            self.say(&r);
            self.collapsed = Some(r);
        }
    }
}

/// Tiles covered by dragging `tool` from `a` to `b`: an L along the longer
/// axis first for line tools, a rectangle for area tools, one tile for depots.
pub fn drag_cells(tool: Tool, a: (usize, usize), b: (usize, usize)) -> Vec<usize> {
    let mut v = Vec::new();
    let mut span = |p: (usize, usize), q: (usize, usize)| {
        for y in p.1.min(q.1)..=p.1.max(q.1) {
            for x in p.0.min(q.0)..=p.0.max(q.0) {
                let i = idx(x, y);
                if !v.contains(&i) {
                    v.push(i);
                }
            }
        }
    };
    if tool.is_single() {
        span(b, b);
    } else if tool.is_line() {
        // In order from the start of the drag to its end (elevated roads
        // ramp from the two ends).
        let (dx, dy) = (b.0 as i32 - a.0 as i32, b.1 as i32 - a.1 as i32);
        let corner = if dx.abs() >= dy.abs() { (b.0, a.1) } else { (a.0, b.1) };
        let mut walk = |p: (usize, usize), q: (usize, usize)| {
            let (mut x, mut y) = (p.0 as i32, p.1 as i32);
            loop {
                let i = idx(x as usize, y as usize);
                if !v.contains(&i) {
                    v.push(i);
                }
                if (x, y) == (q.0 as i32, q.1 as i32) {
                    break;
                }
                x += (q.0 as i32 - x).signum();
                y += (q.1 as i32 - y).signum();
            }
        };
        walk(a, corner);
        walk(corner, b);
    } else {
        span(a, b);
    }
    v
}

/// A ready-made rail-era town, used by tests and the `--demo` start.
fn default_tax() -> f32 {
    BASE_TAX_PCT
}

fn full_budget() -> f32 {
    1.0
}

pub fn demo_town(w: &mut World) {
    let cells = |x0: usize, y0: usize, x1: usize, y1: usize| -> Vec<usize> {
        let mut v = Vec::new();
        for y in y0.min(y1)..=y0.max(y1) {
            for x in x0.min(x1)..=x0.max(x1) {
                v.push(at(x, y));
            }
        }
        v
    };
    w.money = 1e9; // build freely, then reset
    // Depot north of the mainline, main street running south across the tracks.
    w.apply(Tool::Depot, &[at(30, 25)]);
    w.apply(Tool::Road, &cells(30, 24, 30, 24));
    w.apply(Tool::Road, &cells(14, 34, 50, 34)); // extend the country road east
    w.apply(Tool::Road, &cells(30, 18, 30, 45)); // main street (crosses rail)
    for y in [20, 22, 38, 41, 44] {
        w.apply(Tool::Road, &cells(18, y, 46, y));
    }
    for x in [18, 24, 36, 42, 46] {
        w.apply(Tool::Road, &cells(x, 18, x, 24));
        w.apply(Tool::Road, &cells(x, 34, x, 45));
    }
    w.apply(Tool::Road, &cells(18, 18, 46, 18));
    w.apply(Tool::Road, &cells(18, 24, 46, 24));
    // Mills along the tracks
    w.apply(Tool::Zone(Zone::Ind), &cells(19, 25, 29, 25));
    w.apply(Tool::Zone(Zone::Ind), &cells(31, 25, 45, 25));
    w.apply(Tool::Zone(Zone::Ind), &cells(19, 27, 45, 27));
    w.apply(Tool::Road, &cells(18, 28, 46, 28));
    // Shops on main street, housing everywhere else
    w.apply(Tool::Zone(Zone::Com), &cells(29, 35, 29, 44));
    w.apply(Tool::Zone(Zone::Com), &cells(31, 35, 31, 44));
    w.apply(Tool::Zone(Zone::Res), &cells(18, 18, 46, 23));
    w.apply(Tool::Zone(Zone::Res), &cells(18, 35, 46, 45));
    w.apply(Tool::Streetcar, &cells(30, 18, 30, 45));
    w.apply(Tool::Streetcar, &cells(18, 41, 46, 41));
    // Main street and the tram streets are paved with setts.
    w.apply(Tool::Road, &cells(30, 18, 30, 45));
    w.apply(Tool::Road, &cells(18, 41, 46, 41));
    w.apply(Tool::Road, &cells(18, 24, 46, 24));
    w.apply(Tool::Service(SKind::Police), &[at(29, 39)]);
    // A small harbour: a lane down to the inlet, a quay, and warehouses.
    w.apply(Tool::Road, &cells(49, 35, 49, 46));
    w.apply(Tool::Service(SKind::Port), &[at(50, 46)]);
    w.apply(Tool::Zone(Zone::Ind), &cells(48, 38, 48, 45));
    // A bridge over the inlet mouth to a few streets on the east bank.
    w.apply(Tool::Road, &cells(49, 47, 49, 49));
    w.apply(Tool::Road, &cells(50, 49, 58, 49));
    w.apply(Tool::Road, &cells(58, 40, 58, 48));
    w.apply(Tool::Zone(Zone::Res), &cells(59, 40, 60, 48));
    // Farms along the country road west of town, and up and down a lane.
    w.apply(Tool::Road, &cells(8, 28, 8, 40));
    w.apply(Tool::Zone(Zone::Farm), &cells(2, 31, 15, 33));
    w.apply(Tool::Zone(Zone::Farm), &cells(2, 35, 15, 37));
    w.apply(Tool::Zone(Zone::Farm), &cells(5, 28, 7, 30));
    w.apply(Tool::Zone(Zone::Farm), &cells(9, 28, 11, 30));
    w.apply(Tool::Zone(Zone::Farm), &cells(5, 38, 7, 40));
    w.apply(Tool::Zone(Zone::Farm), &cells(9, 38, 11, 40));
    w.own_built();
    w.money = START_MONEY + 6000.0; // a going concern has some savings
}

#[cfg(test)]
mod tests;

/// Name of the era `month` months after the start (for the HUD and the timeline).
pub fn era_name_at(month: u32) -> &'static str {
    let year_f = START_YEAR as f32 + month as f32 / 12.0;
    let year = START_YEAR + (month / 12) as i32;
    if year_f >= 2008.0 && year < 2011 {
        "GREAT RECESSION"
    } else if year >= RETURN_YEAR {
        "RETURN TO TOWN"
    } else if year >= EDGE_YEAR {
        "EDGE CITY"
    } else if year >= MODERN_YEAR {
        "MODERN CITY"
    } else if year >= POSTWAR_YEAR {
        "POSTWAR BOOM"
    } else if year >= 1940 {
        "WAR YEARS"
    } else if year_f >= CRASH_YEAR {
        "DEPRESSION"
    } else if year >= SHIFT_YEAR {
        "MOTOR AGE"
    } else {
        "RAIL ERA"
    }
}
