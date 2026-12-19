//! Plots: the land along the roads where buildings stand.
//!
//! Along each side of each street the frontage is cut into plots about a
//! unit wide and a unit deep (one small building each, as a tile was),
//! square to the road where they meet it; a road drawn with Deep plots
//! has them twice as deep, the building at the front and a yard behind. Plots that would overlap (at
//! junctions, inside bends) are cut against each other and against the
//! ways, so each is a convex polygon of three to six straight sides. A plot
//! is kept only if a unit-square building facing the road fits on it, on
//! dry and not too steep ground; one cut too small for it at a sharp corner
//! joins the next along. Round the outside of a bend the two stretches'
//! end plots run on to meet along a mitre.
//!
//! Plots that are zoned or built on stay put when the roads change (unless
//! a way now runs over them); the empty ones are laid out afresh.

use crate::game::Game;
use std::collections::HashMap;
use std::sync::Arc;
use crate::geom::*;
use crate::net::{Net, Way};
use crate::water::wet;

/// How deep a plot runs back from the road's edge.
pub const PLOT_DEPTH: f32 = 1.0;
/// How deep the plots of a street drawn with Deep plots run.
pub const DEEP: f32 = 2.0;
/// How deep an avenue's and a boulevard's plots run (Kyle's call 4,
/// "auto by road choice": the bigger the road, the bigger the lots).
pub const AVENUE_DEPTH: f32 = 2.0;
pub const BOULEVARD_DEPTH: f32 = 3.0;

/// How deep the plots along segment `s` run: by its road, or on a street
/// or lane drawn with Deep plots, `DEEP`. (Fronts are a unit wide on any
/// road: bigger buildings come of plots merging.)
pub fn depth_of(net: &Net, s: usize) -> f32 {
    let sg = &net.segs[s];
    match sg.way {
        Way::Avenue => AVENUE_DEPTH,
        Way::Boulevard => BOULEVARD_DEPTH,
        _ if sg.deep => DEEP,
        _ => PLOT_DEPTH,
    }
}

/// The widest gap between two roads' edges across which their plots run
/// back to meet (`share`): a block up to about 9 units between centre
/// lines (144 m) is built through, not left with an empty middle.
pub const FILL_GAP: f32 = 8.0;
/// Where a plot looks for the roads behind it (`roads_behind`): this far
/// back from its front's middle, halfway to the farthest it shares land
/// with, so those ways are put in within `BEHIND_REACH` of it (and
/// their half width): a road behind at a gap of 0 to `FILL_GAP` comes
/// within half that, square across, and its samples within a little more.
const BEHIND_AT: f32 = 0.5 * FILL_GAP;
const BEHIND_REACH: f32 = 0.5 * FILL_GAP + 2.5;

/// The deepest plots any fronted way has (`PLOT_DEPTH` with none deeper).
fn deepest(net: &Net) -> f32 {
    (0..net.segs.len()).filter(|&s| net.fronted(s)).map(|s| depth_of(net, s)).fold(PLOT_DEPTH, f32::max)
}
/// The narrowest frontage, and the building that must fit (a square).
pub const MIN_FRONT: f32 = 1.0;
/// The longest stretch of frontage plots too small for a building may be
/// joined into (at an angled corner).
const JOIN_SPAN: f32 = 2.6;
pub const FOOT: f32 = 1.0;
pub const MAX_SIDES: usize = 6;
const FIT_EPS: f32 = 2e-3;
/// Steepest ground a plot may stand on.
pub const MAX_SLOPE: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Zone {
    Res,
    Com,
    Ind,
    Farm,
}

impl Zone {
    pub const ALL: [Zone; 4] = [Zone::Res, Zone::Com, Zone::Ind, Zone::Farm];
    pub fn name(self) -> &'static str {
        match self {
            Zone::Res => "Homes",
            Zone::Com => "Shops",
            Zone::Ind => "Mills",
            Zone::Farm => "Farms",
        }
    }
}

/// What stands on a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BKind {
    Cottage,
    Detached,
    Rowhouse,
    Tenement,
    Shop,
    Store,
    Mill,
    Factory,
    Farmstead,
    /// The later eras' denser buildings (the tile game's density.rs).
    Apartment,
    Townhouse,
    Garden,
    Tower,
    Office,
}

impl BKind {
    pub fn zone(self) -> Zone {
        match self {
            BKind::Cottage | BKind::Detached | BKind::Rowhouse | BKind::Tenement => Zone::Res,
            BKind::Shop | BKind::Store => Zone::Com,
            BKind::Mill | BKind::Factory => Zone::Ind,
            BKind::Farmstead => Zone::Farm,
            BKind::Apartment | BKind::Townhouse | BKind::Garden | BKind::Tower => Zone::Res,
            BKind::Office => Zone::Com,
        }
    }

    /// The era whose style it is built in (0 rail, 1 motor, 2 postwar,
    /// 3 modern).
    pub fn era_rank(self) -> u8 {
        match self {
            BKind::Detached | BKind::Apartment | BKind::Factory | BKind::Store | BKind::Townhouse => 1,
            BKind::Garden => 2,
            BKind::Tower | BKind::Office => 3,
            _ => 0,
        }
    }

    /// Kinds that stand on a block (two plots merged).
    pub fn big(self) -> bool {
        matches!(self, BKind::Tower | BKind::Office)
    }

    /// The later eras' kinds (they don't merge further).
    pub fn later(self) -> bool {
        matches!(self, BKind::Apartment | BKind::Townhouse | BKind::Garden | BKind::Tower | BKind::Office)
    }

    /// How much it crowds its neighbours' land.
    pub fn crowding(self) -> f32 {
        match self {
            BKind::Tenement | BKind::Apartment | BKind::Garden => 1.0,
            BKind::Tower => 1.5,
            BKind::Rowhouse | BKind::Townhouse => 0.3,
            _ => 0.0,
        }
    }
}

/// The most floors an era builds (by `Building::style`), by the plots the
/// building covers: one, two or three, half a block, a whole block. The
/// table in DESIGN-city-scale.md, part B.
const TOP_FLOORS: [[u8; 4]; 6] = [[5, 8, 12, 20], [5, 12, 30, 60], [4, 12, 25, 40], [5, 15, 40, 70], [5, 15, 40, 70], [6, 20, 50, 100]];

/// The most floors `style`'s era builds on `plots` plots' ground.
pub fn top_floors(style: u8, plots: f32) -> u8 {
    let size = if plots >= 10.0 {
        3
    } else if plots >= 3.5 {
        2
    } else if plots >= 1.5 {
        1
    } else {
        0
    };
    TOP_FLOORS[(style as usize).min(TOP_FLOORS.len() - 1)][size]
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Building {
    pub kind: BKind,
    /// 1 to 3.
    pub level: u8,
    /// Ticks since it was built.
    #[serde(alias = "age_months")]
    pub age_weeks: u32,
    /// Which of the kind's looks.
    pub variant: u8,
    /// How many plots it stands across (2 once merged).
    pub wide: u8,
    /// How many plots back from the road it runs, on a lot put together
    /// for it (`lots::Lot`); 1 for the rest.
    pub deep: u8,
    /// How many floors it has: decided as it goes up (`Game::floors_for`),
    /// and a low building adds one as it rises a level. Its room follows
    /// from them (`level_cap`).
    pub floors: u8,
    /// Room (homes for people, or jobs), and how many are taken.
    #[serde(default)]
    pub cap: u16,
    #[serde(default)]
    pub occ: u16,
    /// 0 to 1: rents keep it up, age and emptiness wear it down.
    #[serde(default = "one")]
    pub condition: f32,
    /// Months in a row it has met the next level's needs.
    #[serde(default)]
    pub streak: u32,
    #[serde(default)]
    pub abandoned: bool,
    /// Months it has been burning (0: not on fire).
    #[serde(default)]
    pub fire: u8,
    /// Burned out: a roofless shell until it is cleared.
    #[serde(default)]
    pub ruin: bool,
    /// The fire station (site index) whose crew answered its last fire,
    /// and the months they took to come.
    #[serde(default)]
    pub crew: Option<(u32, u8)>,
    /// The decade-style it was built (or last restyled) in.
    #[serde(default)]
    pub style: u8,
    /// A streetcar-suburb house: roomier than a cottage, never replaced.
    #[serde(default)]
    pub suburb: bool,
    /// The setting a home went up in (`looks`): by the water, on a hill,
    /// by the mills. Looks only.
    #[serde(default = "unset")]
    pub setting: u8,
    /// A home on a deep plot, built on back into its yard: roomier, with
    /// a third more room (`ROOMY`; see `Plot::builds_back`).
    #[serde(default)]
    pub roomy: bool,
    /// An old brick mill or factory converted into apartments.
    #[serde(default)]
    pub loft: bool,
    /// An older house filtered down into a multi-tenant rooming house.
    #[serde(default)]
    pub rooming: bool,
    /// Weeks it has stood abandoned with no one to take it on
    /// (`Game::abandoned_week`; pulled down at `Game::ABANDONED_WEEKS`).
    #[serde(default)]
    pub idle: u16,
}

/// How much more room a home on a deep plot has (`Building::roomy`): a
/// house for 8 rather than 6, as a streetcar-suburb house.
pub const ROOMY: f32 = 4.0 / 3.0;

fn unset() -> u8 {
    crate::looks::SETTING_UNSET
}

fn one() -> f32 {
    1.0
}

impl BKind {
    /// People (homes) or jobs in a usual new one: what the town reckons a
    /// plot will hold before it's built. What stands holds
    /// `Building::level_cap`.
    pub fn capacity(self) -> u16 {
        match self {
            BKind::Cottage | BKind::Detached => 6,
            BKind::Rowhouse => 16,
            BKind::Tenement => 30,
            BKind::Shop => 10,
            BKind::Store => 16,
            BKind::Mill => 40,
            BKind::Factory => 50,
            BKind::Farmstead => 8,
            BKind::Apartment => 27,
            BKind::Townhouse => 21,
            BKind::Garden => 42,
            BKind::Tower => 160,
            BKind::Office => 120,
        }
    }
    /// People or jobs on each floor over one plot (a house holds a
    /// household, whatever its floors, and a farm its hands).
    pub fn per_floor(self) -> f32 {
        match self {
            BKind::Cottage | BKind::Detached | BKind::Farmstead => 6.0,
            BKind::Rowhouse => 8.0,
            BKind::Townhouse => 7.0,
            BKind::Tenement => 10.0,
            BKind::Apartment | BKind::Tower => 9.0,
            BKind::Garden => 14.0,
            BKind::Shop => 5.0,
            BKind::Store | BKind::Office => 8.0,
            BKind::Mill => 20.0,
            BKind::Factory => 25.0,
        }
    }
    /// The floors a low building usually has at `level`, on one plot.
    pub fn storeys(self, level: u8) -> u8 {
        let by = match self {
            BKind::Cottage | BKind::Detached => [1, 1, 2],
            BKind::Farmstead => [1, 1, 1],
            BKind::Rowhouse | BKind::Shop | BKind::Store | BKind::Mill | BKind::Factory => [2, 3, 3],
            BKind::Townhouse | BKind::Garden => [3, 4, 4],
            BKind::Tenement | BKind::Apartment => [3, 4, 5],
            BKind::Tower | BKind::Office => [5, 5, 5],
        };
        by[(level.clamp(1, 3) - 1) as usize]
    }
    /// The most floors the kind is ever built with, whatever its ground.
    pub fn most_floors(self) -> u8 {
        match self {
            BKind::Farmstead => 1,
            BKind::Cottage | BKind::Detached => 2,
            BKind::Factory => 4,
            BKind::Rowhouse | BKind::Townhouse | BKind::Shop | BKind::Mill => 5,
            BKind::Store | BKind::Garden => 6,
            BKind::Tenement => 8,
            BKind::Apartment => 12,
            BKind::Tower | BKind::Office => 100,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            BKind::Cottage => "Cottage",
            BKind::Detached => "Detached house",
            BKind::Rowhouse => "Rowhouse",
            BKind::Tenement => "Tenement",
            BKind::Shop => "Shop",
            BKind::Store => "Store",
            BKind::Mill => "Mill",
            BKind::Factory => "Factory",
            BKind::Farmstead => "Farm",
            BKind::Apartment => "Apartment block",
            BKind::Townhouse => "Townhouses",
            BKind::Garden => "Garden apartments",
            BKind::Tower => "Apartment tower",
            BKind::Office => "Office building",
        }
    }
    /// What it's called merged across two plots.
    pub fn wide_name(self) -> &'static str {
        match self {
            BKind::Shop => "Emporium",
            BKind::Store => "Department store",
            BKind::Mill => "Mill complex",
            BKind::Factory => "Factory works",
            BKind::Rowhouse => "Tenement block",
            BKind::Tenement => "Mansion block",
            BKind::Cottage => "Villa",
            BKind::Detached => "Estate house",
            BKind::Farmstead => "Farm",
            BKind::Apartment => "Apartment court",
            BKind::Townhouse => "Townhouse row",
            BKind::Garden => "Garden court",
            BKind::Tower => "Apartment tower",
            BKind::Office => "Office tower",
        }
    }
    /// Houses that grow by wealth into villas rather than by density.
    pub fn wealthy(self) -> bool {
        matches!(self, BKind::Cottage | BKind::Detached)
    }
    /// Rail-era kinds that suffer once people own cars.
    pub fn car_obsolete(self) -> bool {
        matches!(self, BKind::Rowhouse | BKind::Tenement | BKind::Shop)
    }
}

impl Building {
    /// Whether a business is doing well: open and at least 60% staffed.
    pub fn thriving(&self) -> bool {
        !self.abandoned && self.occupancy() >= 0.6
    }

    pub fn new(kind: BKind, variant: u8) -> Building {
        let mut b = Building { kind, level: 1, age_weeks: 0, variant, wide: 1, deep: 1, floors: 1, cap: 0, occ: 0, condition: 1.0, streak: 0, abandoned: false, fire: 0, ruin: false, crew: None, style: 0, suburb: false, setting: crate::looks::PLAIN, roomy: false, loft: false, rooming: false, idle: 0 };
        b.floors = b.usual_floors();
        b.cap = b.level_cap();
        b
    }
    /// The most floors it could have been built with: its era's top for
    /// the ground it covers, and its kind's.
    pub fn top_floors(&self) -> u8 {
        top_floors(self.style, self.plots()).min(self.kind.most_floors())
    }
    /// How many plots' ground it covers.
    pub fn plots(&self) -> f32 {
        self.wide as f32 * self.deep as f32
    }
    /// The floors it has with no more than the usual call for it: a low
    /// building's by its level, and one more across merged plots; a tower
    /// or an office building's, three fifths of its era's top.
    pub fn usual_floors(&self) -> u8 {
        let top = self.top_floors();
        if self.kind.big() {
            return (top as f32 * 0.6).round() as u8;
        }
        // Half the bigger houses run to a second floor.
        let second = (self.kind.wealthy() && self.level == 2) as u8 * (self.variant % 2);
        (self.kind.storeys(self.level) + (self.wide > 1) as u8 + second).min(top)
    }
    /// Whether it's a tower or an office building that went up lower than
    /// usual, for want of water pressure, ladders, parking and the like
    /// (`needs`): builders take it down for a full one once they can.
    pub fn held_low(&self) -> bool {
        self.kind.big() && self.floors < self.usual_floors()
    }
    /// Effective zone of the standing building (brick lofts act as housing).
    pub fn zone(&self) -> Zone {
        if self.loft { Zone::Res } else { self.kind.zone() }
    }
    /// Its room: people or jobs for each floor over each plot it covers.
    /// A house holds a household, more at each level (a villa 1.3 houses'
    /// worth, a streetcar-suburb house `SUBURB_CAP`), and lofts their
    /// own.
    pub fn level_cap(&self) -> u16 {
        let lvl = [1.0, 1.3, 1.6][(self.level.clamp(1, 3) - 1) as usize];
        let c = if self.loft {
            28.0 * lvl * if self.wide > 1 { 1.3 } else { 1.0 }
        } else if self.suburb {
            lvl * crate::sim::SUBURB_CAP as f32
        } else if self.kind.wealthy() || self.kind == BKind::Farmstead {
            self.kind.capacity() as f32 * lvl * if self.wide > 1 { 1.3 } else { 1.0 }
        } else {
            self.kind.per_floor() * self.floors as f32 * self.plots()
        };
        let c = if self.roomy_now() { c * ROOMY } else { c };
        let c = if self.rooming { c * 1.4 } else { c };
        c.round() as u16
    }
    /// Whether it has a roomy home's extra room: a home on a deep plot,
    /// unless a streetcar-suburb house (roomy already) or a tower block.
    pub fn roomy_now(&self) -> bool {
        self.roomy && self.kind.zone() == Zone::Res && !self.suburb && !self.kind.big() && !self.loft
    }
    pub fn occupancy(&self) -> f32 {
        if self.abandoned || self.cap == 0 { 0.0 } else { self.occ as f32 / self.cap as f32 }
    }
    pub fn name(&self) -> &'static str {
        if self.loft {
            if self.kind == BKind::Factory { "Factory Lofts" } else { "Brick Lofts" }
        } else if self.rooming {
            "Rooming house"
        } else if self.kind == BKind::Office && self.floors < 10 {
            self.kind.name()
        } else if self.wide > 1 {
            self.kind.wide_name()
        } else {
            self.kind.name()
        }
    }
}

/// What the week's sums found for a plot (kept with the save).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PlotState {
    /// Joined by road to the way into the valley.
    pub linked: bool,
    /// What held its desirability down most this week, biggest first:
    /// (`sim::Drag`, how much), for its card.
    pub drags: [(u8, f32); 3],
    /// Residents with jobs, of them driving, and the average trip.
    pub employed: u16,
    pub cars: u16,
    pub commute: f32,
    pub access: f32,
    pub desir: f32,
    pub land_value: f32,
    pub pollution: f32,
    pub congestion: f32,
    pub police: f32,
    pub fire: f32,
    pub school: f32,
    pub health: f32,
    pub park: f32,
    /// How near a college (0..1).
    pub college: f32,
    /// Crime here (a stock that grows and fades), and as felt around.
    pub crime_level: f32,
    pub crime: f32,
    /// Months the plot stays charred after a fire (24 for a ruin).
    pub burn: u8,
    /// How well a mill's goods get away (0..1: rail, lorries).
    pub freight: f32,
    /// Piped water (0..1) and how safe it is; on a working sewer.
    pub water: f32,
    pub water_q: f32,
    /// Electric power (0..1: less in a brownout).
    pub power: f32,
    pub sewered: bool,
    /// Months the well stays foul, sickness lingers, floodwater lies.
    pub fouled: u8,
    pub sick: u8,
    pub flooded: u8,
    /// A flood ruined this season's crop.
    pub crop_lost: bool,
    /// A shop's or mill's jobs this week, as the commute offered them.
    pub jobs: u16,
    /// What a tall building here can count on (`needs`).
    #[serde(skip)]
    pub served: crate::needs::Served,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plot {
    /// The outline, anticlockwise as drawn, 3 to 6 corners.
    pub poly: Vec<P>,
    /// The front: where it meets the road's edge, from one end to the other.
    pub front: [P; 2],
    /// Where its building stands: the centre of the footprint, its four
    /// corners, and the way it faces (toward the road, unit).
    pub centre: P,
    pub foot: [P; 4],
    pub face: P,
    pub zone: Option<Zone>,
    pub building: Option<Building>,
    /// The street (as last laid out) and side it fronts, for zoning a
    /// whole side at once.
    #[serde(default)]
    pub street: u32,
    #[serde(default)]
    pub left: bool,
    #[serde(default)]
    pub st: PlotState,
    /// A parking lot (the motor age): serves workplaces within
    /// `PARKING_REACH`.
    #[serde(default)]
    pub parking: bool,
    /// A park laid out over the plot (the Park tool on an empty plot):
    /// neighbouring ones are one park (`Game::green_parks`).
    #[serde(default)]
    pub green: bool,
    /// In a historic district (painted on: `Game::paint_historic`).
    #[serde(default)]
    pub historic: bool,
    /// How many plots across it was put together from (`lots::Lot`): 1 as
    /// laid out.
    pub lots: u8,
    /// Which side a cross street runs along (`Game::corner_side`), worked
    /// out afresh when plots are laid out or loaded.
    #[serde(skip)]
    pub corner: i8,
}

impl Plot {
    /// Yaw that turns a model's +Z front toward the road.
    pub fn yaw(&self) -> f32 {
        self.face[0].atan2(self.face[1])
    }
    pub fn area(&self) -> f32 {
        area(&self.poly).abs()
    }
    /// Whether the plot runs a unit on behind its building (a deep plot's
    /// back half). Its home either builds on back into the yard
    /// (`Plot::builds_back`), or keeps the yard for a garage once cars come
    /// (a car park behind flats): half and half, by the plot, for variety.
    pub fn room_behind(&self) -> bool {
        let sh = mul(self.face, -FOOT);
        let c = add(self.centre, sh);
        self.foot.iter().all(|&q| inside(&self.poly, lerp(add(q, sh), c, 0.08)))
    }
    /// A deep plot whose home keeps its yard: a garage out back once
    /// cars come (Kyle: "let's keep home garages for variety").
    pub fn keeps_yard(&self) -> bool {
        self.room_behind() && self.yard_lot()
    }
    /// A deep plot whose home builds on back into its yard: roomy
    /// (`Building::roomy`; Kyle: "and also do roomier homes").
    pub fn builds_back(&self) -> bool {
        self.room_behind() && !self.yard_lot()
    }
    /// Which half of the deep plots this one falls in (by where it is, so
    /// it stays put while the plot does).
    fn yard_lot(&self) -> bool {
        let h = (self.centre[0].to_bits() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (self.centre[1].to_bits() as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        (h >> 33) & 1 == 0
    }
    /// The ground its building stands on: its footprint, and the unit
    /// behind for a home built back into its yard. The rest of a built
    /// plot is yard, which a service's site may take (`cut_clear`).
    pub fn building_land(&self) -> Option<[P; 4]> {
        let b = self.building?;
        let mut f = self.foot;
        if b.roomy_now() && self.room_behind() {
            let sh = mul(self.face, -FOOT);
            f[2] = add(f[2], sh);
            f[3] = add(f[3], sh);
        }
        Some(f)
    }

    /// Whether the plot is just laid out: nothing zoned, built or
    /// painted on.
    pub fn bare(&self) -> bool {
        !self.cleared() && !self.historic
    }
    /// Whether something's laid out on it (a zone, a building, a parking
    /// lot or a park): the woods give way.
    pub fn cleared(&self) -> bool {
        self.zone.is_some() || self.building.is_some() || self.parking || self.green
    }
}

/// A built plot's outline cut back clear of a site (`corners`, convex)
/// that takes some of its yard: along whichever of the site's sides
/// leaves it the most land with its building whole (`building_land`).
/// None if no cut does, or it has no building.
pub fn cut_clear(p: &Plot, corners: &[P; 4]) -> Option<Vec<P>> {
    let land = p.building_land()?;
    let c = centroid(corners);
    let mut best: Option<Vec<P>> = None;
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let mut n = left(norm(sub(b, a)));
        if dot(sub(c, a), n) > 0.0 {
            n = mul(n, -1.0);
        }
        if !land.iter().all(|&q| dot(sub(q, a), n) >= -1e-3) {
            continue;
        }
        let cut = tidy(&clip(&p.poly, a, n));
        if cut.len() >= 3 && best.as_ref().is_none_or(|b| area(&cut).abs() > area(b).abs()) {
            best = Some(cut);
        }
    }
    best
}

/// Signed area (positive anticlockwise as drawn, x east, y south).
pub fn area(poly: &[P]) -> f32 {
    let n = poly.len();
    let mut a = 0.0;
    for k in 0..n {
        let (p, q) = (poly[k], poly[(k + 1) % n]);
        a += p[1] * q[0] - p[0] * q[1];
    }
    0.5 * a
}

pub fn centroid(poly: &[P]) -> P {
    let n = poly.len().max(1) as f32;
    let s = poly.iter().fold([0.0, 0.0], |acc, p| add(acc, *p));
    mul(s, 1.0 / n)
}

/// Keep the part of a polygon where dot(p - o, n) >= 0.
pub fn clip(poly: &[P], o: P, n: P) -> Vec<P> {
    let mut out = Vec::new();
    let k = poly.len();
    for i in 0..k {
        let (a, b) = (poly[i], poly[(i + 1) % k]);
        let (da, db) = (dot(sub(a, o), n), dot(sub(b, o), n));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(lerp(a, b, t));
        }
    }
    out
}

/// Inward normals of a convex polygon's edges: (point on edge, normal).
fn edges_in(poly: &[P]) -> Vec<(P, P)> {
    let s = if area(poly) >= 0.0 { 1.0 } else { -1.0 };
    let n = poly.len();
    (0..n)
        .map(|k| {
            let (a, b) = (poly[k], poly[(k + 1) % n]);
            (a, mul(left(norm(sub(b, a))), s))
        })
        .collect()
}

pub fn inside(poly: &[P], p: P) -> bool {
    poly.len() >= 3 && edges_in(poly).iter().all(|&(o, n)| dot(sub(p, o), n) >= -FIT_EPS)
}

/// The area two convex polygons share.
pub fn shared(a: &[P], b: &[P]) -> f32 {
    let mut c = a.to_vec();
    for (o, n) in edges_in(b) {
        c = clip(&c, o, n);
        if c.len() < 3 {
            return 0.0;
        }
    }
    area(&c).abs()
}

/// Drop repeated corners and ones on a straight side, then the corners
/// that matter least until there are at most `MAX_SIDES`.
pub fn tidy(poly: &[P]) -> Vec<P> {
    let mut v: Vec<P> = Vec::new();
    for &p in poly {
        if v.last().is_none_or(|q| dist(*q, p) > 0.03) {
            v.push(p);
        }
    }
    while v.len() > 1 && dist(v[0], *v.last().unwrap()) <= 0.03 {
        v.pop();
    }
    loop {
        let n = v.len();
        if n <= 3 {
            break;
        }
        let (k, a) = (0..n)
            .map(|k| {
                let (p, q, r) = (v[(k + n - 1) % n], v[k], v[(k + 1) % n]);
                (k, (0.5 * cross(sub(q, p), sub(r, p))).abs())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        if n > MAX_SIDES || a < 0.004 {
            v.remove(k);
        } else {
            break;
        }
    }
    v
}

/// The convex hull of points, anticlockwise as drawn.
pub fn hull(pts: &[P]) -> Vec<P> {
    let mut p: Vec<P> = pts.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| dist(*a, *b) < 1e-4);
    if p.len() < 3 {
        return p;
    }
    let turn = |o: P, a: P, b: P| cross(sub(a, o), sub(b, o));
    let mut lower: Vec<P> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<P> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    if area(&lower) < 0.0 {
        lower.reverse();
    }
    lower
}

/// The point at arc length `s` along a sampled line (straight on past
/// either end), and the direction there.
fn along(pts: &[P], cum: &[f32], s: f32) -> (P, P) {
    let last = *cum.last().unwrap();
    if s < 0.0 || s > last {
        let (p, d) = along(pts, cum, s.clamp(0.0, last));
        return (add(p, mul(d, s - s.clamp(0.0, last))), d);
    }
    let k = cum.partition_point(|&c| c < s).clamp(1, pts.len() - 1);
    let (a, b) = (pts[k - 1], pts[k]);
    let l = cum[k] - cum[k - 1];
    let f = if l > 0.0 { ((s - cum[k - 1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    (lerp(a, b, f), norm(sub(b, a)))
}

/// A bucket grid of things near each unit square of the map.
/// The last layout (`lay_out_kept`): what it was laid from, and what each
/// stretch of street laid. Laid out again, only the stretches near what
/// has changed since are worked out afresh, the rest taken as they were:
/// every road built laid the whole town out again, which at city size
/// would take seconds. Not saved.
#[derive(Clone, Default)]
pub struct LaidKept(Option<Arc<Snapshot>>);

/// Not part of what makes two games the same.
impl PartialEq for LaidKept {
    fn eq(&self, _: &LaidKept) -> bool {
        true
    }
}

impl std::fmt::Debug for LaidKept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LaidKept")
    }
}

/// See `LaidKept`.
pub struct Snapshot {
    /// The map's size, whether any way has deep plots, and how the ground
    /// is tiled: if these change, everything is laid afresh.
    global: u64,
    /// Each stretch in the order laid: what it is (`Sources::stretch`)
    /// and what it laid.
    stretches: Vec<(u64, Arc<Laid>)>,
    /// What it was laid from (`Sources`).
    sources: Sources,
}

/// A stretch's plots as laid (their street left 0), the points they were
/// put in `Taken` at (by their place among them) in order, the box round
/// those points, and boxes round the land it tried them on: no plot clear
/// of that changes them.
pub struct Laid {
    plots: Vec<Plot>,
    adds: Vec<(u32, P)>,
    lo: P,
    hi: P,
    tried: Vec<(P, P)>,
}

impl Laid {
    fn tried_in(&self, b: (P, P)) -> bool {
        self.tried.iter().any(|&t| boxes_meet(t, b))
    }
}

/// Whether two boxes meet, or nearly.
fn boxes_meet(a: (P, P), b: (P, P)) -> bool {
    (0..2).all(|i| a.0[i] <= b.1[i] + 0.1 && b.0[i] <= a.1[i] + 0.1)
}

/// What a layout is laid from, but for the streets themselves: the ways,
/// the services and sheds, and the plots kept, each by its hash with the
/// box round it; and the ground's tiles' hashes.
#[derive(Default)]
struct Sources {
    segs: HashMap<u64, Vec<(P, P)>>,
    sites: HashMap<u64, Vec<(P, P)>>,
    keep: HashMap<u64, Vec<(P, P)>>,
    tiles: Vec<u64>,
}

/// Cells (`KEY_CELL` across) of the map near something changed since the
/// last layout.
struct Dirty {
    cells: crate::near::Cells,
}

impl Dirty {
    fn new(size: P) -> Self {
        Dirty { cells: crate::near::Cells::new([0.0, 0.0], size, DIRTY_CELL) }
    }
    fn mark(&mut self, lo: P, hi: P) {
        self.cells.insert(lo, hi, 0);
    }
    fn any(&self, lo: P, hi: P) -> bool {
        self.cells.any_in(lo, hi)
    }
}

/// Which of a sequence of distinct numbers make up a longest run in
/// ascending order (the rest have moved).
fn in_order(v: &[usize]) -> Vec<bool> {
    // Patience sorting: tails[l] is the index ending the best run of
    // length l + 1 found so far; prev links each to the one before it.
    let mut tails: Vec<usize> = Vec::new();
    let mut prev = vec![usize::MAX; v.len()];
    for i in 0..v.len() {
        let l = tails.partition_point(|&t| v[t] < v[i]);
        if l > 0 {
            prev[i] = tails[l - 1];
        }
        if l == tails.len() {
            tails.push(i);
        } else {
            tails[l] = i;
        }
    }
    let mut keep = vec![false; v.len()];
    let mut i = tails.last().copied().unwrap_or(usize::MAX);
    while i != usize::MAX {
        keep[i] = true;
        i = prev[i];
    }
    keep
}

/// The box round some points.
fn box_of<'a>(pts: impl IntoIterator<Item = &'a P>) -> (P, P) {
    pts.into_iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]))
}

/// Mark what differs between two sets of things by hash: every box of a
/// hash that isn't there as many times in both.
fn mark_changed(old: &HashMap<u64, Vec<(P, P)>>, new: &HashMap<u64, Vec<(P, P)>>, dirty: &mut Dirty) {
    for (h, boxes) in new {
        if old.get(h).is_none_or(|o| o.len() != boxes.len()) {
            boxes.iter().for_each(|&(l, u)| dirty.mark(l, u));
        }
    }
    for (h, boxes) in old {
        if new.get(h).is_none_or(|n| n.len() != boxes.len()) {
            boxes.iter().for_each(|&(l, u)| dirty.mark(l, u));
        }
    }
}

/// The plots laid so far round a stretch: those before it (in order), and
/// its own; each by the cells (a unit square) its points are in.
#[derive(Default)]
struct Taken<'a> {
    first: Vec<&'a Plot>,
    cells: Vec<Cellwise>,
    /// The stretch's own points put in, by their plot's place among its
    /// own, in order.
    log: Vec<(u32, P)>,
    /// The land it has tried plots on (`Laid::tried`).
    tried: std::cell::RefCell<Vec<(P, P)>>,
}

/// The cells some points are in, and the box round those cells.
struct Cellwise {
    lo: [i32; 2],
    hi: [i32; 2],
    cells: Vec<[i32; 2]>,
}

impl Cellwise {
    fn new() -> Self {
        Cellwise { lo: [i32::MAX; 2], hi: [i32::MIN; 2], cells: Vec::new() }
    }
    fn at(q: P) -> [i32; 2] {
        q.map(|v| v.floor() as i32)
    }
    fn add(&mut self, q: P) {
        let c = Cellwise::at(q);
        self.lo = [self.lo[0].min(c[0]), self.lo[1].min(c[1])];
        self.hi = [self.hi[0].max(c[0]), self.hi[1].max(c[1])];
        if !self.cells.contains(&c) {
            self.cells.push(c);
        }
    }
    /// Whether one is within `r` cells of `c`.
    fn within(&self, c: [i32; 2], r: i32) -> bool {
        let near = |lo: [i32; 2], hi: [i32; 2]| (0..2).all(|i| lo[i] <= c[i] + r && hi[i] >= c[i] - r);
        near(self.lo, self.hi) && self.cells.iter().any(|&q| near(q, q))
    }
}

impl<'a> Taken<'a> {
    /// Put a kept plot in, before any the stretch lays.
    fn keep(&mut self, p: &'a Plot) {
        let mut c = Cellwise::new();
        p.poly.iter().for_each(|&q| c.add(q));
        // (A plot looks for those it might overlap from its corners: a big
        // lot goes in all over its land.)
        if p.lots > 2 || p.building.is_some_and(|b| b.deep > 1) {
            let (lo, hi) = box_of(&p.poly);
            for y in 0..=(hi[1] - lo[1]) as i32 {
                for x in 0..=(hi[0] - lo[0]) as i32 {
                    let q = [lo[0] + x as f32, lo[1] + y as f32];
                    if inside(&p.poly, q) {
                        c.add(q);
                    }
                }
            }
        }
        self.first.push(p);
        self.cells.push(c);
    }

    /// Put in what a stretch before laid.
    fn laid(&mut self, l: &'a Laid) {
        let n = self.first.len();
        self.first.extend(&l.plots);
        self.cells.extend(l.plots.iter().map(|_| Cellwise::new()));
        for &(id, q) in &l.adds {
            self.cells[n + id as usize].add(q);
        }
    }

    /// Put in a point of the stretch's own plot `id`.
    fn add(&mut self, q: P, id: usize) {
        let k = self.first.len() + id;
        if self.cells.len() <= k {
            self.cells.push(Cellwise::new());
        }
        self.cells[k].add(q);
        self.log.push((id as u32, q));
    }

    /// The plots with a point within `r` cells of p's, in order.
    fn near(&self, p: P, r: i32) -> Vec<usize> {
        let c = Cellwise::at(p);
        (0..self.cells.len()).filter(|&k| self.cells[k].within(c, r)).collect()
    }

    /// Plot k's outline (`own`: the stretch's own plots).
    fn poly<'b>(&'b self, k: usize, own: &'b [Plot]) -> &'b [P] {
        match self.first.get(k) {
            Some(p) => &p.poly,
            None => &own[k - self.first.len()].poly,
        }
    }
}

/// Cells of the indexes the layout keeps.
const KEY_CELL: f32 = 4.0;
/// Cells of the stretches' reaches.
const REACH_CELL: f32 = 16.0;
/// Cells of where things have changed (`Dirty`).
const DIRTY_CELL: f32 = 2.0;
/// How far round a stretch's points the ways and the plots laid already
/// are put where it looks them up (generously: they only need to be
/// there if they're near enough to its plots to change them).
const FILL_REACH: f32 = 18.0;

/// How far round a stretch's points anything its plots are laid from can
/// lie. They run its half width and its deepest plot back from it, and
/// round a corner up to 2.5 times that past its ends (`corner`), so lie
/// within 2.7 times that of its points; filling a block, they run back to
/// meet the plots of a road behind (`FILL_GAP` past this one's edge, and
/// that road's half width); they're cut back from the ways running onto
/// them (a way's half width); and give way to the plots and sites on
/// them, on the ground under them.
fn reach_of(net: &Net, chain: &[usize]) -> f32 {
    let h = net.segs[chain[0]].way.half();
    let d = chain.iter().map(|&s| depth_of(net, s)).fold(0.0, f32::max);
    (2.7 * (h + d)).max(h + FILL_GAP + 1.0) + 1.5
}
/// Ground lattice points across a tile of `Sources::tiles`.
const KEY_TILE: usize = 32;
/// Bump when `lay_out` changes, so nothing laid before is reused.
const KEY_VERSION: u64 = 3;

/// FNV-1a over 64-bit words.
#[derive(Clone, Copy)]
pub(crate) struct Fnv(pub(crate) u64);

impl Fnv {
    pub(crate) fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    pub(crate) fn u(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x100_0000_01b3);
    }
    pub(crate) fn p(&mut self, q: P) {
        self.u(q[0].to_bits() as u64 | (q[1].to_bits() as u64) << 32);
    }
}

impl Sources {
    /// Each way's hash (its curve, kind, depth and whether it's fronted
    /// or raised), and its box.
    fn seg_hashes(net: &Net) -> Vec<(u64, (P, P))> {
        (0..net.segs.len())
            .map(|s| {
                let b = net.bez(s);
                let mut h = Fnv::new();
                b.iter().for_each(|&q| h.p(q));
                let sg = &net.segs[s];
                h.u(sg.way as u64);
                h.u(sg.deep as u64);
                h.u(net.fronted(s) as u64);
                h.u(net.raised(s) as u64);
                (h.0, crate::net::bbox(&b))
            })
            .collect()
    }

    fn new(g: &Game, segs: &[(u64, (P, P))], keep: &[Plot]) -> Self {
        let group = |items: &mut dyn Iterator<Item = (u64, (P, P))>| {
            let mut m: HashMap<u64, Vec<(P, P)>> = HashMap::new();
            for (h, b) in items {
                m.entry(h).or_default().push(b);
            }
            m
        };
        let outline = |o: &[P]| {
            let mut h = Fnv::new();
            h.u(o.len() as u64);
            o.iter().for_each(|&q| h.p(q));
            (h.0, box_of(o))
        };
        let segs = group(&mut segs.iter().copied());
        let sites = group(&mut g.services.iter().map(|s| outline(&s.corners)).chain(g.sheds.iter().map(|s| outline(&s.outline()))));
        let keep = group(&mut keep.iter().map(|p| outline(&p.poly)));
        // The ground's heights in tiles.
        let tiles = g.map.ground.height.tile_hashes(KEY_TILE);
        Sources { segs, sites, keep, tiles }
    }

    /// The box of ground tile k.
    fn tile_box(g: &Game, k: usize) -> (P, P) {
        let f = &g.map.ground.height;
        let tx = f.nx.div_ceil(KEY_TILE);
        let (i, j) = (k % tx, k / tx);
        let w = KEY_TILE as f32 * f.step;
        ([i as f32 * w, j as f32 * w], [(i + 1) as f32 * w, (j + 1) as f32 * w])
    }

    /// What a stretch is: its points, its segments, and its end nodes
    /// with the ways meeting there.
    fn stretch(net: &Net, seg_hash: &[(u64, (P, P))], chain: &[usize], pts: &[P], na: usize, nb: usize) -> u64 {
        let mut h = Fnv::new();
        h.u(pts.len() as u64);
        pts.iter().for_each(|&q| h.p(q));
        h.u(chain.len() as u64);
        for &s in chain {
            h.u(seg_hash[s].0);
        }
        for n in [na, nb] {
            h.p(net.nodes[n].p);
            h.u(net.grade_degree(n) as u64);
            let ends = net.ends(n);
            h.u(ends.len() as u64);
            for e in ends {
                h.u(seg_hash[e.seg].0);
                h.u(e.at_a as u64);
            }
        }
        h.u((na == nb) as u64);
        h.0
    }
}

/// Ids by the cell (`cell` units square: a unit, or coarser for long
/// reaches), in tiles of `BUCKET_TILE` cells made when first put in (over
/// a region, most of the map is empty).
struct Buckets {
    nx: usize,
    ny: usize,
    tx: usize,
    cell: f32,
    slot: Vec<u32>,
    tiles: Vec<Vec<Vec<usize>>>,
}

/// Cells across a tile of `Buckets`.
const BUCKET_TILE: usize = 16;

impl Buckets {
    fn new(size: P) -> Self {
        Buckets::with_cell(size, 1.0)
    }
    fn with_cell(size: P, cell: f32) -> Self {
        let (nx, ny) = ((size[0] / cell) as usize + 1, (size[1] / cell) as usize + 1);
        let tx = nx.div_ceil(BUCKET_TILE);
        Buckets { nx, ny, tx, cell, slot: vec![u32::MAX; tx * ny.div_ceil(BUCKET_TILE)], tiles: Vec::new() }
    }
    fn cell(&self, p: P) -> Option<(usize, usize)> {
        let (x, y) = ((p[0] / self.cell).floor(), (p[1] / self.cell).floor());
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.nx && (y as usize) < self.ny).then_some((x as usize, y as usize))
    }
    /// Put a way in by its samples `pts`, in every cell within `reach` of
    /// one (each cell a run of samples falls in once).
    fn add_way(&mut self, pts: &[(f32, P)], reach: f32, id: usize) {
        let r = (reach / self.cell).ceil() as i32;
        let mut last = None;
        for &(_, p) in pts {
            let c = ((p[0] / self.cell).floor() as i32, (p[1] / self.cell).floor() as i32);
            if last != Some(c) {
                last = Some(c);
                self.add_cell(c, r, id);
            }
        }
    }
    fn add_cell(&mut self, (cx, cy): (i32, i32), r: i32, id: usize) {
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (cx + dx, cy + dy);
                if x >= 0 && y >= 0 && (x as usize) < self.nx && (y as usize) < self.ny {
                    let (x, y) = (x as usize, y as usize);
                    let t = (y / BUCKET_TILE) * self.tx + x / BUCKET_TILE;
                    if self.slot[t] == u32::MAX {
                        self.slot[t] = self.tiles.len() as u32;
                        self.tiles.push(vec![Vec::new(); BUCKET_TILE * BUCKET_TILE]);
                    }
                    let v = &mut self.tiles[self.slot[t] as usize][(y % BUCKET_TILE) * BUCKET_TILE + x % BUCKET_TILE];
                    if v.last() != Some(&id) {
                        v.push(id);
                    }
                }
            }
        }
    }
    fn near(&self, p: P) -> &[usize] {
        let Some((x, y)) = self.cell(p) else { return &[] };
        match self.slot[(y / BUCKET_TILE) * self.tx + x / BUCKET_TILE] {
            u32::MAX => &[],
            s => self.tiles[s as usize][(y % BUCKET_TILE) * BUCKET_TILE + x % BUCKET_TILE].as_slice(),
        }
    }
}

/// Cut a plot outline back from every way it runs onto (by the way's
/// half-width), keeping the side `c` is on. Only those: the cut runs
/// along the way's edge where it comes nearest, and past the end of a way
/// (at a corner, a T, a dead end) that line runs on across land the way
/// doesn't cover, and once cut plots there short or away.
fn clear_of_ways(net: &Net, sm: &[Vec<(f32, P)>], bl: &[Vec<(P, P)>], ways: &Buckets, poly: Vec<P>, skip: &[usize]) -> Vec<P> {
    let mut poly = poly;
    let c = centroid(&poly);
    // (In ascending order, each once: as the cells list them when every
    // way is put in, in order. Looked up from points round the outline
    // no more than 3 apart, so a way running onto it comes within its
    // half width and 1.5 of one.)
    let mut others: Vec<usize> = ways.near(c).to_vec();
    for (k, &a) in poly.iter().enumerate() {
        let b = poly[(k + 1) % poly.len()];
        let n = (dist(a, b) / 3.0).ceil().max(1.0) as usize;
        for j in 0..n {
            others.extend_from_slice(ways.near(lerp(a, b, j as f32 / n as f32)));
        }
    }
    others.sort_unstable();
    others.dedup();
    others.retain(|o| !skip.contains(o));
    for &o in &others {
        let Some((_, q, d)) = nearest_window(&sm[o], &bl[o], c) else { continue };
        let h = net.segs[o].way.half();
        if !runs_onto(&poly, &sm[o], &bl[o], h) {
            continue;
        }
        let mut nn = left(d);
        if dot(sub(c, q), nn) < 0.0 {
            nn = mul(nn, -1.0);
        }
        poly = clip(&poly, add(q, mul(nn, h)), nn);
        if poly.len() < 3 {
            break;
        }
    }
    poly
}

/// The window of a way's samples `sm` nearest c (`bl`: their
/// `near::blocks_of`): (distance, nearest point, direction), the first of
/// the nearest, as a scan of every window in order finds it. Only the
/// blocks that could hold one as near as the nearest block's best are
/// scanned (a plot beside the railway looked at all four thousand of its
/// samples).
fn nearest_window(sm: &[(f32, P)], bl: &[(P, P)], c: P) -> Option<(f32, P, P)> {
    use crate::near::{block_near, block_run, box_distance};
    let window = |wv: &[(f32, P)]| {
        let (a, b) = (wv[0].1, wv[1].1);
        let ab = sub(b, a);
        let f = (dot(sub(c, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
        let q = lerp(a, b, f);
        (dist(q, c), q, ab)
    };
    let first = (0..bl.len()).min_by(|&x, &y| box_distance(bl[x], c).total_cmp(&box_distance(bl[y], c)))?;
    let bound = block_run(sm, first).windows(2).map(|w| window(w).0).fold(f32::INFINITY, f32::min);
    let mut best: Option<(f32, P, P)> = None;
    for (b, &bx) in bl.iter().enumerate() {
        if !block_near(bx, c, bound) {
            continue;
        }
        for wv in block_run(sm, b).windows(2) {
            let (dd, q, ab) = window(wv);
            if best.is_none_or(|bb| dd < bb.0) {
                best = Some((dd, q, norm(ab)));
            }
        }
    }
    best
}

/// Whether a plot outline runs onto a way `h` either side of the line
/// through `pts`: a corner of it on the way, or the way through it.
/// (`bl`: `near::blocks_of(pts)`, to pass over the runs too far off.)
fn runs_onto(poly: &[P], pts: &[(f32, P)], bl: &[(P, P)], h: f32) -> bool {
    use crate::near::{block_near, block_run};
    let on = |q: P| {
        bl.iter().enumerate().filter(|&(_, &bx)| block_near(bx, q, h)).any(|(b, _)| {
            block_run(pts, b).windows(2).any(|w| {
                let (a, b) = (w[0].1, w[1].1);
                let ab = sub(b, a);
                let f = (dot(sub(q, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
                dist(lerp(a, b, f), q) < h - 1e-3
            })
        })
    };
    let edges = edges_in(poly);
    let within = |q: P| edges.iter().all(|&(o, n)| dot(sub(q, o), n) > 1e-3);
    let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
    let overlaps = |&(blo, bhi): &(P, P)| blo[0] <= hi[0] + 1e-3 && bhi[0] >= lo[0] - 1e-3 && blo[1] <= hi[1] + 1e-3 && bhi[1] >= lo[1] - 1e-3;
    poly.iter().any(|&q| on(q)) || bl.iter().enumerate().filter(|(_, bx)| overlaps(bx)).any(|(b, _)| block_run(pts, b).iter().any(|&(_, q)| within(q)))
}

/// The street's direction at each of its points `pts` (the segments
/// `chain` from node `na` on, as `Net::streets` samples them), from the
/// curves themselves: across points a twentieth of a unit apart, their
/// rounding alone turned a straight street's direction enough to cost a
/// plot now and then (ten units of frontage measured as 9.999).
fn tangents(net: &Net, chain: &[usize], na: usize, pts: &[P]) -> Vec<P> {
    let chord = |k: usize| norm(sub(pts[(k + 1).min(pts.len() - 1)], pts[k.saturating_sub(1)]));
    let mut out: Vec<P> = Vec::with_capacity(pts.len());
    let mut node = na;
    for &s in chain {
        let b = net.bez(s);
        let fwd = net.segs[s].a == node;
        node = if fwd { net.segs[s].b } else { net.segs[s].a };
        let mut t: Vec<P> = samples(&b).into_iter().map(|(t, _)| tangent(&b, t)).map(|d| if fwd { d } else { mul(d, -1.0) }).collect();
        if !fwd {
            t.reverse();
        }
        if !out.is_empty() {
            t.remove(0);
        }
        out.extend(t);
    }
    if out.len() != pts.len() {
        return (0..pts.len()).map(chord).collect();
    }
    (0..pts.len()).map(|k| if len(out[k]) > 1e-6 { norm(out[k]) } else { chord(k) }).collect()
}

/// How a street side's end plot meets the next way round its node on
/// that side: how far past the node it must run, and maybe a line it and
/// the plots before it are cut along (a point on it, and the normal toward
/// the plots). `r0`: the street's direction leaving the node; `toward`:
/// the side's normal.
///
/// Round the outside of a bend, of a fork (they meet at more than a
/// straight angle), and round the inside of a gentle one (at less, but
/// well more than a right angle), the two ways' plots meet along a mitre,
/// through where their edges cross and where the backs of their plots do.
/// None at a turn so sharp the plots would run on too far; and at about a
/// right angle or less, where the plots laid second give way (the corner
/// plot is the first's).
fn corner(net: &Net, nd: usize, own: usize, r0: P, toward: P, half: f32, depth: f32) -> Option<(f32, Option<(P, P)>)> {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let sense = if cross(r0, toward) >= 0.0 { 1.0 } else { -1.0 };
    let mut best: Option<(f32, crate::net::End)> = None;
    for e in net.ends(nd) {
        if (e.seg == own && e.at_a == (net.segs[own].a == nd)) || net.raised(e.seg) {
            continue;
        }
        let r = net.dir_from(e);
        let a = cross(r0, r).atan2(dot(r0, r)) * sense;
        let th = if a <= 1e-4 { a + TAU } else { a };
        if best.is_none_or(|b| th < b.0) {
            best = Some((th, e));
        }
    }
    let (th, e) = best?;
    let inside = th > FRAC_PI_2 + 0.2 && th < PI - 0.05;
    if !inside && (th < PI + 0.05 || th > PI + 2.1) {
        return None;
    }
    let rn = net.dir_from(e);
    let hn = net.segs[e.seg].way.half();
    let o = net.nodes[nd].p;
    // Its normal toward this side's plots.
    let away = if (dot(left(rn), r0) > 0.0) == inside { left(rn) } else { right(rn) };
    // (A way with no plots: as if it had this side's.)
    let dn = if net.fronted(e.seg) { depth_of(net, e.seg) } else { depth };
    let meet = |a: P, b: P| -> Option<(f32, P)> {
        let k = cross(r0, rn);
        if k.abs() < 1e-3 {
            return None;
        }
        let t = cross(sub(b, a), rn) / k;
        Some((t, add(a, mul(r0, t))))
    };
    let (tf, f) = meet(add(o, mul(toward, half)), add(o, mul(away, hn)))?;
    let (tb, b) = meet(add(o, mul(toward, half + depth)), add(o, mul(away, hn + dn)))?;
    let past = if inside { 0.0 } else { (-tf).max(-tb).max(0.0) + 0.05 };
    if past > 2.5 * (half + depth) || dist(f, b) < 1e-3 || tf.max(tb) > 2.5 * (half + depth) {
        return None;
    }
    let mut nn = left(norm(sub(b, f)));
    let inner = add(add(o, mul(toward, half + 0.5 * depth)), mul(r0, 1.0 + tf.max(tb).max(0.0)));
    if dot(sub(inner, f), nn) < 0.0 {
        nn = mul(nn, -1.0);
    }
    Some((past, Some((f, nn))))
}

/// The fronted roads behind a plot whose front's middle is `fm` (`back`:
/// from its road toward its back), looked for from `c`: those running
/// alongside its road (within 30°), the plot square across from them (not
/// off an end), and near enough to share the land between (`FILL_GAP`):
/// each with the gap between the two roads' edges, its point nearest `c`,
/// and the way from it toward the plot.
/// (`at`: where the fronted ways are looked up, `BEHIND_AT` behind the
/// front, those put in within `BEHIND_REACH` and their half widths.)
#[allow(clippy::too_many_arguments)]
fn roads_behind(net: &Net, sm: &[Vec<(f32, P)>], bl: &[Vec<(P, P)>], backs: &Buckets, skip: &[usize], c: P, fm: P, back: P, at: P) -> Vec<(usize, f32, P, P)> {
    let mut others: Vec<usize> = backs.near(at).to_vec();
    others.sort_unstable();
    others.dedup();
    others.retain(|o| !skip.contains(o));
    let mut out = Vec::new();
    for &o in &others {
        // (A straight way not alongside: passed over without measuring.)
        let b = net.bez(o);
        let chord = sub(b[3], b[0]);
        let l2 = dot(chord, chord);
        if l2 > 1e-6 && cross(sub(b[1], b[0]), chord).abs() < 1e-3 * l2 && cross(sub(b[2], b[0]), chord).abs() < 1e-3 * l2 && dot(chord, back).abs() > 0.5 * l2.sqrt() {
            continue;
        }
        let Some((_, q, d)) = nearest_window(&sm[o], &bl[o], c) else { continue };
        let mut nn = left(d);
        if dot(sub(c, q), nn) < 0.0 {
            nn = mul(nn, -1.0);
        }
        if dot(nn, back) > -0.87 || dot(norm(sub(c, q)), nn) < 0.87 {
            continue;
        }
        let gap = dot(sub(fm, q), nn) - net.segs[o].way.half();
        if gap <= FILL_GAP {
            out.push((o, gap, q, nn));
        }
    }
    out
}

/// How deep a plot whose road's plots run `a` deep runs when it backs
/// onto plots `b` deep with `gap` between the two roads' edges: the two
/// meet, sharing the land between them by their roads' depths (a
/// boulevard's plots taking three times a street's), as long as that
/// leaves each room for a building (if not, the shallower keeps its
/// building's depth and the other the rest). Farther apart than
/// `FILL_GAP`, each keeps its own. With no room for two buildings, as
/// ever: the first laid out keeps its own.
fn share(a: f32, b: f32, gap: f32) -> f32 {
    if gap > FILL_GAP || gap < 2.0 * FOOT {
        return a;
    }
    let (ka, kb) = (gap * a / (a + b), gap * b / (a + b));
    if ka < FOOT {
        a.min(FOOT)
    } else if kb < FOOT {
        gap - b.min(FOOT)
    } else {
        ka
    }
}

/// Where a unit-square building facing the road fits on a plot: slid
/// along the front as little as it must be. (centre, corners)
fn fit(poly: &[P], e0: P, e1: P, back: P) -> Option<(P, [P; 4])> {
    let front = norm(sub(e1, e0));
    let fm = lerp(e0, e1, 0.5);
    let edges = edges_in(poly);
    // Try placing the building flush at the street edge first, then step slightly back
    // along `back` so inside-of-curve and inside-corner plots (whose front corners were
    // clipped to clear the curving road or meeting cross-street) still fit a building cleanly!
    for &setback in &[0.0f32, 0.12, 0.25, 0.42, 0.62, 0.85] {
        let f_pos = add(fm, mul(back, setback));
        let a0 = add(f_pos, mul(front, -0.5 * FOOT));
        let a1 = add(f_pos, mul(front, 0.5 * FOOT));
        let base = [a0, a1, add(a1, mul(back, FOOT)), add(a0, mul(back, FOOT))];
        let (mut lo, mut hi) = (-10.0f32, 10.0f32);
        let mut ok = true;
        for &(o, nn) in &edges {
            let k = dot(front, nn);
            for c in base {
                let v = dot(sub(c, o), nn) + FIT_EPS * 0.5;
                if k.abs() < 1e-6 {
                    if v < 0.0 {
                        ok = false;
                        break;
                    }
                } else if k > 0.0 {
                    lo = lo.max(-v / k);
                } else {
                    hi = hi.min(-v / k);
                }
            }
            if !ok {
                break;
            }
        }
        if ok && lo <= hi {
            let off = 0.0f32.clamp(lo, hi);
            let sh = mul(front, off);
            return Some((add(add(f_pos, sh), mul(back, 0.5 * FOOT)), base.map(|c| add(c, sh))));
        }
    }
    None
}

/// A turn in a street sharper than this between two of its segments is a
/// corner its plots meet round (radians).
const KINK: f32 = 0.03;

/// A stretch of a street (its index in `Net::streets`): its segments,
/// their points, and the nodes it starts and ends at.
type Stretch = (usize, Vec<usize>, Vec<P>, usize, usize);

/// Every street, split where it turns
/// sharply at a node into stretches whose plots meet round the corner
/// there as at a junction.
fn stretches(net: &Net, sm: &[Vec<(f32, P)>]) -> Vec<Stretch> {
    let mut out = Vec::new();
    for (street, (chain, pts, na, nb)) in net.streets().into_iter().enumerate() {
        // Each segment's way along the street, and where it turns.
        let mut fwd = Vec::with_capacity(chain.len());
        let mut node = na;
        let mut cut = vec![false; chain.len()];
        for (i, &s) in chain.iter().enumerate() {
            let f = net.segs[s].a == node;
            fwd.push(f);
            let end = if f { net.segs[s].b } else { net.segs[s].a };
            if i + 1 < chain.len() {
                let t = chain[i + 1];
                let back = net.dir_from(crate::net::End { seg: s, at_a: !f });
                let on = net.dir_from(crate::net::End { seg: t, at_a: net.segs[t].a == end });
                cut[i] = dot(back, on) > -KINK.cos();
            }
            node = end;
        }
        if !cut.contains(&true) {
            out.push((street, chain, pts, na, nb));
            continue;
        }
        let mut from = 0;
        let mut start = na;
        for i in 0..chain.len() {
            if !cut[i] && i + 1 < chain.len() {
                continue;
            }
            let segs: Vec<usize> = chain[from..=i].to_vec();
            let mut p: Vec<P> = Vec::new();
            for (j, &s) in segs.iter().enumerate() {
                let mut q: Vec<P> = sm[s].iter().map(|&(_, x)| x).collect();
                if !fwd[from + j] {
                    q.reverse();
                }
                if !p.is_empty() {
                    q.remove(0);
                }
                p.extend(q);
            }
            let s = chain[i];
            let end = if fwd[i] { net.segs[s].b } else { net.segs[s].a };
            out.push((street, segs, p, start, end));
            from = i + 1;
            start = end;
        }
    }
    out
}

/// Lay out plots along every street, around the ones in `keep` (which
/// stay as they are).
pub fn lay_out(g: &Game, keep: &[Plot]) -> Vec<Plot> {
    lay_out_kept(g, keep, &LaidKept::default()).0
}

/// `lay_out`, taking each stretch's plots from `kept` where all it is
/// laid from is as it was then (see `LaidKept`); with what was laid this
/// time, to keep for the next.
pub fn lay_out_kept(g: &Game, keep: &[Plot], kept: &LaidKept) -> (Vec<Plot>, LaidKept) {
    let net = &g.net;
    let sm: Vec<Vec<(f32, P)>> = crate::prof!("lay: samples", (0..net.segs.len()).map(|s| samples(&net.bez(s))).collect());
    let bl: Vec<Vec<(P, P)>> = sm.iter().map(|s| crate::near::blocks_of(s)).collect();
    // The deepest plots the roads have (filling blocks, deeper still).
    let dmax = deepest(net);
    let any_deep = dmax > PLOT_DEPTH;
    // The ways by where their plots would reach (and with deep plots, the
    // fronted ones by where deep plots behind them would): put in near
    // the stretches laid afresh, as they are.
    let mut ways = Buckets::new(g.map.size());
    let mut backs = Buckets::with_cell(g.map.size(), 2.0);
    let mut in_ways = vec![false; net.segs.len()];
    let seg_hash = crate::prof!("lay: seg hashes", Sources::seg_hashes(net));
    let mut seg_cells = crate::near::Cells::new([0.0, 0.0], g.map.size(), KEY_CELL);
    for (s, &(_, (lo, hi))) in seg_hash.iter().enumerate() {
        seg_cells.insert(lo, hi, s);
    }
    let sources = crate::prof!("lay: sources", Sources::new(g, &seg_hash, keep));
    let global = {
        let mut h = Fnv::new();
        h.u(KEY_VERSION);
        h.p(g.map.size());
        h.u(any_deep as u64);
        h.u(dmax.to_bits() as u64);
        h.u(sources.tiles.len() as u64);
        h.0
    };
    let old = kept.0.as_deref().filter(|o| o.global == global);
    // Where something has changed since.
    let mut dirty = Dirty::new(g.map.size());
    // (Of the plots, kept or laid.)
    let mut dirty_plots = Dirty::new(g.map.size());
    if let Some(o) = old {
        mark_changed(&o.sources.segs, &sources.segs, &mut dirty);
        mark_changed(&o.sources.sites, &sources.sites, &mut dirty);
        mark_changed(&o.sources.keep, &sources.keep, &mut dirty_plots);
        for (k, (a, b)) in o.sources.tiles.iter().zip(&sources.tiles).enumerate() {
            if a != b {
                let (lo, hi) = Sources::tile_box(g, k);
                dirty.mark(lo, hi);
            }
        }
    }
    let strs = crate::prof!("lay: stretches", stretches(net, &sm));
    let ids: Vec<u64> = strs.iter().map(|(_, chain, pts, na, nb)| Sources::stretch(net, &seg_hash, chain, pts, *na, *nb)).collect();
    let boxes: Vec<(P, P)> = strs
        .iter()
        .map(|st| {
            let (lo, hi) = box_of(&st.2);
            ([lo[0] - FILL_REACH, lo[1] - FILL_REACH], [hi[0] + FILL_REACH, hi[1] + FILL_REACH])
        })
        .collect();
    // What each stretch's plots are laid from lies within these: its
    // points in runs, each run's box out to its reach.
    let reach: Vec<Vec<(P, P)>> = strs
        .iter()
        .map(|st| {
            let (r, pts) = (reach_of(net, &st.1), &st.2);
            (0..pts.len().saturating_sub(1).div_ceil(16).max(1))
                .map(|k| {
                    let (lo, hi) = box_of(&pts[k * 16..((k + 1) * 16 + 1).min(pts.len())]);
                    ([lo[0] - r, lo[1] - r], [hi[0] + r, hi[1] + r])
                })
                .collect()
        })
        .collect();
    // Each stretch as it was laid last time (taken in order, where two
    // are the same), and where it was in the order then.
    let mut was: Vec<Option<(usize, Arc<Laid>)>> = vec![None; strs.len()];
    let mut afresh = vec![old.is_none(); strs.len()];
    if let Some(o) = old {
        let mut by_id: HashMap<u64, std::collections::VecDeque<(usize, &Arc<Laid>)>> = HashMap::new();
        for (r, (id, l)) in o.stretches.iter().enumerate() {
            by_id.entry(*id).or_default().push_back((r, l));
        }
        for (k, id) in ids.iter().enumerate() {
            was[k] = by_id.get_mut(id).and_then(|q| q.pop_front()).map(|(r, l)| (r, l.clone()));
        }
        // Where the plots of those gone were.
        for q in by_id.values() {
            for (_, l) in q {
                if !l.adds.is_empty() {
                    dirty_plots.mark(l.lo, l.hi);
                }
            }
        }
        // Each stretch gives way to the plots laid before it: those that
        // have moved in the order (not in the longest run still in the
        // order they were) are laid afresh, and those near where their
        // plots were too.
        let ranked: Vec<(usize, usize)> = was.iter().enumerate().filter_map(|(k, w)| w.as_ref().map(|(r, _)| (k, *r))).collect();
        let keep_order = in_order(&ranked.iter().map(|&(_, r)| r).collect::<Vec<_>>());
        for (i, &(k, _)) in ranked.iter().enumerate() {
            if !keep_order[i] {
                afresh[k] = true;
                if let Some((_, l)) = &was[k]
                    && !l.adds.is_empty()
                {
                    dirty_plots.mark(l.lo, l.hi);
                }
            }
        }
        for (k, w) in was.iter().enumerate() {
            if w.is_none() {
                afresh[k] = true;
            }
        }
    }
    // What was laid from before stands but for what's changed; the rest
    // is laid afresh, each stretch round the kept plots and those of the
    // stretches before it. Stretches clear of each other are laid at once
    // across the cores, each once the ones before it near it are; and
    // again if one before it then puts other plots where it tried its
    // own. So it comes out as it would one after another.
    let mut now: Vec<Option<Arc<Laid>>> = was.into_iter().map(|w| w.map(|(_, l)| l)).collect();
    let mut todo: Vec<bool> = (0..strs.len())
        .map(|k| afresh[k] || reach[k].iter().any(|&(lo, hi)| dirty.any(lo, hi)) || now[k].as_ref().is_none_or(|l| l.tried.iter().any(|&(lo, hi)| dirty_plots.any(lo, hi))))
        .collect();
    let mut left: Vec<usize> = (0..strs.len()).filter(|&k| todo[k]).collect();
    if !left.is_empty() {
        let mut keep_cells = crate::near::Cells::new([0.0, 0.0], g.map.size(), KEY_CELL);
        for (id, p) in keep.iter().enumerate() {
            let (lo, hi) = box_of(&p.poly);
            keep_cells.insert(lo, hi, id);
        }
        // The stretches by their reach.
        let mut by_reach = crate::near::Cells::new([0.0, 0.0], g.map.size(), REACH_CELL);
        for (k, r) in reach.iter().enumerate() {
            r.iter().for_each(|&(lo, hi)| by_reach.insert(lo, hi, k));
        }
        let mut near = Vec::new();
        // About the land each tries its plots on: where it did last time,
        // or else along its road.
        let land = |k: usize, now: &[Option<Arc<Laid>>]| -> Vec<(P, P)> {
            if let Some(l) = &now[k] {
                return l.tried.clone();
            }
            let trim = reach_of(net, &strs[k].1) - net.segs[strs[k].1[0]].way.half() - dmax - 1.0;
            reach[k].iter().map(|&(lo, hi)| (lo.map(|v| v + trim), hi.map(|v| v - trim))).collect()
        };
        let mut lands: Vec<Vec<(P, P)>> = vec![Vec::new(); strs.len()];
        // Those before each near it still to be laid, found when first
        // wanted.
        let mut before: Vec<Option<Vec<usize>>> = vec![None; strs.len()];
        while !left.is_empty() {
            for &k in &left {
                if lands[k].is_empty() {
                    lands[k] = land(k, &now);
                }
            }
            for &k in &left {
                if before[k].is_none() {
                    let mut b = Vec::new();
                    for &r in &lands[k] {
                        by_reach.touching(r.0, r.1, &mut near);
                        b.extend(near.iter().copied().filter(|&j| j < k && todo[j] && lands[j].iter().any(|&q| boxes_meet(q, r))));
                    }
                    b.sort_unstable();
                    b.dedup();
                    before[k] = Some(b);
                }
            }
            let ready: Vec<usize> = left
                .iter()
                .copied()
                .filter(|&k| {
                    let b = before[k].as_mut().unwrap();
                    while b.last().is_some_and(|&j| !todo[j]) {
                        b.pop();
                    }
                    b.is_empty()
                })
                .collect();
            // The ways near them put in where they look them up.
            for &k in &ready {
                seg_cells.touching(boxes[k].0, boxes[k].1, &mut near);
                for &s in &near {
                    if !in_ways[s] {
                        in_ways[s] = true;
                        // (By where a plot looks for the ways running onto
                        // it: from points round its outline, none more than
                        // 1.5 from it.)
                        ways.add_way(&sm[s], net.segs[s].way.half() + 2.0, s);
                        // (Fronted ways by where the plots in front of a
                        // road behind them, up to `FILL_GAP` off, look for
                        // them: halfway there, `BEHIND_AT`.)
                        if net.fronted(s) {
                            backs.add_way(&sm[s], net.segs[s].way.half() + BEHIND_REACH, s);
                        }
                    }
                }
            }
            let from = LaidFrom { g, sm: &sm, bl: &bl, ways: &ways, backs: &backs, any_deep };
            let laid = crate::par::map(ready.len(), 1, |i| {
                let k = ready[i];
                let (lo, hi) = boxes[k];
                let mut taken = Taken::default();
                let mut near = Vec::new();
                keep_cells.touching(lo, hi, &mut near);
                near.iter().for_each(|&j| taken.keep(&keep[j]));
                by_reach.touching(lo, hi, &mut near);
                for &j in near.iter().take_while(|&&j| j < k) {
                    if let Some(l) = now[j].as_ref().filter(|l| !l.adds.is_empty() && boxes_meet((l.lo, l.hi), (lo, hi))) {
                        taken.laid(l);
                    }
                }
                from.stretch(&strs[k], taken)
            });
            ready.iter().for_each(|&k| todo[k] = false);
            let was: Vec<Option<Arc<Laid>>> = ready.iter().zip(laid).map(|(&k, l)| now[k].replace(Arc::new(l))).collect();
            for (k, was) in ready.into_iter().zip(was) {
                // What it laid differs from last time: the stretches after
                // it that tried plots there are laid afresh too.
                let l = now[k].as_ref().unwrap();
                if was.as_ref().is_some_and(|w| w.plots == l.plots && w.adds == l.adds) {
                    continue;
                }
                for b in was.iter().chain([l]).filter(|l| !l.adds.is_empty()).map(|l| (l.lo, l.hi)) {
                    by_reach.touching(b.0, b.1, &mut near);
                    for &j in near.iter().filter(|&&j| j > k) {
                        if !todo[j] && now[j].as_ref().is_some_and(|l| l.tried_in(b)) {
                            todo[j] = true;
                            before[j] = None;
                            left.push(j);
                        }
                    }
                }
            }
            left.retain(|&k| todo[k]);
            left.sort_unstable();
            left.dedup();
        }
    }
    let mut out: Vec<Plot> = keep.to_vec();
    let mut laid_now: Vec<(u64, Arc<Laid>)> = Vec::with_capacity(strs.len());
    for (k, l) in now.into_iter().enumerate() {
        let l = l.expect("every stretch laid");
        out.extend(l.plots.iter().map(|p| Plot { street: strs[k].0 as u32, ..p.clone() }));
        laid_now.push((ids[k], l));
    }
    (out, LaidKept(Some(Arc::new(Snapshot { global, stretches: laid_now, sources }))))
}

/// What a stretch's plots are laid from: the town, each way's samples and
/// their blocks, the ways by where plots look them up, and whether any
/// road has deep plots.
struct LaidFrom<'a> {
    g: &'a Game,
    sm: &'a [Vec<(f32, P)>],
    bl: &'a [Vec<(P, P)>],
    ways: &'a Buckets,
    backs: &'a Buckets,
    any_deep: bool,
}

impl LaidFrom<'_> {
    /// A stretch's plots, round the ones `taken` so far.
    fn stretch(&self, st: &Stretch, mut taken: Taken) -> Laid {
        let mut out = Vec::new();
        self.lay(st, &mut out, &mut taken);
        let (lo, hi) = box_of(taken.log.iter().map(|a| &a.1));
        // (A few neighbours' together: there are many.)
        let tried = taken.tried.take().chunks(6).map(|c| box_of(c.iter().flat_map(|b| [&b.0, &b.1]))).collect();
        Laid { plots: out, adds: taken.log, lo, hi, tried }
    }

    fn lay(&self, (_, chain, pts, na, nb): &Stretch, out: &mut Vec<Plot>, taken: &mut Taken) {
        let LaidFrom { g, sm, bl, ways, backs, any_deep } = *self;
        let (net, na, nb) = (&g.net, *na, *nb);
        let way = net.segs[chain[0]].way;
        let half = way.half();
        let mut cum = vec![0.0f32; pts.len()];
        for k in 1..pts.len() {
            cum[k] = cum[k - 1] + dist(pts[k - 1], pts[k]);
        }
        let len = *cum.last().unwrap();
        // The depth at arc length u: its segment's.
        let mut ends = Vec::with_capacity(chain.len());
        let mut acc = 0.0f32;
        for &s in chain {
            acc += sm[s].windows(2).map(|w| dist(w[0].1, w[1].1)).sum::<f32>();
            ends.push(acc);
        }
        let depth_at = |u: f32| depth_of(net, chain[ends.partition_point(|&e| e < u).min(chain.len() - 1)]);
        let tans = tangents(net, chain, na, pts);
        let u0 = if net.grade_degree(na) >= 2 { half } else { -half };
        let u1 = len - if net.grade_degree(nb) >= 2 { half } else { -half };
        if u1 <= u0 {
            return;
        }
        for left_side in [true, false] {
            let side = |d: P| if left_side { left(d) } else { right(d) };
            // How deep plots can run where the street bends toward this
            // side (`da`, `db`: its directions either end of a stretch
            // `arc` long): short of where its normals meet. Never less
            // than a plot's usual depth (which is as it always was).
            let room = |depth: f32, da: P, db: P, arc: f32| -> f32 {
                let th = dot(da, db).clamp(-1.0, 1.0).acos();
                if depth <= PLOT_DEPTH || dot(db, side(da)) <= 0.0 || th < 1e-4 {
                    return depth;
                }
                depth.min((arc / th - half - 0.5).max(PLOT_DEPTH))
            };
            // Measure this side along the shorter of its front edge and its
            // back line, so plots on the inside of a bend are still a unit
            // wide at the back (of the building, on a deep plot: the yard
            // behind may narrow). m[k]: that measure up to pts[k].
            let off = |k: usize, w: f32| add(pts[k], mul(side(tans[k]), w));
            let mut m = vec![0.0f32; pts.len()];
            for k in 1..pts.len() {
                let f = dist(off(k - 1, half), off(k, half));
                let b = dist(off(k - 1, half + PLOT_DEPTH), off(k, half + PLOT_DEPTH));
                let c = cum[k] - cum[k - 1];
                let r = if c > 0.0 { f.min(b) / c } else { 1.0 };
                m[k] = m[k - 1] + c * if r > 0.999 { 1.0 } else { r };
            }
            // Arc length on the centre line <-> measure (straight past the
            // ends, where they are alike).
            let to_m = |s: f32| -> f32 {
                if s <= 0.0 {
                    return s;
                }
                if s >= len {
                    return m[m.len() - 1] + s - len;
                }
                let k = cum.partition_point(|&c| c < s).clamp(1, pts.len() - 1);
                let f = (s - cum[k - 1]) / (cum[k] - cum[k - 1]).max(1e-9);
                m[k - 1] + f * (m[k] - m[k - 1])
            };
            let to_s = |v: f32| -> f32 {
                let last = m[m.len() - 1];
                if v <= 0.0 {
                    return v;
                }
                if v >= last {
                    return len + v - last;
                }
                let k = m.partition_point(|&c| c < v).clamp(1, pts.len() - 1);
                let f = (v - m[k - 1]) / (m[k] - m[k - 1]).max(1e-9);
                cum[k - 1] + f * (cum[k] - cum[k - 1])
            };
            let (v0, v1) = (to_m(u0), to_m(u1));
            let n = ((v1 - v0) / MIN_FRONT + 1e-3).floor() as usize;
            let width = if n > 0 { (v1 - v0) / n as f32 } else { 0.0 };
            // Where this side's ends meet the next way round at an angle
            // (round a bend): run past the node to meet its plots.
            let last = pts.len() - 1;
            let m0 = if na != nb { corner(net, na, chain[0], tans[0], side(tans[0]), half, depth_at(0.0)) } else { None };
            let m1 = if na != nb { corner(net, nb, chain[chain.len() - 1], mul(tans[last], -1.0), side(tans[last]), half, depth_at(len)) } else { None };
            // A plot from arc length s0 to s1, cut clear of the ways and the
            // plots laid already (but `skip`): Err(true) if too small or
            // narrow for its building, Err(false) if the ground won't do.
            // (`shallow`: only as deep as its road's plots, not filling
            // the block.)
            let make_d = |s0: f32, s1: f32, out: &[Plot], taken: &Taken, skip: Option<usize>, shallow: bool| -> Result<Plot, bool> {
                let (p0, d0) = along(pts, &cum, s0);
                let (p1, d1) = along(pts, &cum, s1);
                let (pm, dm) = along(pts, &cum, 0.5 * (s0 + s1));
                let (n0, n1, nm) = (side(d0), side(d1), side(dm));
                let e0 = add(p0, mul(n0, half));
                let e1 = add(p1, mul(n1, half));
                // As deep as its road's plots, or back to meet the
                // plots of a road behind (filling the block).
                let base = depth_at(0.5 * (s0 + s1));
                let fm = lerp(e0, e1, 0.5);
                let behind = roads_behind(net, sm, bl, backs, chain, add(fm, mul(nm, 0.5 * FOOT)), fm, nm, add(fm, mul(nm, BEHIND_AT)));
                let fill = behind.iter().map(|&(o, gap, _, _)| share(base, depth_of(net, o), gap)).reduce(f32::min).map_or(base, |d| d.max(base));
                let depth = room(if shallow { base } else { fill }, d0, d1, s1 - s0);
                let b0 = add(p0, mul(n0, half + depth));
                let b1 = add(p1, mul(n1, half + depth));
                let bm = add(pm, mul(nm, half + depth));
                let mut poly = vec![e0, e1, b1, bm, b0];
                // Always take the convex hull when the back pinches/dents inward on the inside of a curve!
                let bending_in = dot(d1, n0) > 0.01 || depth > PLOT_DEPTH;
                if bending_in {
                    poly = hull(&poly);
                }
                if area(&poly) < 0.0 {
                    poly.reverse();
                }
                // (Round the inside, the plots before the end may reach it.)
                for (m, past) in [(m0, s0 < 0.0), (m1, s1 > len)] {
                    if let Some((run, Some((o, nn)))) = m
                        && (past || run == 0.0)
                    {
                        poly = clip(&poly, o, nn);
                    }
                }
                if poly.len() < 3 {
                    return Err(true);
                }
                poly = clear_of_ways(net, sm, bl, ways, poly, chain);
                // Where it backs onto a road's plots, the two share the
                // land between the roads: cut back to its share.
                for &(o, gap, q, nn) in &behind {
                    if poly.len() < 3 {
                        break;
                    }
                    let mine = share(base.min(depth), depth_of(net, o), gap);
                    if mine < depth - 1e-4 {
                        poly = clip(&poly, add(q, mul(nn, net.segs[o].way.half() + gap - mine)), nn);
                    }
                }
                if poly.len() < 3 {
                    return Err(true);
                }
                // Give way to plots already laid out nearby.
                let c = centroid(&poly);
                // (Far enough to find any plot it could overlap: its
                // corners' reach from its middle, and a cell more.)
                let span = poly.iter().map(|&q| dist(q, c)).fold(0.0, f32::max);
                let reach = (span.ceil() as i32 + 1).max(if any_deep || s1 - s0 > 1.6 * MIN_FRONT { 3 } else { 2 });
                taken.tried.borrow_mut().push(box_of(&poly));
                    let nearby = taken.near(c, reach + 1);
                // Each it overlaps it is cut back from along one of that
                // plot's edges: the cuts, of all the ways to choose them
                // (the few best kept at each step), that leave it the most
                // land a building deep from the road (then the most land).
                let score = |p: &[P]| {
                    let front = clip(p, add(lerp(e0, e1, 0.5), mul(nm, FOOT + 0.05)), mul(nm, -1.0));
                    (if front.len() >= 3 { area(&front).abs() } else { 0.0 }) + 0.05 * area(p).abs()
                };
                let mut beam: Vec<(f32, Vec<P>)> = vec![(score(&poly), poly)];
                for &q in &nearby {
                    if skip.is_some_and(|s| q == taken.first.len() + s) {
                        continue;
                    }
                    let mut next: Vec<(f32, Vec<P>)> = Vec::new();
                    for (sc, p) in beam {
                        if shared(&p, taken.poly(q, out)) < 0.02 {
                            next.push((sc, p));
                            continue;
                        }
                        for (o, nn) in edges_in(taken.poly(q, out)) {
                            let cut = clip(&p, o, mul(nn, -1.0));
                            if cut.len() >= 3 {
                                next.push((score(&cut), cut));
                            }
                        }
                    }
                    next.sort_by(|a, b| b.0.total_cmp(&a.0));
                    next.truncate(6);
                    beam = next;
                    if beam.is_empty() {
                        break;
                    }
                }
                let poly = beam.into_iter().next().map(|b| b.1).unwrap_or_default();
                if poly.len() < 3 {
                    return Err(true);
                }
                let mut poly = tidy(&poly);
                if poly.len() < 3 || area(&poly).abs() < FOOT * FOOT - 0.01 {
                    return Err(true);
                }
                if area(&poly) < 0.0 {
                    poly.reverse();
                }
                let Some((centre, foot)) = fit(&poly, e0, e1, nm) else { return Err(true) };
                if !g.clear_of_services(&poly) {
                    return Err(false);
                }
                // On dry, not too steep land, inside the map.
                if !g.map.ground.inside(centre)
                    || foot.iter().chain(poly.iter()).any(|&p| !g.map.ground.inside(p) || wet(&g.map.ground, p))
                    || g.map.ground.slope(centre) > MAX_SLOPE
                {
                    return Err(false);
                }
                Ok(Plot { poly, front: [e0, e1], centre, foot, face: mul(nm, -1.0), zone: None, building: None, street: 0, left: left_side, st: PlotState::default(), parking: false, green: false, historic: false, lots: 1, corner: 0 })
            };
            // Filling the block, then where the land behind won't do
            // (water, a service's grounds, off the map) only as deep as
            // its road's plots. The plots at a side's ends (`end`) stay
            // as deep as their road's: they're the corner plots, and
            // filling they'd take the land the cross street's plots
            // stand on.
            let make = |s0: f32, s1: f32, out: &[Plot], taken: &Taken, skip: Option<usize>, end: bool| -> Result<Plot, bool> {
                match make_d(s0, s1, out, taken, skip, end) {
                    Err(false) if !end => make_d(s0, s1, out, taken, skip, true),
                    got => got,
                }
            };
            let put = |p: Plot, id: Option<usize>, out: &mut Vec<Plot>, taken: &mut Taken| {
                let id = id.unwrap_or(out.len());
                for &q in &p.poly {
                    taken.add(q, id);
                }
                taken.add(centroid(&p.poly), id);
                if id == out.len() {
                    out.push(p);
                } else {
                    out[id] = p;
                }
            };
            // A plot too small or narrow for a building (cut short at an
            // angled corner, or by a plot laid before it) joins the next
            // along, or at the end of the side the one before.
            let mut carry: Option<f32> = None;
            let mut prev: Option<(usize, f32)> = None;
            for k in 0..n {
                let start = to_s(v0 + k as f32 * width);
                let mut s0 = carry.take().unwrap_or(start);
                let mut s1 = to_s(v0 + (k + 1) as f32 * width);
                if k == 0 {
                    s0 = s0.min(-m0.map_or(0.0, |m| m.0));
                }
                if k + 1 == n {
                    s1 = s1.max(len + m1.map_or(0.0, |m| m.0));
                }
                let end = k == 0 || k + 1 == n;
                let mut got = make(s0, s1, out, taken, None, end);
                if s0 < start {
                    // (Joined, it failed, or came out smaller than on its
                    // own: then on its own.)
                    let alone = make(if k == 0 { s0.max(start.min(0.0)) } else { start }, s1, out, taken, None, end);
                    if alone.as_ref().is_ok_and(|a| got.as_ref().is_err() || got.as_ref().is_ok_and(|j| a.area() >= j.area())) {
                        got = alone;
                    }
                }
                match got {
                    Ok(p) => {
                        prev = Some((out.len(), s0));
                        put(p, None, out, taken);
                    }
                    // (A deep plot's corner takes more of the frontage.)
                    Err(true) if k + 1 < n && s1 - s0 < JOIN_SPAN + 2.0 * (depth_at(s0) - PLOT_DEPTH) => carry = Some(s0),
                    Err(true) if k + 1 == n => {
                        if let Some((id, ps0)) = prev.filter(|&(id, ps0)| id + 1 == out.len() && s1 - ps0 < JOIN_SPAN + MIN_FRONT + 2.0 * (depth_at(s1) - PLOT_DEPTH))
                            && let Ok(p) = make(ps0, s1, out, taken, Some(id), true)
                        {
                            put(p, Some(id), out, taken);
                        }
                    }
                    Err(_) => {}
                }
            }
        }
    }
}


impl Game {
    /// Lay the plots out again after the ways changed: zoned and built
    /// plots stay unless a way now runs over their building or their road
    /// has gone; the rest are laid out afresh around them.
    pub fn refresh_plots(&mut self) {
        self.net.index();
        let keep = crate::prof!("plots: kept", self.kept_plots());
        let (plots, laid) = crate::prof!("plots: lay_out", lay_out_kept(self, &keep, &self.laid_kept));
        // ERA_CHECK_LAID=1: lay everything out afresh as well, and stop if
        // what was taken from before differs.
        static CHECK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("ERA_CHECK_LAID").is_ok_and(|v| v == "1"));
        if *CHECK {
            let afresh = lay_out(self, &keep);
            if afresh != plots {
                let k = afresh.iter().zip(&plots).position(|(a, b)| a != b).unwrap_or(afresh.len().min(plots.len()));
                panic!("plots laid from before differ from plots laid afresh: {} against {}, first at {k}: {:?} against {:?}", plots.len(), afresh.len(), plots.get(k).map(|p| p.centre), afresh.get(k).map(|p| p.centre));
            }
        }
        self.plots = plots;
        self.laid_kept = laid;
        crate::prof!("plots: redraw_ground", self.redraw_ground());
        crate::prof!("plots: mark_corners", self.mark_corners());
        crate::prof!("plots: streets", self.kept_streets(keep.len()));
    }

    /// Plots kept from before (the first `kept`) take their street from the
    /// fresh layout of the plot nearest them on the same side.
    fn kept_streets(&mut self, kept: usize) {
        let fresh: Vec<(P, u32, bool)> = self.plots[kept..].iter().map(|p| (lerp(p.front[0], p.front[1], 0.5), p.street, p.left)).collect();
        let by_front = crate::near::Points::new(&fresh.iter().map(|f| Some(f.0)).collect::<Vec<_>>(), 4.0);
        let sides = crate::par::map(kept, 512, |k| {
            let p = &self.plots[k];
            let fm = lerp(p.front[0], p.front[1], 0.5);
            let nearest = |among: &mut dyn Iterator<Item = &(P, u32, bool)>| among.filter(|f| dot(sub(f.0, fm), p.face).abs() < 0.3).map(|f| (dist(f.0, fm), f.1, f.2)).min_by(|a, b| a.0.total_cmp(&b.0));
            // (Looked for farther and farther out.)
            let mut near = Vec::new();
            for r in [4.0, 12.0, 36.0] {
                by_front.around(fm, r, &mut near);
                if let Some(f) = nearest(&mut near.iter().map(|&j| &fresh[j])).filter(|f| f.0 <= r) {
                    return Some((f.1, f.2));
                }
            }
            nearest(&mut fresh.iter()).map(|f| (f.1, f.2))
        });
        for (p, s) in self.plots.iter_mut().zip(sides) {
            if let Some(s) = s {
                (p.street, p.left) = s;
            }
        }
    }

    /// The plots laid out again keeps as they are: those with something
    /// on them still clear of the ways, on a street, and clear of the
    /// services.
    fn kept_plots(&self) -> Vec<Plot> {
        let ways = self.net.ways();
        let stays = crate::par::map(self.plots.len(), 256, |k| !self.plots[k].bare() && self.stays_by(&self.plots[k], &ways));
        self.plots.iter().zip(stays).filter(|(_, stays)| *stays).map(|(p, _)| p.clone()).collect()
    }

    /// Whether a plot would stay as it is when plots are laid out again:
    /// still clear of the ways, on a street, and clear of the services.
    /// (`ways`: `near::Ways` of `self.net`.)
    pub(crate) fn stays_by(&self, p: &Plot, ways: &crate::near::Ways) -> bool {
        let net = &self.net;
        // The footprint a little in from its edges (its front lies on
        // the road's edge). Measured exactly: a mask on a half-unit
        // grid read a unit-deep plot as under its own street on
        // about one street in four, and every new road anywhere
        // then cleared their houses.
        let clear = p.foot.iter().map(|&q| lerp(q, p.centre, 0.25)).chain([p.centre]).all(|q| !ways.over_way(net, q, 0.05));
        let fm = lerp(p.front[0], p.front[1], 0.5);
        let road = ways.nearest_on(net, fm, 1.6, |s| s.way.is_road()).is_some_and(|(s, _, _, d)| net.fronted(s) && d < net.segs[s].way.half() + 0.35);
        clear && road && self.clear_of_services(&p.poly)
    }

    /// The plots there would be with a planned way built (`plan_way`'s
    /// net and new segments), as `refresh_plots` would lay them, the
    /// ground under it settled first: to show what a road would make
    /// before it's built. Only those that aren't there now.
    pub fn plots_with(&self, net: &crate::net::Net, segs: &[usize]) -> Vec<Plot> {
        let mut g = self.clone();
        g.net = net.clone();
        g.net.index();
        g.settle(segs);
        let keep = g.kept_plots();
        let n = keep.len();
        let mut out = lay_out_kept(&g, &keep, &self.laid_kept).0;
        out.drain(..n);
        let now = crate::near::Points::new(&self.plots.iter().map(|q| Some(q.centre)).collect::<Vec<_>>(), 2.0);
        let mut near = Vec::new();
        out.retain(|p| {
            now.around(p.centre, 0.02, &mut near);
            !near.iter().map(|&j| &self.plots[j]).any(|q| dist(q.centre, p.centre) < 0.02 && q.poly.len() == p.poly.len())
        });
        out
    }

    /// The plot at a point.
    pub fn plot_at(&self, p: P) -> Option<usize> {
        self.plots.iter().position(|q| inside(&q.poly, p))
    }

    /// Zone (or with None, unzone) a plot; an empty one only. Returns the
    /// cost (nothing: see `ZONE_COST`), or None if nothing changed.
    pub fn zone_plot(&mut self, k: usize, zone: Option<Zone>) -> Option<f64> {
        let p = self.plots.get(k)?;
        if (p.zone == zone && !p.parking && !p.green) || p.building.is_some() || (zone.is_some() && !self.owns(p.centre)) {
            return None;
        }
        let cost = if zone.is_some() { ZONE_COST * crate::net::price_index(self.year()) } else { 0.0 };
        self.money -= cost;
        self.plots[k].zone = zone;
        self.plots[k].parking = false;
        self.plots[k].green = false;
        Some(cost)
    }

    /// Zone every empty plot along the same side of the same street as
    /// plot k. Returns how many were zoned and the cost. Parks and
    /// parking lots along it stay (zoning one plot at a time turns them
    /// back).
    pub fn zone_side(&mut self, k: usize, zone: Option<Zone>) -> (usize, f64) {
        let Some(p) = self.plots.get(k) else { return (0, 0.0) };
        let (st, l) = (p.street, p.left);
        let mut n = 0;
        let mut cost = 0.0;
        for j in 0..self.plots.len() {
            if self.plots[j].street == st && self.plots[j].left == l && !self.plots[j].green && !self.plots[j].parking {
                if let Some(c) = self.zone_plot(j, zone) {
                    n += 1;
                    cost += c;
                }
            }
        }
        (n, cost)
    }
}

/// Price of zoning a plot, in 1885 dollars: nothing, and a town in the
/// red may still zone, so it can grow its way out (Kyle: "it shouldn't
/// cost to place zones I think. I can't place homes because I'm negative
/// money, so I can't get more property to get more taxes").
pub const ZONE_COST: f64 = 0.0;
/// A parking lot: to lay, to keep a month, and how far it serves.
pub const PARKING_COST: f64 = 250.0;
pub const PARKING_UPKEEP: f64 = 0.5;
pub const PARKING_REACH: f32 = 3.0;
/// A park on plots: to lay out and to keep a month, per unit of area
/// (a plot is about one), as a park service's own square costs (and the
/// upkeep grows as parks get pools and courts: `TECH_UPKEEP`).
pub const GREEN_COST: f64 = 250.0;
pub const GREEN_UPKEEP: f64 = 4.0;
/// Two park plots this close are one park.
const GREEN_JOIN: f32 = 0.12;

/// How far a park on plots reaches, by its whole area: a single plot's
/// about as far as a park service's square (4), a park filling an odd
/// corner less, neighbouring plots together further, up to 6.
pub fn green_reach(area: f32) -> f32 {
    (3.0 + area).clamp(3.0, 6.0)
}

impl Game {
    /// Make plot k a parking lot (clearing what stands there), as the
    /// tile game: the cost, or why not.
    pub fn plan_parking(&self, k: usize) -> Result<f64, String> {
        let p = self.plots.get(k).ok_or("Parking lots go on plots")?;
        if self.year() < crate::era::SHIFT_YEAR {
            return Err(format!("Parking lots come with the motor age ({})", crate::era::SHIFT_YEAR));
        }
        if p.parking {
            return Err("Already a parking lot".into());
        }
        if !self.owns(p.centre) {
            return Err("The town doesn't own that land".into());
        }
        let cost = (PARKING_COST * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    pub fn make_parking(&mut self, k: usize) -> Result<f64, String> {
        let cost = self.plan_parking(k)?;
        let p = &mut self.plots[k];
        p.building = None;
        p.zone = None;
        p.parking = true;
        p.st = PlotState::default();
        self.money -= cost;
        Ok(cost)
    }

    /// Lay out plot k as a park (clearing its zone or parking lot; not a
    /// building): the cost, or why not.
    pub fn plan_green(&self, k: usize) -> Result<f64, String> {
        let p = self.plots.get(k).ok_or("Parks go on plots")?;
        if p.green {
            return Err("Already a park".into());
        }
        if p.building.is_some() {
            return Err("A building stands there (bulldoze it first)".into());
        }
        if !self.owns(p.centre) {
            return Err("The town doesn't own that land".into());
        }
        let cost = (GREEN_COST * p.area() as f64 * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    pub fn make_green(&mut self, k: usize) -> Result<f64, String> {
        let cost = self.plan_green(k)?;
        let p = &mut self.plots[k];
        p.zone = None;
        p.parking = false;
        p.green = true;
        self.money -= cost;
        Ok(cost)
    }

    /// Lay out every empty plot along the same side of the same street as
    /// plot k as park: how many, and the cost.
    pub fn green_side(&mut self, k: usize) -> (usize, f64) {
        let Some(p) = self.plots.get(k) else { return (0, 0.0) };
        let (st, l) = (p.street, p.left);
        let (mut n, mut cost) = (0, 0.0);
        for j in 0..self.plots.len() {
            if self.plots[j].street == st && self.plots[j].left == l && let Ok(c) = self.make_green(j) {
                n += 1;
                cost += c;
            }
        }
        (n, cost)
    }

    /// The parks on plots: each a group of neighbouring park plots.
    pub fn green_parks(&self) -> Vec<Vec<usize>> {
        let ks: Vec<usize> = (0..self.plots.len()).filter(|&k| self.plots[k].green).collect();
        let near = |a: usize, b: usize| {
            let (pa, pb) = (&self.plots[a].poly, &self.plots[b].poly);
            dist(self.plots[a].centre, self.plots[b].centre) < 4.0
                && (pa.iter().any(|&q| crate::ground::poly_distance(pb, q) < GREEN_JOIN) || pb.iter().any(|&q| crate::ground::poly_distance(pa, q) < GREEN_JOIN))
        };
        let mut group: Vec<usize> = (0..ks.len()).collect();
        fn root(g: &mut [usize], mut i: usize) -> usize {
            while g[i] != i {
                g[i] = g[g[i]];
                i = g[i];
            }
            i
        }
        for i in 0..ks.len() {
            for j in i + 1..ks.len() {
                if near(ks[i], ks[j]) {
                    let (a, b) = (root(&mut group, i), root(&mut group, j));
                    group[a.max(b)] = a.min(b);
                }
            }
        }
        let mut out: Vec<Vec<usize>> = Vec::new();
        let mut at = vec![usize::MAX; ks.len()];
        for i in 0..ks.len() {
            let r = root(&mut group, i);
            if at[r] == usize::MAX {
                at[r] = out.len();
                out.push(Vec::new());
            }
            out[at[r]].push(ks[i]);
        }
        out
    }

    /// Whether a place works in the motor age: it fronts a wide road
    /// (avenue or wider) or has a parking lot or garage within reach.
    pub fn car_ready_at(&self, at: P, front: Option<usize>) -> bool {
        front.is_some_and(|s| self.net.segs[s].way.lanes() >= 2)
            || self.garage_near(at)
            || self.plots.iter().any(|q| q.parking && dist(q.centre, at) <= PARKING_REACH)
    }

    /// `car_ready_at`, finding the parking lots by the tick's index.
    pub(crate) fn car_ready_in(&self, at: P, front: Option<usize>, idx: &crate::near::Tick) -> bool {
        front.is_some_and(|s| self.net.segs[s].way.lanes() >= 2) || self.garage_near(at) || {
            let mut near = Vec::new();
            idx.parking.around(at, PARKING_REACH, &mut near);
            near.iter().any(|&j| self.plots[j].parking && dist(self.plots[j].centre, at) <= PARKING_REACH)
        }
    }

    /// Whether plot k works in the motor age: as `car_ready_at`, or a home
    /// with room behind it on a deep plot (a garage out back, or a car park
    /// behind flats).
    pub fn car_ready_plot(&self, k: usize, front: Option<usize>) -> bool {
        let p = &self.plots[k];
        self.home_garage(k) || self.car_ready_at(p.centre, front)
    }

    /// Whether plot k is a home on a deep plot that keeps its yard, for
    /// its own cars (see `Plot::keeps_yard`).
    pub fn home_garage(&self, k: usize) -> bool {
        let p = &self.plots[k];
        p.zone == Some(Zone::Res) && p.keeps_yard()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::net::Way;

    fn flat_game() -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g
    }

    #[test]
    fn a_straight_street_gets_a_row_of_unit_plots_each_side() {
        let mut g = flat_game();
        g.build_way(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false);
        let n = g.plots.len();
        // Ten units long, a half past each dead end: 11 a side.
        assert_eq!(n, 22, "{n}");
        for p in &g.plots {
            assert!((p.area() - 1.0).abs() < 0.02, "{}", p.area());
            assert!(p.poly.len() >= 3 && p.poly.len() <= MAX_SIDES);
            assert!(inside(&p.poly, p.centre));
            assert!((len(p.face) - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_straight_street_gets_all_its_plots_wherever_it_lies() {
        // Ten units of frontage are ten plots (and a half past each dead
        // end): the rounding of points along the street once measured it
        // short here and there, and a side got ten plots 1.1 wide.
        for k in 0..24 {
            let (x, z) = (12.0 + k as f32 * 2.37, 14.0 + k as f32 * 1.91);
            let mut g = flat_game();
            g.build_way(&straight([x, z], [x + 10.0, z]), Way::Street, false);
            assert_eq!(g.plots.len(), 22, "street at {x},{z}");
            let mut g = flat_game();
            g.build_way(&straight([x, z], [x, z + 10.0]), Way::Street, false);
            assert_eq!(g.plots.len(), 22, "street at {x},{z} running south");
        }
    }

    #[test]
    fn the_plots_a_planned_road_shows_are_those_building_it_lays() {
        // Kyle: "I'd like the road tool to show projected plots when
        // you're drawing the road". A street behind one with plots, the
        // block between them, and one crossing them both.
        let mut g = flat_game();
        g.build_way(&straight([20.0, 20.0], [32.0, 20.0]), Way::Street, false);
        g.plots[3].zone = Some(Zone::Res);
        for b in [straight([20.0, 23.0], [32.0, 23.0]), straight([26.0, 17.0], [26.0, 26.0])] {
            let (plan, net, segs) = g.plan_way(&b, Way::Street, false);
            assert!(plan.problem.is_none());
            let shown = g.plots_with(&net, &segs);
            // (Only those that change: the rest are laid as they were.)
            assert!(shown.len() >= 6, "{}", shown.len());
            let before = g.plots.clone();
            g.build_way(&b, Way::Street, false);
            let laid: Vec<&Plot> = g.plots.iter().filter(|p| !before.iter().any(|q| dist(q.centre, p.centre) < 0.02 && q.poly.len() == p.poly.len())).collect();
            assert_eq!(shown.len(), laid.len());
            for p in &shown {
                assert!(laid.iter().any(|q| dist(q.centre, p.centre) < 1e-4 && q.poly == p.poly), "{:?} shown but not laid", p.centre);
            }
            // The zoned plot is no new one (it's kept as it was).
            assert!(!shown.iter().any(|p| dist(p.centre, before[3].centre) < 0.02));
        }
    }

    #[test]
    fn plots_on_a_curve_and_at_an_angled_junction_are_polygons_that_dont_overlap() {
        let mut g = flat_game();
        g.build_way(&bent([20.0, 20.0], [30.0, 16.0], [40.0, 24.0]), Way::Street, false);
        g.build_way(&straight([30.0, 18.0], [26.0, 30.0]), Way::Street, false);
        assert!(g.plots.len() > 30);
        for (i, a) in g.plots.iter().enumerate() {
            assert!(a.poly.len() >= 3 && a.poly.len() <= MAX_SIDES);
            assert!(a.area() >= 0.99);
            for b in &g.plots[i + 1..] {
                assert!(shared(&a.poly, &b.poly) < 0.03, "overlap {}", shared(&a.poly, &b.poly));
            }
        }
        // Some aren't rectangles.
        assert!(g.plots.iter().any(|p| p.poly.len() != 4 || (p.area() - 1.0).abs() > 0.05));
    }

    #[test]
    fn zoned_plots_survive_new_roads_and_a_side_zones_at_once() {
        let mut g = flat_game();
        g.build_way(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false);
        let k = g.plot_at([25.5, 20.9]).unwrap();
        let (n, _) = g.zone_side(k, Some(Zone::Res));
        assert_eq!(n, 11);
        let zoned: Vec<P> = g.plots.iter().filter(|p| p.zone.is_some()).map(|p| p.centre).collect();
        // A cross street through the zoned side takes the plots it covers.
        g.build_way(&straight([25.0, 20.0], [25.0, 28.0]), Way::Street, false);
        let still = g.plots.iter().filter(|p| p.zone == Some(Zone::Res)).count();
        assert!(still >= 8 && still < 11, "{still}");
        assert!(g.plots.iter().filter(|p| p.zone.is_some()).all(|p| zoned.iter().any(|c| dist(*c, p.centre) < 1e-4)));
        // Taking the street away leaves zoned plots with no road: gone.
        while let Some(s) = g.net.segs.iter().position(|_| true) {
            let mid = eval(&g.net.bez(s), 0.5);
            g.bulldoze_at(mid);
        }
        assert!(g.plots.is_empty(), "{}", g.plots.len());
    }

    #[test]
    fn zoned_plots_stay_put_when_a_road_is_built_elsewhere_wherever_their_street_lies() {
        // However the street falls between the half-unit grid lines.
        for k in 0..10 {
            let z = 20.0 + k as f32 * 0.05;
            let mut g = flat_game();
            g.build_way(&straight([20.0, z], [30.0, z]), Way::Street, false);
            let k = g.plot_at([25.5, z + 0.9]).unwrap();
            let (n, _) = g.zone_side(k, Some(Zone::Res));
            assert!(n >= 10, "{n}");
            g.build_way(&straight([20.0, 40.0], [30.0, 40.0]), Way::Street, false);
            let still = g.plots.iter().filter(|p| p.zone == Some(Zone::Res)).count();
            assert_eq!(still, n, "street at z {z}");
        }
    }

    /// Every plot convex, of 3 to 6 sides, holding its building, and no
    /// two overlapping.
    fn sound(g: &Game) {
        for (i, a) in g.plots.iter().enumerate() {
            assert!(a.poly.len() >= 3 && a.poly.len() <= MAX_SIDES, "{} sides", a.poly.len());
            assert_eq!(hull(&a.poly).len(), a.poly.len(), "not convex: {:?}", a.poly);
            assert!(a.foot.iter().all(|&q| inside(&a.poly, lerp(q, a.centre, 0.01))), "building off its plot at {:?}", a.centre);
            for b in &g.plots[i + 1..] {
                assert!(shared(&a.poly, &b.poly) < 0.03, "overlap {} at {:?}", shared(&a.poly, &b.poly), a.centre);
            }
        }
    }

    /// How far a plot runs back from its front.
    fn depth(p: &Plot) -> f32 {
        let back = mul(p.face, -1.0);
        p.poly.iter().map(|&q| dot(sub(q, p.front[0]), back)).fold(0.0, f32::max)
    }

    #[test]
    fn a_road_drawn_with_deep_plots_has_them_twice_as_deep_the_building_at_the_front() {
        // Kyle picked "Plot depth per road": a downtown street's shallow
        // plots and a suburban lane's deep ones.
        let mut g = flat_game();
        let b = straight([20.0, 20.0], [30.0, 20.0]);
        let (plan, net, segs) = g.plan_way_deep(&b, Way::Street, false, true);
        assert!(plan.problem.is_none());
        let shown = g.plots_with(&net, &segs);
        g.build_way_deep(&b, Way::Street, false, true);
        assert!(g.net.segs.iter().all(|s| s.deep));
        assert_eq!(g.plots.len(), 22);
        assert_eq!(shown.len(), 22, "the road tool shows the deep plots it will make");
        for p in &g.plots {
            assert!((p.area() - 2.0).abs() < 0.03, "{}", p.area());
            assert!((depth(p) - DEEP).abs() < 0.01, "{}", depth(p));
            // The building stands at the front, the yard behind.
            assert!((dot(sub(p.centre, p.front[0]), mul(p.face, -1.0)) - 0.5).abs() < 0.01);
        }
        sound(&g);
        // A street drawn without them beside it: as in a town without.
        let b = straight([20.0, 40.0], [30.0, 40.0]);
        g.build_way(&b, Way::Street, false);
        assert!(!g.net.segs.iter().all(|s| s.deep));
        let mut h = flat_game();
        h.build_way(&b, Way::Street, false);
        let theirs: Vec<&Vec<P>> = g.plots.iter().filter(|p| p.centre[1] > 35.0).map(|p| &p.poly).collect();
        assert_eq!(theirs, h.plots.iter().map(|p| &p.poly).collect::<Vec<_>>());
    }

    #[test]
    fn an_avenues_plots_run_two_deep_a_boulevards_three_the_building_at_the_front() {
        // Kyle's call 4: "auto by road choice". Each road alone, and then
        // all three in one town (each as it was alone).
        let roads = [(Way::Lane, 30.0, PLOT_DEPTH), (Way::Street, 50.0, PLOT_DEPTH), (Way::Avenue, 70.0, AVENUE_DEPTH), (Way::Boulevard, 90.0, BOULEVARD_DEPTH)];
        let open = || {
            let mut g = flat_game();
            g.year_set(1920);
            g
        };
        let mut all = open();
        for &(way, y, want) in &roads {
            let b = straight([20.0, y], [30.0, y]);
            let mut g = open();
            g.build_way(&b, way, false);
            assert!(g.plots.len() >= 18, "{way:?}: {}", g.plots.len());
            for p in &g.plots {
                assert!((depth(p) - want).abs() < 0.01, "{way:?}: {}", depth(p));
                // A unit wide (the ends may run on round the road's end).
                assert!(dist(p.front[0], p.front[1]) < 1.6, "{way:?}: {}", dist(p.front[0], p.front[1]));
                assert!((dot(sub(p.centre, p.front[0]), mul(p.face, -1.0)) - 0.5).abs() < 0.01);
            }
            sound(&g);
            all.build_way(&b, way, false);
            let mine: Vec<&Vec<P>> = all.plots.iter().filter(|p| (p.centre[1] - y).abs() < 5.0).map(|p| &p.poly).collect();
            assert_eq!(mine, g.plots.iter().map(|p| &p.poly).collect::<Vec<_>>(), "{way:?}");
        }
    }

    #[test]
    fn plots_backing_onto_each_other_share_the_land_between_the_roads() {
        // (back street's depth, its centre line): two deep streets with
        // 3 between their edges, 1.5 each; deep and shallow with 2.5, the
        // shallow keeping its 1 and the deep the rest; two deep with 5.5,
        // meeting halfway (filling the block); deep and shallow with 6,
        // the deep twice as deep; two deep farther apart than `FILL_GAP`,
        // each its own 2.
        for (deep_b, z, want_a, want_b) in [(true, 24.0, 1.5, 1.5), (false, 23.5, 1.5, 1.0), (true, 26.5, 2.75, 2.75), (false, 27.0, 4.0, 2.0), (true, 29.5, 2.0, 2.0)] {
            for first_a in [true, false] {
                let mut g = flat_game();
                let a = straight([20.0, 20.0], [30.0, 20.0]);
                let b = straight([20.0, z], [30.0, z]);
                if first_a {
                    g.build_way_deep(&a, Way::Street, false, true);
                    g.build_way_deep(&b, Way::Street, false, deep_b);
                } else {
                    g.build_way_deep(&b, Way::Street, false, deep_b);
                    g.build_way_deep(&a, Way::Street, false, true);
                }
                sound(&g);
                let between = |p: &Plot| p.centre[1] > 20.0 && p.centre[1] < z;
                assert_eq!(g.plots.iter().filter(|p| between(p)).count(), 22, "back street at {z}");
                // (Those at the ends stay as deep as their road's, as
                // corner plots do.)
                let mid = |p: &&Plot| between(p) && p.centre[0] > 21.0 && p.centre[0] < 29.0;
                let of_a: Vec<f32> = g.plots.iter().filter(mid).filter(|p| p.face[1] < 0.0).map(depth).collect();
                let of_b: Vec<f32> = g.plots.iter().filter(mid).filter(|p| p.face[1] > 0.0).map(depth).collect();
                assert!(of_a.len() >= 7 && of_b.len() >= 7, "back street at {z}: {} {}", of_a.len(), of_b.len());
                assert!(of_a.iter().all(|d| (d - want_a).abs() < 0.02), "{of_a:?}");
                assert!(of_b.iter().all(|d| (d - want_b).abs() < 0.02), "{of_b:?}");
            }
        }
        // Two shallow streets with less than two buildings' room between:
        // as ever, the first laid out keeps its own and the other none.
        let mut g = flat_game();
        g.build_way_deep(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false, true);
        g.build_way(&straight([20.0, 22.8], [30.0, 22.8]), Way::Street, false);
        sound(&g);
    }

    #[test]
    fn a_blocks_plots_run_back_to_meet_so_its_middle_isnt_left_empty() {
        // Four streets round a block 12 by 6 between centre lines (11 by
        // 5 inside the sidewalks), each order they might be drawn in.
        let sides = [
            straight([20.0, 20.0], [32.0, 20.0]),
            straight([32.0, 20.0], [32.0, 26.0]),
            straight([32.0, 26.0], [20.0, 26.0]),
            straight([20.0, 26.0], [20.0, 20.0]),
        ];
        for order in [[0, 1, 2, 3], [0, 2, 1, 3], [3, 1, 2, 0]] {
            let mut g = flat_game();
            for k in order {
                g.build_way(&sides[k], Way::Street, false);
            }
            sound(&g);
            let inside: Vec<&Plot> = g.plots.iter().filter(|p| p.centre[0] > 20.0 && p.centre[0] < 32.0 && p.centre[1] > 20.0 && p.centre[1] < 26.0).collect();
            let built: f32 = inside.iter().map(|p| p.area()).sum();
            let cover = built / (11.0 * 5.0);
            assert!(cover > 0.85, "{order:?}: {cover} of the block in {} plots", inside.len());
            // The long sides' middle plots meet halfway.
            for p in inside.iter().filter(|p| p.centre[0] > 23.0 && p.centre[0] < 29.0 && p.face[0].abs() < 0.1) {
                assert!((depth(p) - 2.5).abs() < 0.02, "{order:?}: {}", depth(p));
            }
        }
    }

    #[test]
    fn parallel_streets_plots_meet_those_of_the_next_not_the_one_beyond() {
        let mut g = flat_game();
        for y in [20.0, 26.0, 32.0] {
            g.build_way(&straight([20.0, y], [32.0, y]), Way::Street, false);
        }
        sound(&g);
        let mid: Vec<&Plot> = g.plots.iter().filter(|p| p.centre[0] > 22.0 && p.centre[0] < 30.0).collect();
        assert!(mid.len() >= 4 * 7, "{}", mid.len());
        for p in mid {
            let outer = p.centre[1] < 20.0 || p.centre[1] > 32.0;
            let want = if outer { PLOT_DEPTH } else { 2.5 };
            assert!((depth(p) - want).abs() < 0.02, "at {:?}: {}", p.centre, depth(p));
        }
    }

    #[test]
    fn a_site_may_take_a_built_plots_yard_but_not_its_building() {
        use crate::services::{Service, built_over, site_at};
        // Plots of two streets 3 apart meet halfway; a home on the back
        // street's plot behind where a 2-deep site goes on the front one.
        let mut g = flat_game();
        g.build_way(&straight([20.0, 20.0], [32.0, 20.0]), Way::Street, false);
        g.build_way(&straight([20.0, 24.0], [32.0, 24.0]), Way::Street, false);
        let k = (0..g.plots.len()).filter(|&k| g.plots[k].face[1] > 0.5 && g.plots[k].centre[1] < 24.0).min_by(|&a, &b| dist(g.plots[a].centre, [26.0, 23.0]).total_cmp(&dist(g.plots[b].centre, [26.0, 23.0]))).unwrap();
        assert!((depth(&g.plots[k]) - 1.5).abs() < 0.02);
        g.plots[k].building = Some(Building::new(BKind::Cottage, 0));
        let at = [g.plots[k].centre[0], 21.0];
        let (site, _) = site_at(&g.net, Service::Power, at).unwrap();
        assert_eq!(Service::Power.depth(), 2.0);
        assert!(shared(&g.plots[k].poly, &site.corners) > 0.05, "the site reaches its yard");
        assert!(!built_over(&g, &site.corners, None), "only its yard");
        let before = g.plots[k].area();
        g.put_site(site.clone());
        let p = g.plots.iter().find(|p| p.building.is_some()).unwrap();
        assert!(p.area() < before - 0.2 && shared(&p.poly, &site.corners) < 0.01, "{} {}", p.area(), before);
        sound(&g);
        // A site over the building itself is refused.
        let (over, _) = site_at(&g.net, Service::Power, [at[0] + 0.5, 23.0]).unwrap();
        assert!(built_over(&g, &over.corners, None));
    }

    #[test]
    fn deep_plots_round_a_bend_and_at_angled_junctions_hold_their_buildings() {
        let mut g = flat_game();
        g.build_way_deep(&bent([20.0, 20.0], [30.0, 16.0], [40.0, 24.0]), Way::Street, false, true);
        g.build_way_deep(&straight([30.0, 18.0], [26.0, 30.0]), Way::Street, false, true);
        g.build_way_deep(&bent([44.0, 30.0], [48.0, 26.0], [52.0, 30.0]), Way::Lane, false, true);
        sound(&g);
        assert!(g.plots.len() > 40, "{}", g.plots.len());
        assert!(g.plots.iter().filter(|p| depth(p) > 1.9).count() > 25);
    }

    #[test]
    fn a_roads_plot_depth_keeps_through_splits_and_saves() {
        let mut g = flat_game();
        g.build_way_deep(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false, true);
        g.build_way(&straight([25.0, 14.0], [25.0, 26.0]), Way::Street, false);
        // The deep street, cut in two by the crossing: both halves deep.
        let deep: Vec<bool> = g.net.segs.iter().map(|s| s.deep).collect();
        assert_eq!(deep.iter().filter(|&&d| d).count(), 2, "{deep:?}");
        let h = Game::decode(&g.encode()).unwrap();
        assert_eq!(h.net.segs.iter().map(|s| s.deep).collect::<Vec<_>>(), deep);
        // Taking the crossing away joins the halves again, still deep.
        g.bulldoze_at([25.0, 15.0]);
        g.bulldoze_at([25.0, 25.0]);
        assert_eq!(g.net.segs.len(), 1);
        assert!(g.net.segs[0].deep);
        // A deep street running on into a shallow one stays two.
        let mut g = flat_game();
        g.build_way_deep(&straight([20.0, 20.0], [25.0, 20.0]), Way::Street, false, true);
        g.build_way(&straight([25.0, 20.0], [30.0, 20.0]), Way::Street, false);
        g.net.merge_through();
        assert_eq!(g.net.segs.len(), 2);
        g.refresh_plots();
        sound(&g);
        assert_eq!(g.plots.iter().filter(|p| p.centre[0] < 24.5 && depth(p) > 1.9).count(), 10);
    }

    /// Land within a plot's depth of a road's edge, within `r` of `o`,
    /// that's neither road nor plot.
    fn gap_near(g: &Game, o: P, r: f32) -> f32 {
        let step = 0.05;
        let k = (r / step) as i32;
        let mut n = 0;
        for iy in -k..=k {
            for ix in -k..=k {
                let q = [o[0] + ix as f32 * step, o[1] + iy as f32 * step];
                if dist(q, o) > r || g.net.over_way(q, 0.0) {
                    continue;
                }
                let band = g.net.nearest_on(q, 3.0, |s| s.way.is_road()).is_some_and(|(s, _, _, d)| d - g.net.segs[s].way.half() < depth_of(&g.net, s) - 0.02);
                if band && !g.plots.iter().any(|p| inside(&p.poly, q)) {
                    n += 1;
                }
            }
        }
        n as f32 * step * step
    }

    #[test]
    fn plots_meet_round_the_outside_of_a_bend_and_across_a_t() {
        // Kyle picked "Better odd corners". Round a bend the two
        // stretches' plots meet along a mitre (round the outside they left
        // a wedge, 2.5 to 6 square units; round the inside of deep plots,
        // one; at a slight kink a plot was dropped); across a T's mouth the far side's plots run on (the stem's
        // edge, carried on past its end, cut a gap there).
        for deg in [5.0f32, 15.0, 30.0, 45.0, 60.0, 90.0, 105.0, 120.0] {
            for deep in [false, true] {
                let mut g = flat_game();
                let k = [30.0, 30.0];
                let a = (-deg).to_radians();
                g.build_way_deep(&straight([22.0, 30.0], k), Way::Street, false, deep);
                g.build_way_deep(&straight(k, [k[0] + 8.0 * a.cos(), k[1] + 8.0 * a.sin()]), Way::Street, false, deep);
                sound(&g);
                let gap = gap_near(&g, k, 4.5);
                assert!(gap < 0.4, "a {deg} degree bend (deep {deep}) leaves {gap:.2}");
            }
        }
        let mut g = flat_game();
        g.build_way(&straight([20.0, 30.0], [34.0, 30.0]), Way::Street, false);
        g.build_way(&straight([27.0, 30.0], [27.0, 38.0]), Way::Street, false);
        sound(&g);
        assert!(gap_near(&g, [27.0, 30.0], 2.6) < 0.05);
        assert!(g.plot_at([27.0, 29.0]).is_some(), "the far side runs on across the mouth");
    }

    #[test]
    fn plots_fill_the_corners_of_a_fork_and_an_angled_crossing() {
        // Where a corner is too sharp for the end plot's building it
        // joins the next plot along (they were dropped, leaving the
        // corner bare).
        let mut g = flat_game();
        let n = [30.0, 30.0];
        g.build_way(&straight([22.0, 30.0], n), Way::Street, false);
        for deg in [-30.0f32, 30.0] {
            let a = deg.to_radians();
            g.build_way(&straight(n, [n[0] + 8.0 * a.cos(), n[1] + 8.0 * a.sin()]), Way::Street, false);
        }
        sound(&g);
        let fork = gap_near(&g, n, 2.6);
        let mut g = flat_game();
        let c = [30.0, 30.0];
        let a = 60f32.to_radians();
        g.build_way(&straight([23.0, 30.0], [37.0, 30.0]), Way::Street, false);
        g.build_way(&straight([c[0] - 6.0 * a.cos(), c[1] - 6.0 * a.sin()], [c[0] + 6.0 * a.cos(), c[1] + 6.0 * a.sin()]), Way::Street, false);
        sound(&g);
        let cross = gap_near(&g, c, 2.6);
        assert!(fork < 0.4 && cross < 0.6, "fork {fork:.2}, crossing {cross:.2}");
        // Most plots are still a single building's: only corners join.
        assert!(g.plots.iter().filter(|p| p.area() > 1.6).count() <= 4);
    }

    #[test]
    fn hull_is_anticlockwise_and_convex() {
        let h = hull(&[[0.0, 0.0], [2.0, 0.0], [1.0, 1.0], [2.0, 2.0], [0.0, 2.0], [1.0, 0.5]]);
        assert_eq!(h.len(), 4);
        assert!(area(&h) > 0.0);
    }
}
