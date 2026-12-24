//! Procedural low-poly models. Each fits one tile ([-0.5, 0.5] in X and Z),
//! sits on y = 0 and faces +Z (its front, door or platform side).

use crate::mesh::*;

mod parks;
pub use parks::{park_look, PARK_LOOKS, PARK_VARIANTS, PIECES as PARK_PIECES, PIECE_BACKSTOP, PIECE_BANDSTAND, PIECE_BLEACHERS, PIECE_FOUNTAIN, PIECE_MAST, PIECE_MONUMENT, PIECE_PLAYGROUND, PIECE_PLAYGROUND_LATER};
mod air;
mod annexes;
pub(crate) mod amenity;
pub mod bigserv;
mod campus;
pub(crate) mod civic;
mod homes;
pub use homes::{drive_down, drive_strip, drive_x, Home, DRIVE_HALF, DRIVE_X, GARAGE_APRON, GARAGE_HALF, HOME_LOOKS};
pub use air::{APRON, FIELD_LOOKS, LIGHT_PLANE, LIVERIES, PLANE_ERAS, RUNWAY};
mod cycle;
mod motor;
pub use cycle::{CYCLE_FRAMES, CYCLE_LOOKS, CYCLE_STEP};
pub use motor::{bus_era, car_era, exhaust, loco_era, truck_era, BOXCARS, BUS_ERAS, CARS, CAR_BODIES, CAR_ERAS, LOCO_ERAS, TRUCK_ERAS};
mod buildings;
pub use buildings::{ProcClass, ProcSpec};
mod skyscrapers;
pub use skyscrapers::{FLOOR_H, LodTier, SkySpec};
mod power;
pub use power::{stacks, PLANT_KINDS, ROTOR_STEPS, TURBINES, TURBINE_HUB, WIRES, WIRE_Y};
mod ships;
pub mod site;
pub mod play;
pub mod dock;
pub use ships::SHIP_KINDS;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Model {
    /// Buildings: (variant, level 1..=3) or (level).
    Rowhouse(u8, u8),
    Tenement(u8, u8),
    Detached(u8, u8),
    /// A rail-era cottage on a big lot: variant, level.
    Cottage(u8, u8),
    /// A streetcar-suburb house (variant, level).
    Suburban(u8, u8),
    Apartment(u8, u8),
    /// Later styles of the motor-age kinds: (style 0..4, variant, level).
    /// Style 0 1940s-50s, 1 1960s-70s, 2 1980s-90s, 3 2000s-10s.
    House(u8, u8, u8),
    /// Shopping mall: 0 trading, 1 dead.
    Mall(u8),
    /// Town centre on a redeveloped mall.
    TownCentre,
    /// A school of a later generation: 0 1945, 1 1970, 2 1985 on.
    SchoolGen(u8),
    /// The rest of a big building's footprint: see `GROUNDS_*`.
    Grounds(u8),
    Block(u8, u8, u8),
    /// Townhouses: (style 0..TOWNHOUSE_STYLES, variant, level).
    Townhouse(u8, u8, u8),
    /// Apartment tower: (style 0..HIGHRISE_STYLES, variant, level).
    Tower(u8, u8, u8),
    /// Office building: (style 0..HIGHRISE_STYLES, variant, level).
    Office(u8, u8, u8),
    Retail(u8, u8, u8),
    Works(u8, u8, u8),
    Mill(u8, u8),
    Factory(u8, u8),
    Shop(u8, u8),
    Store(u8, u8),
    /// A shop's sign by the street (see `crate::shops`): style, colour.
    Sign(u8, u8),
    /// A trade emblem for an early shop (see `shops::emblem`).
    Emblem(u8),
    /// A building merged across two lots (see `era_sim::merge`): kind (0
    /// emporium, 1 department store, 2 mill complex, 3 factory works, 4
    /// mansion block, 5 apartment court, 6 villa, 7 estate house), variant
    /// (0..2), level. Two tiles
    /// wide, centred between them, front toward +Z.
    Wide(u8, u8, u8),
    /// Passenger railway depot across era tiers: 0 wayside brick/timber, 1 expanded brick junction, 2 modern glazed commuter.
    Depot(u8),
    /// Freight railway depot across era tiers: 0 timber goods shed, 1 brick freight house, 2 corrugated intermodal transload shed.
    FreightDepot(u8),
    /// Demand-driven facility growth annexes (`models::annexes`, issue #13).
    RailPlatform(u8),
    FreightSiding(u8),
    DockBerth(u8),
    DockWarehouse(u8),
    AirportWing(u8),
    AirportRunway(u8),
    /// Police station by era (`0` Victorian stone constabulary, `1` Art Deco brick/limestone precinct,
    /// `2` mid-century concrete & brick civic station, `3` contemporary glass & steel public safety hub).
    Police(u8),
    /// Fire station by era (`0` Victorian brick firehouse w/ hose/bell tower, `1` Art Deco motor firehouse,
    /// `2` mid-century concrete drive-through hall, `3` contemporary steel, glass & brick fire-rescue station).
    FireStation(u8),
    School,
    /// The college's campus by its technology (1 to 6): it grows a
    /// building or two at each refit (`models::campus`).
    College(u8),
    /// A port terminal complex by era (0 Victorian brick wharf, 1 mid-century concrete/cranes, 2 modern container terminal).
    Port(u8),
    /// A finger pier / jetty on pilings, from the quay wall out along +Z (0 timber, 1 concrete, 2 deep-water).
    Jetty(u8),
    /// A burned-out shell: 0 small house or shop, 1 tall block, 2 mill.
    Ruin(u8),
    FireEngine,
    /// Mid-century red-and-white pumper fire engine (1955–1989).
    FireEngineModern,
    /// Contemporary heavy aerial ladder & rescue pumper truck (1990+).
    FireEngineAerial,
    /// Horse-drawn steam pumper (rail era).
    FireWagon,
    /// Road-going police patrol cruiser (0 classic prowl car, 1 modern black-and-white).
    PoliceCar(u8),
    /// An ambulance: the motor ones by era (`AMBULANCES`: a van of the
    /// 1910s, a long car of the 1950s, today's box), then the horse-drawn
    /// one at a frame of the horse's trot (`HORSE_AMBULANCE` on).
    Ambulance(u8),
    /// Two attendants with a stretcher, at a frame of their walk: by dress
    /// (white coats, white tunics, navy), and with someone on it or not
    /// (`bearers`).
    Bearers(u8),
    /// Parabolic firefighting water hose stream arching along +Z.
    WaterJet,
    /// Bright glowing emergency lightbar flash (0 crimson red, 1 electric blue).
    SirenFlash(u8),
    /// Someone at play or at rest, by look and pose (`play::POSES`).
    Player(u8, u8),
    /// What they play with, and the animals about (`play::TOYS`).
    Toy(u8),
    /// A pier's cranes, cargo and carts (`dock::KINDS`).
    Dock(u8),
    /// What a building site is made of (`site::KINDS`).
    Site(u8),
    /// Cargo vessel by class (0 steamer, 1 timber barge, 2 liberty freighter, 3 oil tanker, 4 bulk carrier, 5 container ship, 6 harbor tug), bow toward +Z.
    Ship(u8),
    /// A park: its era's look and its layout (`parks`).
    Park(u8, u8),
    /// A city park's centrepiece (`parks::PIECES`): the monument, the
    /// bandstand, the fountain.
    ParkPiece(u8),
    /// Homes and shops by setting, era and trade (`homes`): painted
    /// Victorian row houses (variant, level); seventies garden apartments;
    /// a corner store (era, variant, level, cross street on the right);
    /// the diner and the drive-in; a cabin by the water (era, variant,
    /// level) and its boathouse (era); a mansion on a hill (era, variant,
    /// level); company housing (0 double house, 1 row; variant, level);
    /// and a spruced-up street's new porch (kind) and awning (colour).
    Victorian(u8, u8),
    GardenApt(u8, u8),
    Corner(u8, u8, u8, bool),
    Diner(u8),
    DriveIn(u8),
    Cabin(u8, u8, u8),
    Boathouse(u8),
    /// A garage at the back of a deep plot, with its drive (0 motor age, 1 postwar on).
    BackGarage(u8),
    /// A house with its side yard kept clear for the drive to a garage
    /// out back (where `drive_x` puts it).
    Driven(Home),
    /// A garage's drive, one long (0 cinder, 1 concrete).
    Drive(u8),
    Mansion(u8, u8, u8),
    MillHouse(u8, u8, u8),
    Porch(u8),
    Awning(u8),
    /// The landmarks (`era_world::civic`): the grand station, the
    /// courthouse, the water tower, the opera house, the museum (with its
    /// glass wing or not), the movie palace (lit or dark), the county
    /// fairground, the sanatorium (as built, or the hospital it becomes),
    /// the drive-in (with cars or not), the stadium and the lighthouse.
    GrandStation,
    Courthouse,
    WaterTower,
    OperaHouse,
    Museum(u8),
    MoviePalace(u8),
    CountyFair,
    Sanatorium(u8),
    DriveInTheater(u8),
    Stadium,
    Lighthouse,
    /// A parking garage: brick, or open concrete decks (1).
    ParkingGarage(u8),
    /// The middle and large sizes of the services that have them
    /// (`bigserv::KINDS`): kind, size (1 or 2), look (`bigserv::look`).
    Big(u8, u8, u8),
    /// A historic district's marker: a brick corner with a cast-iron
    /// sign, gas lamps and a fountain.
    HistoricMarker,
    /// A power plant of its kind (`power`), a wind turbine's rotor at one
    /// of its angles, a power pole and the wires to the next.
    Plant(u8),
    Rotor(u8),
    Pole,
    Wires,
    /// An airport's field (by look; `air::AIRFIELD_LOOK` the airfield's),
    /// a hangar, a terminal (by look), the control tower, a parking
    /// garage, the windsock; a plane's part (era, part, climbing).
    Field(u8),
    Hangar(u8),
    Terminal(u8),
    ControlTower,
    Garage,
    Windsock,
    Plane(u8, u8, bool),
    Hospital,
    SteelWorks,
    /// Freight rail yard by era/state: 0 steam (switch tower, coal stage, water tank, engine house),
    /// 1 diesel (fuelling rack & sand tower), 2 intermodal (straddle gantry crane & containers),
    /// 3 quiet/post-industrial (rusted rails, weeds).
    RailYard(u8),
    /// An engine shed over the end of a line (0 brick, steam age; 1
    /// concrete), and one of its doors (`shed_door`).
    EngineShed(u8),
    ShedDoor(u8),
    Fairground,
    Asylum,
    /// Waterworks by technology: 0 pumping station and reservoir (1885),
    /// 1 sand filters and iron water tower (1900), 2 treatment plant (1915).
    Waterworks(u8),
    /// Settling tanks and a pump house (1915 on).
    SewageWorks,
    /// A grain elevator: 0 the timber elevator, 1 concrete silos (1915 on).
    GrainElevator(u8),
    /// Farmhouse, barn and yard, by era: 0 gable barn and windmill (1885),
    /// 1 gambrel barn, wooden silo and windmill (1900), 2 concrete silo and
    /// tractor shed (1915); and a variant 0..4 (barn paint, windmill).
    Farmstead(u8, u8),
    /// Corn rows across a field: 0 growing green, 1 ripe.
    CropRows(u8),
    /// A shock of wheat sheaves stood up to dry after the harvest.
    Sheaf,
    Haystack,
    /// 0 Holstein, 1 Jersey.
    Cow(u8),
    FruitTree,
    /// Field work: a horse team with a plough at a frame of its walk
    /// (0..HORSE_FRAMES; HORSE_FRAMES standing), or `TRACTOR` a tractor.
    FarmTeam(u8),
    Tree(u8),
    /// A tree of that kind as seen from far off: a few dozen triangles in
    /// its own colours (see `far_tree`).
    TreeFar(u8),
    /// A tree of that kind a few pixels tall: only its crown, in as few
    /// triangles as still have its shape and colour.
    TreeSpeck(u8),
    /// Street and country props: see `PROPS`.
    Prop(u8),
    /// Mossy rock boulders (0..3) for steep slopes and shores.
    Boulder(u8),
    /// Riverside/lakeside reed clusters (0..2).
    Reeds(u8),
    /// Motor-age traffic signal at busy intersections.
    TrafficLight,
    /// Bus stop marker (0: classic post & sign, 1: modern transit shelter).
    BusStop(u8),
    /// A railroad level-crossing signpost facing +Z: 0 wooden crossbuck
    /// (early steam era), 1 steel mast with crossbuck, bell & twin flashing
    /// red lights (motor age), 2 same with automatic gate mechanism box
    /// (postwar+).
    CrossingPost(u8),
    /// An animated red-and-white striped level-crossing gate arm pivoted at
    /// the origin and extending +0.5 along +Z (scaled along Z to lane width,
    /// pitched up when open and flat when lowered).
    CrossingGate,
    /// Stone foundation under a building on sloping ground: unit height.
    Plinth,
    /// A car: era (`motor::car_era`) * `CAR_BODIES` + body.
    Car(u8),
    /// A lorry of its era (`motor::truck_era`).
    Truck(u8),
    /// A transit bus of its era (`motor::bus_era`).
    Bus(u8),
    /// A horse and cart at a frame of the horse's walk (0..HORSE_FRAMES;
    /// HORSE_FRAMES standing).
    Wagon(u8),
    /// Someone walking: look (0..PED_LOOKS, four an era) * PED_FRAMES +
    /// the frame of the walk cycle.
    Pedestrian(u8),
    /// Someone on a bicycle: look (0..CYCLE_LOOKS, two an era) *
    /// CYCLE_FRAMES + the turn of the cranks.
    Cyclist(u8),
    Streetcar,
    /// 0 a steam engine, 1 a diesel (`motor::loco_era`).
    Locomotive(u8),
    Boxcar(u8),
    Flame,
    Smoke,
    ParkedCar(u8),
    /// Modular true-scale era skyscraper or tall tower fitted to an arbitrary footprint.
    Skyscraper(SkySpec),
    /// Combinatorial seed-driven everyday building fitted to an arbitrary footprint.
    Proc(ProcSpec),
    /// A marker floating over a building that wants the player's eye: a
    /// glowing violet diamond, unlike any fire (over an abandoned one,
    /// `freetown::buildings`).
    /// Its tip at the origin, 0.34 tall.
    Alert,
}

/// Number of colour/shape variants for vehicles and the like.
pub const VARIANTS: u8 = 4;
/// Shape variants for houses, tenements, apartments, shops and stores: the
/// low four differ in colour and detail, the high four in form as well.
pub const BUILDING_VARIANTS: u8 = 8;
/// Shape variants for mills and factories.
pub const WORKS_VARIANTS: u8 = 4;
/// Variants of buildings merged across two lots.
pub const WIDE_VARIANTS: u8 = 4;

impl Model {
    /// Buildings and other structures that stand on a level pad.
    pub fn is_structure(self) -> bool {
        matches!(
            self,
            Model::Rowhouse(..)
                | Model::Tenement(..)
                | Model::Detached(..)
                | Model::Cottage(..)
                | Model::Suburban(..)
                | Model::Apartment(..)
                | Model::Mill(..)
                | Model::Factory(..)
                | Model::Shop(..)
                | Model::Store(..)
                | Model::Wide(..)
                | Model::House(..)
                | Model::Mall(_)
                | Model::TownCentre
                | Model::SchoolGen(_)
                | Model::Block(..)
                | Model::Retail(..)
                | Model::Works(..)
                | Model::Depot(_)
                | Model::FreightDepot(_)
                | Model::RailPlatform(_)
                | Model::FreightSiding(_)
                | Model::DockBerth(_)
                | Model::DockWarehouse(_)
                | Model::AirportWing(_)
                | Model::AirportRunway(_)
                | Model::Police(_)
                | Model::FireStation(_)
                | Model::School
                | Model::College(_)
                | Model::Port(_)
                | Model::Ruin(_)
                | Model::Park(..)
                | Model::Plant(_)
                | Model::Field(_)
                | Model::Hangar(_)
                | Model::Terminal(_)
                | Model::ControlTower
                | Model::Garage
                | Model::Hospital
                | Model::SteelWorks
                | Model::RailYard(_)
                | Model::Fairground
                | Model::Asylum
                | Model::Waterworks(_)
                | Model::Big(..)
                | Model::SewageWorks
                | Model::GrainElevator(_)
                | Model::Farmstead(..)
                | Model::Grounds(_)
                | Model::Skyscraper(_)
                | Model::Proc(_)
        )
    }

    /// Parse a `--gallery` model token, supporting both `Model::all()` Debug
    /// names and parametric `Skyscraper(style,w_q,d_q,floors,res,seed)` or
    /// `Proc(class,style,w_q,d_q,floors,seed)` tokens.
    pub fn parse_gallery(token: &str) -> Option<Model> {
        let s = token.replace(' ', "");
        if let Some(inner) = s.strip_prefix("Skyscraper(").and_then(|x| x.strip_suffix(')')) {
            let p: Vec<&str> = inner.split(',').collect();
            if p.len() >= 6 {
                return Some(Model::Skyscraper(SkySpec {
                    style: p[0].parse().ok()?,
                    w_q: p[1].parse().ok()?,
                    d_q: p[2].parse().ok()?,
                    floors: p[3].parse().ok()?,
                    residential: p[4] == "true" || p[4] == "1",
                    seed: p[5].parse().ok()?,
                }));
            }
        }
        if let Some(inner) = s.strip_prefix("Proc(").and_then(|x| x.strip_suffix(')')) {
            let p: Vec<&str> = inner.split(',').collect();
            if p.len() >= 6 {
                let class = match p[0] {
                    "Home" | "0" => ProcClass::Home,
                    "Row" | "1" => ProcClass::Row,
                    "Apt" | "2" => ProcClass::Apt,
                    "Shop" | "3" => ProcClass::Shop,
                    "Industrial" | "Ind" | "4" => ProcClass::Industrial,
                    _ => return None,
                };
                return Some(Model::Proc(ProcSpec {
                    class,
                    style: p[1].parse().ok()?,
                    w_q: p[2].parse().ok()?,
                    d_q: p[3].parse().ok()?,
                    floors: p[4].parse().ok()?,
                    seed: p[5].parse().ok()?,
                    corner: p.get(6).and_then(|v| v.parse().ok()).unwrap_or(0),
                    clear_drive: false,
                }));
            }
        }
        None
    }

    pub fn all() -> Vec<Model> {
        let mut parks: Vec<Model> = (0..PARK_LOOKS).flat_map(|l| (0..PARK_VARIANTS).map(move |v| Model::Park(l, v))).collect();
        parks.extend((0..parks::PIECES).map(Model::ParkPiece));
        parks.extend((0..PLANT_KINDS).map(Model::Plant));
        parks.extend((0..ROTOR_STEPS).map(Model::Rotor));
        parks.extend([Model::Pole, Model::Wires]);
        parks.extend((0..=air::AIRFIELD_LOOK).map(Model::Field));
        parks.extend((0..3).map(Model::Hangar));
        parks.extend((0..FIELD_LOOKS).map(Model::Terminal));
        parks.extend([Model::ControlTower, Model::Garage, Model::Windsock]);
        for l in 1..=3 {
            for k in 0..BUILDING_VARIANTS {
                parks.push(Model::Victorian(k, l));
            }
            for k in 0..LATER_VARIANTS {
                parks.push(Model::GardenApt(k, l));
            }
            for k in 0..homes::HOME_LOOKS {
                for era in 0..2 {
                    parks.extend([Model::Corner(era, k, l, true), Model::Corner(era, k, l, false)]);
                }
                for era in 0..3 {
                    parks.extend([Model::Cabin(era, k, l), Model::Mansion(era, k, l)]);
                }
            }
            for kind in 0..2 {
                for k in 0..2 {
                    parks.push(Model::MillHouse(kind, k, l));
                }
            }
        }
        parks.extend((0..4).flat_map(|k| [Model::Diner(k), Model::DriveIn(k), Model::Awning(k)]));
        parks.extend([Model::GrandStation, Model::Courthouse, Model::WaterTower, Model::OperaHouse, Model::Museum(0), Model::Museum(1), Model::MoviePalace(0), Model::MoviePalace(1)]);
        parks.extend([Model::CountyFair, Model::Sanatorium(0), Model::Sanatorium(1), Model::DriveInTheater(0), Model::DriveInTheater(1), Model::Stadium, Model::Lighthouse, Model::ParkingGarage(0), Model::ParkingGarage(1), Model::HistoricMarker]);
        for k in 0..bigserv::KINDS.len() as u8 {
            for l in 0..3 {
                parks.extend([Model::Big(k, 1, l), Model::Big(k, 2, l)]);
            }
        }
        parks.extend([Model::Boathouse(0), Model::Boathouse(1), Model::Porch(0), Model::Porch(1), Model::BackGarage(0), Model::BackGarage(1), Model::Drive(0), Model::Drive(1)]);
        for e in 0..PLANE_ERAS {
            for part in 0..air::PLANE_PARTS {
                parks.extend([Model::Plane(e, part, false), Model::Plane(e, part, true)]);
            }
        }
        let mut v: Vec<Model> = (0..crate::shops::SIGN_STYLES).flat_map(|s| (0..crate::shops::SIGN_COLOURS).map(move |c| Model::Sign(s, c))).collect();
        v.extend((0..crate::shops::EMBLEMS).map(Model::Emblem));
        v.extend([
            Model::Depot(0),
            Model::Depot(1),
            Model::Depot(2),
            Model::FreightDepot(0),
            Model::FreightDepot(1),
            Model::FreightDepot(2),
            Model::RailPlatform(0),
            Model::RailPlatform(1),
            Model::RailPlatform(2),
            Model::FreightSiding(0),
            Model::FreightSiding(1),
            Model::FreightSiding(2),
            Model::DockBerth(0),
            Model::DockBerth(1),
            Model::DockBerth(2),
            Model::DockWarehouse(0),
            Model::DockWarehouse(1),
            Model::DockWarehouse(2),
            Model::AirportWing(0),
            Model::AirportWing(1),
            Model::AirportRunway(0),
            Model::AirportRunway(1),
            Model::Police(0),
            Model::Police(1),
            Model::Police(2),
            Model::Police(3),
            Model::FireStation(0),
            Model::FireStation(1),
            Model::FireStation(2),
            Model::FireStation(3),
            Model::School,
            Model::Port(0),
            Model::Port(1),
            Model::Port(2),
            Model::Jetty(0),
            Model::Jetty(1),
            Model::Jetty(2),
            Model::Hospital,
            Model::SteelWorks,
            Model::RailYard(0),
            Model::RailYard(1),
            Model::RailYard(2),
            Model::RailYard(3),
            Model::EngineShed(0),
            Model::EngineShed(1),
            Model::ShedDoor(0),
            Model::ShedDoor(1),
            Model::Fairground,
            Model::Asylum,
            Model::Waterworks(0),
            Model::Waterworks(1),
            Model::Waterworks(2),
            Model::SewageWorks,
            Model::GrainElevator(0),
            Model::GrainElevator(1),
            Model::Farmstead(0, 0),
            Model::Farmstead(0, 1),
            Model::Farmstead(0, 2),
            Model::Farmstead(0, 3),
            Model::Farmstead(1, 0),
            Model::Farmstead(1, 1),
            Model::Farmstead(1, 2),
            Model::Farmstead(1, 3),
            Model::Farmstead(2, 0),
            Model::Farmstead(2, 1),
            Model::Farmstead(2, 2),
            Model::Farmstead(2, 3),
            Model::CropRows(0),
            Model::CropRows(1),
            Model::Sheaf,
            Model::Haystack,
            Model::Cow(0),
            Model::Cow(1),
            Model::FruitTree,
            Model::FarmTeam(TRACTOR),
            Model::Streetcar,
            Model::Flame,
            Model::Smoke,
            Model::Alert,
            Model::Ruin(0),
            Model::Ruin(1),
            Model::Ruin(2),
            Model::FireEngine,
            Model::FireEngineModern,
            Model::FireEngineAerial,
            Model::FireWagon,
            Model::Ambulance(0),
            Model::Ambulance(1),
            Model::Ambulance(2),
            Model::PoliceCar(0),
            Model::PoliceCar(1),
            Model::PoliceCar(2),
            Model::PoliceCar(3),
            Model::WaterJet,
            Model::SirenFlash(0),
            Model::SirenFlash(1),
            Model::Ship(0),
            Model::Ship(1),
            Model::Ship(2),
            Model::Ship(3),
            Model::Ship(4),
            Model::Ship(5),
            Model::Ship(6),
        ]);
        v.extend((0..site::KINDS).map(Model::Site));
        for l in 1..=3 {
            for k in 0..WORKS_VARIANTS {
                v.extend([Model::Mill(k, l), Model::Factory(k, l)]);
            }
            for k in 0..BUILDING_VARIANTS {
                v.extend([
                    Model::Rowhouse(k, l),
                    Model::Tenement(k, l),
                    Model::Detached(k, l),
                    Model::Cottage(k, l),
                    Model::Suburban(k, l),
                    Model::Apartment(k, l),
                    Model::Shop(k, l),
                    Model::Store(k, l),
                ]);
            }
            for k in 0..8 {
                for var in 0..WIDE_VARIANTS {
                    v.push(Model::Wide(k, var, l));
                }
            }
        }
        v.extend([Model::Mall(0), Model::Mall(1), Model::TownCentre, Model::SchoolGen(0), Model::SchoolGen(1), Model::SchoolGen(2)]);
        v.extend((0..GROUNDS).map(Model::Grounds));
        v.extend((1..=6).map(Model::College));
        for st in 0..LATER_STYLES {
            for k in 0..LATER_VARIANTS {
                for l in 1..=3 {
                    v.extend([Model::House(st, k, l), Model::Block(st, k, l), Model::Retail(st, k, l), Model::Works(st, k, l)]);
                }
            }
        }
        for k in 0..LATER_VARIANTS {
            for l in 1..=3 {
                v.extend((0..TOWNHOUSE_STYLES).map(|st| Model::Townhouse(st, k, l)));
                v.extend((0..HIGHRISE_STYLES).flat_map(|st| [Model::Tower(st, k, l), Model::Office(st, k, l)]));
            }
            // Towers and offices on two lots side by side.
            for l in 4..=6 {
                v.extend((0..HIGHRISE_STYLES).flat_map(|st| [Model::Tower(st, k, l), Model::Office(st, k, l)]));
            }
        }
        v.push(Model::Plinth);
        v.extend((0..=HORSE_FRAMES).flat_map(|f| [Model::Wagon(f), Model::FarmTeam(f)]));
        v.extend((0..=u8::MAX).map(Model::Pedestrian));
        v.extend((0..ALL_LOOKS).flat_map(|l| (0..play::POSES).map(move |p| Model::Player(l, p))));
        v.extend((0..play::TOYS).map(Model::Toy));
        v.extend((0..=HORSE_FRAMES).map(|f| Model::Ambulance(HORSE_AMBULANCE + f)));
        v.extend((0..6 * PED_FRAMES).map(Model::Bearers));
        v.extend((0..dock::KINDS).map(Model::Dock));
        v.extend((0..CYCLE_LOOKS * CYCLE_FRAMES).map(Model::Cyclist));
        for k in 0..PROPS {
            v.push(Model::Prop(k));
        }
        for k in VARIANTS..TREE_VARIANTS {
            v.push(Model::Tree(k));
        }
        v.extend((0..TREE_VARIANTS).map(Model::TreeFar));
        v.extend((0..TREE_VARIANTS).map(Model::TreeSpeck));
        for k in 0..VARIANTS {
            v.extend([Model::Tree(k), Model::ParkedCar(k)]);
        }
        v.extend((0..BOXCARS).map(Model::Boxcar));
        v.extend((0..CARS).map(Model::Car));
        v.extend((0..TRUCK_ERAS).map(Model::Truck));
        v.extend((0..BUS_ERAS).map(Model::Bus));
        v.extend((0..LOCO_ERAS).map(Model::Locomotive));
        v.extend((0..3).map(Model::Boulder));
        v.extend([
            Model::Reeds(0),
            Model::Reeds(1),
            Model::TrafficLight,
            Model::BusStop(0),
            Model::BusStop(1),
            Model::CrossingPost(0),
            Model::CrossingPost(1),
            Model::CrossingPost(2),
            Model::CrossingGate,
        ]);
        v.append(&mut parks);
        let driven: Vec<Model> = v.iter().filter_map(|&m| Home::of(m)).map(Model::Driven).collect();
        v.extend(driven);
        v
    }

    /// Stable small integer id (for engines that index meshes).
    pub fn id(self) -> usize {
        Model::all().iter().position(|m| *m == self).unwrap()
    }

    pub fn build(self) -> Mesh {
        self.build_clear(None)
    }

    /// Its mesh, with the ground `clear` ([x0, x1, z0, z1]) kept clear
    /// (see `Mesh::keep_clear`).
    pub fn build_clear(self, clear: Option<[f32; 4]>) -> Mesh {
        if let Model::Driven(h) = self {
            return h.model().build_clear(drive_x(h).map(drive_strip));
        }
        let mut m = Mesh::new();
        m.keep_clear = clear;
        // Houses: trim paint and shutters vary by variant.
        let house = match self {
            Model::Detached(v, _) | Model::Cottage(v, _) | Model::Rowhouse(v, _) => Some((v, 0u8)),
            Model::House(s, v, _) | Model::Townhouse(s, v, _) => Some((v, s.wrapping_add(3))),
            Model::Wide(7, v, _) => Some((v, 9)),
            _ => None,
        };
        if let Some((v, k)) = house {
            const TRIM: [Rgba; 5] = [[0.93, 0.92, 0.88, 1.0], [0.20, 0.33, 0.24, 1.0], [0.38, 0.26, 0.17, 1.0], [0.14, 0.14, 0.15, 1.0], [0.88, 0.86, 0.80, 1.0]];
            const SHUTTERS: [Rgba; 4] = [[0.17, 0.30, 0.20, 1.0], [0.12, 0.12, 0.13, 1.0], [0.16, 0.21, 0.34, 1.0], [0.45, 0.17, 0.14, 1.0]];
            let h = (v as usize).wrapping_mul(7) + k as usize * 3;
            m.trim = Some(TRIM[h % 5]);
            // About half of houses have shutters.
            if (h / 2) % 2 == 0 {
                m.shutters = Some(SHUTTERS[(h / 4) % 4]);
            }
        }
        match self {
            Model::Rowhouse(v, l) => rowhouse(&mut m, v, l),
            Model::Tenement(v, l) => tenement(&mut m, v, l),
            Model::Detached(v, l) => detached(&mut m, v, l),
            Model::Cottage(v, l) => cottage(&mut m, v, l),
            Model::Suburban(v, l) => suburban(&mut m, v, l),
            Model::Apartment(v, l) => apartment(&mut m, v, l),
            Model::Mill(v, l) => mill(&mut m, v, l),
            Model::Factory(v, l) => factory(&mut m, v, l),
            Model::Shop(v, l) => shop(&mut m, v, l),
            Model::Store(v, l) => store(&mut m, v, l),
            Model::Sign(st, c) => shop_sign_mesh(&mut m, st, c),
            Model::Emblem(k) => emblem_mesh(&mut m, k),
            Model::Wide(k, v, l) => wide(&mut m, k, v, l),
            Model::House(s, v, l) => later_house(&mut m, s, v, l),
            Model::Mall(d) => mall(&mut m, d > 0),
            Model::TownCentre => town_centre(&mut m),
            Model::Grounds(k) => grounds(&mut m, k),
            Model::SchoolGen(k) => school_gen(&mut m, k),
            Model::Block(s, v, l) => later_block(&mut m, s, v, l),
            Model::Townhouse(s, v, l) => townhouse(&mut m, s, v, l),
            // Levels 4-6: the same on two lots side by side, built with
            // twice the window columns and drawn twice as long.
            Model::Tower(s, v, l) | Model::Office(s, v, l) => {
                let long = l > 3;
                if long {
                    m.stretch_x = 2.0;
                }
                let l = if long { l - 3 } else { l };
                if matches!(self, Model::Tower(..)) { tower(&mut m, s, v, l) } else { office(&mut m, s, v, l) }
                if long {
                    m.move_smoke(0, |p| [p[0] * 2.0, p[1], p[2]]);
                    for p in m.positions.iter_mut() {
                        p[0] *= 2.0;
                    }
                    for n in m.normals.iter_mut() {
                        *n = normalize([n[0] * 0.5, n[1], n[2]]);
                    }
                }
            }
            Model::Retail(s, v, l) => later_retail(&mut m, s, v, l),
            Model::Works(s, v, l) => later_works(&mut m, s, v, l),
            Model::Skyscraper(spec) => return spec.build(),
            Model::Proc(spec) => return spec.build(),
            Model::Depot(tier) => depot(&mut m, tier),
            Model::FreightDepot(tier) => freight_depot_small(&mut m, tier),
            Model::RailPlatform(era) => annexes::rail_platform(&mut m, era),
            Model::FreightSiding(era) => annexes::freight_siding(&mut m, era),
            Model::DockBerth(era) => annexes::dock_berth(&mut m, era),
            Model::DockWarehouse(era) => annexes::dock_warehouse(&mut m, era),
            Model::AirportWing(era) => annexes::airport_wing(&mut m, era),
            Model::AirportRunway(era) => annexes::airport_runway(&mut m, era),
            Model::Police(era) => police(&mut m, era),
            Model::FireStation(era) => fire_station(&mut m, era),
            Model::School => school(&mut m),
            Model::College(k) => campus::college(&mut m, k),
            Model::Port(era) => ships::port(&mut m, era),
            Model::Jetty(era) => ships::jetty(&mut m, era),
            Model::Park(look, var) => parks::park(&mut m, look, var),
            Model::ParkPiece(k) => parks::piece(&mut m, k),
            Model::Plant(k) => power::plant(&mut m, k),
            Model::Rotor(k) => power::rotor(&mut m, k),
            Model::Pole => power::pole(&mut m),
            Model::Wires => power::wires(&mut m),
            Model::Field(k) => air::field(&mut m, k),
            Model::Hangar(k) => air::hangar(&mut m, k),
            Model::Terminal(k) => air::terminal(&mut m, k),
            Model::ControlTower => air::tower(&mut m),
            Model::Garage => air::garage(&mut m),
            Model::Windsock => air::windsock(&mut m),
            Model::Plane(e, part, climb) => air::plane(&mut m, e, part, climb),
            Model::Victorian(v, l) => homes::victorian(&mut m, v, l),
            Model::GardenApt(v, l) => homes::garden_apt(&mut m, v, l),
            Model::Corner(e, v, l, right) => homes::corner_store(&mut m, e, v, l, right),
            Model::Diner(v) => homes::diner(&mut m, v),
            Model::DriveIn(v) => homes::drive_in(&mut m, v),
            Model::Cabin(e, v, l) => homes::cabin(&mut m, e, v, l),
            Model::Boathouse(e) => homes::boathouse(&mut m, e),
            Model::BackGarage(e) => homes::back_garage(&mut m, e),
            Model::Driven(_) => unreachable!("built above"),
            Model::Drive(e) => homes::drive(&mut m, e),
            Model::Mansion(e, v, l) => homes::mansion(&mut m, e, v, l),
            Model::MillHouse(k, v, l) => homes::mill_house(&mut m, k, v, l),
            Model::Porch(k) => homes::porch(&mut m, k),
            Model::Awning(k) => homes::awning(&mut m, k),
            Model::GrandStation => civic::grand_station(&mut m),
            Model::Courthouse => civic::courthouse(&mut m),
            Model::WaterTower => civic::water_tower(&mut m),
            Model::OperaHouse => civic::opera_house(&mut m),
            Model::Museum(k) => civic::museum(&mut m, k > 0),
            Model::MoviePalace(k) => civic::movie_palace(&mut m, k == 0),
            Model::CountyFair => amenity::county_fair(&mut m),
            Model::Sanatorium(k) => amenity::sanatorium(&mut m, k > 0),
            Model::DriveInTheater(k) => amenity::drive_in(&mut m, k == 0),
            Model::Stadium => amenity::stadium(&mut m),
            Model::Lighthouse => amenity::lighthouse(&mut m),
            Model::ParkingGarage(k) => amenity::parking_garage(&mut m, k > 0),
            Model::Big(k, s, l) => bigserv::big(&mut m, k, s, l),
            Model::HistoricMarker => amenity::historic_marker(&mut m),
            Model::Hospital => hospital(&mut m),
            Model::SteelWorks => steel_works(&mut m),
            Model::RailYard(era) => rail_yard(&mut m, era),
            Model::EngineShed(e) => engine_shed(&mut m, e),
            Model::ShedDoor(e) => shed_door(&mut m, e),
            Model::Fairground => amenity::worlds_fair(&mut m),
            Model::Asylum => asylum(&mut m),
            Model::Waterworks(t) => waterworks(&mut m, t),
            Model::SewageWorks => sewage_works(&mut m),
            Model::GrainElevator(k) => grain_elevator(&mut m, k),
            Model::Farmstead(e, k) => farmstead(&mut m, e, k),
            Model::CropRows(r) => crop_rows(&mut m, r),
            Model::Sheaf => sheaf(&mut m),
            Model::Haystack => {
                let straw = rgb(0.80, 0.68, 0.38);
                m.lump(v(0.0, 0.05, 0.0), [0.08, 0.07, 0.08], 41, straw);
                m.cone(0.0, 0.0, 0.09, 0.13, 0.05, 8, darken(straw, 0.9));
            }
            Model::Cow(k) => cow(&mut m, k),
            Model::FruitTree => {
                let from = m.colors.len();
                m.cylinder(0.0, 0.0, 0.0, 0.07, 0.012, 6, rgb(0.36, 0.26, 0.17), rgb(0.36, 0.26, 0.17));
                for (k, (dx, dz)) in [(-0.025f32, 0.0f32), (0.025, 0.01), (0.0, -0.025)].into_iter().enumerate() {
                    m.beam(v(0.0, 0.06, 0.0), v(dx * 1.6, 0.1, dz * 1.6), 0.004, rgb(0.36, 0.26, 0.17));
                    m.lump(v(dx, 0.11 + 0.01 * k as f32, dz), [0.05, 0.04, 0.05], 60 + k as u32, rgb(0.34, 0.52, 0.22));
                }
                for c in &mut m.colors[from..] {
                    let code = if c[1] > c[0] * 1.1 { mat::LEAVES } else { mat::BARK };
                    c[3] = mat::alpha(code);
                }
            }
            Model::FarmTeam(k) => farm_team(&mut m, k),
            Model::Tree(v) => tree(&mut m, v, 0.0, 0.0, 1.0),
            Model::TreeFar(v) => far_tree(&mut m, v, false),
            Model::TreeSpeck(v) => far_tree(&mut m, v, true),
            Model::Prop(k) => prop(&mut m, k),
            Model::Boulder(k) => boulder(&mut m, k),
            Model::Reeds(k) => reeds(&mut m, k),
            Model::TrafficLight => traffic_light(&mut m),
            Model::BusStop(k) => bus_stop(&mut m, k),
            Model::CrossingPost(era) => crossing_post(&mut m, era),
            Model::CrossingGate => crossing_gate(&mut m),
            Model::Plinth => {
                let stone = with(rgb(0.58, 0.54, 0.48), mat::STONE);
                m.cuboid(
                    v(-0.47, 0.0, -0.47),
                    v(0.47, 1.0, 0.47),
                    stone,
                    darken(stone, 0.8),
                );
            }
            Model::Car(v) => motor::car(&mut m, v),
            Model::ParkedCar(v) => motor::car(&mut m, v),
            Model::Truck(e) => motor::truck(&mut m, e),
            Model::Bus(e) => motor::bus(&mut m, e),
            Model::Wagon(f) => wagon(&mut m, f),
            Model::Pedestrian(k) => pedestrian(&mut m, k / PED_FRAMES, k % PED_FRAMES),
            Model::Player(look, pose) => play::player(&mut m, look, pose),
            Model::Toy(k) => play::toy(&mut m, k),
            Model::Cyclist(k) => cycle::cyclist(&mut m, k / CYCLE_FRAMES, k % CYCLE_FRAMES),
            Model::Streetcar => streetcar(&mut m),
            Model::Locomotive(e) => motor::locomotive(&mut m, e),
            Model::Boxcar(v) => motor::train_car(&mut m, v),
            Model::Flame => flame(&mut m),
            Model::Alert => {
                // Two four-sided cones base to base: a diamond on its tip,
                // lit from within (neon: faint by day, bright at night).
                let c = with([0.72, 0.22, 0.95, 1.0], mat::NEON);
                m.cone(0.0, 0.0, 0.14, 0.0, 0.11, 4, c);
                m.cone(0.0, 0.0, 0.14, 0.34, 0.11, 4, c);
            }
            Model::Ruin(k) => ruin(&mut m, k),
            Model::FireEngine => fire_engine(&mut m),
            Model::FireEngineModern => motor::modern_fire_engine(&mut m),
            Model::FireEngineAerial => motor::aerial_fire_engine(&mut m),
            Model::FireWagon => fire_wagon(&mut m),
            Model::Ambulance(k) if k >= HORSE_AMBULANCE => horse_ambulance(&mut m, k - HORSE_AMBULANCE),
            Model::Ambulance(k) => motor::ambulance(&mut m, k),
            Model::Bearers(k) => bearers(&mut m, k),
            Model::PoliceCar(era) => motor::police_cruiser(&mut m, era),
            Model::WaterJet => water_jet(&mut m),
            Model::SirenFlash(kind) => siren_flash(&mut m, kind),
            Model::Site(k) => site::site(&mut m, k),
            Model::Dock(k) => dock::dock(&mut m, k),
            Model::Ship(kind) => ships::ship(&mut m, kind),
            Model::Smoke => {
                // Three puffs with smooth, radial normals (the smoke shader
                // fades them toward their outlines).
                let c = rgb(0.9, 0.9, 0.9);
                for (centre, r) in [([0.0, 0.0, 0.0], [0.08, 0.07, 0.08]), ([0.05, 0.02, 0.03], [0.055, 0.05, 0.055]), ([-0.04, 0.025, -0.03], [0.05, 0.045, 0.05])] {
                    let from = m.positions.len();
                    m.sphere(centre, r, c, 12, 7);
                    for k in from..m.positions.len() {
                        let d = sub(m.positions[k], centre);
                        m.normals[k] = normalize([d[0] / r[0], d[1] / r[1], d[2] / r[2]]);
                    }
                }
            }
        }
        if let Model::House(st, v, l) = self {
            back_yard(&mut m, st, v, l);
        }
        m.keep_clear = None;
        m
    }
}

// ---------------------------------------------------------------- palette

const BRICKS: [Rgba; 4] = [
    with([0.62, 0.27, 0.20, 1.0], mat::BRICK),
    with([0.54, 0.23, 0.18, 1.0], mat::BRICK),
    with([0.70, 0.38, 0.27, 1.0], mat::BRICK),
    with([0.48, 0.28, 0.23, 1.0], mat::BRICK),
];
const CLAPBOARD: [Rgba; 4] = [
    with([0.93, 0.88, 0.72, 1.0], mat::SIDING),
    with([0.70, 0.80, 0.86, 1.0], mat::SIDING),
    with([0.76, 0.85, 0.70, 1.0], mat::SIDING),
    with([0.94, 0.93, 0.90, 1.0], mat::SIDING),
];
const HOUSE_ROOFS: [Rgba; 4] = [
    with([0.55, 0.25, 0.18, 1.0], mat::SHINGLE),
    with([0.30, 0.40, 0.33, 1.0], mat::SHINGLE),
    with([0.38, 0.38, 0.41, 1.0], mat::SHINGLE),
    with([0.45, 0.30, 0.22, 1.0], mat::SHINGLE),
];
const AWNINGS: [Rgba; 4] = [
    [0.75, 0.18, 0.15, 1.0],
    [0.20, 0.45, 0.30, 1.0],
    [0.20, 0.35, 0.65, 1.0],
    [0.85, 0.65, 0.20, 1.0],
];
/// The brass-era motorcars' paint (`mat::BODY`: the traffic repaints them).
const CAR_PAINT: [Rgba; 4] = [
    with([0.08, 0.08, 0.09, 1.0], mat::BODY),
    with([0.15, 0.25, 0.18, 1.0], mat::BODY),
    with([0.38, 0.10, 0.10, 1.0], mat::BODY),
    with([0.15, 0.18, 0.32, 1.0], mat::BODY),
];

const SLATE: Rgba = with([0.24, 0.26, 0.30, 1.0], mat::SLATE);
const WINDOW: Rgba = with([0.14, 0.17, 0.22, 1.0], mat::GLASS);
const GLASS: Rgba = with([0.52, 0.64, 0.72, 1.0], mat::GLASS);
const TRIM: Rgba = [0.88, 0.86, 0.80, 1.0];
const TAR: Rgba = with([0.22, 0.21, 0.21, 1.0], mat::TARROOF);
const STONE: Rgba = with([0.70, 0.67, 0.60, 1.0], mat::STONE);
const CONCRETE: Rgba = with([0.75, 0.73, 0.68, 1.0], mat::CONCRETE);
const WOOD: Rgba = with([0.50, 0.36, 0.24, 1.0], mat::PLANKS);
const DARK_WOOD: Rgba = with([0.32, 0.22, 0.15, 1.0], mat::PLANKS);
const IRON: Rgba = with([0.12, 0.12, 0.13, 1.0], mat::METAL);
const WHEEL: Rgba = [0.07, 0.07, 0.07, 1.0];

fn v(x: f32, y: f32, z: f32) -> V3 {
    [x, y, z]
}

/// A door on the front (+Z) face of a wall at z.
fn door(m: &mut Mesh, cx: f32, z: f32, w: f32, h: f32, color: Rgba) {
    m.mark_door(cx, z, w, h);
    let e = 0.007;
    if h >= 0.09 && w <= 0.12 {
        // A frame, a fanlight over the door and a step in front.
        let f = 0.012;
        let frame = [0.86, 0.84, 0.78, 1.0];
        let back = v(cx, h / 2.0, z - 1.0);
        for (a, b, y0, y1) in [(cx - w / 2.0 - f, cx - w / 2.0, 0.0, h + f), (cx + w / 2.0, cx + w / 2.0 + f, 0.0, h + f), (cx - w / 2.0 - f, cx + w / 2.0 + f, h, h + f), (cx - w / 2.0 - f, cx + w / 2.0 + f, h + f + 0.022, h + 2.0 * f + 0.022)] {
            m.quad_out(v(a, y0, z + e + 0.002), v(b, y0, z + e + 0.002), v(b, y1, z + e + 0.002), v(a, y1, z + e + 0.002), frame, back);
        }
        m.quad_out(v(cx - w / 2.0, h + f, z + e), v(cx + w / 2.0, h + f, z + e), v(cx + w / 2.0, h + f + 0.022, z + e), v(cx - w / 2.0, h + f + 0.022, z + e), WINDOW, back);
        let depth = 0.035f32.min(0.495 - z);
        if depth > 0.01 {
            m.block(v(cx - w * 0.7, 0.0, z), v(cx + w * 0.7, 0.014, z + depth), [0.66, 0.64, 0.6, 1.0]);
        }
        m.block(v(cx + w * 0.28, h * 0.45, z + e), v(cx + w * 0.36, h * 0.5, z + e + 0.008), [0.80, 0.68, 0.30, 1.0]); // knob
    }
    m.quad_out(
        v(cx - w / 2.0, 0.0, z + e),
        v(cx + w / 2.0, 0.0, z + e),
        v(cx + w / 2.0, h, z + e),
        v(cx - w / 2.0, h, z + e),
        color,
        v(cx, h / 2.0, z - 1.0),
    );
}

fn flagpole(m: &mut Mesh, x: f32, z: f32, h: f32, flag: Rgba) {
    m.block(
        v(x - 0.006, 0.0, z - 0.006),
        v(x + 0.006, h, z + 0.006),
        TRIM,
    );
    m.block(
        v(x + 0.006, h - 0.08, z - 0.003),
        v(x + 0.1, h - 0.02, z + 0.003),
        flag,
    );
}

// ---------------------------------------------------------------- housing
//
// Style rules. Rail era: brick, slate, cream trim, dark-green woodwork; level
// 1 is plain, level 2 adds a storey and a cornice, level 3 is Italianate with
// bays, bracketed cornices and iron. Motor age: stucco and clapboard, tile and
// shingle roofs, deco parapets, teal and red accents; levels add size, a
// garage, setbacks and signage.

const RAIL_GREEN: Rgba = [0.16, 0.30, 0.22, 1.0];
const MOTOR_TEAL: Rgba = [0.12, 0.45, 0.46, 1.0];
const TERRACOTTA: Rgba = with([0.70, 0.36, 0.24, 1.0], mat::TILE);
const STUCCO: [Rgba; 4] = [
    with([0.92, 0.86, 0.72, 1.0], mat::STUCCO),
    with([0.86, 0.80, 0.70, 1.0], mat::STUCCO),
    with([0.90, 0.78, 0.66, 1.0], mat::STUCCO),
    with([0.80, 0.82, 0.76, 1.0], mat::STUCCO),
];

/// Bracketed Italianate cornice along the front edge of a flat roof.
fn bracket_cornice(m: &mut Mesh, x0: f32, x1: f32, z1: f32, h: f32, color: Rgba) {
    m.cuboid(
        v(x0 - 0.025, h, z1 - 0.06),
        v(x1 + 0.025, h + 0.035, z1 + 0.04),
        color,
        TAR,
    );
    let n = ((x1 - x0) / 0.07) as usize;
    for k in 0..=n {
        let x = x0 + (x1 - x0) * k as f32 / n.max(1) as f32;
        m.block(
            v(x - 0.008, h - 0.035, z1),
            v(x + 0.008, h, z1 + 0.03),
            color,
        );
    }
}

/// A projecting bay window on the front face.
fn bay(m: &mut Mesh, cx: f32, z1: f32, y0: f32, y1: f32, wall: Rgba) {
    m.cuboid(
        v(cx - 0.06, y0, z1),
        v(cx + 0.06, y1, z1 + 0.05),
        wall,
        TRIM,
    );
    let e = 0.004;
    for f in 0..((y1 - y0) / 0.12).round().max(1.0) as usize {
        let ya = y0 + 0.12 * f as f32 + 0.03;
        m.quad_out(
            v(cx - 0.045, ya, z1 + 0.05 + e),
            v(cx + 0.045, ya, z1 + 0.05 + e),
            v(cx + 0.045, ya + 0.07, z1 + 0.05 + e),
            v(cx - 0.045, ya + 0.07, z1 + 0.05 + e),
            WINDOW,
            v(cx, ya, z1),
        );
    }
}

/// A small gabled dormer on a roof slope facing +Z.
fn dormer(m: &mut Mesh, cx: f32, z: f32, y: f32, w: f32, roof: Rgba, wall: Rgba) {
    m.cuboid(
        v(cx - w / 2.0, y, z - 0.07),
        v(cx + w / 2.0, y + 0.06, z),
        wall,
        wall,
    );
    m.gable(
        cx - w / 2.0 - 0.008,
        z - 0.075,
        cx + w / 2.0 + 0.008,
        z + 0.006,
        y + 0.06,
        0.04,
        true,
        roof,
        wall,
    );
    let e = 0.003;
    m.quad_out(
        v(cx - w * 0.3, y + 0.01, z + e),
        v(cx + w * 0.3, y + 0.01, z + e),
        v(cx + w * 0.3, y + 0.05, z + e),
        v(cx - w * 0.3, y + 0.05, z + e),
        WINDOW,
        v(cx, y + 0.03, z - 1.0),
    );
}

/// A brick chimney with clay pots.
fn chimney(m: &mut Mesh, x: f32, z: f32, y0: f32, y1: f32, brick: Rgba) {
    m.cuboid(
        v(x - 0.022, y0, z - 0.03),
        v(x + 0.022, y1, z + 0.03),
        darken(brick, 0.85),
        darken(brick, 0.6),
    );
    m.block(
        v(x - 0.026, y1 - 0.015, z - 0.034),
        v(x + 0.026, y1, z + 0.034),
        STONE,
    );
    for dz in [-0.012, 0.012] {
        m.cylinder(
            x,
            z + dz,
            y1,
            y1 + 0.03,
            0.007,
            5,
            TERRACOTTA,
            darken(TERRACOTTA, 0.4),
        );
    }
    m.smoke_at([x, y1 + 0.03, z]);
}

/// Horizontal stone bands across the front face at each floor line.
fn string_courses(
    m: &mut Mesh,
    x0: f32,
    x1: f32,
    z1: f32,
    floor_h: f32,
    floors: usize,
    color: Rgba,
) {
    for f in 1..floors {
        let y = floor_h * f as f32;
        m.block(v(x0, y - 0.008, z1), v(x1, y + 0.004, z1 + 0.008), color);
    }
}

/// Window sills under a row of windows on the front face.
fn sills(m: &mut Mesh, x0: f32, x1: f32, z1: f32, y: f32, cols: usize, color: Rgba) {
    let w = (x1 - x0) / cols as f32;
    for c in 0..cols {
        let cx = x0 + w * (c as f32 + 0.5);
        m.block(
            v(cx - w * 0.28, y, z1),
            v(cx + w * 0.28, y + 0.008, z1 + 0.014),
            color,
        );
    }
}

/// Picket fence along the front of a lot.
fn picket_fence(m: &mut Mesh, x0: f32, x1: f32, z: f32, color: Rgba) {
    m.block(v(x0, 0.035, z), v(x1, 0.045, z + 0.006), color);
    let n = ((x1 - x0) / 0.03) as usize;
    for k in 0..=n {
        let x = x0 + (x1 - x0) * k as f32 / n.max(1) as f32;
        m.block(v(x - 0.004, 0.0, z), v(x + 0.004, 0.06, z + 0.006), color);
    }
}

/// Garden beds: rows of flowers or vegetables.
fn garden(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, var: u8) {
    let soil = rgb(0.38, 0.28, 0.18);
    m.pad(x0, z0, x1, z1, 0.008, soil);
    let rows = ((z1 - z0) / 0.05) as usize;
    let flower = [
        rgb(0.85, 0.3, 0.35),
        rgb(0.95, 0.8, 0.3),
        rgb(0.6, 0.4, 0.75),
        rgb(0.3, 0.55, 0.25),
    ][var as usize % 4];
    for r in 0..rows {
        let z = z0 + 0.025 + 0.05 * r as f32;
        let c = if r % 2 == 0 {
            rgb(0.25, 0.5, 0.22)
        } else {
            flower
        };
        m.block(
            v(x0 + 0.01, 0.008, z - 0.012),
            v(x1 - 0.01, 0.03, z + 0.012),
            c,
        );
    }
}

fn rowhouse(m: &mut Mesh, var: u8, lvl: u8) {
    // Narrow houses sharing party walls along the street: two or three to a
    // lot, front-gabled cottages or a terrace under one ridge, and at the top
    // level brownstones or painted Italianate fronts.
    let alt = var >= 4;
    let n = if var % 3 == 0 { 2 } else { 3 };
    let w = 0.84 / n as f32;
    let floors = lvl as usize + 1;
    let painted = [
        rgb(0.80, 0.74, 0.62),
        rgb(0.62, 0.70, 0.72),
        rgb(0.78, 0.66, 0.60),
        rgb(0.70, 0.74, 0.62),
    ];
    for i in 0..n {
        let k = (var as usize + i) % 4;
        let brick = match (lvl, alt) {
            (3, false) => mix(BRICKS[k], rgb(0.42, 0.30, 0.24), 0.5),
            (3, true) => painted[k],
            _ => BRICKS[k],
        };
        let x0 = -0.42 + w * i as f32;
        let x1 = x0 + w;
        let step = 0.03 * ((i + var as usize) % 2) as f32 * (lvl < 3) as u8 as f32;
        let h = 0.15 * floors as f32 + step;
        let (z0, z1) = (-0.28, 0.24 - 0.02 * (alt && lvl < 3) as u8 as f32);
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
        let cols = if n == 2 { 3 } else { 2 };
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, cols, 0, WINDOW);
        for f in 0..floors {
            sills(
                m,
                x0,
                x1,
                z1,
                0.15 * f as f32 + 0.035,
                cols,
                if lvl == 1 { darken(WOOD, 0.9) } else { STONE },
            );
        }
        let door_col = [
            DARK_WOOD,
            RAIL_GREEN,
            rgb(0.45, 0.12, 0.12),
            rgb(0.12, 0.18, 0.35),
        ][(var as usize + i) % 4];
        let dx = if i % 2 == 0 { 0.3 } else { 0.7 };
        door(
            m,
            x0 + w * dx,
            z1,
            0.06,
            0.13,
            if lvl == 1 { DARK_WOOD } else { door_col },
        );
        match lvl {
            1 => {
                if alt {
                    // Front-gabled cottages.
                    m.gable(
                        x0 - 0.005,
                        z0 - 0.03,
                        x1 + 0.005,
                        z1 + 0.04,
                        h,
                        0.14,
                        true,
                        darken(WOOD, 0.75),
                        brick,
                    );
                } else {
                    m.gable(
                        x0 - 0.005,
                        z0 - 0.03,
                        x1 + 0.005,
                        z1 + 0.03,
                        h,
                        0.12,
                        false,
                        darken(WOOD, 0.8),
                        brick,
                    );
                }
                m.block(
                    v(x0 + w * (dx - 0.1), 0.0, z1),
                    v(x0 + w * (dx + 0.1), 0.02, z1 + 0.05),
                    WOOD,
                );
                chimney(m, x1 - 0.03, -0.1, h, h + 0.15, brick);
            }
            2 => {
                if alt {
                    // Mansard-style: steep hip roof with a dormer per house.
                    m.hip(x0 - 0.005, z0 - 0.02, x1 + 0.005, z1 + 0.02, h, 0.16, SLATE);
                    dormer(m, x0 + w * 0.5, z1 - 0.02, h + 0.02, w * 0.45, SLATE, TRIM);
                } else {
                    m.gable(
                        x0 - 0.005,
                        z0 - 0.03,
                        x1 + 0.005,
                        z1 + 0.03,
                        h,
                        0.13,
                        false,
                        SLATE,
                        brick,
                    );
                    if var % 2 == 1 {
                        dormer(m, x0 + w * 0.5, z1 - 0.01, h + 0.01, w * 0.4, SLATE, brick);
                    }
                }
                m.block(
                    v(x0 + w * (dx - 0.12), 0.0, z1),
                    v(x0 + w * (dx + 0.12), 0.03, z1 + 0.06),
                    STONE,
                );
                m.block(v(x0, h - 0.02, z1), v(x1, h, z1 + 0.012), TRIM);
                chimney(m, x1 - 0.025, -0.06, h, h + 0.2, brick);
            }
            _ => {
                // Flat roof, cornice, bay and a stoop with iron rails.
                m.block(v(x0, h, z0), v(x1, h + 0.005, z1), TAR);
                bracket_cornice(
                    m,
                    x0,
                    x1,
                    z1,
                    h,
                    if alt { mix(brick, TRIM, 0.6) } else { TRIM },
                );
                let bx = if dx < 0.5 { 0.68 } else { 0.3 };
                bay(m, x0 + w * bx, z1, 0.04, h - 0.06, brick);
                m.block(
                    v(x0 + w * (dx - 0.15), 0.0, z1),
                    v(x0 + w * (dx + 0.15), 0.06, z1 + 0.09),
                    STONE,
                );
                m.block(
                    v(x0 + w * (dx - 0.16), 0.06, z1 + 0.08),
                    v(x0 + w * (dx + 0.16), 0.1, z1 + 0.09),
                    IRON,
                );
                chimney(m, x1 - 0.025, -0.17, h, h + 0.1, brick);
                if alt {
                    string_courses(m, x0, x1, z1, 0.15, floors, TRIM);
                }
            }
        }
    }
    // Back yards.
    if lvl == 1 {
        m.block(v(-0.42, 0.0, -0.46), v(0.42, 0.06, -0.45), WOOD);
        m.cuboid(v(0.2, 0.0, -0.42), v(0.28, 0.1, -0.34), WOOD, DARK_WOOD);
    }
    if alt {
        garden(m, -0.38, -0.44, -0.1, -0.32, var);
    } else {
        for x in [-0.36, 0.0] {
            m.block(v(x, 0.0, -0.4), v(x + 0.008, 0.1, -0.392), DARK_WOOD);
        }
        m.block(v(-0.36, 0.095, -0.398), v(0.0, 0.1, -0.394), TRIM);
        for k in 0..4 {
            let x = -0.33 + 0.08 * k as f32;
            m.block(
                v(x, 0.06, -0.398),
                v(x + 0.05, 0.095, -0.396),
                CLAPBOARD[(k + var as usize) % 4],
            );
        }
    }
}

fn tenement(m: &mut Mesh, var: u8, lvl: u8) {
    let alt = var >= 4;
    if alt {
        tenement_dumbbell(m, var, lvl);
        return;
    }
    let brick = darken(BRICKS[var as usize % 4], 0.92);
    let floors = 2 + lvl as usize + (var as usize % 2);
    let h = 0.18 * floors as f32;
    let (x0, z0, x1, z1) = (-0.44, -0.40, 0.44, 0.38);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 4, 3, WINDOW);
    m.block(
        v(x0 - 0.01, 0.0, z1 - 0.005),
        v(x1 + 0.01, 0.06, z1 + 0.012),
        STONE,
    );
    if lvl >= 3 {
        bracket_cornice(m, x0, x1, z1, h, TRIM);
        // Shopfronts on the ground floor
        let e = 0.014;
        for cx in [-0.27, 0.27] {
            m.quad_out(
                v(cx - 0.12, 0.04, z1 + e),
                v(cx + 0.12, 0.04, z1 + e),
                v(cx + 0.12, 0.15, z1 + e),
                v(cx - 0.12, 0.15, z1 + e),
                GLASS,
                v(cx, 0.1, 0.0),
            );
            m.quad_out(
                v(cx - 0.13, 0.17, z1),
                v(cx + 0.13, 0.17, z1),
                v(cx + 0.13, 0.13, z1 + 0.09),
                v(cx - 0.13, 0.13, z1 + 0.09),
                AWNINGS[(var as usize) % 4],
                v(cx, 0.0, z1),
            );
        }
    } else {
        m.cuboid(
            v(x0 - 0.03, h, z0 - 0.03),
            v(x1 + 0.03, h + 0.04, z1 + 0.03),
            if lvl == 1 { darken(brick, 0.8) } else { TRIM },
            TAR,
        );
    }
    door(
        m,
        0.0,
        z1 + 0.012,
        0.1,
        0.16,
        if lvl == 1 { DARK_WOOD } else { RAIL_GREEN },
    );
    if lvl >= 2 {
        for f in 1..floors {
            let y = 0.18 * f as f32;
            m.block(v(0.12, y, z1 + 0.01), v(0.38, y + 0.012, z1 + 0.07), IRON);
            m.block(
                v(0.12, y + 0.012, z1 + 0.065),
                v(0.38, y + 0.06, z1 + 0.07),
                IRON,
            );
        }
        m.block(v(0.33, 0.18, z1 + 0.02), v(0.345, h, z1 + 0.035), IRON);
    }
    for x in [-0.35, -0.05, 0.25] {
        m.block(
            v(x, h, -0.3),
            v(x + 0.06, h + 0.12, -0.24),
            darken(brick, 0.8),
        );
        m.smoke_at([x + 0.03, h + 0.12, -0.27]);
    }
    if var % 2 == 0 || lvl == 3 {
        for (lx, lz) in [(-0.27, 0.0), (-0.15, 0.0), (-0.27, 0.12), (-0.15, 0.12)] {
            m.block(
                v(lx - 0.008, h, lz - 0.008),
                v(lx + 0.008, h + 0.1, lz + 0.008),
                DARK_WOOD,
            );
        }
        m.cylinder(-0.21, 0.06, h + 0.1, h + 0.22, 0.08, 8, WOOD, WOOD);
        m.cone(-0.21, 0.06, h + 0.22, h + 0.29, 0.085, 8, DARK_WOOD);
    }
    if lvl == 1 {
        // Laundry lines between the chimneys.
        m.block(v(-0.4, h + 0.08, 0.2), v(0.4, h + 0.085, 0.205), TRIM);
        for k in 0..6 {
            let x = -0.35 + 0.12 * k as f32;
            m.block(
                v(x, h + 0.03, 0.2),
                v(x + 0.06, h + 0.08, 0.203),
                CLAPBOARD[k % 4],
            );
        }
    }
}

/// The alternate tenement: a "dumbbell" plan with an airshaft notch in the
/// middle of each side, pale brick with stone bands, a rooftop bulkhead and
/// the fire escape on the other side.
fn tenement_dumbbell(m: &mut Mesh, var: u8, lvl: u8) {
    let pale = [
        rgb(0.74, 0.60, 0.46),
        rgb(0.66, 0.52, 0.42),
        rgb(0.78, 0.68, 0.52),
        rgb(0.60, 0.42, 0.34),
    ];
    let brick = pale[var as usize % 4];
    let floors = 2 + lvl as usize + (var as usize % 2);
    let fh = 0.17;
    let h = fh * floors as f32;
    let (x0, z0, x1, z1) = (-0.44, -0.40, 0.44, 0.38);
    // Front and back blocks joined by a narrower waist.
    m.cuboid(v(x0, 0.0, 0.02), v(x1, h, z1), brick, TAR);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, -0.14), brick, TAR);
    m.cuboid(
        v(x0 + 0.1, 0.0, -0.14),
        v(x1 - 0.1, h, 0.02),
        darken(brick, 0.9),
        TAR,
    );
    m.windows(v(x0, 0.0, 0.02), v(x1, h, z1), floors, 5, 1, WINDOW);
    string_courses(m, x0, x1, z1, fh, floors, STONE);
    sills(m, x0, x1, z1, 0.03, 5, STONE);
    // Arched heads: a stone band over the top-floor windows.
    m.block(v(x0, h - 0.05, z1), v(x1, h - 0.035, z1 + 0.01), STONE);
    // Cornice: plain pressed-metal or bracketed by level.
    if lvl >= 2 {
        bracket_cornice(
            m,
            x0,
            x1,
            z1,
            h,
            if lvl == 3 { TRIM } else { rgb(0.5, 0.48, 0.44) },
        );
    } else {
        m.block(
            v(x0 - 0.02, h, z1 - 0.03),
            v(x1 + 0.02, h + 0.03, z1 + 0.02),
            darken(brick, 0.8),
        );
    }
    // Stoop and entrance with a transom.
    m.block(v(-0.08, 0.0, z1), v(0.08, 0.05, z1 + 0.08), STONE);
    door(
        m,
        0.0,
        z1 + 0.01,
        0.09,
        0.16,
        if lvl == 1 { DARK_WOOD } else { RAIL_GREEN },
    );
    m.block(v(-0.06, 0.16, z1 + 0.008), v(0.06, 0.19, z1 + 0.012), GLASS);
    if lvl >= 2 {
        for f in 1..floors {
            let y = fh * f as f32;
            m.block(v(-0.38, y, z1 + 0.01), v(-0.14, y + 0.012, z1 + 0.07), IRON);
            m.block(
                v(-0.38, y + 0.012, z1 + 0.065),
                v(-0.14, y + 0.06, z1 + 0.07),
                IRON,
            );
        }
        m.block(v(-0.36, fh, z1 + 0.02), v(-0.345, h, z1 + 0.035), IRON);
    }
    if lvl == 3 {
        for cx in [-0.27, 0.27] {
            let e = 0.014;
            m.quad_out(
                v(cx - 0.12, 0.04, z1 + e),
                v(cx + 0.12, 0.04, z1 + e),
                v(cx + 0.12, 0.15, z1 + e),
                v(cx - 0.12, 0.15, z1 + e),
                GLASS,
                v(cx, 0.1, 0.0),
            );
        }
    }
    // Stair bulkhead and chimneys on the roof.
    m.cuboid(v(0.12, h, -0.1), v(0.26, h + 0.1, 0.06), brick, TAR);
    for x in [-0.36, 0.36] {
        chimney(m, x, -0.3, h, h + 0.12, brick);
    }
    if var % 2 == 1 {
        for (lx, lz) in [(-0.2, -0.3), (-0.08, -0.3), (-0.2, -0.18), (-0.08, -0.18)] {
            m.block(
                v(lx - 0.008, h, lz - 0.008),
                v(lx + 0.008, h + 0.1, lz + 0.008),
                DARK_WOOD,
            );
        }
        m.cylinder(-0.14, -0.24, h + 0.1, h + 0.22, 0.08, 8, WOOD, WOOD);
        m.cone(-0.14, -0.24, h + 0.22, h + 0.29, 0.085, 8, DARK_WOOD);
    }
}

/// A storey-and-a-half cottage with a steep roof, set back on a big lot:
/// picket fence, kitchen garden, a fruit tree, the privy and a washing
/// line. Level 2 adds a kitchen wing at the back, level 3 a dormer and a
/// veranda. The road is toward +Z.
/// A streetcar-suburb house: a two-storey foursquare (or, every third, a
/// low bungalow) under a hipped roof, a deep porch across the front, set
/// back behind a lawn and a clipped hedge.
fn suburban(m: &mut Mesh, var: u8, lvl: u8) {
    let brick = var % 5 == 4;
    let wall = if brick { BRICKS[(var as usize / 5) % 4] } else { CLAPBOARD[(var as usize + 1) % 4] };
    let roof = HOUSE_ROOFS[(var as usize + 1) % 4];
    let bungalow = var % 3 == 2;
    let (x0, z0, x1, z1) = (-0.24, -0.2, 0.2, 0.14);
    let h = if bungalow { 0.12 } else { 0.24 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), if bungalow { 1 } else { 2 }, 2, 2, WINDOW);
    m.hip(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, h, if bungalow { 0.09 } else { 0.11 }, roof);
    // A dormer in the front of the roof.
    if !bungalow || lvl >= 2 {
        let (dx0, dx1) = (-0.07, 0.03);
        m.cuboid(v(dx0, h, z1 - 0.06), v(dx1, h + 0.06, z1 - 0.01), wall, wall);
        m.hip(dx0 - 0.01, z1 - 0.07, dx1 + 0.01, z1, h + 0.06, 0.03, roof);
        m.block(v(dx0 + 0.025, h + 0.012, z1 - 0.009), v(dx1 - 0.025, h + 0.048, z1 - 0.005), WINDOW);
    }
    let cx = -0.02;
    door(m, cx, z1, 0.045, 0.1, DARK_WOOD);
    // The porch: floor, posts on stone piers, its own low roof.
    let pz = z1 + 0.11;
    m.block(v(x0, 0.0, z1), v(x1, 0.03, pz), WOOD);
    for x in [x0 + 0.01, cx - 0.1, cx + 0.08, x1 - 0.03] {
        m.block(v(x - 0.005, 0.0, pz - 0.025), v(x + 0.025, 0.05, pz - 0.0), STONE);
        m.block(v(x, 0.05, pz - 0.02), v(x + 0.02, 0.11, pz - 0.005), TRIM);
    }
    m.quad_out(v(x0 - 0.01, 0.125, z1), v(x1 + 0.01, 0.125, z1), v(x1 + 0.01, 0.105, pz + 0.01), v(x0 - 0.01, 0.105, pz + 0.01), roof, v(cx, 0.0, z1 + 0.05));
    m.block(v(x0 - 0.01, 0.1, pz - 0.01), v(x1 + 0.01, 0.11, pz + 0.01), TRIM);
    m.block(v(cx - 0.04, 0.0, pz), v(cx + 0.04, 0.015, pz + 0.04), STONE); // steps
    // A chimney up the side.
    m.block(v(x1 - 0.01, 0.0, -0.06), v(x1 + 0.03, h + 0.15, -0.02), with(rgb(0.55, 0.3, 0.22), mat::BRICK));
    if lvl >= 3 {
        // A sleeping porch over the back.
        m.cuboid(v(x0 + 0.04, 0.0, z0 - 0.1), v(x1 - 0.08, h * 0.8, z0), wall, wall);
        m.windows(v(x0 + 0.04, 0.0, z0 - 0.1), v(x1 - 0.08, h * 0.8, z0), 1, 3, 1, WINDOW);
        m.hip(x0 + 0.03, z0 - 0.11, x1 - 0.07, z0 + 0.01, h * 0.8, 0.04, roof);
    }
    // Lawn, a path to the street, and a clipped hedge along the front.
    let lawn = with(rgb(0.36, 0.58, 0.28), mat::GRASS);
    m.pad(-0.47, 0.27, 0.47, 0.44, 0.004, lawn);
    m.pad(cx - 0.03, pz + 0.04, cx + 0.03, 0.47, 0.006, rgb(0.66, 0.62, 0.55));
    let hedge = with(rgb(0.22, 0.40, 0.18), mat::FOLIAGE);
    for (a, b) in [(-0.47f32, cx - 0.06), (cx + 0.06, 0.47)] {
        m.block(v(a, 0.0, 0.43), v(b, 0.05, 0.47), hedge);
    }
    // A shade tree on the lawn.
    if var % 2 == 0 {
        m.cylinder(0.33, 0.33, 0.0, 0.12, 0.012, 6, DARK_WOOD, DARK_WOOD);
        m.lump(v(0.33, 0.18, 0.33), [0.09, 0.08, 0.09], 300 + var as u32, with(rgb(0.30, 0.50, 0.22), mat::FOLIAGE));
    }
}

fn cottage(m: &mut Mesh, var: u8, lvl: u8) {
    const COTTAGE_WALLS: [Rgba; 8] = [
        with([0.93, 0.88, 0.72, 1.0], mat::SIDING),  // warm cream clapboard
        with([0.70, 0.80, 0.86, 1.0], mat::SIDING),  // powder blue
        with([0.76, 0.85, 0.70, 1.0], mat::SIDING),  // sage green
        with([0.64, 0.30, 0.22, 1.0], mat::BRICK),   // warm red brick
        with([0.86, 0.78, 0.56, 1.0], mat::SIDING),  // butter yellow
        with([0.62, 0.48, 0.35, 1.0], mat::SHINGLE), // cedar shingle
        with([0.90, 0.89, 0.84, 1.0], mat::SIDING),  // crisp white
        with([0.54, 0.32, 0.24, 1.0], mat::BRICK),   // kiln brick
    ];
    let wall = COTTAGE_WALLS[var as usize % COTTAGE_WALLS.len()];
    let roof = HOUSE_ROOFS[(var as usize + 2) % 4];
    // Some face the road gable-end on, some side-on; scaled to sit naturally beside new homes
    // while keeping x > 0.16 clear on the right for rear-garage driveways.
    let gable_front = var % 2 == 0;
    let (x0, z0, x1, z1) = if gable_front { (-0.34, -0.10, 0.02, 0.24) } else { (-0.36, -0.04, 0.04, 0.24) };
    let h = 0.155;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 1, 2, 2, WINDOW);
    m.gable(x0 - 0.025, z0 - 0.025, x1 + 0.025, z1 + 0.025, h, 0.15, gable_front, roof, wall);
    // Attic window in the front gable, or a dormer.
    let cx = 0.5 * (x0 + x1);
    if gable_front {
        m.block(v(cx - 0.025, h + 0.035, z1 + 0.001), v(cx + 0.025, h + 0.08, z1 + 0.006), WINDOW);
    } else if lvl >= 3 {
        m.cuboid(v(cx - 0.035, h + 0.02, z1 - 0.06), v(cx + 0.035, h + 0.085, z1 - 0.01), wall, wall);
        m.gable(cx - 0.045, z1 - 0.07, cx + 0.045, z1, h + 0.085, 0.035, true, roof, wall);
        m.block(v(cx - 0.018, h + 0.032, z1 - 0.009), v(cx + 0.018, h + 0.07, z1 - 0.005), WINDOW);
    }
    door(m, cx, z1, 0.045, 0.105, DARK_WOOD);
    m.block(v(cx - 0.04, 0.0, z1), v(cx + 0.04, 0.02, z1 + 0.04), STONE); // step
    let cz = 0.5 * (z0 + z1);
    m.block(v(cx - 0.015, h, cz - 0.015), v(cx + 0.015, h + 0.16, cz + 0.015), with(rgb(0.55, 0.3, 0.22), mat::BRICK)); // chimney
    m.smoke_at([cx, h + 0.16, cz]);
    if lvl >= 2 {
        // Kitchen wing out the back with a lean-to roof.
        m.cuboid(v(x0 + 0.03, 0.0, z0 - 0.12), v(x1 - 0.05, 0.09, z0), wall, wall);
        m.quad_out(
            v(x0 + 0.01, 0.11, z0 + 0.005),
            v(x1 - 0.03, 0.11, z0 + 0.005),
            v(x1 - 0.03, 0.085, z0 - 0.135),
            v(x0 + 0.01, 0.085, z0 - 0.135),
            roof,
            v(cx, 0.0, z0 - 0.06),
        );
    }
    if lvl >= 3 {
        // A veranda across the front.
        m.block(v(x0, 0.0, z1), v(x1, 0.02, z1 + 0.07), WOOD);
        for x in [x0 + 0.01, x1 - 0.02] {
            m.block(v(x, 0.02, z1 + 0.06), v(x + 0.01, 0.09, z1 + 0.07), TRIM);
        }
        m.block(v(x0 - 0.01, 0.09, z1), v(x1 + 0.01, 0.1, z1 + 0.08), roof);
    }
    // Picket fence along the front with a gate in line with the door.
    let pick = with(rgb(0.92, 0.91, 0.86), mat::PAINT);
    for (a, b) in [(-0.47f32, cx - 0.05), (cx + 0.05, 0.47)] {
        m.block(v(a, 0.0, 0.445), v(b, 0.04, 0.455), pick);
    }
    m.pad(cx - 0.03, 0.3, cx + 0.03, 0.445, 0.004, rgb(0.62, 0.56, 0.46)); // path
    // Kitchen garden behind: rows of greens on dug earth.
    let earth = with(rgb(0.36, 0.27, 0.19), mat::DIRT);
    m.pad(0.08, -0.44, 0.44, -0.12, 0.006, earth);
    for k in 0..5 {
        let x = 0.12 + 0.07 * k as f32;
        let green = with(if k % 2 == 0 { rgb(0.30, 0.52, 0.22) } else { rgb(0.42, 0.58, 0.26) }, mat::FOLIAGE);
        for p in 0..6 {
            let z = -0.41 + 0.048 * p as f32;
            m.lump(v(x, 0.012, z), [0.014, 0.011, 0.016], 90 + (k * 6 + p) as u32, green);
        }
    }
    // A fruit tree in the side yard.
    let tx = if var % 3 == 0 { 0.3 } else { 0.25 };
    m.cylinder(tx, 0.15, 0.0, 0.06, 0.01, 6, with(rgb(0.36, 0.26, 0.17), mat::BARK), with(rgb(0.36, 0.26, 0.17), mat::BARK));
    m.lump(v(tx, 0.1, 0.15), [0.06, 0.045, 0.06], 80 + var as u32, with(rgb(0.32, 0.5, 0.22), mat::LEAVES));
    // The privy (until the sewers come) and a washing line.
    let pw = with(rgb(0.52, 0.42, 0.30), mat::PLANKS);
    m.cuboid(v(-0.44, 0.0, -0.44), v(-0.38, 0.08, -0.38), pw, pw);
    m.block(v(-0.45, 0.08, -0.45), v(-0.37, 0.088, -0.37), darken(pw, 0.7));
    for z in [-0.34f32, -0.14] {
        m.block(v(-0.3, 0.0, z), v(-0.295, 0.07, z + 0.005), pw);
    }
    m.block(v(-0.3, 0.068, -0.34), v(-0.297, 0.071, -0.14), rgb(0.85, 0.85, 0.82));
    if var % 2 == 1 {
        for (k, c) in [rgb(0.9, 0.9, 0.88), rgb(0.6, 0.66, 0.78)].into_iter().enumerate() {
            let z = -0.3 + 0.07 * k as f32;
            m.block(v(-0.3, 0.035, z), v(-0.297, 0.068, z + 0.04), c);
        }
    }
}

fn detached(m: &mut Mesh, var: u8, lvl: u8) {
    if var >= 4 {
        bungalow(m, var, lvl);
        return;
    }
    let wall = if var % 4 == 3 {
        BRICKS[(var as usize / 4) % 4]
    } else {
        CLAPBOARD[var as usize % 4]
    };
    let roof = HOUSE_ROOFS[(var as usize + 1) % 4];
    let (x0, z0, x1, z1) = if lvl == 1 {
        (-0.28, -0.17, 0.12, 0.13)
    } else {
        (-0.30, -0.20, 0.13, 0.15)
    };
    let h = if lvl == 3 { 0.36 } else { 0.22 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
    m.windows(
        v(x0, 0.0, z0),
        v(x1, h, z1),
        if lvl == 3 { 2 } else { 1 },
        3,
        2,
        WINDOW,
    );
    if var % 2 == 0 || lvl == 3 {
        m.hip(x0 - 0.03, z0 - 0.03, x1 + 0.03, z1 + 0.03, h, 0.13, roof);
    } else {
        m.gable(
            x0 - 0.03,
            z0 - 0.03,
            x1 + 0.03,
            z1 + 0.03,
            h,
            0.15,
            false,
            roof,
            wall,
        );
    }
    // Porch
    m.block(v(-0.2, 0.0, z1), v(0.04, 0.025, z1 + 0.1), WOOD);
    for x in [-0.19, 0.025] {
        m.block(
            v(x, 0.025, z1 + 0.085),
            v(x + if lvl == 3 { 0.022 } else { 0.012 }, 0.15, z1 + 0.097),
            TRIM,
        );
    }
    m.block(v(-0.21, 0.15, z1), v(0.05, 0.165, z1 + 0.11), roof);
    door(m, -0.08, z1, 0.05, 0.13, MOTOR_TEAL);
    let drive = rgb(0.62, 0.60, 0.56);
    m.own_parking = true;
    if lvl == 1 {
        // Gravel drive, no garage yet: the car sits outside.
        m.pad(0.2, -0.1, 0.38, 0.5, 0.006, with(rgb(0.66, 0.62, 0.54), mat::BALLAST));
    } else {
        let garage = mix(wall, TRIM, 0.3);
        m.cuboid(v(0.2, 0.0, -0.08), v(0.42, 0.14, 0.2), garage, garage);
        m.gable(0.19, -0.1, 0.43, 0.22, 0.14, 0.07, true, roof, garage);
        door(m, 0.31, 0.2, 0.16, 0.11, mix(garage, DARK_WOOD, 0.5));
        m.pad(0.22, 0.2, 0.4, 0.5, 0.008, with(drive, mat::CONCRETE));
    }
    if lvl == 3 {
        // Clipped hedge along the front and a chimney.
        m.cuboid(
            v(-0.46, 0.0, 0.4),
            v(0.16, 0.06, 0.45),
            rgb(0.22, 0.42, 0.2),
            rgb(0.26, 0.48, 0.22),
        );
        m.block(
            v(x0 + 0.03, h, -0.05),
            v(x0 + 0.08, h + 0.2, 0.0),
            BRICKS[1],
        );
    }
    tree(m, var.wrapping_add(1), -0.36, -0.36, 0.8);
}

/// The alternate house: a wide Craftsman bungalow (level 1-2) or a
/// foursquare with a hipped roof and a full-width porch (level 3), with a
/// picket fence or garden beds.
fn bungalow(m: &mut Mesh, var: u8, lvl: u8) {
    let shingle = [
        rgb(0.55, 0.42, 0.30),
        rgb(0.42, 0.48, 0.40),
        rgb(0.62, 0.56, 0.46),
        rgb(0.48, 0.40, 0.36),
    ];
    let wall = shingle[var as usize % 4];
    let roof = HOUSE_ROOFS[(var as usize + 2) % 4];
    let trim = if var % 2 == 0 {
        TRIM
    } else {
        rgb(0.30, 0.22, 0.16)
    };
    if lvl == 3 {
        let (x0, z0, x1, z1) = (-0.24, -0.22, 0.14, 0.12);
        let h = 0.36;
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 2, 2, WINDOW);
        m.hip(x0 - 0.04, z0 - 0.04, x1 + 0.04, z1 + 0.04, h, 0.12, roof);
        dormer(m, (x0 + x1) / 2.0, z1 + 0.0, h + 0.02, 0.08, roof, wall);
        m.block(v(x0, 0.0, z1), v(x1, 0.03, z1 + 0.12), WOOD);
        for x in [x0 + 0.01, (x0 + x1) / 2.0, x1 - 0.03] {
            m.block(v(x, 0.03, z1 + 0.1), v(x + 0.02, 0.17, z1 + 0.12), trim);
        }
        m.block(v(x0 - 0.01, 0.17, z1), v(x1 + 0.01, 0.185, z1 + 0.13), roof);
        door(m, -0.05, z1, 0.05, 0.13, MOTOR_TEAL);
        chimney(m, x0 + 0.04, -0.05, h, h + 0.18, BRICKS[1]);
    } else {
        // Low and wide, gable to the street, tapered porch posts on piers.
        let (x0, z0, x1, z1) = (-0.3, -0.18, 0.12, 0.1);
        let h = 0.18;
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), 1, 3, 2, WINDOW);
        m.gable(
            x0 - 0.04,
            z0 - 0.04,
            x1 + 0.04,
            z1 + 0.05,
            h,
            0.1,
            true,
            roof,
            wall,
        );
        // Porch under its own small gable.
        m.block(v(-0.22, 0.0, z1), v(0.04, 0.025, z1 + 0.12), STONE);
        for x in [-0.21, 0.015] {
            m.block(v(x, 0.0, z1 + 0.09), v(x + 0.03, 0.06, z1 + 0.12), STONE);
            m.block(
                v(x + 0.006, 0.06, z1 + 0.095),
                v(x + 0.024, 0.14, z1 + 0.115),
                trim,
            );
        }
        m.gable(
            -0.23,
            z1 - 0.01,
            0.05,
            z1 + 0.13,
            0.14,
            0.06,
            true,
            roof,
            wall,
        );
        door(
            m,
            -0.09,
            z1,
            0.05,
            0.12,
            if var % 2 == 0 { MOTOR_TEAL } else { TERRACOTTA },
        );
        chimney(
            m,
            x1 - 0.02,
            -0.06,
            0.0,
            h + 0.16,
            BRICKS[(var as usize) % 4],
        );
        if lvl == 2 {
            m.own_parking = true;
            let garage = mix(wall, TRIM, 0.2);
            m.cuboid(v(0.22, 0.0, -0.12), v(0.42, 0.13, 0.14), garage, garage);
            m.gable(0.21, -0.13, 0.43, 0.15, 0.13, 0.06, true, roof, garage);
            door(m, 0.32, 0.14, 0.14, 0.1, mix(garage, DARK_WOOD, 0.5));
            m.pad(0.24, 0.14, 0.4, 0.5, 0.008, with(rgb(0.62, 0.60, 0.56), mat::CONCRETE));
        } else {
            m.pad(0.22, -0.06, 0.38, 0.5, 0.006, with(rgb(0.66, 0.62, 0.54), mat::BALLAST));
        }
    }
    if var % 2 == 0 {
        picket_fence(m, -0.46, 0.18, 0.45, TRIM);
    } else {
        garden(m, -0.44, 0.3, -0.26, 0.44, var);
    }
    garden(m, -0.42, -0.44, -0.1, -0.3, var + 1);
    tree(m, var.wrapping_add(2) % 4, 0.33, -0.33, 0.75);
}

fn apartment(m: &mut Mesh, var: u8, lvl: u8) {
    if var >= 4 {
        courtyard_apartment(m, var, lvl);
        return;
    }
    // 1920s apartment block: stucco, deco pilasters, a garage under it.
    let wall = STUCCO[var as usize % 4];
    let accent = if var % 2 == 0 { MOTOR_TEAL } else { TERRACOTTA };
    let floors = 2 + lvl as usize;
    let h = 0.17 * floors as f32;
    let (x0, z0, x1, z1) = (-0.42, -0.38, 0.42, 0.34);
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, rgb(0.5, 0.5, 0.48));
    m.windows(v(x0, 0.17, z0), v(x1, h, z1), floors - 1, 5, 4, WINDOW);
    for x in [-0.3, -0.1, 0.1, 0.3] {
        m.block(
            v(x - 0.012, 0.17, z1),
            v(x + 0.012, h + 0.04, z1 + 0.012),
            accent,
        );
    }
    // Stepped parapet over the entrance
    m.block(v(-0.16, h, z1 - 0.04), v(0.16, h + 0.08, z1 + 0.01), wall);
    m.block(
        v(-0.07, h + 0.08, z1 - 0.04),
        v(0.07, h + 0.14, z1 + 0.01),
        wall,
    );
    m.block(v(-0.16, 0.17, z1), v(0.16, 0.19, z1 + 0.1), accent); // canopy
    door(m, 0.0, z1, 0.1, 0.15, rgb(0.25, 0.25, 0.27));
    for x in [-0.3, 0.26] {
        door(m, x, z1, 0.12, 0.12, rgb(0.42, 0.42, 0.44)); // garages
    }
    if lvl >= 3 {
        // Setback penthouse tier
        m.cuboid(
            v(-0.26, h, -0.26),
            v(0.26, h + 0.16, 0.16),
            wall,
            rgb(0.5, 0.5, 0.48),
        );
        m.windows(v(-0.26, h, -0.26), v(0.26, h + 0.16, 0.16), 1, 3, 2, WINDOW);
        m.block(v(-0.27, h + 0.16, 0.15), v(0.27, h + 0.18, 0.18), accent);
    }
}

/// The alternate apartment: a brick-faced garden-court block, two wings
/// around a planted court open to the street, stone quoins and a water tank.
fn courtyard_apartment(m: &mut Mesh, var: u8, lvl: u8) {
    let brick = [
        rgb(0.58, 0.34, 0.26),
        rgb(0.66, 0.50, 0.38),
        rgb(0.52, 0.30, 0.24),
        rgb(0.70, 0.58, 0.44),
    ][var as usize % 4];
    let stone = with(rgb(0.86, 0.82, 0.72), mat::STONE);
    let floors = 2 + lvl as usize;
    let fh = 0.16;
    let h = fh * floors as f32;
    let (x0, z0, x1, z1) = (-0.44, -0.4, 0.44, 0.38);
    // Back block and two wings.
    m.cuboid(v(x0, 0.0, z0), v(x1, h, -0.1), brick, rgb(0.45, 0.44, 0.42));
    for (a, b) in [(x0, -0.16), (0.16, x1)] {
        m.cuboid(v(a, 0.0, -0.1), v(b, h, z1), brick, rgb(0.45, 0.44, 0.42));
        m.windows(v(a, 0.0, -0.1), v(b, h, z1), floors, 2, 3, WINDOW);
        // Quoins on the street corners.
        for f in 0..floors * 2 {
            let y = fh * 0.5 * f as f32;
            let wdt = if f % 2 == 0 { 0.04 } else { 0.025 };
            for x in [a, b - wdt] {
                m.block(
                    v(x, y, z1 - 0.005),
                    v(x + wdt, y + fh * 0.45, z1 + 0.008),
                    stone,
                );
            }
        }
        m.block(
            v(a - 0.01, h - 0.02, z1 - 0.01),
            v(b + 0.01, h + 0.03, z1 + 0.02),
            stone,
        );
    }
    m.windows(v(-0.16, 0.0, z0), v(0.16, h, -0.1), floors, 2, 0, WINDOW);
    door(m, 0.0, -0.1, 0.08, 0.15, rgb(0.25, 0.22, 0.2));
    m.block(v(-0.06, 0.15, -0.1), v(0.06, 0.19, -0.06), stone);
    // The court: grass, a path and shrubs, a low wall and gate piers.
    m.block(
        v(-0.16, 0.0, -0.1),
        v(0.16, 0.006, z1),
        rgb(0.40, 0.56, 0.30),
    );
    m.block(v(-0.03, 0.006, -0.1), v(0.03, 0.01, z1), stone);
    for (sx, sz) in [(-0.1, 0.0), (0.1, 0.0), (-0.1, 0.2), (0.1, 0.2)] {
        m.blob(v(sx, 0.04, sz), [0.035, 0.04, 0.035], rgb(0.22, 0.42, 0.2));
    }
    for x in [-0.16, 0.12] {
        m.block(v(x, 0.0, z1 - 0.02), v(x + 0.04, 0.08, z1 + 0.02), stone);
    }
    if lvl >= 2 {
        let (tx, tz) = (0.28, -0.28);
        for (lx, lz) in [(-0.05, -0.05), (0.05, -0.05), (-0.05, 0.05), (0.05, 0.05)] {
            m.block(
                v(tx + lx - 0.007, h, tz + lz - 0.007),
                v(tx + lx + 0.007, h + 0.08, tz + lz + 0.007),
                IRON,
            );
        }
        m.cylinder(tx, tz, h + 0.08, h + 0.18, 0.07, 8, WOOD, WOOD);
        m.cone(tx, tz, h + 0.18, h + 0.24, 0.075, 8, DARK_WOOD);
    }
    if lvl >= 3 {
        for (a, b) in [(x0, -0.16), (0.16, x1)] {
            m.block(
                v(a + 0.03, h, z1 - 0.06),
                v(b - 0.03, h + 0.07, z1 - 0.02),
                stone,
            );
        }
    }
}

// ---------------------------------------------------------------- industry

fn mill(m: &mut Mesh, var: u8, lvl: u8) {
    // Variants: 0 sawtooth weaving shed, 1 gabled shed with a clerestory
    // monitor, 2 tall textile mill with a cupola'd stair tower, 3 sawtooth
    // with a water tower and loading dock. The chimney stays put (smoke).
    let brick = BRICKS[[0, 2, 3, 1][var as usize % 4]];
    let (x0, z0, x1, z1) = match lvl {
        1 => (-0.40, -0.36, 0.24, 0.24),
        _ => (-0.46, -0.42, 0.38, 0.30),
    };
    let floors = lvl.max(1) as usize + (var == 2) as usize;
    let h = 0.2 + 0.16 * floors as f32 - if lvl == 1 { 0.06 } else { 0.0 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors + 1, 7, 5, WINDOW);
    sills(m, x0, x1, z1, 0.03, 7, STONE);
    match var % 4 {
        1 => {
            // Gabled roof with a glazed monitor along the ridge.
            m.gable(
                x0 - 0.02,
                z0 - 0.02,
                x1 + 0.02,
                z1 + 0.02,
                h,
                0.12,
                false,
                SLATE,
                brick,
            );
            let (mz0, mz1) = (-0.08 + (z0 + z1) / 2.0, 0.08 + (z0 + z1) / 2.0);
            m.cuboid(
                v(x0 + 0.08, h + 0.08, mz0),
                v(x1 - 0.08, h + 0.16, mz1),
                GLASS,
                SLATE,
            );
            m.gable(
                x0 + 0.07,
                mz0 - 0.02,
                x1 - 0.07,
                mz1 + 0.02,
                h + 0.16,
                0.04,
                false,
                SLATE,
                GLASS,
            );
        }
        2 => {
            // Low-pitch gable and a stair tower with a cupola and bell.
            m.gable(
                x0 - 0.02,
                z0 - 0.02,
                x1 + 0.02,
                z1 + 0.02,
                h,
                0.08,
                false,
                SLATE,
                brick,
            );
            let (tx0, tx1) = (-0.08, 0.06);
            m.cuboid(
                v(tx0, 0.0, z1 - 0.06),
                v(tx1, h + 0.26, z1 + 0.04),
                brick,
                brick,
            );
            m.windows(
                v(tx0, 0.0, z1 - 0.06),
                v(tx1, h + 0.26, z1 + 0.04),
                floors + 2,
                1,
                0,
                WINDOW,
            );
            let cx = (tx0 + tx1) / 2.0;
            for (dx, dz) in [(-0.04, -0.03), (0.04, -0.03), (-0.04, 0.03), (0.04, 0.03)] {
                m.block(
                    v(cx + dx - 0.006, h + 0.26, z1 - 0.01 + dz - 0.006),
                    v(cx + dx + 0.006, h + 0.34, z1 - 0.01 + dz + 0.006),
                    TRIM,
                );
            }
            m.hip(
                cx - 0.06,
                z1 - 0.07,
                cx + 0.06,
                z1 + 0.05,
                h + 0.34,
                0.08,
                rgb(0.35, 0.55, 0.48),
            );
        }
        _ => {
            // Sawtooth roof: teeth run along X, glazing faces north (-Z).
            let teeth = 4;
            let tz = (z1 - z0) / teeth as f32;
            for t in 0..teeth {
                let za = z0 + tz * t as f32;
                let zb = za + tz;
                let top = h + 0.12;
                let inside = v(0.5 * (x0 + x1), h + 0.04, 0.5 * (za + zb));
                m.quad_out(
                    v(x0, h, zb),
                    v(x1, h, zb),
                    v(x1, top, za),
                    v(x0, top, za),
                    SLATE,
                    inside,
                );
                m.quad_out(
                    v(x0, h, za),
                    v(x1, h, za),
                    v(x1, top, za),
                    v(x0, top, za),
                    GLASS,
                    inside,
                );
                m.tri_out(v(x0, h, za), v(x0, h, zb), v(x0, top, za), brick, inside);
                m.tri_out(v(x1, h, za), v(x1, h, zb), v(x1, top, za), brick, inside);
            }
        }
    }
    let stack = if lvl == 1 { 0.85 } else { 1.2 };
    m.cylinder(0.32, -0.34, 0.0, stack, 0.055, 10, darken(brick, 0.9), IRON);
    m.smoke_at([0.32, stack, -0.34]);
    m.cylinder(
        0.32,
        -0.34,
        stack - 0.08,
        stack,
        0.068,
        10,
        darken(brick, 0.7),
        IRON,
    );
    for k in 1..4 {
        let y = stack * k as f32 / 4.0;
        m.cylinder(
            0.32,
            -0.34,
            y,
            y + 0.02,
            0.06,
            10,
            darken(brick, 0.75),
            IRON,
        );
    }
    if lvl >= 3 && var != 2 {
        m.cylinder(-0.38, -0.36, 0.0, 1.1, 0.05, 10, darken(brick, 0.85), IRON);
        m.cylinder(-0.38, -0.36, 1.02, 1.1, 0.062, 10, darken(brick, 0.7), IRON);
        m.smoke_at([-0.38, 1.1, -0.36]);
        m.cuboid(
            v(-0.12, 0.0, z1 - 0.1),
            v(0.04, h + 0.2, z1 + 0.02),
            brick,
            brick,
        );
        m.hip(-0.13, z1 - 0.11, 0.05, z1 + 0.03, h + 0.2, 0.1, SLATE);
        m.block(
            v(-0.1, h + 0.05, z1 + 0.02),
            v(0.02, h + 0.12, z1 + 0.03),
            RAIL_GREEN,
        );
    }
    if var == 3 || (lvl >= 2 && var == 1) {
        // Water tower on steel legs behind the mill.
        let (tx, tz) = (-0.3, -0.3);
        for (lx, lz) in [(-0.05, -0.05), (0.05, -0.05), (-0.05, 0.05), (0.05, 0.05)] {
            m.block(
                v(tx + lx - 0.008, h, tz + lz - 0.008),
                v(tx + lx + 0.008, h + 0.16, tz + lz + 0.008),
                IRON,
            );
        }
        m.cylinder(tx, tz, h + 0.16, h + 0.3, 0.08, 10, WOOD, WOOD);
        m.cone(tx, tz, h + 0.3, h + 0.37, 0.085, 10, DARK_WOOD);
    }
    // Loading dock with crates and barrels, or a plain yard.
    m.block(v(-0.3, 0.0, z1), v(0.1, 0.05, z1 + 0.12), STONE);
    door(m, -0.1, z1, 0.16, 0.2, DARK_WOOD);
    m.block(v(0.12, 0.0, z1 + 0.02), v(0.22, 0.08, z1 + 0.12), WOOD);
    if var % 2 == 1 {
        for (k, x) in [-0.26, -0.2, 0.26].iter().enumerate() {
            m.cylinder(
                *x,
                z1 + 0.15,
                0.0,
                0.05,
                0.022,
                6,
                darken(WOOD, 0.8 + 0.05 * k as f32),
                DARK_WOOD,
            );
        }
        m.cuboid(
            v(0.25, 0.0, z1 + 0.04),
            v(0.33, 0.07, z1 + 0.12),
            WOOD,
            darken(WOOD, 0.8),
        );
    }
}

/// Where a model's smoke comes out (its chimney and stack tops, in its
/// own space), worked out once a model by building it.
pub fn smoke_tops(model: Model) -> std::sync::Arc<[V3]> {
    use std::collections::HashMap;
    use std::sync::{Arc, LazyLock, Mutex};
    static TOPS: LazyLock<Mutex<HashMap<Model, Arc<[V3]>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Some(t) = TOPS.lock().unwrap().get(&model) {
        return t.clone();
    }
    let t: Arc<[V3]> = model.build().smoke.iter().map(|s| s.1).collect();
    TOPS.lock().unwrap().insert(model, t.clone());
    t
}

/// How far a model reaches behind its origin and ahead of it (along -z
/// and +z), and half its width: worked out once a model by building it.
pub fn extent(model: Model) -> (f32, f32, f32) {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    type Reach = (f32, f32, f32);
    static EXT: LazyLock<Mutex<HashMap<Model, Reach>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Some(e) = EXT.lock().unwrap().get(&model) {
        return *e;
    }
    let m = model.build();
    let e = m.positions.iter().fold((0.0f32, 0.0f32, 0.0f32), |(b, f, w), p| (b.max(-p[2]), f.max(p[2]), w.max(p[0].abs())));
    EXT.lock().unwrap().insert(model, e);
    e
}

/// Stack top height for smoke, by level (mill, then factory).
pub fn stack_top(mill: bool, level: u8) -> (V3, f32) {
    if mill {
        ([0.32, 0.0, -0.34], if level == 1 { 0.87 } else { 1.22 })
    } else {
        let h = factory_height(level);
        ([-0.35, 0.0, -0.33], h + 0.38)
    }
}

fn factory_height(lvl: u8) -> f32 {
    [0.3, 0.44, 0.58][(lvl.clamp(1, 3) - 1) as usize]
}

fn factory(m: &mut Mesh, var: u8, lvl: u8) {
    // Variants: 0 concrete daylight factory, 1 with roof monitors, 2 brick
    // and steel with a barrel-vaulted shed, 3 two bays with a rooftop tank.
    let (x0, z0, x1, z1) = if lvl == 1 {
        (-0.4, -0.38, 0.4, 0.3)
    } else {
        (-0.46, -0.44, 0.46, 0.34)
    };
    let h = factory_height(lvl);
    let wall = match var % 4 {
        2 => rgb(0.60, 0.36, 0.28),
        3 => rgb(0.78, 0.76, 0.70),
        _ => CONCRETE,
    };
    let band = [
        MOTOR_TEAL,
        TERRACOTTA,
        rgb(0.2, 0.3, 0.45),
        rgb(0.55, 0.45, 0.2),
    ][var as usize % 4];
    if var % 4 == 2 {
        // Brick front block with a long barrel-roofed shed behind.
        m.cuboid(v(x0, 0.0, 0.0), v(x1, h, z1), wall, rgb(0.5, 0.48, 0.45));
        m.windows(v(x0, 0.0, 0.0), v(x1, h, z1), lvl as usize + 1, 6, 2, GLASS);
        m.cuboid(
            v(x0 + 0.04, 0.0, z0),
            v(x1 - 0.04, h * 0.7, 0.0),
            rgb(0.55, 0.56, 0.58),
            rgb(0.5, 0.5, 0.5),
        );
        m.cylinder_x(
            x0 + 0.04,
            x1 - 0.04,
            h * 0.7,
            (z0 + 0.0) / 2.0,
            (0.0 - z0) / 2.0,
            10,
            rgb(0.48, 0.5, 0.52),
            rgb(0.55, 0.56, 0.58),
        );
    } else {
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, rgb(0.55, 0.55, 0.53));
        m.windows(v(x0, 0.0, z0), v(x1, h, z1), lvl as usize + 1, 6, 5, GLASS);
        for i in 0..=6 {
            let x = x0 + (x1 - x0) * i as f32 / 6.0;
            m.block(
                v(x - 0.012, 0.0, z1),
                v(x + 0.012, h, z1 + 0.015),
                darken(wall, 0.9),
            );
        }
        // Parapet rim & rooftop vent/skylight for silhouette depth.
        rooftop_trim(m, x0, z0, x1, z1, h, darken(wall, 0.85), var % 2 == 0);
    }
    if var % 4 == 1 {
        // Raised glass monitors along the roof.
        for k in 0..3 {
            let z = z0 + 0.12 + 0.24 * k as f32;
            m.cuboid(
                v(x0 + 0.1, h, z),
                v(x1 - 0.1, h + 0.07, z + 0.08),
                GLASS,
                rgb(0.45, 0.45, 0.45),
            );
        }
    }
    m.block(v(x0, h, z1 - 0.01), v(x1, h + 0.06, z1 + 0.02), band); // sign band
    if lvl >= 2 || var == 3 {
        let (tx, tz) = if var == 3 {
            (-0.2, -0.2)
        } else {
            (0.25, -0.18)
        };
        for (lx, lz) in [(-0.07, -0.07), (0.07, -0.07), (-0.07, 0.07), (0.07, 0.07)] {
            m.block(
                v(tx + lx - 0.01, h, tz + lz - 0.01),
                v(tx + lx + 0.01, h + 0.16, tz + lz + 0.01),
                IRON,
            );
        }
        if var == 3 {
            // Steel spherical tank.
            m.sphere(
                [tx, h + 0.24, tz],
                [0.1, 0.1, 0.1],
                rgb(0.7, 0.72, 0.74),
                10,
                6,
            );
        } else {
            m.cylinder(tx, tz, h + 0.16, h + 0.3, 0.1, 10, WOOD, WOOD);
            m.cone(tx, tz, h + 0.3, h + 0.38, 0.105, 10, DARK_WOOD);
        }
    }
    m.cylinder(
        -0.35,
        -0.33,
        h,
        h + 0.35,
        0.04,
        8,
        rgb(0.5, 0.48, 0.45),
        IRON,
    );
    m.smoke_at([-0.35, h + 0.35, -0.33]);
    if lvl >= 3 {
        // Deco office block on the front corner with a rooftop sign.
        m.cuboid(
            v(-0.46, 0.0, 0.1),
            v(-0.16, h + 0.14, 0.38),
            STUCCO[var as usize % 4],
            rgb(0.5, 0.5, 0.48),
        );
        m.windows(
            v(-0.46, 0.0, 0.1),
            v(-0.16, h + 0.14, 0.38),
            4,
            3,
            2,
            WINDOW,
        );
        m.block(v(-0.42, h + 0.14, 0.3), v(-0.2, h + 0.26, 0.32), band);
    }
    // Loading bays with trucks' aprons, and pallets.
    door(m, 0.1, z1 + 0.015, 0.2, 0.18, rgb(0.35, 0.36, 0.38));
    m.block(
        v(-0.05, 0.0, z1),
        v(0.25, 0.004, z1 + 0.15),
        rgb(0.5, 0.48, 0.45),
    );
    if var % 2 == 1 {
        door(m, 0.34, z1 + 0.015, 0.14, 0.15, rgb(0.35, 0.36, 0.38));
        for x in [0.3, 0.38] {
            m.cuboid(
                v(x, 0.0, z1 + 0.04),
                v(x + 0.06, 0.04, z1 + 0.1),
                WOOD,
                darken(WOOD, 0.85),
            );
        }
    }
}

// ---------------------------------------------------------------- commerce

fn shop(m: &mut Mesh, var: u8, lvl: u8) {
    if var >= 4 {
        shop_alt(m, var, lvl);
        return;
    }
    let aw = AWNINGS[var as usize % 4];
    let (x0, z0, x1, z1) = (-0.4, -0.3, 0.4, 0.3);
    let e = 0.008;
    if lvl == 1 {
        // Wooden false-front general store
        let wall = CLAPBOARD[(var as usize + 1) % 4];
        m.cuboid(v(x0, 0.0, z0), v(x1, 0.24, z1), wall, wall);
        m.gable(
            x0,
            z0,
            x1,
            z1 - 0.02,
            0.24,
            0.1,
            true,
            darken(WOOD, 0.8),
            wall,
        );
        m.block(v(x0, 0.0, z1 - 0.02), v(x1, 0.38, z1), wall); // false front
        m.block(v(-0.25, 0.28, z1), v(0.25, 0.34, z1 + 0.01), RAIL_GREEN); // sign board
        m.quad_out(
            v(-0.3, 0.03, z1 + e),
            v(0.3, 0.03, z1 + e),
            v(0.3, 0.17, z1 + e),
            v(-0.3, 0.17, z1 + e),
            GLASS,
            v(0.0, 0.1, 0.0),
        );
        door(m, 0.0, z1 + 2.0 * e, 0.08, 0.17, DARK_WOOD);
        m.block(v(x0, 0.0, z1), v(x1, 0.02, z1 + 0.12), WOOD); // boardwalk
        m.block(v(x0, 0.2, z1), v(x1, 0.215, z1 + 0.12), darken(WOOD, 0.8)); // porch roof
        return;
    }
    let brick = BRICKS[(var as usize + 2) % 4];
    let h = if lvl == 2 { 0.46 } else { 0.66 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
    m.windows(
        v(x0, 0.23, z0),
        v(x1, h, z1),
        lvl as usize - 1,
        3,
        2,
        WINDOW,
    );
    m.quad_out(
        v(-0.34, 0.03, z1 + e),
        v(0.34, 0.03, z1 + e),
        v(0.34, 0.2, z1 + e),
        v(-0.34, 0.2, z1 + e),
        GLASS,
        v(0.0, 0.1, 0.0),
    );
    door(m, 0.0, z1 + 2.0 * e, 0.08, 0.17, RAIL_GREEN);
    m.quad_out(
        v(-0.38, 0.26, z1),
        v(0.38, 0.26, z1),
        v(0.38, 0.2, z1 + 0.13),
        v(-0.38, 0.2, z1 + 0.13),
        aw,
        v(0.0, 0.0, z1),
    );
    if lvl == 2 {
        m.cuboid(
            v(x0 - 0.02, h, z1 - 0.02),
            v(x1 + 0.02, h + 0.06, z1 + 0.02),
            TRIM,
            TAR,
        );
    } else {
        bracket_cornice(m, x0, x1, z1, h, TRIM);
        // Corner turret with a conical cap
        m.cylinder(x1 - 0.02, z1 - 0.02, 0.23, h + 0.1, 0.07, 8, brick, TAR);
        m.cone(x1 - 0.02, z1 - 0.02, h + 0.1, h + 0.26, 0.085, 8, SLATE);
        m.block(v(-0.2, h + 0.035, z1 - 0.02), v(0.2, h + 0.12, z1), TRIM); // name pediment
    }
}

fn store(m: &mut Mesh, var: u8, lvl: u8) {
    if var >= 4 {
        store_alt(m, var, lvl);
        return;
    }
    let wall = STUCCO[var as usize % 4];
    let (x0, z0, x1, z1) = if lvl == 1 {
        (-0.36, -0.26, 0.36, 0.26)
    } else {
        (-0.46, -0.32, 0.46, 0.26)
    };
    let h = [0.22, 0.28, 0.46][(lvl.clamp(1, 3) - 1) as usize];
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, rgb(0.45, 0.45, 0.45));
    rooftop_trim(m, x0, z0, x1, z1, h, darken(wall, 0.82), lvl >= 2);
    let e = 0.008;
    m.quad_out(
        v(x0 + 0.04, 0.03, z1 + e),
        v(x1 - 0.04, 0.03, z1 + e),
        v(x1 - 0.04, 0.2, z1 + e),
        v(x0 + 0.04, 0.2, z1 + e),
        GLASS,
        v(0.0, 0.1, 0.0),
    );
    let sign = AWNINGS[(var as usize + 1) % 4];
    m.block(v(x0 + 0.06, 0.21, z1), v(x1 - 0.06, 0.26, z1 + 0.02), sign);
    door(m, 0.0, z1 + 2.0 * e, 0.12, 0.17, rgb(0.3, 0.3, 0.32));
    if lvl >= 2 {
        m.block(v(-0.2, h, z1 - 0.03), v(0.2, h + 0.1, z1 + 0.01), wall);
        m.block(
            v(-0.08, h + 0.1, z1 - 0.03),
            v(0.08, h + 0.16, z1 + 0.01),
            wall,
        );
    }
    if lvl >= 3 {
        m.windows(v(x0, 0.26, z0), v(x1, h, z1), 1, 6, 4, WINDOW);
        // Vertical blade sign and a stepped tower
        m.block(
            v(x1 - 0.1, 0.25, z1 + 0.02),
            v(x1 - 0.08, h + 0.3, z1 + 0.1),
            sign,
        );
        m.cuboid(
            v(-0.1, h + 0.16, z1 - 0.12),
            v(0.1, h + 0.3, z1 - 0.02),
            wall,
            MOTOR_TEAL,
        );
        for x in [-0.3, 0.3] {
            m.block(
                v(x - 0.01, 0.26, z1),
                v(x + 0.01, h + 0.04, z1 + 0.012),
                MOTOR_TEAL,
            );
        }
    }
}

/// Alternate rail-era shops: a two-storey galleried general store (level
/// 1), then cast-iron fronts with tall columns and a pediment (levels 2-3).
fn shop_alt(m: &mut Mesh, var: u8, lvl: u8) {
    let (x0, z0, x1, z1) = (-0.4, -0.3, 0.4, 0.3);
    let e = 0.008;
    if lvl == 1 {
        let wall = CLAPBOARD[(var as usize + 2) % 4];
        let h = 0.36;
        m.cuboid(v(x0, 0.0, z0), v(x1, h, z1 - 0.1), wall, wall);
        m.hip(
            x0 - 0.02,
            z0 - 0.02,
            x1 + 0.02,
            z1 - 0.08,
            h,
            0.1,
            darken(WOOD, 0.75),
        );
        m.windows(v(x0, 0.18, z0), v(x1, h, z1 - 0.1), 1, 4, 2, WINDOW);
        let zf = z1 - 0.1;
        m.quad_out(
            v(-0.32, 0.03, zf + e),
            v(0.32, 0.03, zf + e),
            v(0.32, 0.15, zf + e),
            v(-0.32, 0.15, zf + e),
            GLASS,
            v(0.0, 0.1, 0.0),
        );
        door(m, 0.0, zf + 2.0 * e, 0.08, 0.15, DARK_WOOD);
        // Gallery: posts, a balcony floor and rail, and a roof over it.
        m.block(v(x0, 0.0, zf), v(x1, 0.02, z1 + 0.04), WOOD);
        for k in 0..5 {
            let x = x0 + 0.01 + (x1 - x0 - 0.03) * k as f32 / 4.0;
            m.block(v(x, 0.02, z1 + 0.02), v(x + 0.015, h, z1 + 0.035), TRIM);
        }
        m.block(v(x0, 0.18, zf), v(x1, 0.195, z1 + 0.04), WOOD);
        m.block(v(x0, 0.195, z1 + 0.025), v(x1, 0.25, z1 + 0.035), TRIM);
        m.block(
            v(x0 - 0.01, h, zf),
            v(x1 + 0.01, h + 0.015, z1 + 0.05),
            darken(WOOD, 0.75),
        );
        m.block(
            v(-0.22, 0.27, zf + e),
            v(0.22, 0.32, zf + 0.012),
            AWNINGS[var as usize % 4],
        );
        return;
    }
    let iron = [
        rgb(0.30, 0.34, 0.30),
        rgb(0.55, 0.52, 0.46),
        rgb(0.26, 0.28, 0.34),
        rgb(0.62, 0.58, 0.50),
    ][var as usize % 4];
    let h = if lvl == 2 { 0.5 } else { 0.7 };
    let floors = if lvl == 2 { 2 } else { 3 };
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), iron, TAR);
    // Tall glazed bays between columns, floor by floor.
    let fh = h / floors as f32;
    for f in 0..floors {
        let y = fh * f as f32;
        for c in 0..4 {
            let cx = x0 + 0.1 + 0.2 * c as f32;
            let top = y + fh * if f == 0 { 0.8 } else { 0.7 };
            m.quad_out(
                v(cx - 0.07, y + 0.03, z1 + e),
                v(cx + 0.07, y + 0.03, z1 + e),
                v(cx + 0.07, top, z1 + e),
                v(cx - 0.07, top, z1 + e),
                if f == 0 { GLASS } else { WINDOW },
                v(cx, y + 0.1, 0.0),
            );
        }
        m.block(
            v(x0, y + fh - 0.012, z1),
            v(x1, y + fh, z1 + 0.02),
            darken(iron, 0.8),
        );
    }
    for c in 0..5 {
        let x = x0 + 0.2 * c as f32;
        m.block(
            v(x - 0.012, 0.0, z1),
            v(x + 0.012, h, z1 + 0.025),
            darken(iron, 0.85),
        );
    }
    door(m, 0.0, z1 + 2.0 * e, 0.08, 0.18, RAIL_GREEN);
    // Pediment over the centre.
    let inside = v(0.0, h, z1 - 0.1);
    m.tri_out(
        v(-0.2, h, z1 + 0.02),
        v(0.2, h, z1 + 0.02),
        v(0.0, h + 0.1, z1 + 0.02),
        darken(iron, 0.9),
        inside,
    );
    m.block(
        v(x0 - 0.02, h, z1 - 0.02),
        v(x1 + 0.02, h + 0.03, z1 + 0.03),
        darken(iron, 0.8),
    );
    if lvl == 3 {
        flagpole(m, 0.0, z1 - 0.05, h + 0.3, rgb(0.8, 0.2, 0.2));
    }
    chimney(m, x0 + 0.06, z0 + 0.08, h, h + 0.12, BRICKS[2]);
}

/// Alternate motor-age stores: streamline moderne with a rounded corner and
/// speed stripes, and at level 3 a cinema-style marquee and vertical sign.
fn store_alt(m: &mut Mesh, var: u8, lvl: u8) {
    let wall = [
        rgb(0.94, 0.92, 0.86),
        rgb(0.86, 0.88, 0.84),
        rgb(0.92, 0.84, 0.76),
        rgb(0.80, 0.84, 0.88),
    ][var as usize % 4];
    let accent = [
        MOTOR_TEAL,
        TERRACOTTA,
        rgb(0.15, 0.25, 0.5),
        rgb(0.2, 0.2, 0.22),
    ][var as usize % 4];
    let (x0, z0, x1, z1) = if lvl == 1 {
        (-0.38, -0.28, 0.3, 0.26)
    } else {
        (-0.46, -0.34, 0.34, 0.26)
    };
    let h = [0.24, 0.32, 0.5][(lvl.clamp(1, 3) - 1) as usize];
    let r = 0.12;
    // Body with a quarter-round corner on the right front.
    m.cuboid(
        v(x0, 0.0, z0),
        v(x1, h, z1 - r),
        wall,
        rgb(0.45, 0.45, 0.45),
    );
    m.cuboid(
        v(x0, 0.0, z1 - r),
        v(x1 - r, h, z1),
        wall,
        rgb(0.45, 0.45, 0.45),
    );
    m.cylinder(x1 - r, z1 - r, 0.0, h, r, 12, wall, rgb(0.45, 0.45, 0.45));
    // Speed stripes wrapping the corner.
    for y in [h - 0.05, h - 0.08] {
        m.block(v(x0, y, z1), v(x1 - r, y + 0.012, z1 + 0.006), accent);
        m.cylinder(x1 - r, z1 - r, y, y + 0.012, r + 0.006, 12, accent, accent);
    }
    let e = 0.008;
    m.quad_out(
        v(x0 + 0.04, 0.03, z1 + e),
        v(x1 - r - 0.02, 0.03, z1 + e),
        v(x1 - r - 0.02, 0.18, z1 + e),
        v(x0 + 0.04, 0.18, z1 + e),
        GLASS,
        v(0.0, 0.1, 0.0),
    );
    m.block(v(x0, 0.19, z1), v(x1 - r, 0.21, z1 + 0.08), accent); // canopy
    door(m, x0 + 0.12, z1 + 2.0 * e, 0.1, 0.16, rgb(0.3, 0.3, 0.32));
    if lvl >= 2 {
        m.windows(
            v(x0, 0.22, z0),
            v(x1 - r, h, z1),
            lvl as usize - 1,
            5,
            3,
            WINDOW,
        );
    }
    if lvl >= 3 {
        // Marquee and a vertical sign rising from the corner.
        m.cuboid(
            v(x0 + 0.04, 0.2, z1),
            v(x1 - r, 0.27, z1 + 0.14),
            accent,
            rgb(0.95, 0.9, 0.6),
        );
        m.block(
            v(x0 + 0.06, 0.215, z1 + 0.14),
            v(x1 - r - 0.02, 0.255, z1 + 0.142),
            rgb(0.98, 0.95, 0.75),
        );
        m.block(
            v(x1 - 0.05, h, z1 - 0.05),
            v(x1 - 0.03, h + 0.32, z1 + 0.04),
            accent,
        );
        m.block(
            v(x1 - 0.052, h + 0.02, z1 + 0.04),
            v(x1 - 0.028, h + 0.3, z1 + 0.045),
            rgb(0.98, 0.9, 0.5),
        );
    }
}

// ---------------------------------------------------------------- civic

fn hospital(m: &mut Mesh) {
    let wall = with(rgb(0.90, 0.88, 0.82), mat::STUCCO);
    let roof = rgb(0.40, 0.42, 0.45);
    // Central block and two wings
    m.cuboid(v(-0.16, 0.0, -0.3), v(0.16, 0.5, 0.26), wall, roof);
    m.windows(v(-0.16, 0.0, -0.3), v(0.16, 0.5, 0.26), 3, 3, 4, WINDOW);
    for x0 in [-0.46, 0.16] {
        m.cuboid(v(x0, 0.0, -0.22), v(x0 + 0.3, 0.36, 0.18), wall, roof);
        m.windows(v(x0, 0.0, -0.22), v(x0 + 0.3, 0.36, 0.18), 2, 3, 3, WINDOW);
    }
    // Pedimented entrance and a red cross
    m.block(v(-0.1, 0.0, 0.26), v(0.1, 0.2, 0.32), STONE);
    m.gable(-0.12, 0.25, 0.12, 0.34, 0.2, 0.07, true, wall, wall);
    door(m, 0.0, 0.32, 0.08, 0.14, DARK_WOOD);
    let red = rgb(0.80, 0.12, 0.12);
    m.block(v(-0.06, 0.37, 0.261), v(0.06, 0.4, 0.27), red);
    m.block(v(-0.015, 0.325, 0.261), v(0.015, 0.445, 0.27), red);
    flagpole(m, 0.0, -0.05, 0.75, red);
    // Ambulance bay
    m.pad(0.20, 0.18, 0.44, 0.48, 0.006, with(rgb(0.56, 0.55, 0.52), mat::CONCRETE));
}

fn steel_works(m: &mut Mesh) {
    let shed = rgb(0.38, 0.32, 0.28);
    let rust = rgb(0.55, 0.28, 0.16);
    // Long shed with a clerestory
    m.cuboid(
        v(-0.48, 0.0, -0.1),
        v(0.2, 0.32, 0.46),
        shed,
        rgb(0.28, 0.27, 0.27),
    );
    m.cuboid(
        v(-0.4, 0.32, 0.1),
        v(0.12, 0.42, 0.26),
        shed,
        rgb(0.28, 0.27, 0.27),
    );
    m.windows(
        v(-0.4, 0.32, 0.1),
        v(0.12, 0.42, 0.26),
        1,
        6,
        0,
        rgb(0.9, 0.55, 0.2),
    ); // furnace glow
    door(m, -0.1, 0.46, 0.18, 0.2, rgb(0.2, 0.2, 0.2));
    // Blast furnace: tapering stack on a base, with hot-blast stoves
    m.cylinder(0.33, -0.25, 0.0, 0.15, 0.13, 10, rust, rust);
    m.cylinder(0.33, -0.25, 0.15, 0.62, 0.09, 10, rust, IRON);
    m.cone(0.33, -0.25, 0.62, 0.7, 0.07, 10, IRON);
    for (x, z) in [(0.12, -0.38), (0.22, -0.42), (0.42, -0.02)] {
        m.cylinder(x, z, 0.0, 0.46, 0.05, 8, rgb(0.45, 0.43, 0.42), IRON);
        m.sphere(
            v(x, 0.46, z),
            [0.05, 0.03, 0.05],
            rgb(0.45, 0.43, 0.42),
            8,
            3,
        );
    }
    // Stacks
    for (x, z, h) in [
        (-0.4, -0.38, 1.35),
        (-0.22, -0.38, 1.25),
        (-0.04, -0.38, 1.15),
    ] {
        m.cylinder(x, z, 0.0, h, 0.045, 10, rgb(0.32, 0.30, 0.30), IRON);
        m.smoke_at([x, h, z]);
    }
    // Ore pile and a skip incline
    m.cone(0.36, 0.3, 0.0, 0.12, 0.13, 8, rgb(0.42, 0.18, 0.12));
    m.quad_out(
        v(0.3, 0.02, 0.12),
        v(0.36, 0.02, 0.12),
        v(0.36, 0.55, -0.18),
        v(0.3, 0.55, -0.18),
        IRON,
        v(0.33, 0.0, 0.0),
    );
}

/// Smoke stack tops for the steel works (for smoke puffs).
pub const STEEL_STACKS: [[f32; 4]; 3] = [
    [-0.4, 1.35, -0.38, 0.0],
    [-0.22, 1.25, -0.38, 0.0],
    [-0.04, 1.15, -0.38, 0.0],
];

/// An engine shed's doorway: half its width, and its height (a steam
/// engine's chimney goes in under it).
pub const SHED_DOOR_HALF: f32 = 0.17;
pub const SHED_DOOR_HIGH: f32 = 0.38;

/// An engine shed over the end of a line (`era_world::loops::Shed`), the
/// middle of its doorway at the origin and +Z out through it, the line
/// running in along -Z. 0: brick under a slate roof, tall windows down
/// its sides and a smoke vent along the ridge (the steam age); 1: concrete
/// under a low roof of sheeting, a band of windows high up (from the
/// thirties). Its doors are drawn apart (`shed_door`): they open and shut.
fn engine_shed(m: &mut Mesh, era: u8) {
    use era_world::loops::{SHED_LEN, SHED_PAST, SHED_WIDE};
    let (x1, z0, z1) = (0.5 * SHED_WIDE, -(SHED_LEN + SHED_PAST), 0.0);
    let x0 = -x1;
    let t = 0.035;
    let h = 0.44;
    let (dw, dh) = (SHED_DOOR_HALF, SHED_DOOR_HIGH);
    let (wall, roof, pitch) = if era == 0 { (BRICKS[1], SLATE, 0.2) } else { (with([0.80, 0.79, 0.75, 1.0], mat::CONCRETE), with([0.46, 0.48, 0.50, 1.0], mat::METAL), 0.08) };
    let soot = with(rgb(0.09, 0.09, 0.09), mat::PAINT);
    // The walls: down each side, across the back, and round the doorway.
    m.cuboid(v(x0, 0.0, z0), v(x0 + t, h, z1), wall, wall);
    m.cuboid(v(x1 - t, 0.0, z0), v(x1, h, z1), wall, wall);
    m.cuboid(v(x0 + t, 0.0, z0), v(x1 - t, h, z0 + t), wall, wall);
    m.cuboid(v(x0 + t, 0.0, z1 - t), v(-dw, h, z1), wall, wall);
    m.cuboid(v(dw, 0.0, z1 - t), v(x1 - t, h, z1), wall, wall);
    m.cuboid(v(-dw, dh, z1 - t), v(dw, h, z1), wall, wall);
    // Sooted black inside.
    let inside = v(0.0, 0.2, 0.5 * (z0 + z1));
    for (a, b) in [(x0 + t + 0.002, x0 + t + 0.002), (x1 - t - 0.002, x1 - t - 0.002)] {
        m.quad_out(v(a, 0.0, z0 + t), v(b, 0.0, z1 - t), v(b, h, z1 - t), v(a, h, z0 + t), soot, inside);
    }
    m.quad_out(v(x0 + t, 0.0, z0 + t + 0.002), v(x1 - t, 0.0, z0 + t + 0.002), v(x1 - t, h, z0 + t + 0.002), v(x0 + t, h, z0 + t + 0.002), soot, inside);
    m.quad_out(v(-dw, dh - 0.002, z1 - t), v(dw, dh - 0.002, z1 - t), v(dw, dh - 0.002, z1), v(-dw, dh - 0.002, z1), soot, v(0.0, dh + 0.1, z1 - 0.5 * t));
    m.gable(x0 - 0.03, z0 - 0.02, x1 + 0.03, z1 + 0.02, h, pitch, true, roof, wall);
    let bays = 7;
    let bay = (z1 - z0) / bays as f32;
    if era == 0 {
        // Pilasters between tall windows, a stone sill under each.
        let pier = darken(wall, 0.85);
        for i in 0..=bays {
            let z = z0 + i as f32 * bay;
            for x in [x0 - 0.012, x1] {
                m.block(v(x, 0.0, (z - 0.025).max(z0)), v(x + 0.012, h, (z + 0.025).min(z1)), pier);
            }
        }
        for i in 0..bays {
            let zc = z0 + (i as f32 + 0.5) * bay;
            for (x, o) in [(x0, -0.004), (x1, 0.004)] {
                let (a, b) = if o < 0.0 { (x + o, x) } else { (x, x + o) };
                m.block(v(a, 0.1, zc - 0.11), v(b, 0.33, zc + 0.11), WINDOW);
                m.block(v(a - o.abs(), 0.09, zc - 0.125), v(b + o.abs(), 0.1, zc + 0.125), STONE);
            }
        }
        // A stone arch-band over the doorway; a smoke vent along the ridge.
        m.block(v(-dw - 0.04, dh, z1), v(dw + 0.04, dh + 0.04, z1 + 0.01), STONE);
        let ridge = h + pitch;
        m.cuboid(v(-0.05, ridge - 0.04, z0 + 0.25), v(0.05, ridge + 0.055, z1 - 0.25), soot, soot);
        m.gable(-0.075, z0 + 0.23, 0.075, z1 - 0.23, ridge + 0.055, 0.035, true, darken(roof, 0.6), soot);
    } else {
        // A band of windows high up each side; vents on the roof.
        for i in 0..bays {
            let zc = z0 + (i as f32 + 0.5) * bay;
            for (a, b) in [(x0 - 0.004, x0), (x1, x1 + 0.004)] {
                m.block(v(a, 0.27, zc - 0.17), v(b, 0.39, zc + 0.17), GLASS);
            }
        }
        m.block(v(-dw - 0.03, dh, z1), v(dw + 0.03, dh + 0.025, z1 + 0.008), darken(wall, 0.8));
        for i in 0..3 {
            let zc = z0 + (i as f32 + 0.5) * (z1 - z0) / 3.0;
            m.cuboid(v(-0.04, h + pitch - 0.01, zc - 0.04), v(0.04, h + pitch + 0.05, zc + 0.04), IRON, IRON);
        }
    }
}

/// One of an engine shed's doors, its hinge at the origin and the door
/// along +X across half the doorway: 0 planked, painted red-brown, braced;
/// 1 green-painted steel with panes along the top.
fn shed_door(m: &mut Mesh, era: u8) {
    let (w, h, t) = (SHED_DOOR_HALF - 0.004, SHED_DOOR_HIGH - 0.006, 0.008);
    if era == 0 {
        let paint = with(rgb(0.42, 0.16, 0.12), mat::PLANKS);
        m.block(v(0.0, 0.0, -t), v(w, h, t), paint);
        let brace = darken(paint, 0.75);
        for s in [-1.0f32, 1.0] {
            let z = s * (t + 0.002);
            for y in [0.03, 0.5 * h, h - 0.03] {
                m.block(v(0.01, y - 0.008, z - 0.002), v(w - 0.01, y + 0.008, z + 0.002), brace);
            }
            m.beam(v(0.015, 0.04, z), v(w - 0.015, 0.5 * h - 0.01, z), 0.006, brace);
            m.beam(v(0.015, 0.5 * h + 0.01, z), v(w - 0.015, h - 0.04, z), 0.006, brace);
        }
    } else {
        let paint = with(rgb(0.22, 0.36, 0.28), mat::METAL);
        m.block(v(0.0, 0.0, -t), v(w, h, t), paint);
        for s in [-1.0f32, 1.0] {
            let z = s * (t + 0.001);
            m.block(v(0.02, h - 0.1, z - 0.001), v(w - 0.02, h - 0.03, z + 0.001), GLASS);
        }
    }
}

/// Freight yard era/state: 0 steam (1885–1949), 1 diesel (1950–69),
/// 2 intermodal (1970+ active), 3 quiet/post-industrial (2000+ low industry).
pub fn rail_yard_era(year: i32, active: bool) -> u8 {
    if year >= 2000 && !active {
        3
    } else if year >= 1970 {
        2
    } else if year >= 1950 {
        1
    } else {
        0
    }
}

/// Draw a straight or diagonal track segment (ties + rails matching main-line
/// `ways.rs` gauge ±0.075) from `a` to `b` in true-scale yard coordinates.
fn yard_track(m: &mut Mesh, a: [f32; 2], b: [f32; 2], rail_col: Rgba, ties: bool) {
    let dx = b[0] - a[0];
    let dz = b[1] - a[1];
    let len = dx.hypot(dz);
    if len < 1e-4 {
        return;
    }
    let dir = [dx / len, dz / len];
    let right = [-dir[1], dir[0]];
    if ties {
        let steps = (len / 0.11).floor().max(1.0) as usize;
        for k in 0..=steps {
            let t = k as f32 / steps.max(1) as f32;
            let cx = a[0] + dx * t;
            let cz = a[1] + dz * t;
            let p0 = [(cx - right[0] * 0.13).clamp(-1.48, 1.48), (cz - right[1] * 0.13).clamp(-0.48, 0.48)];
            let p1 = [(cx + right[0] * 0.13).clamp(-1.48, 1.48), (cz + right[1] * 0.13).clamp(-0.48, 0.48)];
            let d0 = [dir[0] * 0.018, dir[1] * 0.018];
            let q0 = v((p0[0] - d0[0]).clamp(-1.49, 1.49), 0.022, (p0[1] - d0[1]).clamp(-0.49, 0.49));
            let q1 = v((p1[0] - d0[0]).clamp(-1.49, 1.49), 0.022, (p1[1] - d0[1]).clamp(-0.49, 0.49));
            let q2 = v((p1[0] + d0[0]).clamp(-1.49, 1.49), 0.022, (p1[1] + d0[1]).clamp(-0.49, 0.49));
            let q3 = v((p0[0] + d0[0]).clamp(-1.49, 1.49), 0.022, (p0[1] + d0[1]).clamp(-0.49, 0.49));
            m.quad_out(q0, q1, q2, q3, TIE_WOOD, v(cx, 0.0, cz));
        }
    }
    for o in [-0.075f32, 0.075] {
        let r0 = v((a[0] + right[0] * o).clamp(-1.49, 1.49), 0.032, (a[1] + right[1] * o).clamp(-0.49, 0.49));
        let r1 = v((b[0] + right[0] * o).clamp(-1.49, 1.49), 0.032, (b[1] + right[1] * o).clamp(-0.49, 0.49));
        m.beam(r0, r1, 0.010, rail_col);
    }
}

/// Wheel-stop bumper block at the end of a siding.
fn track_bumper(m: &mut Mesh, x: f32, z: f32) {
    let steel = with(rgb(0.45, 0.44, 0.42), mat::METAL);
    let red = with(rgb(0.76, 0.18, 0.14), mat::PAINT);
    for dz in [-0.075f32, 0.075] {
        m.beam(v(x - 0.04, 0.024, z + dz), v(x, 0.085, z + dz), 0.008, steel);
        m.beam(v(x + 0.03, 0.024, z + dz), v(x, 0.085, z + dz), 0.008, steel);
    }
    m.block(v(x - 0.016, 0.056, z - 0.10), v(x + 0.016, 0.095, z + 0.10), red);
}

/// True-scale freight yard (3.0 by 1.0 units, fitted via `civic::fit` so nothing stretches):
/// connected turnout ladder off the main-line side (+Z) into three full-gauge parallel
/// sidings with bumpers, plus era-specific yard buildings (steam, diesel, intermodal, quiet).
/// Rolling stock and the shunting switcher are placed as live `Model::Boxcar`/`Locomotive`
/// instances in `freetown.rs`.
fn rail_yard(m: &mut Mesh, era: u8) {
    let from = m.positions.len();
    let (w, d) = (3.0f32, 1.0f32);
    let ballast = if era == 3 {
        with(rgb(0.44, 0.43, 0.37), mat::BALLAST)
    } else {
        with(rgb(0.46, 0.42, 0.38), mat::BALLAST)
    };
    let steel = if era == 3 {
        with(rgb(0.46, 0.28, 0.18), mat::METAL) // rusted rails in quiet post-industrial yard
    } else {
        with(rgb(0.60, 0.62, 0.66), mat::METAL)
    };
    // Ground-hugging ballast bed across the whole 3×1 yard footprint.
    m.pad(-1.5, -0.5, 1.5, 0.5, 0.016, ballast);

    // Three full-gauge parallel sidings (z = +0.26 lead/shunt, +0.02 middle, -0.22 yard)
    // joined to the main-line side (+Z = +0.50) by angled turnout ladders at both ends.
    let z_lead = 0.26f32;
    let z_mid = 0.02f32;
    let z_south = -0.22f32;
    // Main-line turnout connections entering toward +Z edge (strictly inside 3×1 bounds)
    yard_track(m, [-1.36, 0.40], [-0.96, z_lead], steel, true);
    yard_track(m, [1.36, 0.40], [0.96, z_lead], steel, true);
    // Lead/shunt track running the length of the yard
    yard_track(m, [-1.30, z_lead], [1.30, z_lead], steel, true);
    // Ladder turnouts fanning down from the lead track into middle and south sidings
    yard_track(m, [-0.96, z_lead], [-0.66, z_mid], steel, true);
    yard_track(m, [-0.66, z_mid], [-0.36, z_south], steel, true);
    yard_track(m, [0.96, z_lead], [0.70, z_mid], steel, true);
    // Parallel storage sidings
    yard_track(m, [-0.66, z_mid], [0.92, z_mid], steel, true);
    yard_track(m, [-0.36, z_south], [0.82, z_south], steel, true);
    // Wheel-stop bumpers at dead ends
    track_bumper(m, -1.32, z_lead);
    track_bumper(m, 1.32, z_lead);
    track_bumper(m, 0.94, z_mid);
    track_bumper(m, 0.84, z_south);

    match era {
        0 => {
            // Steam era (1885–1949): brick switch tower, timber coal stage, elevated wooden
            // water tank with spout, and small brick engine house / yard office.
            let brick = with(rgb(0.62, 0.34, 0.24), mat::BRICK);
            let wood = with(rgb(0.48, 0.35, 0.22), mat::PLANKS);
            let coal = rgb(0.11, 0.11, 0.12);

            // Two-storey interlocking switch tower overlooking the east turnout ladder
            m.cuboid(v(1.06, 0.016, -0.45), v(1.38, 0.34, -0.18), brick, brick);
            m.cuboid(v(1.04, 0.19, -0.46), v(1.40, 0.34, -0.17), wood, wood);
            m.windows(v(1.04, 0.19, -0.46), v(1.40, 0.34, -0.17), 1, 3, 2, WINDOW);
            m.hip(1.01, -0.49, 1.43, -0.14, 0.34, 0.11, SLATE);

            // Timber coal stage & coal heap on the west side
            m.cuboid(v(-1.42, 0.016, -0.45), v(-0.98, 0.24, -0.18), DARK_WOOD, DARK_WOOD);
            m.gable(-1.44, -0.47, -0.96, -0.16, 0.24, 0.09, false, SLATE, DARK_WOOD);
            m.block(v(-1.12, 0.14, -0.18), v(-1.02, 0.19, -0.08), IRON); // angled chute
            m.lump(v(-0.84, 0.08, -0.34), [0.13, 0.065, 0.10], 19, coal);

            // Elevated wooden water tank on timber trestle legs with spout
            let (wx, wz) = (-0.64f32, -0.36f32);
            for dx in [-0.06f32, 0.06] {
                for dz in [-0.06f32, 0.06] {
                    m.block(v(wx + dx - 0.014, 0.016, wz + dz - 0.014), v(wx + dx + 0.014, 0.22, wz + dz + 0.014), DARK_WOOD);
                }
            }
            m.cylinder(wx, wz, 0.22, 0.40, 0.11, 14, wood, wood);
            for hy in [0.26f32, 0.31, 0.36] {
                m.cylinder(wx, wz, hy, hy + 0.008, 0.114, 14, IRON, IRON);
            }
            m.cone(wx, wz, 0.40, 0.48, 0.125, 14, SLATE);
            m.beam(v(wx, 0.28, wz + 0.10), v(wx, 0.20, wz + 0.22), 0.012, IRON); // water spout

            // Yard office / light shed on the south-east street frontage
            m.cuboid(v(0.18, 0.016, -0.46), v(0.76, 0.18, -0.34), brick, brick);
            m.windows(v(0.18, 0.016, -0.46), v(0.76, 0.18, -0.34), 1, 4, 1, WINDOW);
            m.gable(0.16, -0.48, 0.78, -0.32, 0.18, 0.07, false, SLATE, brick);
            m.block(v(0.24, 0.22, -0.42), v(0.29, 0.30, -0.37), brick); // chimney
        }
        1 => {
            // Diesel era (1950–1969): modernised concrete dispatch tower, silver diesel fuel
            // storage tank, covered fuelling rack canopy, and tall steel sanding tower.
            let conc = with(rgb(0.74, 0.73, 0.69), mat::CONCRETE);
            let tank_metal = with(rgb(0.78, 0.80, 0.82), mat::METAL);
            let steel_blue = with(rgb(0.24, 0.36, 0.48), mat::METAL);
            let yellow = with(rgb(0.90, 0.72, 0.16), mat::PAINT);

            // Concrete yard dispatch office & tower (east)
            m.cuboid(v(1.04, 0.016, -0.46), v(1.42, 0.20, -0.18), conc, TAR);
            m.windows(v(1.04, 0.02, -0.46), v(1.42, 0.20, -0.18), 1, 3, 2, WINDOW);
            m.cuboid(v(1.14, 0.20, -0.40), v(1.36, 0.38, -0.22), steel_blue, TAR);
            m.windows(v(1.14, 0.24, -0.40), v(1.36, 0.36, -0.22), 1, 2, 2, WINDOW);
            m.block(v(1.11, 0.38, -0.43), v(1.39, 0.40, -0.19), steel_blue);

            // Horizontal silver diesel fuel tank on concrete cradles (west)
            m.cylinder_x(-1.40, -0.96, 0.14, -0.36, 0.095, 14, tank_metal, tank_metal);
            for cx in [-1.32f32, -1.04] {
                m.block(v(cx - 0.022, 0.016, -0.43), v(cx + 0.022, 0.08, -0.29), conc);
            }
            // Covered diesel fuelling rack beside the track
            m.block(v(-0.88, 0.016, -0.44), v(-0.46, 0.032, -0.32), conc);
            for px in [-0.84f32, -0.50] {
                m.block(v(px - 0.012, 0.032, -0.39), v(px + 0.012, 0.24, -0.37), yellow);
            }
            m.block(v(-0.90, 0.24, -0.46), v(-0.44, 0.26, -0.30), steel_blue);

            // Tall steel sanding tower with elevated sand drum & delivery pipes
            let (sx, sz) = (-0.24f32, -0.38f32);
            for dx in [-0.045f32, 0.045] {
                m.block(v(sx + dx - 0.010, 0.016, sz - 0.04), v(sx + dx + 0.010, 0.34, sz + 0.04), IRON);
            }
            m.cylinder(sx, sz, 0.30, 0.46, 0.075, 12, tank_metal, tank_metal);
            m.cone(sx, sz, 0.46, 0.52, 0.082, 12, tank_metal);
            m.beam(v(sx, 0.32, sz + 0.07), v(sx, 0.18, sz + 0.20), 0.009, yellow);
        }
        2 => {
            // Intermodal era (1970+ active): concrete container apron, towering straddle
            // gantry crane spanning tracks, stacked shipping containers & floodlight masts.
            let conc = with(rgb(0.72, 0.72, 0.70), mat::CONCRETE);
            let crane_y = with(rgb(0.92, 0.72, 0.14), mat::METAL);
            let crane_b = with(rgb(0.16, 0.34, 0.56), mat::METAL);
            let containers = [
                with(rgb(0.72, 0.18, 0.14), mat::METAL),
                with(rgb(0.18, 0.36, 0.62), mat::METAL),
                with(rgb(0.84, 0.44, 0.14), mat::METAL),
                with(rgb(0.18, 0.48, 0.30), mat::METAL),
            ];
            // Concrete staging apron along the street side
            m.pad(-1.46, -0.48, 1.46, -0.30, 0.022, conc);

            // Straddle intermodal gantry crane spanning the south & middle sidings
            let gx = -0.18f32;
            for sx in [-0.14f32, 0.14] {
                for sz in [-0.42f32, 0.14] {
                    m.block(v(gx + sx - 0.022, 0.022, sz - 0.022), v(gx + sx + 0.022, 0.48, sz + 0.022), crane_y);
                }
                // Horizontal cross-girder bridge across the tracks
                m.block(v(gx + sx - 0.024, 0.45, -0.45), v(gx + sx + 0.024, 0.51, 0.17), crane_y);
            }
            // Longitudinal top tie-beams & operator cab trolley
            m.block(v(gx - 0.16, 0.48, -0.45), v(gx + 0.16, 0.52, -0.40), crane_b);
            m.block(v(gx - 0.16, 0.48, 0.12), v(gx + 0.16, 0.52, 0.17), crane_b);
            m.cuboid(v(gx - 0.09, 0.36, -0.22), v(gx + 0.09, 0.46, -0.08), crane_b, crane_b);
            m.block(v(gx - 0.08, 0.38, -0.078), v(gx + 0.08, 0.44, -0.072), CAR_GLASS);
            // Spreader cables & suspended orange container mid-lift
            for sx in [-0.12f32, 0.12] {
                for sz in [-0.04f32, 0.04] {
                    m.beam(v(gx + sx * 0.7, 0.45, -0.15 + sz), v(gx + sx, 0.28, -0.15 + sz), 0.005, IRON);
                }
            }
            m.cuboid(v(gx - 0.14, 0.18, -0.20), v(gx + 0.14, 0.28, -0.10), containers[2], containers[2]);

            // Stacked containers on the west staging apron
            for &(cx, cz, y0, ci) in &[
                (-1.22f32, -0.40f32, 0.022f32, 0usize),
                (-1.22, -0.40, 0.118, 1),
                (-0.84, -0.40, 0.022, 3),
                (-0.84, -0.40, 0.118, 0),
                (0.46, -0.40, 0.022, 1),
                (0.84, -0.40, 0.022, 2),
            ] {
                m.cuboid(v(cx - 0.16, y0, cz - 0.052), v(cx + 0.16, y0 + 0.094, cz + 0.052), containers[ci], containers[ci]);
            }

            // Modern dispatch office (east) & twin floodlight masts
            m.cuboid(v(1.06, 0.022, -0.46), v(1.42, 0.22, -0.32), conc, TAR);
            m.windows(v(1.06, 0.04, -0.46), v(1.42, 0.20, -0.32), 1, 3, 1, WINDOW);
            m.block(v(1.05, 0.22, -0.47), v(1.43, 0.245, -0.31), crane_b);
            for fx in [-1.42f32, 1.42] {
                m.cylinder(fx, -0.44, 0.022, 0.56, 0.012, 6, IRON, IRON);
                m.block(v(fx - 0.05, 0.54, -0.45), v(fx + 0.05, 0.58, -0.42), LAMP_GLOW);
            }
        }
        _ => {
            // Quiet / Post-industrial era (2000+ low industry): weathered boarded yard office
            // and overgrown grass/weed tufts poking through the ballast and unused sidings.
            let old_brick = with(rgb(0.46, 0.36, 0.32), mat::BRICK);
            let board = with(rgb(0.42, 0.35, 0.26), mat::PLANKS);
            let weed = with(rgb(0.32, 0.48, 0.22), mat::FOLIAGE);
            m.cuboid(v(1.06, 0.016, -0.46), v(1.40, 0.20, -0.22), old_brick, TAR);
            m.hip(1.04, -0.48, 1.42, -0.20, 0.20, 0.08, SLATE);
            // Boarded-up windows on the quiet office
            for bx in [1.14f32, 1.28] {
                m.block(v(bx - 0.035, 0.06, -0.464), v(bx + 0.035, 0.14, -0.456), board);
                m.block(v(bx - 0.035, 0.06, -0.224), v(bx + 0.035, 0.14, -0.216), board);
            }
            // Overgrown weed clumps along the quiet sidings & ballast edges
            for (k, &(wx, wz)) in [
                (-1.26f32, -0.36f32),
                (-0.92, -0.26),
                (-0.56, -0.38),
                (-0.18, -0.18),
                (0.14, -0.36),
                (0.48, -0.20),
                (0.76, -0.38),
                (-0.42, 0.04),
                (0.32, 0.02),
                (-0.88, 0.24),
            ]
            .iter()
            .enumerate()
            {
                m.lump(v(wx, 0.048, wz), [0.085, 0.036, 0.065], 31 + k as u32 * 7, weed);
            }
        }
    }

    civic::fit(m, from, w, d);
}

const TIE_WOOD: Rgba = with([0.30, 0.22, 0.16, 1.0], mat::PLANKS);

fn asylum(m: &mut Mesh) {
    let stone = with(rgb(0.58, 0.55, 0.50), mat::STONE);
    let roof = SLATE;
    // Kirkbride plan: central tower block with stepped wings, behind a wall
    m.cuboid(v(-0.12, 0.0, -0.3), v(0.12, 0.46, 0.1), stone, roof);
    m.hip(-0.13, -0.31, 0.13, 0.11, 0.46, 0.12, roof);
    m.cuboid(v(-0.05, 0.46, -0.15), v(0.05, 0.66, -0.05), stone, roof);
    m.cone(0.0, -0.1, 0.66, 0.78, 0.07, 4, roof);
    m.windows(v(-0.12, 0.0, -0.3), v(0.12, 0.46, 0.1), 3, 2, 3, WINDOW);
    for (x0, x1, z0, z1) in [
        (-0.44, -0.12, -0.24, 0.04),
        (0.12, 0.44, -0.24, 0.04),
        (-0.48, -0.36, -0.42, -0.24),
        (0.36, 0.48, -0.42, -0.24),
    ] {
        m.cuboid(v(x0, 0.0, z0), v(x1, 0.32, z1), stone, roof);
        m.gable(
            x0 - 0.01,
            z0 - 0.01,
            x1 + 0.01,
            z1 + 0.01,
            0.32,
            0.08,
            false,
            roof,
            stone,
        );
        m.windows(v(x0, 0.0, z0), v(x1, 0.32, z1), 2, 3, 1, WINDOW);
    }
    door(m, 0.0, 0.1, 0.07, 0.12, DARK_WOOD);
    // Perimeter wall with a gate
    let wall = darken(stone, 0.85);
    m.block(v(-0.49, 0.0, 0.38), v(-0.07, 0.1, 0.42), wall);
    m.block(v(0.07, 0.0, 0.38), v(0.49, 0.1, 0.42), wall);
    m.block(v(-0.49, 0.0, -0.49), v(-0.46, 0.1, 0.42), wall);
    m.block(v(0.46, 0.0, -0.49), v(0.49, 0.1, 0.42), wall);
    m.pad(-0.5, -0.5, 0.5, 0.38, 0.008, with(rgb(0.40, 0.55, 0.32), mat::GRASS));
}

/// The railway depot across three expansion tiers:
/// 0: wayside brick station house with clock tower & timber platform canopy.
/// 1: expanded station with an attached freight goods shed, loading dock & full canopy.
/// 2: modern regional commuter & freight hub with glazed concourse & cantilevered steel awning.
fn depot(m: &mut Mesh, tier: u8) {
    let mut d = Mesh::new();
    match tier {
        0 => depot_facing_platform(&mut d),
        1 => depot_expanded(&mut d),
        _ => depot_modern(&mut d),
    }
    m.append(&d, std::f32::consts::PI, [0.0, 0.0, 0.0]);
    if tier >= 2 {
        // Wide glazed modern street entrance with canopy & accessible concrete ramp
        let steel = with(rgb(0.24, 0.28, 0.34), mat::METAL);
        let conc = with(rgb(0.68, 0.67, 0.64), mat::CONCRETE);
        door(m, 0.0, 0.30, 0.14, 0.16, steel);
        m.block(v(-0.18, 0.18, 0.30), v(0.18, 0.20, 0.40), steel);
        m.block(v(-0.16, 0.0, 0.30), v(0.16, 0.025, 0.38), conc);
        // Side accessible concrete ramp with steel handrail
        let inside_r = v(0.26, 0.0, 0.34);
        m.quad_out(v(0.16, 0.025, 0.30), v(0.36, 0.002, 0.30), v(0.36, 0.002, 0.38), v(0.16, 0.025, 0.38), conc, inside_r);
        m.tri_out(v(0.16, 0.0, 0.38), v(0.36, 0.0, 0.38), v(0.16, 0.025, 0.38), conc, v(0.26, 0.01, 0.30));
        m.tri_out(v(0.16, 0.0, 0.30), v(0.16, 0.025, 0.30), v(0.36, 0.0, 0.30), conc, v(0.26, 0.01, 0.38));
        m.beam(v(0.16, 0.075, 0.38), v(0.36, 0.050, 0.38), 0.006, steel);
    } else {
        door(m, 0.0, 0.3, 0.08, 0.15, DARK_WOOD);
        m.block(v(-0.1, 0.0, 0.3), v(0.1, 0.025, 0.37), STONE); // steps
    }
}

/// Trackside semaphore train-order signal mast at `(x, z)` facing +z.
fn depot_semaphore(m: &mut Mesh, x: f32, z: f32, dual: bool) {
    let red = with(rgb(0.80, 0.16, 0.12), mat::PAINT);
    let yellow = with(rgb(0.92, 0.76, 0.18), mat::PAINT);
    m.cylinder(x, z, 0.04, 0.40, 0.010, 6, IRON, IRON);
    m.block(v(x - 0.008, 0.34, z - 0.006), v(x + 0.075, 0.365, z + 0.006), red);
    m.block(v(x - 0.012, 0.345, z + 0.006), v(x + 0.012, 0.368, z + 0.018), LAMP_GLOW);
    if dual {
        m.block(v(x - 0.075, 0.29, z - 0.006), v(x + 0.008, 0.315, z + 0.006), yellow);
    }
}

/// Tier 0 wayside passenger depot facing its platform (+z).
fn depot_facing_platform(m: &mut Mesh) {
    let wall = with(rgb(0.72, 0.55, 0.38), mat::BRICK);
    let roof = rgb(0.25, 0.38, 0.30);
    m.cuboid(v(-0.34, 0.0, -0.30), v(0.34, 0.22, 0.02), wall, wall);
    m.windows(v(-0.34, 0.0, -0.30), v(0.34, 0.22, 0.02), 1, 5, 2, WINDOW);
    door(m, 0.0, 0.02, 0.08, 0.15, DARK_WOOD);
    // Ticket agent's projecting bay window overlooking the track
    m.cuboid(v(-0.24, 0.05, 0.02), v(-0.12, 0.16, 0.065), wall, roof);
    m.block(v(-0.22, 0.08, 0.062), v(-0.14, 0.14, 0.068), WINDOW);
    m.hip(-0.42, -0.38, 0.42, 0.20, 0.22, 0.12, roof); // deep eaves over the platform
    m.block(v(-0.46, 0.0, 0.02), v(0.46, 0.04, 0.48), STONE); // boarding platform
    for x in [-0.38, -0.12, 0.12, 0.38] {
        m.block(v(x - 0.01, 0.04, 0.36), v(x + 0.01, 0.20, 0.38), DARK_WOOD);
    }
    m.block(v(-0.44, 0.20, 0.18), v(0.44, 0.215, 0.42), roof); // platform canopy
    // Wooden platform waiting bench & baggage cart with luggage trunks
    m.block(v(0.14, 0.04, 0.18), v(0.34, 0.075, 0.23), DARK_WOOD);
    m.block(v(-0.34, 0.055, 0.14), v(-0.22, 0.070, 0.22), DARK_WOOD);
    m.cuboid(v(-0.32, 0.070, 0.15), v(-0.26, 0.115, 0.21), with(rgb(0.46, 0.24, 0.14), mat::PLANKS), DARK_WOOD);
    // Train-order semaphore mast at platform corner
    depot_semaphore(m, -0.42, 0.42, false);
    // Clock tower
    m.cuboid(v(-0.05, 0.30, -0.12), v(0.05, 0.45, -0.02), wall, wall);
    m.block(v(-0.03, 0.38, -0.018), v(0.03, 0.43, -0.012), TRIM);
    m.hip(-0.07, -0.14, 0.07, 0.0, 0.45, 0.08, roof);
}

/// Tier 1 expanded passenger junction station: stately two-storey brick waiting
/// hall with clock cupola, ticket wing, benches, dual semaphore, and full-width canopy.
fn depot_expanded(m: &mut Mesh) {
    let brick = with(rgb(0.66, 0.36, 0.24), mat::BRICK);
    let trim = with(rgb(0.86, 0.83, 0.76), mat::STONE);
    let roof = with(rgb(0.22, 0.34, 0.28), mat::SLATE);
    // Main two-storey brick headhouse centered along the platform
    m.cuboid(v(-0.32, 0.0, -0.30), v(0.32, 0.30, 0.04), brick, brick);
    m.windows(v(-0.32, 0.0, -0.30), v(0.32, 0.30, 0.04), 2, 5, 2, WINDOW);
    door(m, 0.0, 0.04, 0.10, 0.16, DARK_WOOD);
    m.block(v(-0.33, 0.285, -0.31), v(0.33, 0.305, 0.05), trim);
    m.hip(-0.36, -0.35, 0.36, 0.12, 0.30, 0.12, roof);
    // Side single-storey waiting pavilions
    for (x0, x1) in [(-0.46f32, -0.32), (0.32, 0.46)] {
        m.cuboid(v(x0, 0.0, -0.26), v(x1, 0.19, 0.02), brick, brick);
        m.windows(v(x0, 0.0, -0.26), v(x1, 0.19, 0.02), 1, 1, 2, WINDOW);
        m.hip(x0 - 0.02, -0.28, x1 + 0.02, 0.05, 0.19, 0.07, roof);
    }
    // Tall clock cupola over headhouse
    m.cuboid(v(-0.08, 0.38, -0.18), v(0.08, 0.56, -0.04), brick, brick);
    m.block(v(-0.05, 0.46, -0.036), v(0.05, 0.53, -0.030), TRIM);
    m.hip(-0.10, -0.20, 0.10, -0.02, 0.56, 0.10, roof);
    // Dual semaphore signal mast at the platform end
    depot_semaphore(m, -0.42, 0.43, true);
    // Extended full-width stone platform, benches & iron-post canopy
    m.block(v(-0.49, 0.0, 0.04), v(0.49, 0.045, 0.49), STONE);
    for bx in [-0.28f32, 0.22] {
        m.block(v(bx - 0.10, 0.045, 0.18), v(bx + 0.10, 0.082, 0.23), DARK_WOOD);
    }
    for x in [-0.44f32, -0.22, 0.0, 0.22, 0.44] {
        m.block(v(x - 0.01, 0.045, 0.38), v(x + 0.01, 0.23, 0.40), IRON);
    }
    m.block(v(-0.48, 0.23, 0.12), v(0.48, 0.248, 0.45), roof);
}

/// Tier 2 modern passenger commuter station: concrete & steel glazed waiting
/// concourse, lit fascia sign, skylight platform canopy, yellow safety strip & benches.
fn depot_modern(m: &mut Mesh) {
    let conc = with(rgb(0.76, 0.75, 0.72), mat::CONCRETE);
    let steel = with(rgb(0.24, 0.28, 0.34), mat::METAL);
    let accent = with(rgb(0.16, 0.38, 0.56), mat::PAINT);
    let sign = with(rgb(0.96, 0.88, 0.62), mat::BACKLIT);
    // Full-width modern glazed waiting concourse + dispatch/signal box
    m.cuboid(v(-0.44, 0.0, -0.30), v(0.44, 0.32, 0.08), conc, steel);
    m.windows(v(-0.44, 0.04, -0.30), v(0.44, 0.30, 0.08), 2, 7, 2, WINDOW);
    m.block(v(-0.46, 0.32, -0.32), v(0.46, 0.36, 0.12), steel);
    m.block(v(-0.26, 0.28, 0.082), v(0.26, 0.32, 0.095), sign);
    m.block(v(-0.46, 0.32, -0.326), v(0.46, 0.35, -0.316), accent);
    // Signal & dispatch box on roof
    m.cuboid(v(-0.34, 0.36, -0.20), v(-0.12, 0.49, -0.04), steel, steel);
    m.windows(v(-0.34, 0.38, -0.20), v(-0.12, 0.47, -0.04), 1, 2, 1, WINDOW);
    // Full-width concrete platform, yellow safety edge, benches & glass windbreaks
    m.block(v(-0.495, 0.0, 0.08), v(0.495, 0.05, 0.495), conc);
    m.block(v(-0.495, 0.05, 0.455), v(0.495, 0.054, 0.490), with(rgb(0.92, 0.76, 0.18), mat::ROADMARK));
    for bx in [-0.24f32, 0.24] {
        m.block(v(bx - 0.11, 0.05, 0.22), v(bx + 0.11, 0.085, 0.26), DARK_WOOD);
        m.block(v(bx - 0.11, 0.085, 0.21), v(bx + 0.11, 0.18, 0.22), CAR_GLASS);
    }
    for x in [-0.42f32, -0.14, 0.14, 0.42] {
        m.block(v(x - 0.012, 0.05, 0.32), v(x + 0.012, 0.26, 0.345), steel);
    }
    m.block(v(-0.49, 0.26, 0.14), v(0.49, 0.28, 0.47), steel);
    m.block(v(-0.44, 0.28, 0.22), v(0.44, 0.288, 0.39), CAR_GLASS);
}

/// Small (1×1) dedicated Freight Depot across 3 eras, rotated so its loading
/// dock faces the track (`-z`) and truck bay faces the street (`+z`).
fn freight_depot_small(m: &mut Mesh, tier: u8) {
    let mut d = Mesh::new();
    let gravel = with(rgb(0.48, 0.45, 0.40), mat::BALLAST);
    let conc = with(rgb(0.68, 0.67, 0.64), mat::CONCRETE);
    let steel = with(rgb(0.24, 0.28, 0.34), mat::METAL);
    let crate_c = with(rgb(0.66, 0.52, 0.30), mat::PLANKS);
    let yard_col = if tier >= 2 { conc } else { gravel };
    // Gravel / concrete yard base across the whole 1×1 footprint
    d.block(v(-0.49, 0.0, -0.49), v(0.49, 0.012, 0.49), yard_col);
    // Raised loading dock along the track side (+z before PI rotation)
    let dock_c = if tier == 0 { with(rgb(0.50, 0.38, 0.25), mat::PLANKS) } else { conc };
    d.block(v(-0.48, 0.0, 0.12), v(0.48, 0.075, 0.48), dock_c);
    // Goods shed body + era roof + sliding/roll-up cargo doors
    match tier {
        0 => {
            // Timber goods shed with weathered planks, gable slate roof, crates & hand jib crane
            let wood = with(rgb(0.52, 0.38, 0.24), mat::PLANKS);
            let roof = with(rgb(0.26, 0.28, 0.30), mat::SLATE);
            d.cuboid(v(-0.42, 0.06, -0.26), v(0.24, 0.28, 0.14), wood, wood);
            d.gable(-0.45, -0.30, 0.27, 0.20, 0.28, 0.12, false, roof, wood);
            // Wide sliding wooden freight doors (track & street sides)
            for bx in [-0.26f32, 0.04] {
                d.block(v(bx - 0.08, 0.075, 0.138), v(bx + 0.08, 0.22, 0.152), DARK_WOOD);
                d.block(v(bx - 0.08, 0.065, -0.272), v(bx + 0.08, 0.21, -0.258), DARK_WOOD);
            }
            // Stacked wooden crates & barrels on dock
            d.cuboid(v(0.26, 0.075, 0.16), v(0.35, 0.155, 0.25), crate_c, crate_c);
            d.cuboid(v(0.36, 0.075, 0.18), v(0.44, 0.14, 0.26), darken(crate_c, 0.85), crate_c);
            d.cuboid(v(0.29, 0.155, 0.17), v(0.37, 0.22, 0.25), crate_c, crate_c);
            d.cylinder(-0.38, 0.32, 0.075, 0.15, 0.032, 8, DARK_WOOD, DARK_WOOD);
            d.cylinder(-0.31, 0.35, 0.075, 0.15, 0.032, 8, DARK_WOOD, DARK_WOOD);
            // Trackside iron jib crane on the right dock corner
            d.cylinder(0.38, 0.36, 0.075, 0.34, 0.016, 8, IRON, IRON);
            d.beam(v(0.38, 0.30, 0.36), v(0.24, 0.42, 0.44), 0.012, IRON);
            d.beam(v(0.38, 0.18, 0.36), v(0.29, 0.37, 0.41), 0.008, IRON);
        }
        1 => {
            // Brick freight house with tin gable roof, loading canopy, pallets & era truck
            let brick = with(rgb(0.64, 0.34, 0.24), mat::BRICK);
            let tin = with(rgb(0.46, 0.50, 0.52), mat::METAL);
            let green = with(rgb(0.18, 0.34, 0.26), mat::PAINT);
            d.cuboid(v(-0.44, 0.06, -0.24), v(0.28, 0.30, 0.14), brick, brick);
            d.gable(-0.46, -0.28, 0.30, 0.22, 0.30, 0.11, false, tin, brick);
            for bx in [-0.28f32, -0.06, 0.14] {
                d.block(v(bx - 0.07, 0.075, 0.138), v(bx + 0.07, 0.22, 0.152), green);
                d.block(v(bx - 0.07, 0.065, -0.252), v(bx + 0.07, 0.21, -0.238), green);
            }
            // Dock overhang canopy
            d.block(v(-0.44, 0.24, 0.14), v(0.28, 0.256, 0.36), tin);
            // Crates & steel jib crane
            d.cuboid(v(0.30, 0.075, 0.15), v(0.42, 0.16, 0.26), crate_c, crate_c);
            d.cuboid(v(0.32, 0.16, 0.16), v(0.41, 0.23, 0.25), darken(crate_c, 0.85), crate_c);
            d.cylinder(0.40, 0.36, 0.075, 0.36, 0.016, 8, steel, steel);
            d.beam(v(0.40, 0.32, 0.36), v(0.24, 0.44, 0.44), 0.013, with(rgb(0.86, 0.66, 0.16), mat::PAINT));
            // Parked delivery truck alongside the street loading bay (-z before rotation)
            d.append(&motor::parked_truck(1, with(rgb(0.26, 0.38, 0.48), mat::PAINT)), std::f32::consts::FRAC_PI_2, v(-0.10, 0.012, -0.36));
        }
        _ => {
            // Modern corrugated steel transload depot with roll-up doors, containers & freight truck
            let metal = with(rgb(0.50, 0.56, 0.62), mat::METAL);
            let door_m = with(rgb(0.84, 0.86, 0.88), mat::METAL);
            let gold = with(rgb(0.86, 0.66, 0.16), mat::PAINT);
            let box_red = with(rgb(0.72, 0.22, 0.18), mat::PAINT);
            let box_blue = with(rgb(0.18, 0.40, 0.64), mat::PAINT);
            d.cuboid(v(-0.45, 0.06, -0.22), v(0.18, 0.32, 0.14), metal, steel);
            d.block(v(-0.46, 0.32, -0.23), v(0.19, 0.345, 0.16), steel);
            d.block(v(-0.45, 0.25, 0.14), v(0.18, 0.268, 0.36), steel);
            for bx in [-0.30f32, -0.10, 0.08] {
                d.block(v(bx - 0.065, 0.075, 0.138), v(bx + 0.065, 0.22, 0.152), door_m);
                d.block(v(bx - 0.065, 0.065, -0.232), v(bx + 0.065, 0.21, -0.218), door_m);
            }
            // Stacked intermodal shipping containers on the right pad
            d.cuboid(v(0.22, 0.075, 0.14), v(0.46, 0.165, 0.34), box_blue, box_blue);
            d.cuboid(v(0.22, 0.165, 0.14), v(0.46, 0.255, 0.34), box_red, box_red);
            // Yellow yard floodlight mast
            d.cylinder(0.42, 0.42, 0.075, 0.46, 0.012, 6, gold, gold);
            d.block(v(0.38, 0.45, 0.39), v(0.45, 0.48, 0.44), LAMP_GLOW);
            // Parked modern freight box truck alongside street loading dock
            d.append(&motor::parked_truck(2, with(rgb(0.86, 0.86, 0.84), mat::PAINT)), std::f32::consts::FRAC_PI_2, v(-0.10, 0.012, -0.36));
        }
    }
    m.append(&d, std::f32::consts::PI, [0.0, 0.0, 0.0]);
}

/// Small police station by era (`0` Victorian stone constabulary, `1` Art Deco
/// brick/limestone precinct, `2` mid-century concrete & brick civic station,
/// `3` contemporary glass & steel public safety hub).
fn police(m: &mut Mesh, era: u8) {
    let blue_lamp = with(rgb(0.24, 0.50, 1.0), mat::NEON);
    let civic_blue = with(rgb(0.14, 0.28, 0.58), mat::PAINT);
    let limestone = with(rgb(0.84, 0.80, 0.70), mat::STONE);
    let concrete = with(rgb(0.72, 0.71, 0.68), mat::CONCRETE);
    let dark_steel = with(rgb(0.20, 0.23, 0.27), mat::METAL);
    let silver = with(rgb(0.72, 0.74, 0.78), mat::METAL);
    let apron = with(rgb(0.52, 0.51, 0.48), mat::CONCRETE);

    match era {
        0 => {
            // 1885–1914 Victorian Stone Constabulary: rusticated cut stone, hipped slate roof,
            // granite entry steps, twin glowing blue globe lanterns & corner call box.
            let (x0, z0, x1, z1) = (-0.36, -0.32, 0.34, 0.20);
            let h = 0.40;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), STONE, TAR);
            // Cut-stone plinth & belt course
            m.block(v(x0 - 0.014, 0.0, z0 - 0.014), v(x1 + 0.014, 0.045, z1 + 0.014), darken(STONE, 0.85));
            m.block(v(x0 - 0.010, h * 0.52, z0 - 0.010), v(x1 + 0.010, h * 0.56, z1 + 0.010), limestone);
            m.windows(v(x0, 0.04, z0), v(x1, h, z1), 2, 4, 3, WINDOW);
            m.cuboid(v(x0 - 0.022, h, z0 - 0.022), v(x1 + 0.022, h + 0.042, z1 + 0.022), darken(STONE, 0.85), SLATE);
            m.hip(x0 - 0.018, z0 - 0.018, x1 + 0.018, z1 + 0.018, h + 0.042, 0.14, SLATE);
            // Copper ridge cresting
            m.block(v(x0 + 0.14, h + 0.175, -0.07), v(x1 - 0.14, h + 0.195, -0.05), with(rgb(0.32, 0.54, 0.44), mat::METAL));
            // Raised entry steps, oak precinct door & glowing blue globe lanterns
            m.block(v(-0.13, 0.0, z1), v(0.11, 0.032, z1 + 0.11), STONE);
            door(m, -0.01, z1, 0.095, 0.175, rgb(0.14, 0.20, 0.34));
            for x in [-0.105f32, 0.085] {
                m.block(v(x - 0.014, 0.155, z1 + 0.008), v(x + 0.014, 0.205, z1 + 0.038), blue_lamp);
            }
            // Victorian iron police telephone call box by the front corner
            m.cuboid(v(0.36, 0.0, 0.24), v(0.43, 0.15, 0.31), civic_blue, civic_blue);
            m.hip(0.355, 0.235, 0.435, 0.315, 0.15, 0.028, civic_blue);
            m.block(v(0.388, 0.175, 0.268), v(0.402, 0.195, 0.282), blue_lamp);
            flagpole(m, -0.34, 0.38, 0.72, rgb(0.70, 0.15, 0.15));
        }
        1 => {
            // 1915–1964 Art Deco Brick & Limestone Precinct: warm brick bays, stepped limestone
            // Art Deco parapet, recessed bronze entry, rooftop two-way radio mast & parked prowl car.
            let brick = with(rgb(0.62, 0.34, 0.24), mat::BRICK);
            let (x0, z0, x1, z1) = (-0.40, -0.34, 0.18, 0.20);
            let h = 0.42;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
            // Vertical Art Deco limestone piers & stepped center crown
            for px in [x0, -0.18, -0.04, x1 - 0.045] {
                m.block(v(px, 0.0, z1 - 0.01), v(px + 0.045, h + 0.03, z1 + 0.016), limestone);
            }
            m.cuboid(v(x0 - 0.012, h, z0 - 0.012), v(x1 + 0.012, h + 0.045, z1 + 0.015), limestone, TAR);
            m.cuboid(v(-0.24, h + 0.045, z1 - 0.14), v(0.02, h + 0.105, z1 + 0.018), limestone, TAR);
            m.block(v(-0.20, h + 0.055, z1 + 0.016), v(-0.02, h + 0.088, z1 + 0.024), civic_blue);
            m.windows(v(x0 + 0.04, 0.06, z0), v(x1 - 0.04, h - 0.02, z1), 2, 3, 2, WINDOW);
            // Entry canopy, double doors & vertical Art Deco blue sconces
            m.block(v(-0.20, 0.175, z1), v(-0.02, 0.202, z1 + 0.09), limestone);
            door(m, -0.11, z1, 0.11, 0.17, rgb(0.14, 0.22, 0.38));
            for sx in [-0.185f32, -0.035] {
                m.block(v(sx - 0.011, 0.10, z1 + 0.010), v(sx + 0.011, 0.17, z1 + 0.028), blue_lamp);
            }
            // Rooftop two-way police radio mast
            m.beam(v(-0.26, h + 0.04, -0.20), v(-0.26, h + 0.36, -0.20), 0.008, IRON);
            for ry in [0.16f32, 0.25, 0.32] {
                m.beam(v(-0.31, h + ry, -0.20), v(-0.21, h + ry, -0.20), 0.004, IRON);
            }
            // Side patrol apron with classic 40s/50s cruiser ready to roll
            m.pad(0.20, -0.22, 0.46, 0.46, 0.008, apron);
            m.append(&motor::parked_police_era(1), 0.0, v(0.33, 0.010, 0.14));
            flagpole(m, -0.36, 0.38, 0.72, rgb(0.70, 0.15, 0.15));
        }
        2 => {
            // 1965–1984 Mid-Century Civic Concrete & Brick Station: cantilevered concrete slab canopy,
            // horizontal ribbon windows, civic blue fascia, radio dispatch tower & boxy black-and-white cruiser.
            let brick = with(rgb(0.56, 0.36, 0.28), mat::BRICK);
            let (x0, z0, x1, z1) = (-0.42, -0.34, 0.18, 0.18);
            let h = 0.36;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), concrete, TAR);
            // Brick lower-left admin wing wrap
            m.cuboid(v(x0, 0.0, z0), v(-0.14, h * 0.85, z1 + 0.005), brick, TAR);
            // Horizontal mid-century ribbon window bands with crisp aluminum mullions
            m.block(v(x0 + 0.04, 0.21, z1 - 0.002), v(x1 - 0.04, 0.30, z1 + 0.009), with(rgb(0.24, 0.34, 0.44), mat::GLASS));
            for mx in [-0.26f32, -0.12, 0.02] {
                m.block(v(mx - 0.005, 0.21, z1 + 0.005), v(mx + 0.005, 0.30, z1 + 0.013), silver);
            }
            m.block(v(x0 - 0.006, 0.21, z0 + 0.06), v(x0 + 0.003, 0.30, z1 - 0.05), WINDOW);
            m.block(v(x1 - 0.003, 0.21, z0 + 0.06), v(x1 + 0.006, 0.30, z1 - 0.05), WINDOW);
            // Crisp concrete roof fascia + civic blue identification band
            m.cuboid(v(x0 - 0.025, h, z0 - 0.025), v(x1 + 0.025, h + 0.04, z1 + 0.03), concrete, TAR);
            m.block(v(x0 - 0.028, h + 0.01, z1 + 0.026), v(x1 + 0.028, h + 0.034, z1 + 0.035), civic_blue);
            // Cantilevered glazed entrance lobby with framed double glass doors & blue canopy strip
            m.block(v(-0.12, 0.0, z1), v(0.14, 0.16, z1 + 0.014), with(rgb(0.16, 0.24, 0.34), mat::GLASS));
            for mx in [-0.12f32, -0.05, 0.01, 0.07, 0.14] {
                m.block(v(mx - 0.005, 0.0, z1 + 0.008), v(mx + 0.005, 0.16, z1 + 0.020), silver);
            }
            m.block(v(-0.16, 0.16, z1), v(0.18, 0.19, z1 + 0.14), concrete);
            m.block(v(-0.14, 0.17, z1 + 0.13), v(0.16, 0.19, z1 + 0.148), blue_lamp);
            // Rooftop dispatch microwave/radio mast + HVAC unit
            m.cuboid(v(-0.34, h + 0.04, -0.24), v(-0.14, h + 0.11, -0.06), silver, silver);
            m.beam(v(0.06, h + 0.04, -0.22), v(0.06, h + 0.40, -0.22), 0.009, silver);
            m.cylinder(0.06, -0.18, h + 0.26, h + 0.31, 0.028, 8, with(rgb(0.95, 0.95, 0.94), mat::PAINT), with(rgb(0.95, 0.95, 0.94), mat::PAINT));
            // Side concrete patrol bay with iconic boxy black-and-white interceptor
            m.pad(0.20, -0.24, 0.46, 0.46, 0.008, apron);
            m.append(&motor::parked_police_era(2), 0.0, v(0.33, 0.010, 0.14));
            flagpole(m, -0.36, 0.38, 0.70, rgb(0.70, 0.15, 0.15));
        }
        _ => {
            // 1985+ Contemporary Glass & Steel Public Safety Hub: architectural aluminum & charcoal
            // cladding, bright glazed curtain-wall lobby, angled blue sunshade canopy, rooftop solar
            // panels & radome, and a modern Police Interceptor SUV parked beside the entry.
            let glass_wall = with(rgb(0.20, 0.34, 0.46), mat::GLASS);
            let solar = with(rgb(0.10, 0.16, 0.30), mat::METAL);
            let (x0, z0, x1, z1) = (-0.42, -0.34, 0.18, 0.16);
            let h = 0.40;
            // Right dark charcoal core + taller left architectural aluminum-and-glass dispatch wing
            m.cuboid(v(-0.12, 0.0, z0), v(x1, h, z1), dark_steel, TAR);
            m.cuboid(v(x0, 0.0, z0), v(-0.10, h + 0.05, z1 - 0.02), silver, TAR);
            // Dark charcoal architectural plinth & upper accent band on left wing
            m.block(v(x0 - 0.006, 0.0, z1 - 0.026), v(-0.095, 0.075, z1 - 0.014), dark_steel);
            m.block(v(x0 - 0.006, h + 0.008, z1 - 0.026), v(-0.095, h + 0.036, z1 - 0.014), civic_blue);
            // Two sleek horizontal curtain-window bands on left aluminum wing
            for &(wy0, wy1) in &[(0.11f32, 0.21f32), (0.25f32, 0.36f32)] {
                m.block(v(x0 + 0.035, wy0, z1 - 0.024), v(-0.135, wy1, z1 - 0.012), glass_wall);
                for mx in [-0.30f32, -0.22] {
                    m.block(v(mx - 0.004, wy0, z1 - 0.016), v(mx + 0.004, wy1, z1 - 0.008), dark_steel);
                }
            }
            m.block(v(x0 - 0.006, 0.23, z0 + 0.06), v(x0 + 0.006, 0.35, z1 - 0.08), glass_wall);
            // Tall contemporary glazed curtain wall across front-right lobby
            m.cuboid(v(-0.10, 0.01, z1 - 0.06), v(x1 + 0.01, h - 0.02, z1 + 0.025), glass_wall, dark_steel);
            for mx in [-0.02f32, 0.06, 0.14] {
                m.block(v(mx - 0.005, 0.01, z1 + 0.020), v(mx + 0.005, h - 0.02, z1 + 0.032), dark_steel);
            }
            m.block(v(-0.10, 0.19, z1 + 0.020), v(x1 + 0.01, 0.21, z1 + 0.032), dark_steel);
            // Crisp overhanging steel & glowing civic-blue entrance canopy
            m.block(v(-0.14, 0.175, z1 + 0.02), v(0.20, 0.202, z1 + 0.17), dark_steel);
            m.block(v(-0.14, 0.182, z1 + 0.165), v(0.20, 0.202, z1 + 0.178), blue_lamp);
            // Rooftop tilted solar array + communications radome + tall comms mast
            for sx in [-0.36f32, -0.22] {
                m.block(v(sx, h + 0.055, -0.26), v(sx + 0.11, h + 0.072, -0.08), solar);
            }
            m.sphere(v(0.06, h + 0.06, -0.18), [0.055, 0.055, 0.055], with(rgb(0.95, 0.95, 0.94), mat::PAINT), 10, 6);
            m.beam(v(0.06, h + 0.06, -0.18), v(0.06, h + 0.36, -0.18), 0.007, silver);
            // Side bay with contemporary white/navy Police Interceptor SUV
            m.pad(0.20, -0.24, 0.46, 0.46, 0.008, apron);
            m.append(&motor::parked_police_era(3), 0.0, v(0.33, 0.010, 0.14));
            flagpole(m, -0.36, 0.38, 0.72, rgb(0.14, 0.38, 0.85));
        }
    }
}

/// Small fire station by era (`0` Victorian brick firehouse w/ hose/bell tower,
/// `1` Art Deco motor firehouse, `2` mid-century concrete drive-through hall,
/// `3` contemporary steel, glass & brick fire-rescue station).
fn fire_station(m: &mut Mesh, era: u8) {
    let brick = with(rgb(0.68, 0.22, 0.16), mat::BRICK);
    let fire_red = with(rgb(0.76, 0.12, 0.10), mat::PAINT);
    let cream = with(rgb(0.86, 0.81, 0.70), mat::STONE);
    let concrete = with(rgb(0.74, 0.73, 0.70), mat::CONCRETE);
    let dark_steel = with(rgb(0.20, 0.22, 0.25), mat::METAL);
    let silver = with(rgb(0.72, 0.74, 0.77), mat::METAL);
    let apron = with(rgb(0.55, 0.54, 0.51), mat::CONCRETE);
    let glass_bay = with(rgb(0.24, 0.34, 0.42), mat::GLASS);

    match era {
        0 => {
            // 1885–1914 Victorian Red-Brick Firehouse with arched bays & tall hose/bell tower.
            let (x0, z0, x1, z1) = (-0.40, -0.32, 0.20, 0.26);
            let h = 0.40;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
            m.windows(v(x0, h * 0.55, z0), v(x1, h, z1), 1, 3, 2, WINDOW);
            for cx in [-0.24f32, 0.04] {
                door(m, cx, z1, 0.18, 0.20, rgb(0.45, 0.10, 0.08));
                // Limestone keystone lintel over each arched engine bay
                m.block(v(cx - 0.10, 0.20, z1 - 0.005), v(cx + 0.10, 0.225, z1 + 0.015), cream);
            }
            m.block(v(x0 - 0.01, h, z1 - 0.01), v(x1 + 0.01, h + 0.042, z1 + 0.025), cream);
            // Tall Victorian hose-drying & bell tower with hipped slate cap
            m.cuboid(v(0.20, 0.0, -0.32), v(0.40, 0.84, -0.12), brick, brick);
            m.windows(v(0.20, 0.28, -0.32), v(0.40, 0.82, -0.12), 2, 1, 1, WINDOW);
            m.block(v(0.19, 0.82, -0.33), v(0.41, 0.85, -0.11), cream);
            m.hip(0.18, -0.34, 0.42, -0.10, 0.85, 0.11, SLATE);
            m.pad(-0.38, z1, 0.22, 0.50, 0.006, apron);
        }
        1 => {
            // 1915–1964 Art Deco / Interwar Motor Firehouse: cream stone & red brick bays,
            // stepped Art Deco pediment with civic crest, wide glazed motor doors & sleek hose tower.
            let (x0, z0, x1, z1) = (-0.42, -0.34, 0.22, 0.24);
            let h = 0.42;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), cream, TAR);
            // Warm red-brick corner piers & decorative horizontal banding
            for px in [x0 - 0.005, x1 - 0.055] {
                m.block(v(px, 0.0, z0 - 0.005), v(px + 0.06, h, z1 + 0.006), brick);
            }
            m.block(v(x0 - 0.01, h - 0.03, z1 - 0.005), v(x1 + 0.01, h + 0.01, z1 + 0.015), fire_red);
            // Stepped Art Deco pediment crowning the apparatus hall
            m.cuboid(v(-0.26, h, z1 - 0.14), v(0.06, h + 0.09, z1 + 0.016), cream, TAR);
            m.block(v(-0.15, h + 0.02, z1 + 0.014), v(-0.05, h + 0.075, z1 + 0.024), fire_red);
            // Upper bunkhouse windows
            m.windows(v(x0 + 0.06, 0.24, z0), v(x1 - 0.06, h - 0.03, z1), 1, 3, 2, WINDOW);
            // Twin wide motor-pumper overhead doors with glazed upper panels
            for cx in [-0.25f32, 0.05] {
                m.block(v(cx - 0.105, 0.0, z1 - 0.002), v(cx + 0.105, 0.215, z1 + 0.010), fire_red);
                m.block(v(cx - 0.088, 0.11, z1 + 0.008), v(cx + 0.088, 0.195, z1 + 0.015), WINDOW);
            }
            // Streamlined square Art Deco cream-stone hose tower with glass-block vertical slot
            m.cuboid(v(0.22, 0.0, -0.34), v(0.42, 0.78, -0.14), cream, TAR);
            m.block(v(0.21, 0.72, -0.35), v(0.43, 0.75, -0.13), fire_red);
            m.block(v(0.29, 0.20, -0.142), v(0.35, 0.68, -0.130), WINDOW);
            m.pad(-0.40, z1, 0.24, 0.50, 0.006, apron);
        }
        2 => {
            // 1965–1984 Mid-Century Concrete Drive-Through Fire Hall: wide cantilevered roof slab,
            // tall twin red-trimmed glazed sectional overhead doors, bunk/dispatch wing & radio mast.
            let (x0, z0, x1, z1) = (-0.44, -0.34, 0.16, 0.24);
            let h = 0.34;
            // Main apparatus bay hall (brick side walls + crisp concrete fascia)
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
            m.cuboid(v(x0 - 0.03, h, z0 - 0.02), v(x1 + 0.03, h + 0.045, z1 + 0.07), concrete, TAR);
            m.block(v(x0 - 0.032, h + 0.008, z1 + 0.064), v(x1 + 0.032, h + 0.034, z1 + 0.076), fire_red);
            // Tall glazed sectional overhead apparatus doors
            for cx in [-0.28f32, 0.00] {
                m.block(v(cx - 0.115, 0.0, z1 - 0.002), v(cx + 0.115, 0.275, z1 + 0.012), concrete);
                m.block(v(cx - 0.102, 0.008, z1 + 0.008), v(cx + 0.102, 0.262, z1 + 0.016), fire_red);
                for ry in [0.11f32, 0.185] {
                    m.block(v(cx - 0.088, ry, z1 + 0.014), v(cx + 0.088, ry + 0.055, z1 + 0.020), WINDOW);
                }
            }
            // Attached single-storey concrete living & dispatch wing on the right
            m.cuboid(v(0.16, 0.0, -0.30), v(0.44, 0.24, 0.20), concrete, TAR);
            m.cuboid(v(0.15, 0.24, -0.31), v(0.45, 0.275, 0.22), concrete, TAR);
            m.block(v(0.20, 0.10, 0.195), v(0.40, 0.195, 0.206), WINDOW);
            m.block(v(0.436, 0.10, -0.22), v(0.448, 0.195, 0.12), WINDOW);
            // Steel rooftop dispatch antenna + siren horn
            m.beam(v(0.30, 0.275, -0.18), v(0.30, 0.64, -0.18), 0.009, silver);
            m.cylinder(0.30, -0.18, 0.48, 0.53, 0.032, 8, fire_red, silver);
            m.pad(-0.42, z1, 0.22, 0.50, 0.006, apron);
        }
        _ => {
            // 1985+ Contemporary Steel, Glass & Brick Fire-Rescue Station: bold modern apparatus hall
            // with tall glass-panel bay doors, architectural brick + silver ribbed cladding, rooftop
            // solar panels, glowing red emergency accent strip, and glazed EMS/dispatch wing.
            let solar = with(rgb(0.10, 0.16, 0.30), mat::METAL);
            let red_glow = with(rgb(0.95, 0.18, 0.12), mat::NEON);
            let (x0, z0, x1, z1) = (-0.44, -0.34, 0.18, 0.24);
            let h = 0.38;
            // Dark steel structural hall + warm architectural brick base & silver ribbed upper cladding
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), dark_steel, TAR);
            m.cuboid(v(x0 - 0.005, 0.0, z0 - 0.005), v(x0 + 0.06, h, z1 + 0.008), brick, dark_steel);
            m.cuboid(v(x0, h - 0.10, z0 - 0.005), v(x1, h, z1 + 0.010), silver, dark_steel);
            // Bold cantilevered modern roof overhang + glowing red emergency fascia stripe
            m.cuboid(v(x0 - 0.03, h, z0 - 0.03), v(x1 + 0.03, h + 0.045, z1 + 0.09), dark_steel, silver);
            m.block(v(x0 - 0.032, h + 0.010, z1 + 0.084), v(x1 + 0.032, h + 0.030, z1 + 0.098), red_glow);
            // Twin tall modern full-glass sectional apparatus doors with crimson steel frames
            for cx in [-0.27f32, 0.01] {
                m.block(v(cx - 0.118, 0.0, z1 - 0.002), v(cx + 0.118, 0.295, z1 + 0.012), fire_red);
                m.block(v(cx - 0.102, 0.012, z1 + 0.008), v(cx + 0.102, 0.282, z1 + 0.018), glass_bay);
                for ry in [0.09f32, 0.16, 0.23] {
                    m.block(v(cx - 0.104, ry, z1 + 0.016), v(cx + 0.104, ry + 0.008, z1 + 0.022), dark_steel);
                }
            }
            // Attached contemporary brick & glass EMS / crew quarters wing
            m.cuboid(v(0.18, 0.0, -0.32), v(0.45, 0.28, 0.18), brick, TAR);
            m.cuboid(v(0.18, 0.08, 0.16), v(0.44, 0.24, 0.192), glass_bay, dark_steel);
            m.cuboid(v(0.17, 0.28, -0.33), v(0.46, 0.315, 0.24), dark_steel, silver);
            // Rooftop solar panel arrays + red-and-white emergency communications mast
            for sx in [-0.36f32, -0.18, 0.00] {
                m.block(v(sx, h + 0.050, -0.26), v(sx + 0.13, h + 0.068, -0.06), solar);
            }
            m.beam(v(0.32, 0.315, -0.18), v(0.32, 0.68, -0.18), 0.008, with(rgb(0.95, 0.95, 0.94), mat::PAINT));
            m.block(v(0.310, 0.56, -0.190), v(0.330, 0.64, -0.170), fire_red);
            m.pad(-0.42, z1, 0.22, 0.50, 0.006, apron);
        }
    }
}

fn school(m: &mut Mesh) {
    let brick = BRICKS[2];
    let (x0, z0, x1, z1) = (-0.46, -0.3, 0.46, 0.2);
    let h = 0.36;
    m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
    m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 7, 3, WINDOW);
    m.gable(
        x0 - 0.02,
        z0 - 0.03,
        x1 + 0.02,
        z1 + 0.03,
        h,
        0.14,
        false,
        SLATE,
        brick,
    );
    door(m, 0.0, z1, 0.1, 0.17, DARK_WOOD);
    m.gable(-0.1, z1, 0.1, z1 + 0.08, 0.2, 0.06, true, SLATE, TRIM); // entry gable
    // Bell cupola
    m.cuboid(v(-0.05, h + 0.1, -0.1), v(0.05, h + 0.22, 0.0), TRIM, TRIM);
    m.hip(-0.07, -0.12, 0.07, 0.02, h + 0.22, 0.1, SLATE);
    flagpole(m, -0.38, 0.38, 0.6, rgb(0.2, 0.3, 0.7));
}

// ---------------------------------------------------------------- nature

/// Tree kinds: 0-2 round broadleaf, 3 small fir, 4 tall pine, 5 birch,
/// 6 broad oak, 7 poplar.
pub const TREE_VARIANTS: u8 = 8;
/// Tree kinds that grow in hill woods.
pub const CONIFERS: [u8; 2] = [3, 4];

fn tree(m: &mut Mesh, var: u8, x: f32, z: f32, s: f32) {
    // Leaves get the foliage texture, trunks bark.
    let from = m.colors.len();
    tree_shape(m, var, x, z, s);
    let conifer = var == 4 || (var < 4 && var % 4 == 3);
    for c in &mut m.colors[from..] {
        let code = if c[1] <= c[0] * 1.1 {
            mat::BARK
        } else if conifer {
            mat::FOLIAGE
        } else {
            mat::LEAVES
        };
        c[3] = mat::alpha(code);
    }
}

/// A tree of kind `var` for far off: its trunk a thin post and its crown
/// one low cone (the firs and pines) or rough ellipsoid, the size of the
/// full tree's and in its average colours, keeping their materials (so
/// snow and autumn show on it too).
fn far_tree(m: &mut Mesh, var: u8, speck: bool) {
    let mut full = Mesh::new();
    tree(&mut full, var, 0.0, 0.0, 1.0);
    let bark = mat::alpha(mat::BARK);
    let (mut trunk, mut crown, mut nt, mut nc) = ([0.0f32; 3], [0.0f32; 3], 0.0f32, 0.0f32);
    let (mut lo, mut hi, mut r) = (f32::MAX, f32::MIN, 0.0f32);
    let mut code = mat::alpha(mat::LEAVES);
    for (p, c) in full.positions.iter().zip(&full.colors) {
        if (c[3] - bark).abs() < 1e-4 {
            (0..3).for_each(|i| trunk[i] += c[i]);
            nt += 1.0;
        } else {
            (0..3).for_each(|i| crown[i] += c[i]);
            nc += 1.0;
            code = c[3];
            lo = lo.min(p[1]);
            hi = hi.max(p[1]);
            r = r.max(p[0].hypot(p[2]));
        }
    }
    if nc == 0.0 {
        return;
    }
    let trunk = [trunk[0] / nt.max(1.0), trunk[1] / nt.max(1.0), trunk[2] / nt.max(1.0), bark];
    let crown = [crown[0] / nc, crown[1] / nc, crown[2] / nc, code];
    let r = 0.8 * r;
    if !speck {
        m.cylinder(0.0, 0.0, -0.01, lo + 0.25 * (hi - lo), 0.02, 5, trunk, trunk);
    }
    let from = m.normals.len();
    if speck {
        // Four or five sides, a little wider to cover what the rounder does;
        // a broadleaf's crown a point below the widest part and one above.
        let r = 1.15 * r;
        if CONIFERS.contains(&var) {
            m.cone(0.0, 0.0, lo, hi, r, 5, crown);
        } else {
            let mid = 0.5 * (lo + hi);
            m.cone(0.0, 0.0, mid, hi + 0.1 * (hi - lo), r, 4, crown);
            m.cone(0.0, 0.0, mid, lo, r, 4, crown);
        }
    } else if CONIFERS.contains(&var) {
        m.cone(0.0, 0.0, lo, hi, r, 7, crown);
    } else {
        m.sphere([0.0, 0.5 * (lo + hi), 0.0], [r, 0.5 * (hi - lo), r], crown, 7, 3);
    }
    // Its crown lit as if mostly facing up, as the full tree's boughs and
    // leaves are on the whole (so snow lies on it as on them).
    for n in &mut m.normals[from..] {
        *n = normalize([0.5 * n[0], 0.5 * n[1] + 1.0, 0.5 * n[2]]);
    }
}

fn tree_shape(m: &mut Mesh, var: u8, x: f32, z: f32, s: f32) {
    let trunk = rgb(0.37, 0.25, 0.15);
    let pine_bark = rgb(0.42, 0.24, 0.16);
    let dark_trunk = rgb(0.26, 0.19, 0.13);
    let greens = [
        rgb(0.26, 0.48, 0.22),
        rgb(0.22, 0.43, 0.20),
        rgb(0.34, 0.54, 0.26),
        rgb(0.18, 0.35, 0.22),
    ];
    let g = greens[var as usize % 4];
    let seed = (var as u32 + 1)
        .wrapping_mul(7919)
        .wrapping_add(((x * 1000.0) as i32 as u32).wrapping_mul(31))
        .wrapping_add((z * 1000.0) as i32 as u32);
    let tilt_x = ((seed % 11) as f32 - 5.0) * 0.0022 * s;
    let tilt_z = (((seed / 11) % 11) as f32 - 5.0) * 0.0022 * s;

    if var == 4 {
        // Tall eastern pine: gently curved lower trunk, tiered irregular needle bough whorls, needle leader tip.
        let pgreen = rgb(0.15, 0.30, 0.19);
        let mid = v(x + tilt_x * 0.7, 0.25 * s, z + tilt_z * 0.7);
        let top = v(x + tilt_x * 1.4, 0.52 * s, z + tilt_z * 1.4);
        m.tapered_limb(v(x, -0.01 * s, z), mid, 0.025 * s, 0.016 * s, 7, pine_bark);
        m.tapered_limb(mid, top, 0.016 * s, 0.004 * s, 6, pine_bark);
        let whorls: &[(f32, f32, f32, f32, usize, f32)] = &[
            (0.21, 0.126, 0.022, 0.024, 7, 0.20),
            (0.265, 0.114, 0.020, 0.022, 6, 0.85),
            (0.32, 0.102, 0.018, 0.021, 6, 1.45),
            (0.375, 0.088, 0.016, 0.020, 6, 2.15),
            (0.425, 0.070, 0.013, 0.018, 5, 0.45),
            (0.47, 0.052, 0.010, 0.016, 5, 1.15),
            (0.505, 0.032, 0.006, 0.014, 4, 1.80),
        ];
        for (k, &(h, r, droop, thick, fronds, tw)) in whorls.iter().enumerate() {
            let f = h / 0.52;
            let cx = x + tilt_x * 1.4 * f;
            let cz = z + tilt_z * 1.4 * f;
            let tint = mix(pgreen, rgb(0.26, 0.43, 0.23), k as f32 / 9.0);
            m.bough_whorl(cx, cz, h * s, r * s, droop * s, thick * s, fronds, tw, seed + k as u32, tint);
        }
        let tip_col = mix(pgreen, rgb(0.28, 0.46, 0.24), 0.38);
        m.tapered_limb(v(x + tilt_x * 1.35, 0.49 * s, z + tilt_z * 1.35), v(x + tilt_x * 1.5, 0.545 * s, z + tilt_z * 1.5), 0.020 * s, 0.0025 * s, 6, tip_col);
        return;
    }

    if var % 4 == 3 {
        // Norway / blue spruce: dense overlapping drooping 3D bough whorls tapering to a needle spire.
        let sgreen = rgb(0.18, 0.35, 0.23);
        m.tapered_limb(v(x, -0.01 * s, z), v(x, 0.385 * s, z), 0.024 * s, 0.004 * s, 7, dark_trunk);
        let whorls: &[(f32, f32, f32, f32, usize, f32)] = &[
            (0.072, 0.132, 0.034, 0.024, 8, 0.15),
            (0.122, 0.118, 0.030, 0.022, 7, 0.62),
            (0.172, 0.102, 0.026, 0.020, 7, 1.12),
            (0.222, 0.085, 0.022, 0.018, 6, 1.68),
            (0.270, 0.066, 0.018, 0.016, 6, 2.25),
            (0.315, 0.048, 0.014, 0.014, 5, 0.45),
            (0.352, 0.030, 0.010, 0.012, 5, 1.05),
        ];
        for (k, &(h, r, droop, thick, fronds, tw)) in whorls.iter().enumerate() {
            let tint = mix(sgreen, rgb(0.27, 0.45, 0.27), k as f32 / 9.0);
            m.bough_whorl(x, z, h * s, r * s, droop * s, thick * s, fronds, tw, seed + k as u32, tint);
        }
        let tip_col = mix(sgreen, rgb(0.29, 0.48, 0.28), 0.35);
        m.tapered_limb(v(x, 0.335 * s, z), v(x, 0.405 * s, z), 0.020 * s, 0.0025 * s, 6, tip_col);
        return;
    }

    // Broadleaf skeleton: flared root base, gently curved primary trunk, tapered spreading limbs & secondary forks.
    let limbs = |m: &mut Mesh, h: f32, r: f32, cy: f32, cr: f32, n: usize, bark: Rgba| {
        let base_top = v(x + tilt_x, h * 0.94 * s, z + tilt_z);
        let knee = v(x + tilt_x * 0.4, h * 0.48 * s, z + tilt_z * 0.4);
        m.tapered_limb(v(x, -0.012 * s, z), knee, r * 1.38 * s, r * 0.92 * s, 7, bark);
        m.tapered_limb(knee, base_top, r * 0.92 * s, r * 0.68 * s, 6, bark);
        for k in 0..n {
            let a = k as f32 * std::f32::consts::TAU / n as f32 + var as f32 * 0.9;
            let elbow = v(x + tilt_x + a.cos() * cr * 0.34 * s, (cy - cr * 0.16) * s, z + tilt_z + a.sin() * cr * 0.34 * s);
            m.tapered_limb(base_top, elbow, r * 0.54 * s, r * 0.30 * s, 5, bark);
            for (da, up, out) in [(-0.55f32, 0.14f32, 0.64f32), (0.48, 0.32, 0.58)] {
                let b = a + da;
                let tip = v(x + b.cos() * cr * out * s, (cy + cr * up) * s, z + b.sin() * cr * out * s);
                m.tapered_limb(elbow, tip, r * 0.26 * s, r * 0.11 * s, 4, bark);
            }
        }
        m.tapered_limb(base_top, v(x + tilt_x * 1.2, (cy + cr * 0.42) * s, z + tilt_z * 1.2), r * 0.38 * s, r * 0.14 * s, 5, bark);
    };

    let crown = |m: &mut Mesh, center_y: f32, lobes: &[(f32, f32, f32, f32)], squash: f32, base_col: Rgba| {
        let canopy_center = v(x, center_y * s, z);
        for (k, &(dx, dy, dz, r)) in lobes.iter().enumerate() {
            let tone = 0.88 + 0.22 * ((seed.wrapping_add(k as u32 * 37) % 100) as f32 / 100.0);
            let sun_k = (0.12 + 0.55 * (dy - center_y + 0.08) / 0.20 + 0.25 * dx).clamp(0.0, 0.48);
            let col = mix(base_col, rgb(0.50, 0.64, 0.27), sun_k);
            m.foliage_tuft(v(x + dx * s, dy * s, z + dz * s), [r * s, r * squash * s, r * s], canopy_center, seed.wrapping_add(k as u32 * 13), darken(col, tone));
        }
    };

    if var == 5 {
        // Paper birch: slim creamy-white tapered trunk with dark lenticel bands, airy delicate foliage sprays.
        let bark = rgb(0.88, 0.86, 0.80);
        limbs(m, 0.16, 0.012, 0.24, 0.068, 3, bark);
        for y in [0.055, 0.095, 0.135] {
            m.block(v(x - 0.0125 * s, y * s, z - 0.0125 * s), v(x + 0.0125 * s, (y + 0.007) * s, z + 0.0125 * s), rgb(0.20, 0.20, 0.20));
        }
        crown(
            m,
            0.25,
            &[
                (0.0, 0.245, 0.0, 0.050),
                (0.044, 0.210, 0.022, 0.042),
                (-0.040, 0.198, -0.024, 0.043),
                (0.016, 0.288, -0.020, 0.040),
                (-0.026, 0.272, 0.034, 0.038),
                (0.034, 0.255, -0.032, 0.035),
                (-0.034, 0.232, 0.036, 0.034),
                (0.028, 0.305, 0.018, 0.032),
                (-0.016, 0.322, -0.012, 0.030),
                (0.004, 0.342, 0.004, 0.026),
            ],
            0.88,
            rgb(0.42, 0.59, 0.24),
        );
        return;
    }

    if var == 6 {
        // Heritage oak: heavy buttressed trunk, wide gnarled limbs, deep multi-lobed spreading canopy.
        limbs(m, 0.115, 0.030, 0.215, 0.15, 5, trunk);
        let lobes = [
            (0.0, 0.22, 0.0, 0.072),
            (0.098, 0.190, 0.032, 0.068),
            (-0.092, 0.190, -0.040, 0.070),
            (0.022, 0.268, -0.058, 0.064),
            (-0.038, 0.180, 0.092, 0.066),
            (0.064, 0.245, 0.068, 0.060),
            (-0.080, 0.242, 0.050, 0.058),
            (0.078, 0.236, -0.070, 0.056),
            (-0.068, 0.258, -0.055, 0.054),
            (0.0, 0.295, 0.018, 0.058),
            (0.042, 0.290, -0.026, 0.050),
            (-0.036, 0.292, 0.032, 0.048),
            (0.0, 0.322, 0.0, 0.042),
        ];
        crown(m, 0.23, &lobes, 0.72, rgb(0.21, 0.40, 0.17));
        return;
    }

    if var == 7 {
        // Lombardy poplar: slender columnar trunk with steeply shingled vertical foliage clusters.
        m.tapered_limb(v(x, -0.01 * s, z), v(x, 0.34 * s, z), 0.018 * s, 0.005 * s, 6, trunk);
        crown(
            m,
            0.23,
            &[
                (0.0, 0.118, 0.0, 0.040),
                (0.012, 0.165, -0.008, 0.042),
                (-0.011, 0.205, 0.010, 0.042),
                (0.009, 0.248, 0.008, 0.038),
                (-0.008, 0.288, -0.009, 0.034),
                (0.006, 0.328, -0.004, 0.029),
                (-0.004, 0.365, 0.004, 0.024),
                (0.0, 0.398, 0.0, 0.018),
            ],
            1.45,
            rgb(0.26, 0.45, 0.20),
        );
        return;
    }

    if var == 1 {
        // American elm: taller vase-shaped trunk high-forking under a wide umbrella canopy.
        limbs(m, 0.135, 0.022, 0.23, 0.135, 4, trunk);
        let mut lobes = Vec::with_capacity(14);
        lobes.push((0.0, 0.255, 0.0, 0.068));
        for k in 0..7 {
            let a = k as f32 * std::f32::consts::TAU / 7.0 + 0.3;
            let rad = 0.072 + 0.015 * (k % 2) as f32;
            lobes.push((a.cos() * rad, 0.238 + 0.018 * (k % 3) as f32, a.sin() * rad, 0.056));
        }
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::TAU / 4.0 + 0.8;
            lobes.push((a.cos() * 0.038, 0.286, a.sin() * 0.038, 0.050));
        }
        lobes.push((0.0, 0.312, 0.0, 0.040));
        crown(m, 0.25, &lobes, 0.68, g);
        return;
    }

    // Sugar maple & linden (var 0, 2): sculpted limbs supporting 14 airy tiered branch sprays.
    limbs(m, 0.108, 0.021, 0.21, 0.12, 4, trunk);
    let mut lobes = Vec::with_capacity(14);
    lobes.push((0.0, 0.215, 0.0, 0.068));
    for k in 0..7 {
        let a = k as f32 * std::f32::consts::TAU / 7.0 + var as f32 * 0.7;
        let rad = 0.064 + 0.012 * ((k * 3 + var as usize) % 2) as f32;
        let r = 0.048 + 0.012 * ((k + var as usize) % 3) as f32;
        lobes.push((a.cos() * rad, 0.188 + 0.026 * ((k * 2 + var as usize) % 3) as f32, a.sin() * rad, r));
    }
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::TAU / 4.0 + var as f32 * 0.4;
        lobes.push((a.cos() * 0.034, 0.264 + 0.012 * (k % 2) as f32, a.sin() * 0.034, 0.046));
    }
    lobes.push((0.006, 0.302, -0.004, 0.038));
    crown(m, 0.22, &lobes, 0.78, g);
}

// ---------------------------------------------------------------- vehicles

fn wheels(m: &mut Mesh, x: f32, zs: &[f32], r: f32) {
    for &z in zs {
        for sx in [-x, x] {
            tyre(m, sx, z, r, 0.018, rgb(0.55, 0.55, 0.56));
        }
    }
}

/// A rubber-tyred disc wheel at (x, z), axle across X, with a hub cap.
fn tyre(m: &mut Mesh, x: f32, z: f32, r: f32, w: f32, hub: Rgba) {
    m.cylinder_x(x - w / 2.0, x + w / 2.0, r, z, r, 12, WHEEL, WHEEL);
    let o = x.signum() * (w / 2.0 + 0.002);
    m.cylinder_x(x + o - 0.002, x + o + 0.002, r, z, r * 0.5, 8, hub, hub);
}

/// A wooden spoked wheel (carts, wagons, early motorcars): iron-shod rim,
/// spokes and hub, so you can see through it.
fn spoked_wheel(m: &mut Mesh, x: f32, z: f32, r: f32, spokes: usize, wood: Rgba) {
    let from = m.vertex_count();
    let at = |a: f32, rr: f32| v(x, r + rr * a.sin(), z + rr * a.cos());
    let n = 14;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        m.beam(at(a0, r * 0.93), at(a1, r * 0.93), r * 0.07, IRON);
    }
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * std::f32::consts::TAU + 0.2;
        m.beam(at(a, r * 0.15), at(a, r * 0.88), r * 0.035, wood);
    }
    m.cylinder_x(x - 0.008, x + 0.008, r, z, r * 0.16, 8, darken(wood, 0.8), IRON);
    m.moves(from, crate::mesh::Motion::Wheel { y: r, z, r });
}

/// Frames of a horse's walk (and one more standing square), and how far
/// it goes in one stride (all four hooves once), so its legs keep pace
/// with the cart or plough (Kyle: "horses should have a walking
/// animation too").
pub const HORSE_FRAMES: u8 = 8;
pub const HORSE_STEP: f32 = 0.12;
/// The share of a stride each hoof is on the ground.
const STANCE: f32 = 0.65;
/// `Model::FarmTeam`: a tractor rather than a horse team.
pub const TRACTOR: u8 = HORSE_FRAMES + 1;

/// The frame of the walk a horse is at, `walked` strides along (standing
/// square when it isn't going).
pub fn horse_frame(walked: f32, going: bool) -> u8 {
    if going { (walked.rem_euclid(1.0) * HORSE_FRAMES as f32) as u8 % HORSE_FRAMES } else { HORSE_FRAMES }
}

/// Where a horse is in its stride at a frame (0..1), or none standing.
fn gait(frame: u8) -> Option<f32> {
    (frame < HORSE_FRAMES).then(|| frame as f32 / HORSE_FRAMES as f32)
}

/// Where a hoof is `p` through the stride whose step begins `at` through
/// it: forward of under its shoulder or hip, and lifted. A four-beat walk:
/// on the ground for STANCE of the stride, sweeping back as the horse goes
/// on over it, then lifted and swung forward.
fn hoof(p: f32, at: f32) -> (f32, f32) {
    use std::f32::consts::PI;
    // Each hoof sweeps back under the body as far as the horse goes
    // while it's down, so it doesn't slide.
    const REACH: f32 = HORSE_STEP * STANCE / 2.0;
    let q = (p - at).rem_euclid(1.0);
    if q < STANCE {
        (REACH * (1.0 - 2.0 * q / STANCE), 0.0)
    } else {
        let f = (q - STANCE) / (1.0 - STANCE);
        (REACH * (2.0 * f - 1.0), 0.018 * (f * PI).sin())
    }
}

/// The hooves in the order they step, a quarter of a stride apart: near
/// hind, near fore, off hind, off fore (x across, z along, step, fore).
const LEGS: [(f32, f32, f32, bool); 4] = [(-0.012, -0.045, 0.0, false), (-0.012, 0.042, 0.25, true), (0.012, -0.045, 0.5, false), (0.012, 0.042, 0.75, true)];

/// A horse facing +Z at (x, z) (centre of its body), `gait` through its
/// walk (0..1), or standing square: each hoof in turn (`hoof`), knee or
/// hock bent as it lifts, the head nodding twice a stride.
fn horse(m: &mut Mesh, x: f32, z: f32, coat: Rgba, gait: Option<f32>) {
    use std::f32::consts::TAU;
    let dark = darken(coat, 0.55);
    let nod = gait.map_or(0.0, |p| 0.005 * (p * 2.0 * TAU).cos());
    m.blob(v(x, 0.088, z), [0.024, 0.027, 0.062], coat);
    m.blob(v(x, 0.095, z + 0.045), [0.022, 0.026, 0.03], coat); // chest
    m.beam(v(x, 0.1, z + 0.055), v(x, 0.15 - nod * 0.6, z + 0.085), 0.012, coat); // neck
    m.beam(v(x, 0.155 - nod * 0.6, z + 0.08), v(x, 0.128 - nod, z + 0.118), 0.0105, coat); // head
    m.beam(v(x, 0.158 - nod * 0.6, z + 0.075), v(x, 0.108, z + 0.05), 0.005, dark); // mane
    for (ex, ez) in [(-0.004, 0.083), (0.004, 0.083)] {
        m.beam(v(x + ex, 0.158 - nod * 0.6, z + ez), v(x + ex, 0.172 - nod * 0.6, z + ez - 0.004), 0.003, coat); // ears
    }
    m.beam(v(x, 0.1, z - 0.06), v(x, 0.05, z - 0.075), 0.006, dark); // tail
    for (lx, lz, at, fore) in LEGS {
        let (dz, lift) = gait.map_or((0.0, 0.0), |p| hoof(p, at));
        let bend = if fore { 0.004 + lift * 0.8 } else { -0.004 - lift * 0.5 };
        let knee = v(x + lx, 0.032 + lift * 0.7, z + lz + dz * 0.5 + bend);
        m.beam(v(x + lx, 0.075, z + lz), knee, 0.0065, coat);
        m.beam(knee, v(x + lx, lift, z + lz + dz), 0.005, dark);
    }
    // Collar and harness.
    m.beam(v(x - 0.022, 0.115, z + 0.055), v(x + 0.022, 0.115, z + 0.055), 0.007, rgb(0.25, 0.16, 0.10));
}

/// A seated driver in a coat and hat, at (x, y, z).
fn driver(m: &mut Mesh, x: f32, y: f32, z: f32, coat: Rgba) {
    m.block(v(x - 0.012, y, z - 0.01), v(x + 0.012, y + 0.035, z + 0.01), coat);
    m.blob(v(x, y + 0.045, z), [0.0085, 0.009, 0.0085], rgb(0.85, 0.68, 0.55));
    m.cylinder(x, z, y + 0.05, y + 0.06, 0.011, 8, rgb(0.15, 0.13, 0.12), rgb(0.15, 0.13, 0.12));
}

fn truck(m: &mut Mesh) {
    // A chain-drive 1920s lorry: cab, long bonnet, stake bed with a
    // tarpaulined load.
    let paint = with(rgb(0.25, 0.32, 0.22), mat::BODY);
    let black = with(rgb(0.08, 0.08, 0.09), mat::PAINT);
    let chrome = with(rgb(0.7, 0.7, 0.66), mat::METAL);
    m.cuboid(v(-0.06, 0.035, -0.2), v(0.06, 0.055, 0.19), black, black); // frame
    tail_lamps(m, 0.05, 0.04, -0.2);
    m.cuboid(v(-0.042, 0.055, 0.12), v(0.042, 0.11, 0.19), paint, paint); // bonnet
    m.block(v(-0.04, 0.05, 0.19), v(0.04, 0.115, 0.197), chrome);
    m.block(v(-0.033, 0.058, 0.197), v(0.033, 0.108, 0.199), darken(chrome, 0.4));
    for sx in [-0.05f32, 0.05] {
        m.cylinder(sx, 0.19, 0.09, 0.105, 0.01, 8, chrome, LAMP_GLOW);
        m.block(v(sx - 0.012, 0.06, 0.09), v(sx + 0.012, 0.07, 0.19), black); // fenders
    }
    m.cuboid(v(-0.06, 0.055, 0.05), v(0.06, 0.16, 0.12), paint, black); // cab
    m.block(v(-0.05, 0.11, 0.12), v(0.05, 0.15, 0.123), CAR_GLASS);
    for sx in [-0.0605f32, 0.0605] {
        m.quad_out(v(sx, 0.11, 0.06), v(sx, 0.11, 0.11), v(sx, 0.15, 0.11), v(sx, 0.15, 0.06), CAR_GLASS, v(0.0, 0.12, 0.085));
    }
    driver(m, -0.025, 0.07, 0.085, rgb(0.3, 0.28, 0.22));
    // Stake bed.
    let wood = with(rgb(0.52, 0.40, 0.27), mat::PLANKS);
    m.cuboid(v(-0.066, 0.055, -0.2), v(0.066, 0.065, 0.045), wood, wood);
    for k in 0..6 {
        let z = -0.195 + k as f32 * 0.047;
        for sx in [-0.064f32, 0.06] {
            m.block(v(sx, 0.065, z), v(sx + 0.004, 0.12, z + 0.006), wood);
        }
    }
    for y in [0.085f32, 0.115] {
        for sx in [-0.066f32, 0.062] {
            m.block(v(sx, y, -0.2), v(sx + 0.004, y + 0.006, 0.045), wood);
        }
    }
    let tarp = with(rgb(0.55, 0.52, 0.40), mat::STUCCO);
    m.cuboid(v(-0.055, 0.065, -0.185), v(0.055, 0.125, 0.03), tarp, tarp);
    m.blob(v(0.0, 0.125, -0.08), [0.052, 0.022, 0.1], tarp);
    for z in [-0.16f32, -0.08, 0.0] {
        m.block(v(-0.057, 0.065, z), v(0.057, 0.148, z + 0.004), rgb(0.3, 0.25, 0.18)); // ropes
    }
    for (sx, z) in [(-0.064f32, -0.14f32), (0.064, -0.14), (-0.06, 0.135), (0.06, 0.135)] {
        tyre(m, sx, z, 0.032, if z < 0.0 { 0.026 } else { 0.018 }, chrome);
    }
}

fn wagon(m: &mut Mesh, frame: u8) {
    // Horse and delivery cart with a driver, sacks and a barrel.
    horse(m, 0.0, 0.15, rgb(0.38, 0.25, 0.15), gait(frame));
    m.beam(v(-0.03, 0.085, 0.03), v(-0.026, 0.09, 0.12), 0.004, DARK_WOOD); // shafts
    m.beam(v(0.03, 0.085, 0.03), v(0.026, 0.09, 0.12), 0.004, DARK_WOOD);
    let wood = with(rgb(0.55, 0.42, 0.28), mat::PLANKS);
    m.cuboid(v(-0.055, 0.06, -0.16), v(0.055, 0.07, 0.03), wood, wood); // bed
    for sx in [-0.057f32, 0.053] {
        m.block(v(sx, 0.07, -0.16), v(sx + 0.004, 0.1, 0.03), wood); // sides
    }
    m.block(v(-0.057, 0.07, -0.162), v(0.057, 0.1, -0.158), wood);
    m.block(v(-0.05, 0.07, 0.02), v(0.05, 0.11, 0.035), DARK_WOOD); // seat box
    driver(m, -0.015, 0.11, 0.025, rgb(0.28, 0.25, 0.22));
    let sack = with(rgb(0.78, 0.70, 0.52), mat::STUCCO);
    m.blob(v(-0.025, 0.088, -0.05), [0.022, 0.018, 0.03], sack);
    m.blob(v(0.02, 0.088, -0.09), [0.022, 0.018, 0.03], sack);
    m.blob(v(0.0, 0.11, -0.07), [0.02, 0.016, 0.028], darken(sack, 0.9));
    m.cylinder(0.025, -0.13, 0.07, 0.11, 0.018, 8, with(rgb(0.45, 0.32, 0.2), mat::PLANKS), wood);
    for sx in [-0.068f32, 0.068] {
        spoked_wheel(m, sx, -0.07, 0.05, 12, rgb(0.48, 0.36, 0.22));
    }
}

fn streetcar(m: &mut Mesh) {
    // A double-truck electric streetcar: green dash and cream window band,
    // clerestory roof, open platforms at each end, trolley pole up to the wire.
    let cream = with(rgb(0.92, 0.86, 0.62), mat::PAINT);
    let green = with(rgb(0.18, 0.40, 0.28), mat::PAINT);
    let grey = with(rgb(0.38, 0.38, 0.40), mat::TARROOF);
    m.cuboid(v(-0.075, 0.035, -0.26), v(0.075, 0.09, 0.26), green, green);
    m.cuboid(v(-0.075, 0.09, -0.26), v(0.075, 0.165, 0.26), cream, cream);
    m.block(v(-0.0755, 0.088, -0.26), v(0.0755, 0.094, 0.26), with(rgb(0.75, 0.62, 0.25), mat::METAL)); // gold line
    for i in 0..7 {
        let z = -0.235 + i as f32 * 0.068;
        for x in [-0.0755f32, 0.0755] {
            m.quad_out(v(x, 0.105, z), v(x, 0.105, z + 0.05), v(x, 0.155, z + 0.05), v(x, 0.155, z), WINDOW, v(0.0, 0.13, z));
        }
    }
    // Platforms with dashes and headlamps.
    for e in [-1.0f32, 1.0] {
        let z0 = e * 0.26;
        let z1 = e * 0.31;
        m.cuboid(v(-0.07, 0.035, z0.min(z1)), v(0.07, 0.085, z0.max(z1)), green, with(rgb(0.4, 0.32, 0.22), mat::PLANKS));
        m.block(v(-0.065, 0.085, z1.min(z1 - e * 0.006)), v(0.065, 0.16, z1.max(z1 - e * 0.006)), WINDOW);
        for sx in [-0.068f32, 0.062] {
            m.block(v(sx, 0.085, z0.min(z1)), v(sx + 0.006, 0.17, z0.max(z1)), green);
        }
        m.cylinder(0.0, z1, 0.06, 0.075, 0.012, 8, with(rgb(0.7, 0.7, 0.66), mat::METAL), LAMP_GLOW);
        m.block(v(-0.04, 0.17, z1.min(z1 - e * 0.004)), v(0.04, 0.19, z1.max(z1 - e * 0.004)), rgb(0.1, 0.1, 0.1)); // destination
        m.block(v(-0.07, 0.165, z0.min(z1)), v(0.07, 0.172, z0.max(z1)), grey);
    }
    m.cuboid(v(-0.07, 0.165, -0.26), v(0.07, 0.178, 0.26), grey, grey);
    m.cuboid(v(-0.035, 0.178, -0.22), v(0.035, 0.2, 0.22), cream, grey); // clerestory
    m.beam(v(0.0, 0.2, -0.15), v(0.0, 0.33, 0.05), 0.004, IRON); // trolley pole
    m.cylinder(0.0, 0.05, 0.33, 0.336, 0.008, 6, IRON, IRON);
    // Trucks.
    for z in [-0.17f32, 0.17] {
        m.block(v(-0.06, 0.02, z - 0.06), v(0.06, 0.035, z + 0.06), IRON);
        for dz in [-0.035f32, 0.035] {
            let from = m.vertex_count();
            wheels(m, 0.055, &[z + dz], 0.018);
            motor::wheel_marks(m, 0.066, 0.018, z + dz, 0.018);
            m.moves(from, crate::mesh::Motion::Wheel { y: 0.018, z: z + dz, r: 0.018 / motor::BOGIE_TURN });
        }
    }
}

/// Roofless, smoke-blackened walls with gaping windows, charred beams and
/// rubble inside.
fn ruin(m: &mut Mesh, k: u8) {
    let (hx, hz, h) = match k {
        0 => (0.3, 0.26, 0.34),
        1 => (0.34, 0.3, 0.62),
        _ => (0.44, 0.34, 0.42),
    };
    let brick = with(rgb(0.36, 0.22, 0.18), mat::BRICK);
    let soot = rgb(0.10, 0.09, 0.09);
    let t = 0.035;
    m.block(v(-hx, 0.0, -hz), v(hx, 0.02, hz), rgb(0.16, 0.14, 0.13)); // ash floor
    // Four walls, each broken off at a ragged height, in short segments.
    let segs = 6;
    for side in 0..4 {
        for s in 0..segs {
            let f0 = -1.0 + 2.0 * s as f32 / segs as f32;
            let f1 = -1.0 + 2.0 * (s + 1) as f32 / segs as f32;
            let jag = [1.0, 0.75, 0.9, 0.55, 0.8, 0.95, 0.6, 0.85][(s + side * 3 + k as usize) % 8];
            let top = h * jag;
            let col = if s % 2 == 0 {
                brick
            } else {
                darken(brick, 0.8)
            };
            let (lo, hi) = match side {
                0 => (v(hx * f0, 0.0, hz - t), v(hx * f1, top, hz)),
                1 => (v(hx * f0, 0.0, -hz), v(hx * f1, top, -hz + t)),
                2 => (v(hx - t, 0.0, hz * f0), v(hx, top, hz * f1)),
                _ => (v(-hx, 0.0, hz * f0), v(-hx + t, top, hz * f1)),
            };
            m.cuboid(lo, hi, col, soot);
            // Empty window holes: dark recesses on both faces.
            let mut y = 0.09;
            while y + 0.08 < top {
                if s % 2 == 1 || k == 2 {
                    let (wlo, whi) = match side {
                        0 => (
                            v(hx * f0 + 0.02, y, hz - t - 0.003),
                            v(hx * f1 - 0.02, y + 0.06, hz + 0.003),
                        ),
                        1 => (
                            v(hx * f0 + 0.02, y, -hz - 0.003),
                            v(hx * f1 - 0.02, y + 0.06, -hz + t + 0.003),
                        ),
                        2 => (
                            v(hx - t - 0.003, y, hz * f0 + 0.02),
                            v(hx + 0.003, y + 0.06, hz * f1 - 0.02),
                        ),
                        _ => (
                            v(-hx - 0.003, y, hz * f0 + 0.02),
                            v(-hx + t + 0.003, y + 0.06, hz * f1 - 0.02),
                        ),
                    };
                    m.block(wlo, whi, soot);
                }
                y += 0.14;
            }
        }
    }
    // Fallen roof beams and rubble
    for (x, z, a) in [(-0.1, -0.05, 0.4f32), (0.08, 0.08, -0.3), (0.0, -0.12, 1.2)] {
        let (c, s) = (a.cos() * 0.2, a.sin() * 0.2);
        m.quad_out(
            v(x - c, 0.03, z - s),
            v(x + c, 0.03, z + s),
            v(x + c, 0.06, z + s),
            v(x - c, 0.12, z - s),
            soot,
            v(x, 1.0, z),
        );
    }
    m.cone(0.05, -0.05, 0.0, 0.07, 0.12, 6, darken(brick, 0.6));
    m.cone(-0.12, 0.1, 0.0, 0.05, 0.09, 6, rgb(0.25, 0.22, 0.2));
    if k == 2 {
        m.cylinder(-0.3, -0.2, 0.0, 0.8, 0.045, 8, brick, soot); // the stack survives
    }
}

/// Funnel top of the ship, for smoke.
pub const SHIP_FUNNEL: [f32; 3] = [0.0, 0.44, -0.06];

/// Horse-drawn steam pumper red, with a ladder and brass boiler.
fn fire_engine(m: &mut Mesh) {
    // A 1920s motor pumper: red bodywork, brass pump and bell, an open
    // crew bench, hose bed and a ladder racked along the side.
    let red = with(rgb(0.78, 0.12, 0.10), mat::PAINT);
    let brass = with(rgb(0.85, 0.68, 0.30), mat::METAL);
    let chrome = with(rgb(0.75, 0.74, 0.70), mat::METAL);
    let black = with(rgb(0.08, 0.08, 0.09), mat::PAINT);
    m.cuboid(v(-0.06, 0.035, -0.21), v(0.06, 0.06, 0.2), black, black); // frame
    tail_lamps(m, 0.05, 0.042, -0.21);
    m.cuboid(v(-0.045, 0.06, 0.11), v(0.045, 0.11, 0.2), red, red); // bonnet
    m.block(v(-0.043, 0.055, 0.2), v(0.043, 0.118, 0.207), brass); // radiator
    m.block(v(-0.036, 0.062, 0.207), v(0.036, 0.11, 0.209), darken(brass, 0.4));
    for sx in [-0.052f32, 0.052] {
        m.cylinder(sx, 0.2, 0.09, 0.108, 0.011, 8, brass, LAMP_GLOW);
        m.block(v(sx - 0.014, 0.065, 0.09), v(sx + 0.014, 0.075, 0.2), black); // fenders
    }
    m.block(v(-0.07, 0.04, 0.215), v(0.07, 0.05, 0.222), chrome); // bumper
    m.block(v(-0.05, 0.11, 0.105), v(0.05, 0.16, 0.11), CAR_GLASS); // windscreen
    m.cuboid(v(-0.06, 0.06, 0.04), v(0.06, 0.1, 0.11), red, with(rgb(0.25, 0.15, 0.1), mat::PLANKS)); // seat
    driver(m, -0.025, 0.1, 0.07, rgb(0.1, 0.1, 0.18));
    driver(m, 0.025, 0.1, 0.07, rgb(0.1, 0.1, 0.18));
    m.cylinder(0.0, 0.02, 0.06, 0.15, 0.03, 10, brass, brass); // pump
    m.cylinder(0.0, 0.02, 0.15, 0.17, 0.012, 8, brass, brass); // bell
    m.cuboid(v(-0.062, 0.06, -0.21), v(0.062, 0.12, 0.0), red, red); // hose body
    for k in 0..6 {
        let z = -0.2 + 0.033 * k as f32;
        m.cylinder_x(-0.05, 0.05, 0.128, z + 0.015, 0.012, 6, rgb(0.82, 0.78, 0.66), rgb(0.82, 0.78, 0.66)); // hose folds
    }
    let wood = with(rgb(0.72, 0.60, 0.42), mat::PLANKS);
    for sx in [-0.068f32, 0.064] {
        for y in [0.1f32, 0.125] {
            m.block(v(sx, y, -0.21), v(sx + 0.004, y + 0.006, 0.08), wood); // ladder rails
        }
        for k in 0..9 {
            let z = -0.2 + 0.033 * k as f32;
            m.block(v(sx, 0.1, z), v(sx + 0.004, 0.131, z + 0.004), wood);
        }
        m.block(v(sx * 1.04, 0.06, -0.12), v(sx * 1.04 + 0.004, 0.064, 0.04), chrome); // grab rail
    }
    for (sx, z) in [(-0.064f32, -0.14f32), (0.064, -0.14), (-0.06, 0.15), (0.06, 0.15)] {
        tyre(m, sx, z, 0.032, if z < 0.0 { 0.024 } else { 0.018 }, brass);
    }
}

fn fire_wagon(m: &mut Mesh) {
    // A pair of greys pulling a red steam pumper with a brass boiler,
    // a driver and a stoker.
    let red = with(rgb(0.72, 0.12, 0.10), mat::PAINT);
    let brass = with(rgb(0.85, 0.68, 0.30), mat::METAL);
    let grey = rgb(0.78, 0.76, 0.72);
    for x in [-0.032f32, 0.032] {
        horse(m, x, 0.17, grey, None);
    }
    m.beam(v(0.0, 0.08, 0.02), v(0.0, 0.1, 0.13), 0.005, DARK_WOOD); // pole
    m.cuboid(v(-0.055, 0.06, -0.18), v(0.055, 0.085, 0.04), red, red); // chassis
    m.cuboid(v(-0.05, 0.085, 0.0), v(0.05, 0.12, 0.05), red, with(rgb(0.25, 0.15, 0.1), mat::PLANKS)); // driver's box
    driver(m, 0.0, 0.12, 0.025, rgb(0.12, 0.12, 0.2));
    m.cylinder(0.0, -0.1, 0.085, 0.24, 0.038, 12, brass, brass); // boiler
    for y in [0.12f32, 0.18] {
        m.cylinder(0.0, -0.1, y, y + 0.008, 0.041, 12, IRON, IRON);
    }
    m.cylinder(0.0, -0.1, 0.24, 0.3, 0.013, 8, IRON, IRON); // stack
    m.cone(0.0, -0.1, 0.29, 0.31, 0.022, 8, brass);
    m.cylinder(0.04, -0.03, 0.085, 0.15, 0.016, 8, brass, brass); // pump
    m.cylinder_x(-0.05, 0.05, 0.1, -0.165, 0.018, 8, rgb(0.85, 0.8, 0.7), rgb(0.85, 0.8, 0.7)); // hose reel
    driver(m, 0.0, 0.085, -0.17, rgb(0.12, 0.12, 0.2));
    for sx in [-0.066f32, 0.066] {
        spoked_wheel(m, sx, -0.11, 0.045, 12, with(rgb(0.72, 0.12, 0.10), mat::PAINT));
        spoked_wheel(m, sx, 0.01, 0.035, 10, with(rgb(0.72, 0.12, 0.10), mat::PAINT));
    }
}

/// Lamp glass and headlamps: glow at night.
pub const LAMP_GLOW: Rgba = with([1.0, 0.95, 0.75, 1.0], mat::LAMP);
/// A motor vehicle's tail lamps: red, lit after dark.
pub const TAIL_LAMP: Rgba = with([0.78, 0.07, 0.05, 1.0], mat::TAIL);

/// A pair of tail lamps across the back at z (facing -Z), x apart from
/// the middle, at height y.
fn tail_lamps(m: &mut Mesh, x: f32, y: f32, z: f32) {
    for sx in [-x, x] {
        m.block(v(sx - 0.008, y, z - 0.004), v(sx + 0.008, y + 0.012, z), TAIL_LAMP);
    }
}

/// Props: 0 gas lamp, 1 electric street light (arm toward +Z), 2 telegraph
/// pole, 3 hydrant, 4 bench, 5 bush, 6 flowers, 7 rock.
pub const PROPS: u8 = 10;
pub const PROP_GAS_LAMP: u8 = 0;
pub const PROP_STREET_LIGHT: u8 = 1;
pub const PROP_POLE: u8 = 2;
pub const PROP_HYDRANT: u8 = 3;
pub const PROP_BENCH: u8 = 4;
pub const PROP_BUSH: u8 = 5;
pub const PROP_FLOWERS: u8 = 6;
pub const PROP_ROCK: u8 = 7;
/// Cast-iron hand pump over a yard well (homes without piped water).
pub const PROP_PUMP: u8 = 8;
/// Post-and-rail fence along a field edge (along X, one tile long).
pub const PROP_FENCE: u8 = 9;

fn prop(m: &mut Mesh, k: u8) {
    match k {
        PROP_GAS_LAMP => {
            m.cylinder(0.0, 0.0, 0.0, 0.02, 0.012, 6, RAIL_GREEN, RAIL_GREEN);
            m.block(v(-0.004, 0.0, -0.004), v(0.004, 0.2, 0.004), RAIL_GREEN);
            m.cuboid(
                v(-0.016, 0.19, -0.016),
                v(0.016, 0.23, 0.016),
                with(rgb(1.0, 0.86, 0.55), mat::LAMP),
                RAIL_GREEN,
            );
            m.cone(0.0, 0.0, 0.23, 0.25, 0.022, 6, RAIL_GREEN);
        }
        PROP_STREET_LIGHT => {
            let grey = rgb(0.45, 0.46, 0.48);
            m.block(v(-0.005, 0.0, -0.005), v(0.005, 0.3, 0.005), grey);
            m.block(v(-0.003, 0.29, 0.0), v(0.003, 0.3, 0.09), grey);
            m.cuboid(
                v(-0.012, 0.28, 0.07),
                v(0.012, 0.295, 0.11),
                LAMP_GLOW,
                grey,
            );
        }
        PROP_POLE => {
            let wood = rgb(0.42, 0.32, 0.22);
            m.block(v(-0.007, 0.0, -0.007), v(0.007, 0.34, 0.007), wood);
            m.block(v(-0.06, 0.3, -0.005), v(0.06, 0.312, 0.005), wood);
            m.block(v(-0.045, 0.26, -0.004), v(0.045, 0.27, 0.004), wood);
            for x in [-0.05, -0.02, 0.02, 0.05] {
                m.block(
                    v(x - 0.003, 0.312, -0.003),
                    v(x + 0.003, 0.322, 0.003),
                    rgb(0.6, 0.75, 0.8),
                );
            }
        }
        PROP_HYDRANT => {
            let red = rgb(0.75, 0.15, 0.12);
            m.cylinder(0.0, 0.0, 0.0, 0.04, 0.012, 6, red, red);
            m.cone(0.0, 0.0, 0.04, 0.052, 0.013, 6, red);
            m.block(v(-0.018, 0.022, -0.005), v(0.018, 0.03, 0.005), red);
        }
        PROP_BENCH => {
            m.block(v(-0.05, 0.022, -0.012), v(0.05, 0.028, 0.012), WOOD);
            m.block(v(-0.05, 0.028, -0.014), v(0.05, 0.05, -0.01), WOOD);
            for x in [-0.045, 0.04] {
                m.block(v(x, 0.0, -0.012), v(x + 0.006, 0.022, 0.012), IRON);
            }
        }
        PROP_BUSH => {
            let g = with(rgb(0.24, 0.44, 0.20), mat::FOLIAGE);
            let cc = v(0.0, 0.022, 0.0);
            m.foliage_tuft(v(0.0, 0.028, 0.0), [0.046, 0.030, 0.046], cc, 11, g);
            m.foliage_tuft(v(0.028, 0.026, 0.018), [0.032, 0.024, 0.032], cc, 12, mix(g, rgb(0.38, 0.56, 0.28), 0.35));
            m.foliage_tuft(v(-0.028, 0.022, 0.022), [0.028, 0.022, 0.028], cc, 13, darken(g, 0.90));
            m.foliage_tuft(v(0.004, 0.024, -0.028), [0.030, 0.023, 0.030], cc, 14, darken(g, 0.94));
        }
        PROP_FLOWERS => {
            for (k, (x, z)) in [
                (-0.03, -0.02),
                (0.02, -0.03),
                (0.0, 0.02),
                (0.035, 0.025),
                (-0.035, 0.03),
            ]
            .iter()
            .enumerate()
            {
                let c = [
                    rgb(0.95, 0.85, 0.3),
                    rgb(0.9, 0.9, 0.95),
                    rgb(0.75, 0.45, 0.85),
                    rgb(0.95, 0.5, 0.4),
                ][k % 4];
                m.block(
                    v(x - 0.002, 0.0, z - 0.002),
                    v(x + 0.002, 0.02, z + 0.002),
                    rgb(0.3, 0.5, 0.25),
                );
                m.block(
                    v(x - 0.007, 0.02, z - 0.007),
                    v(x + 0.007, 0.028, z + 0.007),
                    c,
                );
            }
        }
        PROP_FENCE => {
            let w = with(rgb(0.52, 0.42, 0.30), mat::PLANKS);
            for k in 0..5 {
                let x = -0.49 + 0.245 * k as f32;
                m.block(v(x - 0.006, 0.0, -0.006), v(x + 0.006, 0.06, 0.006), w);
            }
            for y in [0.025, 0.05] {
                m.block(v(-0.495, y - 0.004, -0.003), v(0.495, y + 0.004, 0.003), w);
            }
        }
        PROP_PUMP => {
            let iron = with(rgb(0.16, 0.22, 0.18), mat::PAINT);
            // Stone well cover, the pump barrel, spout, handle and a bucket.
            m.cylinder(0.0, 0.0, 0.0, 0.012, 0.035, 8, STONE, STONE);
            m.cylinder(0.0, 0.0, 0.012, 0.1, 0.009, 8, iron, iron);
            m.cylinder(0.0, 0.0, 0.1, 0.108, 0.012, 8, iron, iron);
            m.beam(v(0.0, 0.075, 0.0), v(0.0, 0.07, 0.032), 0.004, iron);
            m.beam(v(0.0, 0.1, -0.004), v(0.0, 0.135, -0.05), 0.0035, iron);
            m.cylinder(0.0, 0.045, 0.012, 0.035, 0.012, 8, with(rgb(0.45, 0.33, 0.2), mat::PLANKS), rgb(0.2, 0.3, 0.38));
        }
        _ => {
            let r = with(rgb(0.56, 0.54, 0.50), mat::ROCK);
            m.blob(v(0.0, 0.02, 0.0), [0.06, 0.035, 0.045], r);
            m.blob(v(0.045, 0.012, 0.02), [0.03, 0.02, 0.03], darken(r, 0.9));
        }
    }
}

/// Parapet coping lip, HVAC unit and roof hatch on flat commercial/industrial roofs.
fn rooftop_trim(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, h: f32, coping: Rgba, has_ac: bool) {
    let t = 0.014;
    let ph = 0.018;
    m.block(v(x0, h, z0), v(x1, h + ph, z0 + t), coping);
    m.block(v(x0, h, z1 - t), v(x1, h + ph, z1), coping);
    m.block(v(x0, h, z0 + t), v(x0 + t, h + ph, z1 - t), coping);
    m.block(v(x1 - t, h, z0 + t), v(x1, h + ph, z1 - t), coping);
    let cx = 0.5 * (x0 + x1);
    let cz = 0.5 * (z0 + z1);
    if has_ac && (x1 - x0) > 0.35 && (z1 - z0) > 0.28 {
        let metal = with(rgb(0.68, 0.70, 0.72), mat::METAL);
        m.block(v(cx - 0.14, h, cz - 0.06), v(cx - 0.04, h + 0.032, cz + 0.04), metal);
        m.block(v(cx - 0.12, h + 0.032, cz - 0.04), v(cx - 0.06, h + 0.042, cz + 0.02), IRON);
        m.block(v(cx + 0.05, h, cz - 0.04), v(cx + 0.12, h + 0.022, cz + 0.03), darken(metal, 0.8));
    }
}

/// Stratified mossy cliff/shoreline boulders (`Boulder(0..3)`).
fn boulder(m: &mut Mesh, k: u8) {
    let rock = with(rgb(0.50, 0.48, 0.44), mat::ROCK);
    let moss = with(rgb(0.28, 0.44, 0.20), mat::GRASS);
    let seed = 311 + k as u32 * 97;
    match k % 3 {
        0 => {
            m.lump(v(0.0, 0.022, 0.0), [0.095, 0.058, 0.075], seed, rock);
            m.lump(v(-0.045, 0.014, 0.035), [0.052, 0.036, 0.046], seed + 1, darken(rock, 0.86));
            m.lump(v(0.015, 0.062, -0.01), [0.045, 0.016, 0.035], seed + 2, moss);
        }
        1 => {
            m.lump(v(0.0, 0.032, 0.0), [0.075, 0.068, 0.065], seed, darken(rock, 0.94));
            m.lump(v(0.055, 0.018, -0.025), [0.048, 0.032, 0.042], seed + 3, rock);
            m.lump(v(-0.04, 0.012, -0.03), [0.036, 0.022, 0.032], seed + 4, darken(rock, 0.82));
        }
        _ => {
            m.lump(v(-0.02, 0.016, 0.0), [0.068, 0.036, 0.052], seed, rock);
            m.lump(v(0.04, 0.012, 0.02), [0.045, 0.025, 0.040], seed + 5, darken(rock, 0.88));
            m.lump(v(-0.02, 0.040, 0.005), [0.038, 0.012, 0.028], seed + 6, moss);
        }
    }
}

/// Lakeside / riverside reed and cattail clumps (`Reeds(0..2)`).
fn reeds(m: &mut Mesh, k: u8) {
    let stalk = with(rgb(0.28, 0.45, 0.18), mat::GRASS);
    let head = rgb(0.32, 0.20, 0.12);
    let n = 7 + (k as usize % 2) * 3;
    for i in 0..n {
        let a = i as f32 * std::f32::consts::TAU / n as f32 + k as f32 * 0.7;
        let rad = 0.012 + 0.024 * ((i * 5 + k as usize) % 4) as f32 / 3.0;
        let x = a.cos() * rad;
        let z = a.sin() * rad;
        let h = 0.075 + 0.045 * ((i * 3 + k as usize) % 5) as f32 / 4.0;
        let tilt_x = x * 1.4;
        let tilt_z = z * 1.4;
        m.beam(v(x, 0.0, z), v(tilt_x, h, tilt_z), 0.0024, darken(stalk, 0.85 + 0.25 * (i % 2) as f32));
        if i % 3 == 0 {
            m.cylinder(tilt_x * 0.88, tilt_z * 0.88, h * 0.72, h * 0.92, 0.0048, 5, head, head);
        }
    }
}

/// Motor-age iron traffic light post with overhanging signal head (+Z over road).
fn traffic_light(m: &mut Mesh) {
    let post = with(rgb(0.18, 0.20, 0.21), mat::METAL);
    let box_c = with(rgb(0.22, 0.21, 0.18), mat::PAINT);
    m.cylinder(0.0, 0.0, 0.0, 0.018, 0.012, 6, post, post);
    m.cylinder(0.0, 0.0, 0.0, 0.24, 0.006, 6, post, post);
    m.beam(v(0.0, 0.23, 0.0), v(0.0, 0.23, 0.11), 0.004, post);
    // Vertical 3-lens signal head hanging at end of arm.
    m.block(v(-0.012, 0.165, 0.095), v(0.012, 0.225, 0.118), box_c);
    let red = with(rgb(0.88, 0.12, 0.08), mat::TAIL);
    let amber = with(rgb(0.95, 0.62, 0.10), mat::SIGNAL);
    let green = with(rgb(0.15, 0.85, 0.32), mat::NEON);
    for (y, col) in [(0.210f32, red), (0.193, amber), (0.176, green)] {
        m.block(v(-0.006, y - 0.005, 0.092), v(0.006, y + 0.005, 0.121), col);
    }
}

/// Railroad level-crossing signpost facing oncoming road traffic (+Z):
/// - `era == 0` (< 1925): white timber crossbuck signpost with X blades
/// - `era == 1` (1925–1954): steel mast, crossbuck, warning bell, twin hooded
///   flashing crimson signal lamps (`mat::SIGNAL`, left/right alternating)
/// - `era == 2` (1955+): steel mast, crossbuck, bell, twin flashing crimson
///   lamps, and side-mounted automatic gate motor housing.
fn crossing_post(m: &mut Mesh, era: u8) {
    let white = with([0.95, 0.95, 0.92, 1.0], mat::PAINT);
    let black = with([0.12, 0.13, 0.14, 1.0], mat::PAINT);
    let steel = with([0.66, 0.68, 0.70, 1.0], mat::METAL);
    let iron = with([0.24, 0.25, 0.27, 1.0], mat::METAL);
    let base_col = with([0.68, 0.67, 0.64, 1.0], mat::CONCRETE);
    let red_lamp = with([0.78, 0.10, 0.08, 1.0], mat::SIGNAL);
    // Concrete foundation pedestal & cast-iron collar
    m.cuboid(v(-0.024, 0.0, -0.024), v(0.024, 0.020, 0.024), base_col, base_col);
    if era == 0 {
        // Early timber crossbuck post (0.30 tall)
        m.cuboid(v(-0.011, 0.020, -0.011), v(0.011, 0.30, 0.011), white, white);
        // Black base band (classic railway marker paint)
        m.cuboid(v(-0.012, 0.020, -0.012), v(0.012, 0.075, 0.012), black, black);
        // Classic wooden X crossbuck blades mounted on front (+Z)
        let cy = 0.255;
        let cz = 0.014;
        for sgn in [-1.0f32, 1.0] {
            let a = v(-0.072, cy - sgn * 0.048, cz);
            let b = v(0.072, cy + sgn * 0.048, cz);
            m.beam(a, b, 0.014, white);
            // Dark border lettering hint across the blade face
            m.beam(v(-0.058, cy - sgn * 0.039, cz + 0.008), v(0.058, cy + sgn * 0.039, cz + 0.008), 0.004, black);
        }
        // Lower "TRACKS" sign plate
        m.block(v(-0.026, 0.165, 0.009), v(0.026, 0.192, 0.017), white);
        m.block(v(-0.018, 0.173, 0.016), v(0.018, 0.184, 0.019), black);
        return;
    }
    // Era 1 & 2: Galvanized steel signal mast (0.34 tall) + top warning bell
    m.cylinder(0.0, 0.0, 0.020, 0.045, 0.017, 6, iron, iron);
    m.cylinder(0.0, 0.0, 0.040, 0.340, 0.009, 8, steel, steel);
    // Cast-iron warning bell on top of mast
    m.cylinder(0.0, 0.0, 0.340, 0.362, 0.018, 8, iron, steel);
    // White X crossbuck near the top (y = 0.285)
    let cy = 0.285;
    let cz = 0.013;
    for sgn in [-1.0f32, 1.0] {
        m.beam(v(-0.075, cy - sgn * 0.046, cz), v(0.075, cy + sgn * 0.046, cz), 0.013, white);
        m.beam(v(-0.060, cy - sgn * 0.037, cz + 0.008), v(0.060, cy + sgn * 0.037, cz + 0.008), 0.0038, black);
    }
    // Horizontal signal cross-arm + twin circular hooded crimson signal lamps (x = ±0.056)
    let sy = 0.195;
    m.beam(v(-0.062, sy, 0.004), v(0.062, sy, 0.004), 0.0065, steel);
    for sx in [-0.056f32, 0.056] {
        // Circular black target backplate & visors facing both +Z (oncoming) and -Z (rear)
        m.cylinder_z(sx, sy, -0.004, 0.014, 0.026, 10, black, black);
        // Upper sun hood visor over each lens
        m.block(v(sx - 0.018, sy + 0.010, 0.012), v(sx + 0.018, sy + 0.018, 0.028), black);
        // Crimson flashing lens (x > 0 is left lamp, x < 0 is right lamp -> alternating in shader!)
        m.cylinder_z(sx, sy, 0.013, 0.019, 0.014, 8, red_lamp, red_lamp);
        // Rear confirmation lens so the crossing flashes from both directions
        m.cylinder_z(sx, sy, -0.009, -0.003, 0.012, 8, red_lamp, red_lamp);
    }
    // "2 TRACKS" plaque between crossbuck & lights
    m.block(v(-0.026, 0.228, 0.009), v(0.026, 0.250, 0.016), white);
    m.block(v(-0.018, 0.235, 0.015), v(0.018, 0.243, 0.018), black);
    if era >= 2 {
        // Automatic gate motor mechanism housing at y = 0.098
        m.cuboid(v(-0.026, 0.068, -0.032), v(0.026, 0.126, 0.016), steel, iron);
        m.block(v(-0.020, 0.080, -0.034), v(0.020, 0.114, -0.030), iron);
    }
}

/// Animated red-and-white diagonally striped railroad crossing gate arm,
/// pivoted at (0, 0, 0) and extending +0.50 along +Z (scaled along Z per lane
/// width; pitched up ~81° when open and flat at 0° when lowered).
fn crossing_gate(m: &mut Mesh) {
    let red = with([0.84, 0.14, 0.12, 1.0], mat::PAINT);
    let white = with([0.96, 0.96, 0.93, 1.0], mat::PAINT);
    let iron = with([0.24, 0.25, 0.27, 1.0], mat::METAL);
    let red_lamp = with([0.82, 0.10, 0.08, 1.0], mat::SIGNAL);
    // Cast-iron pivot hub & rear counterweight arm (-Z)
    m.cylinder_x(-0.018, 0.018, 0.0, 0.0, 0.016, 8, iron, iron);
    m.cuboid(v(-0.008, -0.008, -0.072), v(0.008, 0.008, 0.0), iron, iron);
    m.cylinder_x(-0.022, 0.022, 0.0, -0.058, 0.020, 8, iron, iron);
    // Alternating red-and-white striped boom arm (z = 0.0..0.50)
    const SEGS: usize = 8;
    for k in 0..SEGS {
        let z0 = 0.50 * k as f32 / SEGS as f32;
        let z1 = 0.50 * (k + 1) as f32 / SEGS as f32;
        let col = if k % 2 == 0 { red } else { white };
        let h = 0.011 - 0.003 * (k as f32 / SEGS as f32);
        m.cuboid(v(-0.006, -h, z0), v(0.006, h, z1), col, col);
    }
    // Three crimson warning marker lights perched along the top of the arm
    // (slight ±X offset lets outer & inner lamps alternate flashing via mat::SIGNAL).
    for (i, z) in [0.14f32, 0.29, 0.44].into_iter().enumerate() {
        let sx = if i % 2 == 0 { 0.002 } else { -0.002 };
        m.block(v(sx - 0.004, 0.008, z - 0.005), v(sx + 0.004, 0.016, z + 0.005), iron);
        m.block(v(sx - 0.006, 0.015, z - 0.007), v(sx + 0.006, 0.027, z + 0.007), red_lamp);
    }
}

/// Bus stop marker: 0 classic post & enamel sign, 1 modern glass transit shelter.
fn bus_stop(m: &mut Mesh, kind: u8) {
    let blue = with(rgb(0.16, 0.36, 0.64), mat::PAINT);
    let steel = with(rgb(0.42, 0.44, 0.46), mat::METAL);
    if kind == 0 {
        m.cylinder(0.0, 0.0, 0.0, 0.19, 0.005, 6, steel, steel);
        m.block(v(-0.022, 0.15, -0.005), v(0.022, 0.20, 0.005), blue);
        m.block(v(-0.016, 0.162, -0.006), v(0.016, 0.188, 0.006), with(rgb(0.94, 0.94, 0.90), mat::PAINT));
    } else {
        // Glass shelter facing +Z (the road).
        m.block(v(-0.075, 0.0, -0.032), v(0.075, 0.008, 0.028), CONCRETE);
        for x in [-0.068f32, 0.068] {
            m.block(v(x - 0.004, 0.008, -0.028), v(x + 0.004, 0.155, -0.020), steel);
            m.block(v(x - 0.004, 0.008, 0.018), v(x + 0.004, 0.155, 0.026), steel);
        }
        m.block(v(-0.064, 0.015, -0.026), v(0.064, 0.145, -0.022), GLASS);
        m.block(v(-0.078, 0.152, -0.034), v(0.078, 0.166, 0.034), blue);
        m.block(v(-0.048, 0.028, -0.016), v(0.048, 0.036, 0.004), WOOD);
        m.block(v(-0.035, 0.166, 0.030), v(0.035, 0.182, 0.036), with(rgb(0.95, 0.85, 0.45), mat::BACKLIT));
    }
}

/// A grain elevator by the track, front (the road) toward +Z, the railway
/// behind. Before 1915 the tall timber "prairie cathedral": a cribbed bin
/// house with a cupola (the headhouse) on top, a driveway shed for the
/// wagons, a spout over the track. After, a row of concrete silos with a
/// headhouse on the end.
fn grain_elevator(m: &mut Mesh, kind: u8) {
    let iron = with(rgb(0.26, 0.28, 0.27), mat::METAL);
    if kind == 0 {
        let wall = with(rgb(0.62, 0.30, 0.20), mat::PLANKS);
        let roof = with(rgb(0.40, 0.40, 0.42), mat::METAL);
        // The bin house.
        m.cuboid(v(-0.2, 0.0, -0.22), v(0.2, 0.95, 0.12), wall, wall);
        m.gable(-0.22, -0.24, 0.22, 0.14, 0.95, 0.14, true, roof, wall);
        // The cupola on the ridge.
        m.cuboid(v(-0.08, 1.0, -0.12), v(0.08, 1.2, 0.02), wall, wall);
        m.gable(-0.1, -0.14, 0.1, 0.04, 1.2, 0.07, true, roof, wall);
        m.block(v(-0.04, 1.05, 0.021), v(0.04, 1.12, 0.026), WINDOW);
        // Painted name band and a few small windows up the face.
        m.block(v(-0.2, 0.72, 0.121), v(0.2, 0.8, 0.126), with(rgb(0.92, 0.90, 0.84), mat::PAINT));
        for y in [0.3f32, 0.55] {
            m.block(v(-0.03, y, 0.121), v(0.03, y + 0.06, 0.126), WINDOW);
        }
        // Driveway shed for the farmers' wagons.
        m.cuboid(v(-0.26, 0.0, 0.12), v(0.18, 0.18, 0.36), wall, wall);
        m.gable(-0.28, 0.1, 0.2, 0.38, 0.18, 0.08, false, roof, wall);
        m.block(v(-0.12, 0.0, 0.361), v(0.04, 0.14, 0.366), DARK_WOOD);
        // Spout over the track.
        m.beam(v(0.0, 0.7, -0.22), v(0.0, 0.25, -0.46), 0.015, iron);
    } else {
        let concrete = CONCRETE;
        // Four silos in a row along the track, the headhouse at the end.
        for k in 0..4 {
            let x = -0.3 + 0.18 * k as f32;
            m.cylinder(x, -0.16, 0.0, 1.0, 0.09, 14, concrete, concrete);
            m.cylinder(x, 0.02, 0.0, 1.0, 0.09, 14, concrete, concrete);
        }
        m.block(v(-0.4, 1.0, -0.26), v(0.24, 1.04, 0.12), concrete); // gallery deck
        m.cuboid(v(0.24, 0.0, -0.26), v(0.44, 1.3, 0.12), concrete, concrete);
        m.windows(v(0.24, 0.0, -0.26), v(0.44, 1.3, 0.12), 6, 1, 1, WINDOW);
        m.block(v(-0.36, 1.04, -0.12), v(0.24, 1.12, -0.02), concrete); // conveyor gallery
        // Truck dump shed in front, spout over the track behind.
        let shed = with(rgb(0.55, 0.55, 0.52), mat::METAL);
        m.cuboid(v(0.12, 0.0, 0.14), v(0.46, 0.16, 0.36), shed, shed);
        m.beam(v(0.34, 0.9, -0.26), v(0.34, 0.25, -0.46), 0.015, iron);
    }
}

/// A 1915 sewage works: a brick pump house by the road, two round
/// settling tanks with their skimmer bridges, and an aeration channel.
fn sewage_works(m: &mut Mesh) {
    let brick = with(rgb(0.56, 0.32, 0.24), mat::BRICK);
    let murk = with(rgb(0.30, 0.30, 0.20), mat::WATER);
    let iron = with(rgb(0.26, 0.28, 0.27), mat::METAL);
    // Pump house.
    m.cuboid(v(-0.44, 0.0, 0.12), v(-0.04, 0.24, 0.42), brick, brick);
    m.windows(v(-0.44, 0.0, 0.12), v(-0.04, 0.24, 0.42), 1, 3, 2, WINDOW);
    m.gable(-0.46, 0.10, -0.02, 0.44, 0.24, 0.09, false, SLATE, brick);
    door(m, -0.24, 0.42, 0.06, 0.13, DARK_WOOD);
    m.cylinder(-0.38, 0.16, 0.0, 0.5, 0.03, 8, brick, darken(brick, 0.5));
    // Two round settling tanks.
    for (cx, cz) in [(0.2, -0.22), (0.2, 0.2)] {
        m.cylinder(cx, cz, 0.0, 0.06, 0.19, 20, CONCRETE, CONCRETE);
        m.cylinder(cx, cz, 0.06, 0.062, 0.17, 20, murk, murk);
        m.cylinder(cx, cz, 0.06, 0.1, 0.015, 6, iron, iron);
        m.beam(v(cx - 0.18, 0.08, cz), v(cx + 0.18, 0.08, cz), 0.008, iron);
    }
    // Aeration channel along the back.
    m.block(v(-0.46, 0.0, -0.46), v(-0.04, 0.04, -0.12), CONCRETE);
    m.flat(-0.44, -0.44, -0.06, -0.14, 0.042, murk);
    for k in 0..4 {
        let x = -0.42 + k as f32 * 0.11;
        m.beam(v(x, 0.05, -0.44), v(x, 0.05, -0.14), 0.005, iron);
    }
}

/// The town's waterworks in three generations; front (the road) toward +Z.
fn waterworks(m: &mut Mesh, tech: u8) {
    let brick = with(rgb(0.58, 0.30, 0.22), mat::BRICK);
    let water = with(rgb(0.16, 0.30, 0.40), mat::WATER);
    let concrete = CONCRETE;
    match tech {
        0 => {
            // Brick engine house with tall arched windows and a slate roof,
            // the boiler chimney behind, and an open reservoir in a stone rim.
            m.cuboid(v(-0.46, 0.0, 0.02), v(0.02, 0.3, 0.4), brick, brick);
            m.windows(v(-0.46, 0.0, 0.02), v(0.02, 0.3, 0.4), 1, 4, 3, WINDOW);
            m.gable(-0.48, 0.0, 0.04, 0.42, 0.3, 0.12, false, SLATE, brick);
            door(m, -0.22, 0.4, 0.07, 0.15, DARK_WOOD);
            m.cylinder(-0.36, -0.1, 0.0, 0.86, 0.04, 10, brick, darken(brick, 0.5));
            m.cylinder(-0.36, -0.1, 0.8, 0.86, 0.05, 10, STONE, darken(STONE, 0.5));
            m.block(v(-0.42, 0.0, -0.16), v(-0.3, 0.12, -0.04), brick); // boiler house
            // Reservoir.
            let (x0, z0, x1, z1) = (0.08, -0.46, 0.47, 0.36);
            m.block(v(x0, 0.0, z0), v(x1, 0.025, z1), STONE);
            m.flat(x0 + 0.02, z0 + 0.02, x1 - 0.02, z1 - 0.02, 0.03, water);
            for (a, b) in [((x0, z0), (x1, z0 + 0.02)), ((x0, z1 - 0.02), (x1, z1)), ((x0, z0), (x0 + 0.02, z1)), ((x1 - 0.02, z0), (x1, z1))] {
                m.block(v(a.0, 0.0, a.1), v(b.0, 0.045, b.1), STONE);
            }
            // Iron railing posts along the front.
            for k in 0..6 {
                let x = x0 + 0.03 + k as f32 * (x1 - x0 - 0.06) / 5.0;
                m.block(v(x - 0.003, 0.045, z1 - 0.013), v(x + 0.003, 0.085, z1 - 0.007), IRON);
            }
            m.block(v(x0, 0.08, z1 - 0.013), v(x1, 0.085, z1 - 0.007), IRON);
        }
        1 => {
            // Slow sand filter beds, a brick filter house and an iron
            // water tower on braced legs.
            let sand = with(rgb(0.78, 0.70, 0.52), mat::SAND);
            for (z0, z1, wet) in [(-0.46, -0.2, true), (-0.16, 0.1, false)] {
                m.block(v(-0.47, 0.0, z0), v(-0.03, 0.05, z1), concrete);
                m.flat(-0.45, z0 + 0.02, -0.05, z1 - 0.02, 0.052, if wet { water } else { sand });
            }
            m.cuboid(v(-0.46, 0.0, 0.18), v(-0.06, 0.22, 0.42), brick, brick);
            m.windows(v(-0.46, 0.0, 0.18), v(-0.06, 0.22, 0.42), 1, 3, 2, WINDOW);
            m.gable(-0.48, 0.16, -0.04, 0.44, 0.22, 0.09, false, SLATE, brick);
            door(m, -0.26, 0.42, 0.06, 0.13, DARK_WOOD);
            let (cx, cz) = (0.24, -0.12);
            let iron = with(rgb(0.28, 0.32, 0.30), mat::METAL);
            let tank = with(rgb(0.34, 0.42, 0.38), mat::PAINT);
            let legs = [(-0.12, -0.12), (0.12, -0.12), (0.12, 0.12), (-0.12, 0.12)];
            for (k, &(dx, dz)) in legs.iter().enumerate() {
                m.block(v(cx + dx * 1.2 - 0.02, 0.0, cz + dz * 1.2 - 0.02), v(cx + dx * 1.2 + 0.02, 0.03, cz + dz * 1.2 + 0.02), concrete);
                m.beam(v(cx + dx * 1.2, 0.0, cz + dz * 1.2), v(cx + dx, 0.72, cz + dz), 0.011, iron);
                let (ex, ez) = legs[(k + 1) % 4];
                for (ya, yb) in [(0.05, 0.38), (0.38, 0.7)] {
                    let fa = 1.2 - 0.2 * ya / 0.72;
                    let fb = 1.2 - 0.2 * yb / 0.72;
                    m.beam(v(cx + dx * fa, ya, cz + dz * fa), v(cx + ex * fb, yb, cz + ez * fb), 0.004, iron);
                    m.beam(v(cx + ex * fa, ya, cz + ez * fa), v(cx + dx * fb, yb, cz + dz * fb), 0.004, iron);
                }
            }
            m.cylinder(cx, cz, 0.0, 0.72, 0.015, 6, iron, iron); // riser pipe
            m.cylinder(cx, cz, 0.7, 0.72, 0.17, 16, iron, iron); // balcony
            m.cylinder(cx, cz, 0.72, 0.93, 0.15, 16, tank, tank);
            m.cone(cx, cz, 0.93, 1.03, 0.16, 16, tank);
            m.cylinder(cx, cz, 1.03, 1.06, 0.012, 6, iron, iron);
        }
        _ => {
            // Concrete filtration and chlorination plant, round settling
            // basins, and a tall concrete standpipe.
            m.cuboid(v(-0.47, 0.0, 0.1), v(0.12, 0.28, 0.44), concrete, darken(concrete, 0.8));
            m.windows(v(-0.47, 0.0, 0.1), v(0.12, 0.28, 0.44), 2, 6, 3, WINDOW);
            m.block(v(-0.48, 0.28, 0.09), v(0.13, 0.3, 0.45), darken(concrete, 0.92)); // parapet
            m.block(v(-0.25, 0.0, 0.44), v(-0.11, 0.2, 0.47), darken(concrete, 0.85));
            door(m, -0.18, 0.47, 0.08, 0.15, DARK_WOOD);
            for (bx, bz) in [(-0.33, -0.25), (-0.03, -0.25)] {
                m.cylinder(bx, bz, 0.0, 0.07, 0.14, 18, concrete, concrete);
                m.cylinder(bx, bz, 0.07, 0.072, 0.125, 18, water, water);
                m.beam(v(bx - 0.14, 0.08, bz), v(bx + 0.14, 0.08, bz), 0.006, IRON); // sweep bridge
            }
            let (cx, cz) = (0.3, -0.18);
            m.cylinder(cx, cz, 0.0, 1.08, 0.1, 18, concrete, concrete);
            for y in [0.3, 0.6, 0.9] {
                m.cylinder(cx, cz, y, y + 0.015, 0.104, 18, darken(concrete, 0.88), darken(concrete, 0.88));
            }
            m.cylinder(cx, cz, 1.02, 1.1, 0.115, 18, darken(concrete, 0.9), darken(concrete, 0.9));
            m.cone(cx, cz, 1.1, 1.17, 0.11, 18, darken(concrete, 0.8));
            m.cuboid(v(0.22, 0.0, 0.2), v(0.42, 0.14, 0.4), concrete, darken(concrete, 0.8)); // chlorine house
            m.windows(v(0.22, 0.0, 0.2), v(0.42, 0.14, 0.4), 1, 2, 2, WINDOW);
        }
    }
}

/// A gambrel ("barn") roof over x0..x1, z0..z1 from eave height `y`, rising
/// `h`, ridge along Z, with the pentagon gable ends walled in `wall`.
fn gambrel(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, h: f32, roof: Rgba, wall: Rgba) {
    let w = x1 - x0;
    let cx = 0.5 * (x0 + x1);
    // Section: eave, knee, ridge, knee, eave.
    let sec = [(x0 - 0.01, y), (x0 + 0.17 * w, y + 0.6 * h), (cx, y + h), (x1 - 0.17 * w, y + 0.6 * h), (x1 + 0.01, y)];
    let inside = v(cx, y + 0.3 * h, 0.5 * (z0 + z1));
    for k in 0..4 {
        let (a, b) = (sec[k], sec[k + 1]);
        m.quad_out(v(a.0, a.1, z0 - 0.012), v(b.0, b.1, z0 - 0.012), v(b.0, b.1, z1 + 0.012), v(a.0, a.1, z1 + 0.012), roof, inside);
    }
    for z in [z0, z1] {
        let c = v(cx, y + 0.45 * h, z);
        let pts = [v(x0, y, z), v(x0 + 0.17 * w, y + 0.6 * h, z), v(cx, y + h, z), v(x1 - 0.17 * w, y + 0.6 * h, z), v(x1, y, z)];
        for k in 0..4 {
            m.tri_out(c, pts[k], pts[k + 1], wall, v(cx, y, 0.5 * (z0 + z1)));
        }
        m.tri_out(c, pts[4], pts[0], wall, v(cx, y, 0.5 * (z0 + z1)));
    }
}

/// Farmhouse with a porch, the barn, and by era a windmill, silo or
/// tractor shed; the road is toward +Z.
fn farmstead(m: &mut Mesh, era: u8, var: u8) {
    let white = with([rgb(0.90, 0.88, 0.82), rgb(0.86, 0.82, 0.68), rgb(0.88, 0.88, 0.86), rgb(0.74, 0.80, 0.82)][var as usize % 4], mat::SIDING);
    // Barn red, weathered grey boards, ochre, red again.
    let red = with([rgb(0.62, 0.17, 0.12), rgb(0.52, 0.48, 0.42), rgb(0.72, 0.52, 0.22), rgb(0.55, 0.16, 0.13)][var as usize % 4], mat::SIDING);
    let windmill = var % 2 == 0;
    let shingle = with(rgb(0.30, 0.26, 0.24), mat::SHINGLE);
    let trim = rgb(0.92, 0.9, 0.86);
    // Farmhouse.
    m.cuboid(v(-0.44, 0.0, 0.12), v(-0.14, 0.2, 0.36), white, white);
    m.windows(v(-0.44, 0.0, 0.12), v(-0.14, 0.2, 0.36), 2, 3, 2, WINDOW);
    m.gable(-0.46, 0.1, -0.12, 0.38, 0.2, 0.1, false, shingle, white);
    door(m, -0.29, 0.36, 0.045, 0.09, DARK_WOOD);
    m.block(v(-0.42, 0.0, 0.36), v(-0.16, 0.02, 0.43), WOOD); // porch floor
    for x in [-0.41, -0.29, -0.17] {
        m.block(v(x - 0.005, 0.02, 0.42), v(x + 0.005, 0.1, 0.43), trim);
    }
    m.block(v(-0.43, 0.1, 0.355), v(-0.15, 0.11, 0.44), shingle);
    m.block(v(-0.22, 0.2, 0.2), v(-0.19, 0.34, 0.24), with(rgb(0.55, 0.3, 0.22), mat::BRICK)); // chimney
    m.smoke_at([-0.205, 0.34, 0.22]);
    // Barn: gable before 1900, gambrel after.
    let (bx0, bz0, bx1, bz1) = (0.0, -0.44, 0.38, 0.02);
    m.cuboid(v(bx0, 0.0, bz0), v(bx1, 0.2, bz1), red, red);
    if era == 0 {
        m.gable(bx0 - 0.015, bz0 - 0.015, bx1 + 0.015, bz1 + 0.015, 0.2, 0.15, true, shingle, red);
    } else {
        gambrel(m, bx0, bz0, bx1, bz1, 0.2, 0.17, with(rgb(0.32, 0.30, 0.30), mat::SHINGLE), red);
    }
    // Big doors on the yard side with a white X brace, a hay door above.
    let dz = bz1 + 0.002;
    m.block(v(0.11, 0.0, bz1), v(0.27, 0.15, dz), darken(red, 0.8));
    m.beam(v(0.115, 0.005, dz + 0.002), v(0.265, 0.145, dz + 0.002), 0.004, trim);
    m.beam(v(0.115, 0.145, dz + 0.002), v(0.265, 0.005, dz + 0.002), 0.004, trim);
    m.block(v(0.16, 0.22, bz1), v(0.22, 0.28, dz), darken(red, 0.7));
    match era {
        0 | 1 if windmill => {
            // A water-pumping windmill on a timber lattice.
            let (wx, wz) = (-0.33, -0.3);
            let wood = with(rgb(0.55, 0.47, 0.36), mat::PLANKS);
            for (dx, dz) in [(-0.04f32, -0.04f32), (0.04, -0.04), (0.04, 0.04), (-0.04, 0.04)] {
                m.beam(v(wx + dx, 0.0, wz + dz), v(wx + dx * 0.3, 0.5, wz + dz * 0.3), 0.005, wood);
            }
            for y in [0.15, 0.32] {
                m.block(v(wx - 0.035, y, wz - 0.035), v(wx + 0.035, y + 0.006, wz + 0.035), wood);
            }
            let hub = v(wx, 0.52, wz + 0.03);
            for k in 0..12 {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                m.beam(hub, v(wx + a.cos() * 0.07, 0.52 + a.sin() * 0.07, wz + 0.03), 0.006, rgb(0.8, 0.78, 0.72));
            }
            m.block(v(wx - 0.003, 0.5, wz - 0.12), v(wx + 0.003, 0.56, wz - 0.03), rgb(0.8, 0.78, 0.72)); // vane
            m.cylinder(wx + 0.1, wz + 0.02, 0.0, 0.05, 0.04, 10, wood, with(rgb(0.2, 0.32, 0.4), mat::WATER)); // tank
        }
        0 | 1 => {
            // A woodpile and the well's hand pump.
            m.block(v(-0.42, 0.0, -0.36), v(-0.2, 0.05, -0.3), DARK_WOOD);
            m.cylinder(-0.3, -0.18, 0.0, 0.03, 0.03, 8, STONE, STONE);
            m.block(v(-0.305, 0.03, -0.185), v(-0.295, 0.08, -0.175), IRON);
        }
        _ => {
            // Tractor shed: open-fronted, a lean-to roof.
            let tin = with(rgb(0.55, 0.55, 0.55), mat::METAL);
            m.block(v(-0.44, 0.0, -0.44), v(-0.42, 0.13, -0.18), WOOD);
            m.block(v(-0.2, 0.0, -0.44), v(-0.18, 0.13, -0.18), WOOD);
            m.block(v(-0.44, 0.0, -0.44), v(-0.18, 0.15, -0.42), WOOD);
            m.quad_out(v(-0.46, 0.16, -0.46), v(-0.16, 0.16, -0.46), v(-0.16, 0.12, -0.16), v(-0.46, 0.12, -0.16), tin, v(-0.3, 0.0, -0.3));
        }
    }
    if era >= 1 {
        let (sx, sz) = (0.41, 0.18);
        let side = if era == 1 { with(rgb(0.58, 0.46, 0.32), mat::PLANKS) } else { CONCRETE };
        m.cylinder(sx, sz, 0.0, 0.46, 0.065, 12, side, side);
        if era == 1 {
            for y in [0.1, 0.22, 0.34] {
                m.cylinder(sx, sz, y, y + 0.008, 0.067, 12, IRON, IRON);
            }
        }
        m.cone(sx, sz, 0.46, 0.52, 0.07, 12, with(rgb(0.45, 0.45, 0.46), mat::METAL));
    }
    // A kitchen garden fence and a few hens' worth of yard.
    let fence = with(rgb(0.85, 0.83, 0.78), mat::PAINT);
    m.block(v(-0.46, 0.0, 0.46), v(-0.1, 0.035, 0.465), fence);
}

/// Rows of corn plants across the tile (rows along Z): each plant a stalk
/// and a few drooping leaves, a tassel on top.
fn crop_rows(m: &mut Mesh, ripe: u8) {
    let c = if ripe == 0 { rgb(0.30, 0.52, 0.20) } else { rgb(0.70, 0.62, 0.36) };
    let leaf = with(c, mat::FOLIAGE);
    let tassel = with(if ripe == 0 { rgb(0.70, 0.66, 0.36) } else { rgb(0.55, 0.45, 0.28) }, mat::FOLIAGE);
    let mut seed = 17u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 8) as f32 / 16_777_216.0
    };
    for k in 0..8 {
        let x = -0.42 + 0.12 * k as f32;
        for p in 0..14 {
            let z = -0.45 + 0.065 * p as f32 + 0.02 * rnd();
            let px = x + 0.012 * (rnd() - 0.5);
            let h = 0.075 + 0.02 * rnd();
            let shade = 0.85 + 0.2 * rnd();
            let col = darken(leaf, shade);
            m.beam(v(px, 0.0, z), v(px, h, z), 0.0035, col);
            for l in 0..3 {
                let a = rnd() * std::f32::consts::TAU;
                let y = h * (0.35 + 0.2 * l as f32);
                let (dx, dz) = (a.cos() * 0.03, a.sin() * 0.03);
                let base = v(px, y, z);
                let tip = v(px + dx, y - 0.012, z + dz);
                let side = v(-a.sin() * 0.006, 0.0, a.cos() * 0.006);
                let mid = v(px + dx * 0.5 + side[0], y + 0.008, z + dz * 0.5 + side[2]);
                let mid2 = v(px + dx * 0.5 - side[0], y + 0.008, z + dz * 0.5 - side[2]);
                m.tri_out(base, mid, tip, col, v(px, y - 1.0, z));
                m.tri_out(base, mid2, tip, col, v(px, y - 1.0, z));
            }
            m.beam(v(px, h, z), v(px, h + 0.014, z), 0.003, tassel);
        }
    }
}

fn sheaf(m: &mut Mesh) {
    let straw = rgb(0.84, 0.72, 0.42);
    for (k, a) in [0.0f32, 1.6, 3.2, 4.7].into_iter().enumerate() {
        let (dx, dz) = (a.cos() * 0.012, a.sin() * 0.012);
        m.beam(v(dx * 2.0, 0.0, dz * 2.0), v(dx * 0.3, 0.07, dz * 0.3), 0.011 + 0.001 * k as f32, darken(straw, 0.9 + 0.03 * k as f32));
    }
    m.cone(0.0, 0.0, 0.06, 0.09, 0.018, 6, straw);
}

fn cow(m: &mut Mesh, k: u8) {
    let (coat, patch) = if k == 0 { (rgb(0.92, 0.91, 0.88), rgb(0.12, 0.12, 0.12)) } else { (rgb(0.58, 0.38, 0.22), rgb(0.46, 0.29, 0.17)) };
    // A deep, barrel body on short legs, the head carried low.
    m.lump(v(0.0, 0.042, 0.0), [0.026, 0.024, 0.045], 70 + k as u32, coat);
    if k == 0 {
        m.lump(v(0.012, 0.05, 0.012), [0.017, 0.017, 0.02], 75, patch);
        m.lump(v(-0.014, 0.046, -0.02), [0.014, 0.016, 0.016], 76, patch);
    }
    for (x, z) in [(-0.014f32, -0.03f32), (0.014, -0.03), (-0.014, 0.03), (0.014, 0.03)] {
        m.beam(v(x, 0.0, z), v(x, 0.028, z), 0.0055, darken(coat, 0.8));
    }
    m.lump(v(0.0, 0.04, 0.052), [0.013, 0.014, 0.018], 77, coat); // head
    m.block(v(-0.009, 0.028, 0.064), v(0.009, 0.04, 0.073), rgb(0.82, 0.62, 0.58)); // muzzle
    for x in [-0.016f32, 0.016] {
        m.beam(v(x * 0.5, 0.05, 0.05), v(x, 0.056, 0.048), 0.0025, rgb(0.85, 0.82, 0.74)); // horns
    }
    m.beam(v(0.0, 0.05, -0.044), v(0.0, 0.02, -0.05), 0.002, darken(coat, 0.6)); // tail
}

/// A plough team: two horses and a ploughman, or a tractor; heading +Z.
fn farm_team(m: &mut Mesh, k: u8) {
    let iron = with(rgb(0.25, 0.25, 0.26), mat::METAL);
    if k != TRACTOR {
        // The pair half a stride apart.
        let g = gait(k);
        horse(m, -0.03, 0.1, rgb(0.40, 0.26, 0.16), g);
        horse(m, 0.03, 0.1, rgb(0.28, 0.2, 0.14), g.map(|p| (p + 0.5).fract()));
        m.beam(v(0.0, 0.07, 0.02), v(0.0, 0.03, -0.1), 0.004, WOOD);
        m.beam(v(0.0, 0.03, -0.1), v(0.0, 0.0, -0.13), 0.006, iron); // share
        m.beam(v(-0.015, 0.06, -0.15), v(0.0, 0.03, -0.1), 0.003, WOOD); // handles
        m.beam(v(0.015, 0.06, -0.15), v(0.0, 0.03, -0.1), 0.003, WOOD);
        driver(m, 0.0, 0.0, -0.18, rgb(0.3, 0.32, 0.4));
    } else {
        let body = with(rgb(0.42, 0.44, 0.46), mat::PAINT);
        let red = with(rgb(0.68, 0.18, 0.12), mat::PAINT);
        m.cuboid(v(-0.022, 0.035, -0.02), v(0.022, 0.07, 0.09), body, body); // engine and tank
        m.block(v(-0.024, 0.03, 0.085), v(0.024, 0.075, 0.095), darken(body, 0.6)); // radiator
        m.cylinder(0.0, 0.06, 0.07, 0.1, 0.005, 6, IRON, IRON); // exhaust
        m.block(v(-0.02, 0.07, -0.04), v(0.02, 0.078, -0.01), IRON); // seat
        for x in [-0.045f32, 0.045] {
            m.cylinder_x(x - 0.012, x + 0.012, 0.045, -0.03, 0.045, 12, iron, red);
        }
        for x in [-0.03f32, 0.03] {
            m.cylinder_x(x - 0.008, x + 0.008, 0.025, 0.07, 0.025, 10, iron, red);
        }
        driver(m, 0.0, 0.03, -0.035, rgb(0.3, 0.32, 0.4));
        m.beam(v(0.0, 0.03, -0.06), v(0.0, 0.01, -0.13), 0.004, iron);
        m.block(v(-0.05, 0.0, -0.15), v(0.05, 0.02, -0.13), iron); // disc harrow
    }
}

fn flame(m: &mut Mesh) {
    // Organic multi-tongued 3D fire cluster: smooth-normal teardrop flames
    // curved into licking tongues (animated with Fresnel edge-softening & 3D
    // turbulence by `flame.gdshader`).
    let start = m.positions.len();
    let mut tongue = |ox: f32, oz: f32, rad: f32, height: f32, lean_x: f32, lean_z: f32| {
        const SEGS: usize = 12;
        let rings: [(f32, f32, Rgba); 7] = [
            (0.00, 0.52, rgb(1.00, 0.86, 0.34)),
            (0.14, 0.96, rgb(1.00, 0.72, 0.18)),
            (0.32, 1.00, rgb(1.00, 0.48, 0.06)),
            (0.52, 0.78, rgb(0.98, 0.28, 0.02)),
            (0.72, 0.48, rgb(0.88, 0.12, 0.01)),
            (0.88, 0.20, rgb(0.74, 0.05, 0.01)),
            (1.00, 0.02, rgb(0.55, 0.02, 0.00)),
        ];
        let mut prev_ring: Option<Vec<V3>> = None;
        let mut prev_col = rings[0].2;
        for &(fy, fr, col) in &rings {
            let y = fy * height;
            let r = rad * fr;
            // Gentle S-curve sway along height so each tongue looks fluid and organic.
            let curl = (fy * std::f32::consts::PI).sin() * 0.35;
            let cx = ox + lean_x * (fy * fy + curl * 0.25);
            let cz = oz + lean_z * (fy * fy - curl * 0.20);
            let mut ring = Vec::with_capacity(SEGS);
            for s in 0..SEGS {
                let a = s as f32 / SEGS as f32 * std::f32::consts::TAU;
                let ripple = 1.0 + 0.12 * (a * 3.0 + fy * 5.0).sin() + 0.06 * (a * 5.0 - fy * 3.0).cos();
                ring.push(v(cx + a.cos() * r * ripple, y, cz + a.sin() * r * ripple));
            }
            if let Some(pr) = prev_ring {
                let center = v(cx, y - 0.04, cz);
                for s in 0..SEGS {
                    let s2 = (s + 1) % SEGS;
                    let mid_col = mix(prev_col, col, 0.5);
                    m.quad_out(pr[s], pr[s2], ring[s2], ring[s], mid_col, center);
                }
            }
            prev_ring = Some(ring);
            prev_col = col;
        }
    };
    // Tall central roaring tongue + three curling flanking licks.
    tongue(0.0, 0.0, 0.135, 0.44, 0.025, -0.02);
    tongue(0.062, 0.032, 0.088, 0.34, 0.055, 0.032);
    tongue(-0.058, 0.038, 0.084, 0.30, -0.048, 0.038);
    tongue(0.008, -0.060, 0.080, 0.27, -0.022, -0.052);
    m.smooth_normals_range(start, 0.05);
}

/// Parabolic firefighting water stream arching from `(0, 0, 0)` out to `(0, 0.25, 1.0)` along `+Z`.
fn water_jet(m: &mut Mesh) {
    let start = m.positions.len();
    const STEPS: usize = 12;
    const SEGS: usize = 8;
    let mut prev: Option<Vec<V3>> = None;
    for k in 0..=STEPS {
        let t = k as f32 / STEPS as f32;
        let z = t;
        // High-pressure parabolic hose arc rising smoothly to the target!
        let y = 0.42 * t - 0.18 * t * t;
        // Sleek pressurized stream near nozzle, fanning gently into foamy mist spray near impact.
        let r = 0.008 + 0.017 * t * t;
        let col = mix(rgb(0.68, 0.88, 1.0), rgb(0.95, 0.98, 1.0), t);
        let mut ring = Vec::with_capacity(SEGS);
        for s in 0..SEGS {
            let a = s as f32 / SEGS as f32 * std::f32::consts::TAU;
            ring.push(v(a.cos() * r, y + a.sin() * r, z));
        }
        if let Some(pr) = prev {
            let center = v(0.0, y, z - 0.05);
            for s in 0..SEGS {
                let s2 = (s + 1) % SEGS;
                m.quad_out(pr[s], pr[s2], ring[s2], ring[s], col, center);
            }
        }
        prev = Some(ring);
    }
    m.smooth_normals_range(start, 0.05);
}

/// Glowing HDR emergency beacon halo (`0 = crimson red`, `1 = electric blue`).
fn siren_flash(m: &mut Mesh, kind: u8) {
    let col = if kind == 0 { rgb(1.0, 0.14, 0.10) } else { rgb(0.14, 0.54, 1.0) };
    let core = if kind == 0 { rgb(1.0, 0.65, 0.55) } else { rgb(0.68, 0.88, 1.0) };
    m.blob(v(0.0, 0.0, 0.0), v(0.032, 0.024, 0.032), col);
    m.blob(v(0.0, 0.0, 0.0), v(0.016, 0.014, 0.016), core);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_garage_drive_runs_down_a_clear_side_yard() {
        // Kyle: "some of the homes with garages the garage has the garden
        // right on the garage. looks like maybe a bush as well". A house
        // with a garage out back is drawn with nothing standing where its
        // drive runs (a fence or bed across it cut back to either side),
        // and none of the house itself taken for it.
        let (mut with, mut own) = (0, 0);
        for m in Model::all() {
            let Some(h) = Home::of(m) else { continue };
            let Some(x) = drive_x(h) else {
                own += h.model().build().own_parking as usize;
                continue;
            };
            with += 1;
            assert!((DRIVE_X[0]..=DRIVE_X[1]).contains(&x.abs()), "{h:?}: {x}");
            let mesh = Model::Driven(h).build();
            let dw = DRIVE_HALF[1] + 0.005;
            for t in mesh.indices.chunks(3) {
                let p: Vec<V3> = t.iter().map(|&i| mesh.positions[i as usize]).collect();
                let (lo, hi) = (p.iter().map(|q| q[0]).fold(9.0, f32::min), p.iter().map(|q| q[0]).fold(-9.0, f32::max));
                let top = p.iter().map(|q| q[1]).fold(0.0, f32::max);
                let z = p.iter().map(|q| q[2]).sum::<f32>() / 3.0;
                assert!(!(hi > x - dw && lo < x + dw && z > -0.5 && z < 0.5 && top > 0.003), "{h:?}: something stands on its drive at {x}: {p:?}");
            }
            // None of the house: no wall or roof left out, and its
            // chimneys where they were.
            assert!(!mesh.cleared.iter().any(homes::is_house), "{h:?}: {:?}", mesh.cleared);
            let whole = h.model().build();
            assert_eq!(mesh.smoke.iter().map(|s| s.1).collect::<Vec<_>>(), whole.smoke.iter().map(|s| s.1).collect::<Vec<_>>(), "{h:?}");
        }
        // Every rail-era cottage and streetcar-suburb house has room, and
        // those that don't are mostly houses with their own garage, carport
        // or drive.
        for v in 0..BUILDING_VARIANTS {
            for l in 1..=3 {
                assert!(drive_x(Home::Cottage(v, l)).is_some() && drive_x(Home::Suburban(v, l)).is_some());
            }
        }
        assert!(with >= 90 && own >= 90, "{with} with a drive, {own} with their own parking");
    }

    #[test]
    fn works_smoke_from_the_top_of_a_stack() {
        for model in Model::all() {
            let works = matches!(model, Model::Mill(..) | Model::Factory(..) | Model::Wide(2 | 3, ..) | Model::SteelWorks);
            let m = model.build();
            assert!(!works || !m.smoke.is_empty(), "{model:?} has no stack");
            for &(_, p) in &m.smoke {
                // Something of the mesh lies just under it (the stack's
                // rim), and nothing far above it.
                let near = m.positions.iter().any(|q| (q[0] - p[0]).abs() < 0.08 && (q[2] - p[2]).abs() < 0.08 && (p[1] - q[1]).abs() < 0.04);
                assert!(near, "{model:?}: smoke at {p:?} isn't on a chimney");
            }
        }
    }

    #[test]
    fn no_window_covers_a_door() {
        let mut fixed = Vec::new();
        for model in Model::all() {
            let m = model.build();
            for (o, r) in &m.panes {
                assert!(r.start == r.end || !m.doors.iter().any(|d| d.meets(o)), "{model:?}: a window over a door");
            }
            if m.panes_dropped > 0 {
                fixed.push(format!("{model:?} {}", m.panes_dropped));
            }
        }
        eprintln!("{} models had windows where their doors are: {}", fixed.len(), fixed.join(", "));
    }

    #[test]
    fn every_model_builds_with_sane_geometry() {
        for model in Model::all() {
            let m = model.build();
            assert!(m.triangle_count() > 4, "{model:?} is empty");
            assert_eq!(m.positions.len(), m.normals.len());
            assert_eq!(m.positions.len(), m.colors.len());
            assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
            for n in &m.normals {
                assert!(
                    (dot(*n, *n) - 1.0).abs() < 1e-3,
                    "{model:?} has a bad normal"
                );
            }
            let (lo, hi) = m.bounds();
            if matches!(model, Model::Ship(_) | Model::Plane(..) | Model::EngineShed(_) | Model::WaterJet | Model::SirenFlash(_) | Model::Site(_) | Model::Toy(_) | Model::Dock(_)) {
                continue; // a vessel, or over the end of a line: not a building on a lot
            }
            let reach = match model {
                Model::Port(_) => 0.8, // the crane's jib over the quay
                Model::Jetty(_) => 1.05,
                _ => 0.5,
            };
            // A merged building spans two lots along X.
            let half = if matches!(model, Model::Wide(..)) || matches!(model, Model::Tower(_, _, 4..) | Model::Office(_, _, 4..)) { 1.0 } else { 0.5 };
            assert!(
                lo[0] >= -half && hi[0] <= half,
                "{model:?} too wide: {lo:?} {hi:?}"
            );
            assert!(
                lo[2] >= -0.5 && hi[2] <= reach,
                "{model:?} too deep: {lo:?} {hi:?}"
            );
            // A jetty's piles and a quay's wall stand in the water.
            let floor = match model {
                Model::Jetty(_) => -1.01,
                Model::Grounds(GROUNDS_QUAY) | Model::DockBerth(_) => -0.61,
                _ => -0.31,
            };
            assert!(lo[1] >= floor, "{model:?} sinks: {lo:?}");
        }
    }

    #[test]
    fn faces_point_outward() {
        // For a closed convex box every normal points away from its centre.
        let mut m = Mesh::new();
        m.cuboid(
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            rgb(1.0, 1.0, 1.0),
            rgb(1.0, 1.0, 1.0),
        );
        for t in m.indices.chunks(3) {
            let c = scale(
                add(
                    add(m.positions[t[0] as usize], m.positions[t[1] as usize]),
                    m.positions[t[2] as usize],
                ),
                1.0 / 3.0,
            );
            let n = m.normals[t[0] as usize];
            assert!(dot(n, sub(c, [0.5, 0.5, 0.5])) > 0.0);
            // and the winding agrees with the normal (counter-clockwise from outside)
            let w = cross(
                sub(m.positions[t[1] as usize], m.positions[t[0] as usize]),
                sub(m.positions[t[2] as usize], m.positions[t[0] as usize]),
            );
            assert!(dot(w, n) > 0.0);
        }
    }

    #[test]
    fn a_walking_horse_keeps_two_hooves_down_and_none_slides() {
        let n = 400;
        for k in 0..n {
            let p = k as f32 / n as f32;
            let down = LEGS.iter().filter(|l| hoof(p, l.2).1 == 0.0).count();
            assert!((2..=3).contains(&down), "{down} hooves down at {p}");
            // A hoof that stays down goes back as far as the horse goes on.
            let p2 = p + 1.0 / n as f32;
            for l in LEGS {
                let ((z1, y1), (z2, y2)) = (hoof(p, l.2), hoof(p2, l.2));
                if y1 == 0.0 && y2 == 0.0 {
                    let slide = (z2 - z1) + HORSE_STEP / n as f32;
                    assert!(slide.abs() < 1e-5, "the hoof stepping at {} slides {slide} at {p}", l.2);
                }
            }
        }
        // Frames of the walk differ from each other and from standing.
        let feet = |m: Model| m.build().positions.iter().filter(|q| q[1] < 0.02).map(|q| [(q[0] * 1e4) as i32, (q[1] * 1e4) as i32, (q[2] * 1e4) as i32]).collect::<Vec<_>>();
        let all: Vec<Vec<[i32; 3]>> = (0..=HORSE_FRAMES).map(|f| feet(Model::Wagon(f))).collect();
        for a in 0..all.len() {
            for b in a + 1..all.len() {
                assert_ne!(all[a], all[b], "frames {a} and {b} have the same feet");
            }
        }
        assert_eq!(horse_frame(3.2, false), HORSE_FRAMES);
        assert_eq!(horse_frame(3.25, true), 2);
    }

    #[test]
    fn model_ids_are_unique() {
        let all = Model::all();
        for (k, m) in all.iter().enumerate() {
            assert_eq!(m.id(), k);
        }
    }
}

// ---------------------------------------------------------------- later styles
//
// The motor-age kinds (house, apartments, store, works) rebuilt in the look
// of later decades. Style 0: 1940s-50s (Cape Cods and ranches, red-brick
// garden flats, drive-ins with pylon signs, sawtooth plants). Style 1:
// 1960s-70s (split-levels in brown and harvest gold, concrete slab towers,
// strip malls with mansard fascias, metal-clad plants). Style 2: 1980s-90s
// (vinyl-sided houses with big garage doors, stucco garden apartments under
// gables, beige big boxes, mirrored-glass office parks). Style 3: 2000s-10s
// (flat-roofed boxes and townhouses, colourful five-over-ones on shopfronts,
// glass storefronts with planters, white distribution sheds and glass
// campuses).

/// Variants of each later-style model.
pub const LATER_VARIANTS: u8 = 6;
/// Later styles (1940s-50s, 1960s-70s, 1980s-90s, 2000s-10s).
pub const LATER_STYLES: u8 = 4;

const PASTELS: [Rgba; 4] = [
    with([0.72, 0.88, 0.80, 1.0], mat::SIDING),
    with([0.95, 0.80, 0.80, 1.0], mat::SIDING),
    with([0.96, 0.92, 0.70, 1.0], mat::SIDING),
    with([0.74, 0.84, 0.94, 1.0], mat::SIDING),
];
const SEVENTIES: [Rgba; 4] = [
    with([0.52, 0.38, 0.24, 1.0], mat::PLANKS),
    with([0.62, 0.58, 0.32, 1.0], mat::SIDING),
    with([0.80, 0.62, 0.30, 1.0], mat::SIDING),
    with([0.70, 0.60, 0.48, 1.0], mat::SIDING),
];
const VINYL: [Rgba; 4] = [
    with([0.88, 0.84, 0.74, 1.0], mat::SIDING),
    with([0.80, 0.80, 0.78, 1.0], mat::SIDING),
    with([0.74, 0.80, 0.82, 1.0], mat::SIDING),
    with([0.86, 0.80, 0.68, 1.0], mat::SIDING),
];
const PANELS: [Rgba; 4] = [
    with([0.92, 0.92, 0.90, 1.0], mat::STUCCO),
    with([0.24, 0.25, 0.27, 1.0], mat::METAL),
    with([0.70, 0.50, 0.32, 1.0], mat::PLANKS),
    with([0.56, 0.64, 0.68, 1.0], mat::METAL),
];
const POP: [Rgba; 4] = [
    [0.86, 0.42, 0.22, 1.0],
    [0.20, 0.56, 0.62, 1.0],
    [0.90, 0.74, 0.22, 1.0],
    [0.50, 0.66, 0.34, 1.0],
];
const MIRROR: Rgba = with([0.30, 0.42, 0.50, 1.0], mat::GLASS);
const LAWN: Rgba = with([0.30, 0.52, 0.26, 1.0], mat::GRASS);
const LOT: Rgba = with([0.30, 0.30, 0.31, 1.0], mat::ASPHALT);

const LOT_CAR_PAINT: [Rgba; 12] = [
    with([0.72, 0.14, 0.14, 1.0], mat::PAINT),
    with([0.16, 0.30, 0.56, 1.0], mat::PAINT),
    with([0.84, 0.85, 0.86, 1.0], mat::PAINT),
    with([0.16, 0.38, 0.26, 1.0], mat::PAINT),
    with([0.88, 0.74, 0.24, 1.0], mat::PAINT),
    with([0.24, 0.54, 0.56, 1.0], mat::PAINT),
    with([0.48, 0.14, 0.20, 1.0], mat::PAINT),
    with([0.82, 0.42, 0.16, 1.0], mat::PAINT),
    with([0.46, 0.48, 0.52, 1.0], mat::PAINT),
    with([0.78, 0.72, 0.58, 1.0], mat::PAINT),
    with([0.12, 0.13, 0.15, 1.0], mat::PAINT),
    with([0.42, 0.58, 0.76, 1.0], mat::PAINT),
];

fn later_car(m: &mut Mesh, x: f32, z: f32, along_z: bool, k: u8) {
    m.own_parking = true;
    let paint = LOT_CAR_PAINT[(k as usize * 5 + 3) % LOT_CAR_PAINT.len()];
    // Compact & sedan profiles match road `motor::car` scale while fitting neatly
    // inside single-plot residential driveways without clipping garages or lot edges.
    let style = if k % 3 == 0 { motor::PARKED_SEDAN } else { motor::PARKED_COMPACT };
    let yaw = if along_z {
        if k % 2 == 0 { 0.0 } else { std::f32::consts::PI }
    } else if k % 2 == 0 {
        std::f32::consts::FRAC_PI_2
    } else {
        -std::f32::consts::FRAC_PI_2
    };
    m.append(&motor::parked_car(style, paint), yaw, v(x, 0.010, z));
}

/// The glass of a car, parked or on the move: dark reflective automotive
/// glazing, not lit up at night like a building window.
const CAR_GLASS: Rgba = with([0.10, 0.14, 0.20, 1.0], mat::CARGLASS);

/// A painted parking lot with true-scale cars along the front (z from z0 to 0.49).
/// Deep aprons (`0.49 - z0 >= 0.29`) get perpendicular nose-in stalls with wheel
/// stops; narrower front strips get parallel kerbside bays so cars stay inside the lot.
fn later_lot(m: &mut Mesh, x0: f32, x1: f32, z0: f32, cars: u8, seed: u8) {
    m.own_parking = true;
    m.pad(x0, z0, x1, 0.49, 0.006, LOT);
    let w = x1 - x0;
    let depth = 0.49 - z0;
    let stripe = with([0.92, 0.92, 0.88, 1.0], mat::PAINT);
    let stop = with([0.78, 0.77, 0.74, 1.0], mat::CONCRETE);
    if depth >= 0.29 {
        let n = ((w - 0.04) / 0.185).floor().max(1.0) as usize;
        let pitch = (w - 0.04) / n as f32;
        let zc = (z0 + 0.155).min(0.355);
        for k in 0..=n {
            let sx = x0 + 0.02 + pitch * k as f32;
            m.pad(sx - 0.0025, zc - 0.125, sx + 0.0025, zc + 0.125, 0.008, stripe);
        }
        let mut placed = 0u8;
        for k in 0..n {
            let x = x0 + 0.02 + pitch * (k as f32 + 0.5);
            m.block(v(x - 0.045, 0.006, zc - 0.115), v(x + 0.045, 0.017, zc - 0.098), stop);
            if (k as u8 + seed) % 3 != 1 && placed < cars {
                let paint = LOT_CAR_PAINT[((k as u8 + seed) as usize * 5 + 3) % LOT_CAR_PAINT.len()];
                let style = ((k as u8).wrapping_add(seed)) % 4;
                let yaw = if (k as u8 + seed) % 2 == 0 { 0.0 } else { std::f32::consts::PI };
                m.append(&motor::parked_car(style, paint), yaw, v(x, 0.010, zc));
                placed += 1;
            }
        }
    } else {
        let n = ((w - 0.04) / 0.30).floor().max(1.0) as usize;
        let pitch = (w - 0.04) / n as f32;
        let zc = (0.5 * (z0 + 0.48)).clamp(z0 + 0.062, 0.432);
        for k in 0..=n {
            let sx = x0 + 0.02 + pitch * k as f32;
            m.pad(sx - 0.0025, zc - 0.056, sx + 0.0025, zc + 0.056, 0.008, stripe);
        }
        let mut placed = 0u8;
        for k in 0..n {
            let x = x0 + 0.02 + pitch * (k as f32 + 0.5);
            if ((k as u8 + seed) % 3 != 2 || n <= 2) && placed < cars {
                later_car(m, x, zc, false, (k as u8).wrapping_add(seed));
                placed += 1;
            }
        }
    }
}

/// Houses by later style.
fn later_house(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let l = lvl as f32;
    m.pad(-0.48, 0.2, 0.48, 0.48, 0.004, LAWN);
    if var >= 3 {
        later_house_alt(m, s, var, lvl);
        return;
    }
    match s {
        0 => {
            let wall = PASTELS[(var + lvl) as usize % 4];
            let roof = HOUSE_ROOFS[(var as usize + 2) % 4];
            if var == 0 && lvl < 3 {
                // Cape Cod: a steep little gable and two dormers.
                let (x0, x1, z0, z1) = (-0.22, 0.16, -0.12, 0.12);
                m.cuboid(v(x0, 0.0, z0), v(x1, 0.17, z1), wall, wall);
                m.windows(v(x0, 0.0, z0), v(x1, 0.17, z1), 1, 3, 2, WINDOW);
                m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, 0.17, 0.17, false, roof, wall);
                for x in [-0.12, 0.06] {
                    m.cuboid(v(x - 0.035, 0.2, 0.0), v(x + 0.035, 0.27, 0.09), wall, wall);
                    m.gable(x - 0.045, 0.0, x + 0.045, 0.1, 0.27, 0.04, true, roof, wall);
                }
                door(m, -0.03, z1, 0.05, 0.12, POP[var as usize % 4]);
                m.pad(0.24, -0.05, 0.38, 0.48, 0.006, CONCRETE);
            } else {
                // Ranch: long and low, a picture window, a carport.
                let w = 0.22 + 0.03 * l;
                let (x0, x1, z0, z1) = (-w, w - 0.1, -0.14, 0.12);
                m.cuboid(v(x0, 0.0, z0), v(x1, 0.15, z1), wall, wall);
                m.block(v(x0 + 0.04, 0.05, z1), v(x0 + 0.2, 0.12, z1 + 0.006), WINDOW);
                m.windows(v(x0 + 0.24, 0.0, z0), v(x1, 0.15, z1), 1, 2, 2, WINDOW);
                m.hip(x0 - 0.03, z0 - 0.04, x1 + 0.03, z1 + 0.04, 0.15, 0.07, roof);
                door(m, x0 + 0.23, z1, 0.045, 0.11, POP[(var + 1) as usize % 4]);
                let cx = x1 + 0.03;
                if lvl >= 2 {
                    m.block(v(cx, 0.145, -0.1), v(cx + 0.2, 0.16, 0.16), TRIM);
                    for (px, pz) in [(cx + 0.18, -0.08), (cx + 0.18, 0.14)] {
                        m.block(v(px, 0.0, pz), v(px + 0.012, 0.145, pz + 0.012), TRIM);
                    }
                }
                m.pad(cx, -0.1, cx + 0.18, 0.48, 0.006, CONCRETE);
                later_car(m, cx + 0.09, 0.05, true, var + lvl);
                m.block(v(0.28, 0.0, 0.36), v(0.3, 0.06, 0.37), TRIM); // mailbox
            }
            tree(m, var, -0.38, -0.36, 0.7);
        }
        1 => {
            // Split-level: a low wing and a raised wing half a storey up.
            let wall = SEVENTIES[(var + lvl) as usize % 4];
            let roof = HOUSE_ROOFS[(var as usize + 1) % 4];
            let stone = STONE;
            let (x0, xm, x1) = (-0.36, -0.06, 0.2 + 0.03 * l);
            m.cuboid(v(x0, 0.0, -0.14), v(xm, 0.15, 0.14), wall, wall);
            m.block(v(x0, 0.0, 0.14), v(xm, 0.07, 0.146), stone);
            m.windows(v(x0, 0.0, -0.14), v(xm, 0.15, 0.14), 1, 2, 2, WINDOW);
            m.gable(x0 - 0.02, -0.16, xm, 0.16, 0.15, 0.05, false, roof, wall);
            m.cuboid(v(xm, 0.0, -0.16), v(x1, 0.25, 0.12), wall, wall);
            m.windows(v(xm, 0.12, -0.16), v(x1, 0.25, 0.12), 1, 2, 2, WINDOW);
            m.gable(xm, -0.18, x1 + 0.02, 0.14, 0.25, 0.05, false, roof, wall);
            // Double garage under the raised wing.
            m.block(v(xm + 0.03, 0.0, 0.12), v(x1 - 0.03, 0.1, 0.126), mix(wall, DARK_WOOD, 0.5));
            m.pad(xm + 0.01, 0.12, x1 + 0.01, 0.48, 0.006, CONCRETE);
            later_car(m, xm + 0.075, 0.31, true, var + 2);
            if lvl >= 2 {
                later_car(m, x1 - 0.065, 0.31, true, var + 3);
            }
            door(m, -0.2, 0.14, 0.045, 0.12, POP[2]);
            if lvl == 3 {
                m.block(v(x0 - 0.1, 0.0, -0.42), v(x0 + 0.12, 0.01, -0.24), with([0.35, 0.70, 0.85, 1.0], mat::GLASS)); // pool
            }
            tree(m, var.wrapping_add(2), 0.38, -0.36, 0.8);
        }
        2 => {
            // 1980s-90s suburban colonial/cross-gable with varied era siding & brick palettes.
            const SUBURB80: [Rgba; 6] = [
                with([0.88, 0.84, 0.74, 1.0], mat::SIDING),
                with([0.74, 0.80, 0.84, 1.0], mat::SIDING),
                with([0.64, 0.34, 0.28, 1.0], mat::BRICK),
                with([0.74, 0.78, 0.70, 1.0], mat::SIDING),
                with([0.86, 0.80, 0.66, 1.0], mat::STUCCO),
                with([0.52, 0.56, 0.62, 1.0], mat::SIDING),
            ];
            let wall = SUBURB80[(var as usize * 2 + lvl as usize) % SUBURB80.len()];
            let roof = HOUSE_ROOFS[(var as usize + lvl as usize) % 4];
            let h = if lvl >= 2 { 0.34 } else { 0.21 };
            let (x0, x1, z0, z1) = (-0.34, 0.08, -0.20, 0.12);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), if lvl >= 2 { 2 } else { 1 }, 3, 2, WINDOW);
            m.gable(x0 - 0.025, z0 - 0.025, x1 + 0.025, z1 + 0.025, h, 0.13, false, roof, wall);
            // A front gable over the entry, two storeys tall on a big house.
            m.cuboid(v(-0.18, 0.0, z1), v(-0.04, h, z1 + 0.06), wall, wall);
            m.gable(-0.19, z1 - 0.02, -0.03, z1 + 0.07, h, 0.11, true, roof, wall);
            m.block(v(-0.14, h * 0.55, z1 + 0.06), v(-0.08, h * 0.8, z1 + 0.066), WINDOW);
            door(m, -0.11, z1 + 0.06, 0.05, 0.12, POP[(var + 1) as usize % 4]);
            m.pad(-0.15, z1 + 0.06, -0.07, 0.48, 0.006, CONCRETE);
            // Garage forward of the house.
            let gw = if lvl >= 2 { 0.30 } else { 0.22 };
            m.cuboid(v(x1, 0.0, -0.06), v(x1 + gw, 0.16, 0.20), wall, wall);
            m.gable(x1, -0.08, x1 + gw + 0.01, 0.22, 0.16, 0.075, true, roof, wall);
            m.block(v(x1 + 0.03, 0.0, 0.20), v(x1 + gw - 0.03, 0.115, 0.206), TRIM);
            m.pad(x1 + 0.02, 0.20, x1 + gw - 0.02, 0.48, 0.006, CONCRETE);
            later_car(m, x1 + gw * 0.5, 0.35, true, var + lvl + 1);
            tree(m, var, -0.4, 0.36, 0.55);
            tree(m, var.wrapping_add(3), 0.4, -0.38, 0.7);
        }
        _ => {
            // Contemporary architectural box in varied stucco/charcoal/cedar/slate panels, or townhomes.
            if var == 2 || lvl == 3 {
                let n = 3;
                for k in 0..n {
                    let x0 = -0.42 + 0.28 * k as f32;
                    let wall = PANELS[(k + var as usize) % 4];
                    let h = 0.3 + 0.04 * ((k + var as usize) % 2) as f32;
                    m.cuboid(v(x0, 0.0, -0.2), v(x0 + 0.27, h, 0.12), wall, TAR);
                    m.block(v(x0 + 0.03, 0.13, 0.12), v(x0 + 0.24, h - 0.03, 0.126), WINDOW);
                    door(m, x0 + 0.08, 0.12, 0.045, 0.11, POP[k % 4]);
                    m.block(v(x0 + 0.15, 0.0, 0.12), v(x0 + 0.25, 0.06, 0.2), LAWN); // planter
                }
                for k in 0..2 {
                    m.block(v(-0.3 + 0.3 * k as f32, 0.0, 0.38), v(-0.29 + 0.3 * k as f32, 0.06, 0.4), IRON); // bike rack
                }
            } else {
                let lower = PANELS[(var as usize) % 4];
                let upper = PANELS[(var as usize + 2) % 4];
                m.cuboid(v(-0.34, 0.0, -0.18), v(0.10, 0.18, 0.14), lower, TAR);
                m.cuboid(v(-0.16, 0.18, -0.22), v(0.24, 0.34, 0.18), upper, TAR);
                m.block(v(-0.31, 0.03, 0.14), v(-0.04, 0.15, 0.146), WINDOW);
                m.block(v(-0.12, 0.21, 0.18), v(0.20, 0.31, 0.186), WINDOW);
                door(m, 0.02, 0.14, 0.05, 0.12, POP[(var + 1) as usize % 4]);
                m.pad(-0.02, 0.14, 0.06, 0.48, 0.006, CONCRETE);
                m.pad(0.12, -0.10, 0.30, 0.48, 0.006, CONCRETE);
                later_car(m, 0.21, 0.30, true, var + 1);
                m.block(v(0.22, 0.34, -0.18), v(0.23, 0.35, 0.14), TRIM);
                // Solar panels on the roof.
                m.block(v(-0.12, 0.345, -0.18), v(0.08, 0.355, 0.0), with([0.12, 0.16, 0.28, 1.0], mat::GLASS));
            }
            tree(m, var, -0.4, -0.38, 0.65);
        }
    }
}

/// Apartments by later style.
fn later_block(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let fh = 0.17;
    match s {
        0 => {
            // Red-brick garden apartments with iron balconies.
            let floors = 1 + lvl as usize;
            let h = fh * floors as f32;
            let wall = BRICKS[var as usize % 4];
            let (x0, z0, x1, z1) = (-0.42, -0.3, 0.42, 0.18);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, TAR);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 6, 3, WINDOW);
            for f in 1..floors {
                for x in [-0.28, 0.0, 0.28] {
                    m.block(v(x - 0.08, fh * f as f32, z1), v(x + 0.08, fh * f as f32 + 0.012, z1 + 0.06), CONCRETE);
                    m.block(v(x - 0.08, fh * f as f32 + 0.012, z1 + 0.055), v(x + 0.08, fh * f as f32 + 0.05, z1 + 0.06), IRON);
                }
            }
            m.block(v(-0.06, h, -0.02), v(0.06, h + 0.04, 0.06), wall);
            door(m, 0.0, z1, 0.08, 0.13, TRIM);
            m.pad(-0.48, 0.26, 0.48, 0.48, 0.004, LAWN);
            tree(m, var, -0.36, 0.38, 0.6);
            tree(m, var.wrapping_add(1), 0.36, 0.38, 0.6);
        }
        1 => {
            // Concrete slab tower: bands of balconies, a brown spandrel.
            let floors = 2 + 2 * lvl as usize;
            let h = fh * floors as f32;
            let band = SEVENTIES[var as usize % 4];
            let (x0, z0, x1, z1) = (-0.3, -0.22, 0.3, 0.12);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), CONCRETE, CONCRETE);
            m.windows(v(x0, fh, z0), v(x1, h, z1), floors - 1, 5, 3, WINDOW);
            for f in 1..floors {
                let y = fh * f as f32;
                m.block(v(x0, y, z1), v(x1, y + 0.03, z1 + 0.05), band);
            }
            m.block(v(x0 + 0.08, h, -0.1), v(x0 + 0.2, h + 0.08, 0.0), CONCRETE); // lift housing
            m.block(v(x0, 0.0, z1), v(x1, fh * 0.9, z1 + 0.006), MIRROR);
            later_lot(m, -0.48, 0.48, 0.24, 5, var);
        }
        2 => {
            // Stucco garden apartments under a jumble of gables.
            let floors = 2 + (lvl as usize).min(2);
            let h = fh * floors as f32;
            let wall = STUCCO[var as usize % 4];
            let roof = TERRACOTTA;
            for (x0, x1, z0, z1) in [(-0.44, -0.02, -0.32, 0.06), (0.02, 0.44, -0.24, 0.12)] {
                m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
                m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 3, 2, WINDOW);
                m.hip(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.1, roof);
                m.cuboid(v(0.5 * (x0 + x1) - 0.06, 0.0, z1), v(0.5 * (x0 + x1) + 0.06, h, z1 + 0.04), wall, wall);
                m.gable(0.5 * (x0 + x1) - 0.07, z1 - 0.03, 0.5 * (x0 + x1) + 0.07, z1 + 0.05, h, 0.08, true, roof, wall);
            }
            later_lot(m, -0.48, 0.48, 0.26, 4, var + 1);
        }
        _ => {
            // Five-over-one: shopfronts under timber-frame flats in panels.
            let floors = 2 + lvl as usize;
            let h = fh * (floors + 1) as f32;
            let (x0, z0, x1, z1) = (-0.46, -0.36, 0.46, 0.3);
            m.cuboid(v(x0, 0.0, z0), v(x1, fh, z1), DARK_WOOD, DARK_WOOD);
            m.block(v(x0 + 0.02, 0.01, z1), v(x1 - 0.02, fh - 0.03, z1 + 0.006), GLASS);
            for k in 0..4 {
                let xa = x0 + 0.23 * k as f32;
                let wall = PANELS[(k + var as usize) % 4];
                m.cuboid(v(xa, fh, z0), v(xa + 0.23, h, z1), wall, TAR);
                m.windows(v(xa, fh, z0), v(xa + 0.23, h, z1), floors, 2, 3, WINDOW);
            }
            m.block(v(-0.1, h, -0.1), v(0.2, h + 0.01, 0.1), LAWN); // roof garden
            for x in [-0.3, 0.0, 0.3] {
                tree(m, var.wrapping_add(x as u8), x, 0.42, 0.4);
            }
        }
    }
}

/// Shops by later style.
fn later_retail(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    match s {
        0 => {
            // Drive-in: low and glassy, an angled canopy, a pylon sign.
            let (x0, z0, x1, z1) = (-0.4, -0.34, 0.2 + 0.06 * lvl as f32, -0.02);
            let wall = PASTELS[var as usize % 4];
            m.cuboid(v(x0, 0.0, z0), v(x1, 0.15, z1), wall, TAR);
            rooftop_trim(m, x0, z0, x1, z1, 0.15, darken(wall, 0.82), false);
            m.block(v(x0 + 0.02, 0.02, z1), v(x1 - 0.02, 0.12, z1 + 0.006), GLASS);
            m.quad_out(v(x0 - 0.02, 0.15, z1), v(x1 + 0.02, 0.15, z1), v(x1 + 0.02, 0.19, z1 + 0.12), v(x0 - 0.02, 0.19, z1 + 0.12), POP[var as usize % 4], v(0.0, 0.0, z0));
            later_lot(m, -0.48, 0.48, 0.12, 4, var);
        }
        1 => {
            // Strip mall: a long brick row under a shingled mansard fascia.
            let n = 2 + lvl as usize;
            let (x0, x1, z0, z1) = (-0.46, 0.46, -0.4, -0.12);
            m.cuboid(v(x0, 0.0, z0), v(x1, 0.14, z1), BRICKS[3], TAR);
            m.quad_out(v(x0, 0.12, z1 + 0.04), v(x1, 0.12, z1 + 0.04), v(x1, 0.19, z1), v(x0, 0.19, z1), HOUSE_ROOFS[3], v(0.0, 0.0, z0));
            for k in 0..n {
                let xa = x0 + (x1 - x0) * k as f32 / n as f32;
                let xb = xa + (x1 - x0) / n as f32;
                m.block(v(xa + 0.02, 0.0, z1), v(xb - 0.02, 0.1, z1 + 0.006), GLASS);
                m.block(v(xa + 0.03, 0.135, z1 + 0.03), v(xb - 0.03, 0.165, z1 + 0.045), SEVENTIES[(k + var as usize) % 4]);
            }
            later_lot(m, -0.48, 0.48, 0.0, 5, var + 1);
        }
        2 => {
            // Big box: beige block, a red band, a sea of parking.
            let h = 0.2 + 0.04 * lvl as f32;
            let (x0, x1, z0, z1) = (-0.46, 0.46, -0.46, -0.06);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), STUCCO[1], TAR);
            rooftop_trim(m, x0, z0, x1, z1, h, darken(STUCCO[1], 0.82), true);
            m.block(v(x0, h - 0.05, z1), v(x1, h - 0.02, z1 + 0.006), POP[(var as usize) % 2 * 2]);
            m.cuboid(v(-0.1, 0.0, z1), v(0.1, h + 0.04, z1 + 0.04), STUCCO[2], TAR);
            m.block(v(-0.07, 0.0, z1 + 0.04), v(0.07, 0.1, z1 + 0.046), GLASS);
            m.block(v(-0.25, 0.04, z1 + 0.01), v(-0.15, 0.08, z1 + 0.04), [0.8, 0.8, 0.8, 1.0]); // carts
            later_lot(m, -0.48, 0.48, 0.04, 5, var);
        }
        _ => {
            // Glass storefronts, timber slats, planters and bikes: no parking.
            let floors = lvl as usize;
            let h = 0.17 * (floors + 1) as f32;
            let (x0, z0, x1, z1) = (-0.44, -0.36, 0.44, 0.2);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), PANELS[(var as usize + 1) % 4], TAR);
            rooftop_trim(m, x0, z0, x1, z1, h, darken(PANELS[(var as usize + 1) % 4], 0.84), true);
            m.block(v(x0 + 0.02, 0.0, z1), v(x1 - 0.02, 0.15, z1 + 0.006), GLASS);
            if floors > 0 {
                m.windows(v(x0, 0.17, z0), v(x1, h, z1), floors, 4, 3, WINDOW);
            }
            for k in 0..8 {
                let x = x0 + 0.05 + 0.11 * k as f32;
                m.block(v(x, 0.15, z1), v(x + 0.02, 0.2, z1 + 0.01), PANELS[2]);
            }
            for x in [-0.32, 0.0, 0.32] {
                m.block(v(x - 0.05, 0.0, 0.3), v(x + 0.05, 0.05, 0.36), CONCRETE);
                m.blob(v(x, 0.07, 0.33), [0.05, 0.04, 0.03], LAWN);
            }
            m.block(v(-0.2, 0.0, 0.42), v(0.2, 0.004, 0.46), POP[1]); // bike lane paint
        }
    }
}

/// Workplaces by later style.
fn later_works(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let l = lvl as f32;
    match s {
        0 => {
            // Brick plant under a sawtooth roof, a squat stack.
            let (x0, x1, z0, z1) = (-0.44, 0.44, -0.4, 0.14);
            let h = 0.18 + 0.03 * l;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), BRICKS[(var as usize + 1) % 4], TAR);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), 1, 6, 3, WINDOW);
            let n = 4;
            for k in 0..n {
                let za = z0 + (z1 - z0) * k as f32 / n as f32;
                let zb = za + (z1 - z0) / n as f32;
                m.quad_out(v(x0, h, za), v(x1, h, za), v(x1, h + 0.08, zb), v(x0, h + 0.08, zb), TAR, v(0.0, 0.0, 0.0));
                m.quad_out(v(x0, h, zb), v(x1, h, zb), v(x1, h + 0.08, zb), v(x0, h + 0.08, zb), GLASS, v(0.0, 0.0, -1.0));
            }
            m.cylinder(0.34, -0.3, h, h + 0.3 + 0.1 * l, 0.04, 8, BRICKS[1], IRON);
            m.smoke_at([0.34, h + 0.3 + 0.1 * l, -0.3]);
            later_lot(m, -0.48, 0.1, 0.24, 2, var);
        }
        1 => {
            // Corrugated metal shed with tanks and a gantry.
            let metal = PANELS[3];
            let (x0, x1, z0, z1) = (-0.44, 0.24, -0.4, 0.16);
            let h = 0.2 + 0.04 * l;
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), metal, mix(metal, TAR, 0.4));
            m.gable(x0, z0, x1, z1, h, 0.05, true, mix(metal, TAR, 0.3), metal);
            m.block(v(x0 + 0.1, 0.0, z1), v(x0 + 0.26, 0.15, z1 + 0.006), DARK_WOOD);
            for (k, z) in [-0.28, -0.08, 0.12].into_iter().enumerate().take(lvl as usize) {
                m.cylinder(0.36, z, 0.0, 0.22, 0.07, 10, TRIM, CONCRETE);
                let _ = k;
            }
            m.beam(v(0.24, 0.2, -0.3), v(0.36, 0.22, -0.28), 0.01, POP[2]);
            later_lot(m, -0.48, 0.2, 0.28, 2, var);
        }
        2 => {
            // Office park: low offices in a band of mirrored glass.
            let floors = 1 + lvl as usize;
            let h = 0.17 * floors as f32;
            let (x0, x1, z0, z1) = (-0.38, 0.38, -0.4, -0.02);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), STUCCO[0], TAR);
            for f in 0..floors {
                let y = 0.17 * f as f32;
                m.block(v(x0, y + 0.04, z1), v(x1, y + 0.14, z1 + 0.006), MIRROR);
                m.block(v(x0 - 0.006, y + 0.04, z0), v(x0, y + 0.14, z1), MIRROR);
            }
            m.cuboid(v(-0.08, 0.0, z1), v(0.08, h + 0.03, z1 + 0.05), STUCCO[2], TAR);
            m.pad(-0.4, 0.02, -0.22, 0.1, 0.004, LAWN);
            later_lot(m, -0.2, 0.48, 0.06, 4, var);
            tree(m, var, -0.32, 0.1, 0.5);
        }
        _ => {
            if var == 2 {
                // Tech campus: glass over a green roof, trees, bikes.
                let floors = 1 + lvl as usize;
                let h = 0.17 * floors as f32;
                m.cuboid(v(-0.4, 0.0, -0.36), v(0.1, h, 0.1), GLASS, LAWN);
                m.cuboid(v(0.1, 0.0, -0.2), v(0.42, h * 0.6, 0.2), PANELS[2], LAWN);
                m.windows(v(0.1, 0.0, -0.2), v(0.42, h * 0.6, 0.2), floors.max(1), 3, 3, WINDOW);
                for (x, z) in [(-0.32, 0.3), (0.0, 0.36), (0.3, 0.36)] {
                    tree(m, var.wrapping_add((x * 10.0) as u8), x, z, 0.5);
                }
            } else {
                // Distribution shed: a vast white box, dock doors, trucks.
                let h = 0.18 + 0.04 * l;
                let (x0, x1, z0, z1) = (-0.46, 0.46, -0.44, 0.06);
                m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), PANELS[0], CONCRETE);
                for k in 0..6 {
                    let x = x0 + 0.08 + 0.14 * k as f32;
                    m.block(v(x, 0.0, z1), v(x + 0.08, 0.1, z1 + 0.006), PANELS[1]);
                }
                m.block(v(x0, h - 0.04, z1), v(x1, h - 0.02, z1 + 0.006), POP[var as usize % 4]);
                m.pad(-0.48, 0.06, 0.48, 0.49, 0.006, LOT);
                for k in 0..lvl {
                    let x = -0.3 + 0.28 * k as f32;
                    m.block(v(x - 0.035, 0.0, 0.1), v(x + 0.035, 0.1, 0.36), TRIM);
                    m.block(v(x - 0.03, 0.0, 0.36), v(x + 0.03, 0.08, 0.44), POP[(k + 2) as usize % 4]);
                }
            }
        }
    }
}

/// A mall lot's bays at true size (2 by 2 units): rows at z, bays from x.
const MALL_ROWS: [f32; 2] = [0.34, 0.74];
const MALL_BAYS: usize = 10;
const MALL_BAY0: f32 = -0.81;
const MALL_BAY: f32 = 0.18;

/// A shopping mall: 0 trading (anchor stores, a skylit atrium, a full
/// lot), 1 dead (faded, signs gone, boarded doors, weeds in an empty lot).
fn mall(m: &mut Mesh, dead: bool) {
    let wall = if dead { rgb(0.66, 0.63, 0.58) } else { STUCCO[1] };
    let (x0, x1, z0, z1) = (-0.47, 0.47, -0.47, -0.02);
    m.cuboid(v(x0, 0.0, z0), v(x1, 0.2, z1), wall, TAR);
    // Anchors at each end, a touch taller.
    for (a, b, k) in [(x0, -0.22, 0usize), (0.22, x1, 2)] {
        m.cuboid(v(a, 0.0, z0), v(b, 0.26, z1 + 0.02), mix(wall, TRIM, 0.3), TAR);
        let sign = if dead { mix(wall, TAR, 0.2) } else { POP[k] };
        m.block(v(a + 0.04, 0.19, z1 + 0.02), v(b - 0.04, 0.24, z1 + 0.026), sign);
    }
    // Atrium skylight and entrance.
    m.gable(-0.16, z0 + 0.1, 0.16, z1 - 0.06, 0.2, 0.07, false, if dead { mix(GLASS, TAR, 0.5) } else { GLASS }, wall);
    m.cuboid(v(-0.07, 0.0, z1), v(0.07, 0.17, z1 + 0.05), mix(wall, TRIM, 0.5), TAR);
    m.block(v(-0.05, 0.0, z1 + 0.05), v(0.05, 0.11, z1 + 0.056), if dead { DARK_WOOD } else { GLASS });
    // (The lot is its grounds: GROUNDS_MALL_LOT, or the dead lot.)
    if dead {
        m.block(v(0.36, 0.0, 0.4), v(0.38, 0.3, 0.42), TRIM);
        m.block(v(0.3, 0.24, 0.395), v(0.44, 0.32, 0.425), rgb(0.5, 0.5, 0.48));
    } else {
        // Cars in the bays at their true size: built full size, then
        // shrunk into the unit square the mall's 2 by 2 instance stretches.
        let from = m.positions.len();
        for (row, &z) in MALL_ROWS.iter().enumerate() {
            for k in 0..MALL_BAYS {
                if (k * 7 + row * 3) % 5 == 0 {
                    continue;
                }
                let x = MALL_BAY0 + MALL_BAY * k as f32;
                let paint = LOT_CAR_PAINT[((k + row * 5) * 5 + 3) % LOT_CAR_PAINT.len()];
                let style = ((k + row * 3) % 4) as u8;
                let yaw = if (k + row) % 3 == 0 { std::f32::consts::PI } else { 0.0 };
                m.append(&motor::parked_car(style, paint), yaw, v(x, 0.014, z));
            }
        }
        civic::fit(m, from, 2.0, 2.0);
        m.block(v(0.36, 0.0, 0.4), v(0.38, 0.36, 0.42), TRIM);
        m.block(v(0.29, 0.28, 0.395), v(0.45, 0.38, 0.425), POP[1]);
    }
}

/// A town centre on an old mall site: flats over shops round a square.
fn town_centre(m: &mut Mesh) {
    let fh = 0.17;
    for (k, (x0, z0, x1, z1)) in [(-0.47, -0.47, -0.12, -0.05), (0.12, -0.47, 0.47, -0.05), (-0.47, 0.18, -0.2, 0.47), (0.2, 0.18, 0.47, 0.47)].into_iter().enumerate() {
        let floors = 2 + (k % 2);
        let h = fh * (floors + 1) as f32;
        m.cuboid(v(x0, 0.0, z0), v(x1, fh, z1), DARK_WOOD, DARK_WOOD);
        m.cuboid(v(x0, fh, z0), v(x1, h, z1), PANELS[k % 4], TAR);
        m.windows(v(x0, fh, z0), v(x1, h, z1), floors, 3, 3, WINDOW);
        m.block(v(x0 + 0.02, 0.01, z1), v(x1 - 0.02, fh - 0.03, z1 + 0.006), GLASS);
    }
    // The square: paving, trees, a fountain, café umbrellas.
    m.block(v(-0.2, 0.0, -0.05), v(0.2, 0.006, 0.18), with([0.78, 0.74, 0.66, 1.0], mat::PAVING));
    m.cylinder(0.0, 0.06, 0.0, 0.03, 0.05, 12, STONE, with([0.4, 0.6, 0.75, 1.0], mat::GLASS));
    for (x, z) in [(-0.14, 0.12), (0.14, 0.12)] {
        tree(m, 3, x, z, 0.35);
    }
    for (k, x) in [-0.08, 0.08].into_iter().enumerate() {
        m.block(v(x - 0.004, 0.0, -0.01), v(x + 0.004, 0.07, 0.0), TRIM);
        m.cone(x, -0.005, 0.06, 0.08, 0.04, 8, POP[k * 2]);
    }
}

/// Later schools: 0 consolidated brick school with yellow buses (1945),
/// 1 open-plan concrete school with a gym (1970), 2 glass magnet / STEM
/// campus with a playing field (1985 on).
fn school_gen(m: &mut Mesh, k: u8) {
    match k {
        0 => {
            m.cuboid(v(-0.44, 0.0, -0.42), v(0.44, 0.18, -0.08), BRICKS[2], TAR);
            m.windows(v(-0.44, 0.0, -0.42), v(0.44, 0.18, -0.08), 1, 8, 3, WINDOW);
            m.cuboid(v(-0.08, 0.0, -0.08), v(0.08, 0.24, 0.0), BRICKS[1], TAR);
            door(m, 0.0, 0.0, 0.08, 0.13, TRIM);
            flagpole(m, 0.2, 0.08, 0.36, [0.7, 0.15, 0.15, 1.0]);
            m.pad(-0.48, 0.1, 0.1, 0.48, 0.005, LOT);
            for k in 0..2 {
                let x = -0.34 + 0.21 * k as f32;
                m.pad(x - 0.095, 0.12, x - 0.090, 0.46, 0.007, TRIM);
                m.append(&motor::parked_school_bus(), 0.0, v(x, 0.010, 0.30));
            }
        }
        1 => {
            m.cuboid(v(-0.46, 0.0, -0.44), v(0.1, 0.16, 0.04), CONCRETE, TAR);
            m.block(v(-0.46, 0.04, 0.04), v(0.1, 0.12, 0.046), SEVENTIES[2]);
            m.cuboid(v(0.14, 0.0, -0.44), v(0.46, 0.26, -0.06), SEVENTIES[0], TAR); // gym
            m.block(v(0.16, 0.18, -0.06), v(0.44, 0.22, -0.054), WINDOW);
            door(m, -0.18, 0.04, 0.1, 0.11, MIRROR);
            m.pad(-0.48, 0.12, 0.48, 0.48, 0.005, LAWN);
            m.pad(0.1, 0.2, 0.44, 0.44, 0.008, with(rgb(0.62, 0.36, 0.26), mat::DIRT)); // running track
            m.pad(0.14, 0.24, 0.4, 0.4, 0.009, LAWN);
        }
        _ => {
            m.cuboid(v(-0.46, 0.0, -0.46), v(-0.04, 0.34, -0.1), GLASS, LAWN);
            m.cuboid(v(-0.04, 0.0, -0.46), v(0.46, 0.2, -0.16), PANELS[2], TAR);
            m.windows(v(-0.04, 0.0, -0.46), v(0.46, 0.2, -0.16), 1, 5, 3, WINDOW);
            m.block(v(-0.2, 0.34, -0.4), v(0.0, 0.35, -0.2), with([0.12, 0.16, 0.28, 1.0], mat::GLASS)); // solar
            m.pad(-0.48, -0.06, 0.48, 0.48, 0.005, with([0.24, 0.56, 0.26, 1.0], mat::GRASS)); // field
            for z in [0.0, 0.42] {
                m.block(v(-0.02, 0.005, z), v(0.02, 0.06, z + 0.02), TRIM); // goals
            }
            m.block(v(-0.4, 0.005, 0.2), v(-0.38, 0.007, 0.22), TRIM);
            for k in 0..3 {
                m.block(v(0.3 + 0.04 * k as f32, 0.0, -0.1), v(0.31 + 0.04 * k as f32, 0.05, -0.06), IRON); // bike racks
            }
        }
    }
}

/// Grounds on the spare tiles of a big building's footprint.
pub const GROUNDS_FIELD: u8 = 0;
pub const GROUNDS_GREEN: u8 = 1;
pub const GROUNDS_RESERVOIR: u8 = 2;
pub const GROUNDS_PARKING: u8 = 3;
pub const GROUNDS_YARD: u8 = 4;
pub const GROUNDS_PLAZA: u8 = 5;
pub const GROUNDS_FAIR: u8 = 6;
pub const GROUNDS_DEAD_LOT: u8 = 7;
/// Brown floodwater lying over a plot (the free world).
pub const GROUNDS_FLOOD: u8 = 8;
/// A port's quay: stone setts out to a wall dropping into the water at
/// its far (+Z) edge, with bollards, a bit of cargo and a crane rail.
pub const GROUNDS_QUAY: u8 = 9;
/// A mall's lot: painted bays sized for true-size cars (the mall parks
/// its own), lamp posts.
pub const GROUNDS_MALL_LOT: u8 = 12;
/// A works' plain gravel yard, fenced at the sides and back.
pub const GROUNDS_WORKS: u8 = 10;
/// A campus lawn: a walk up from the street and one across the quad, the
/// founder's statue where they cross (the campus plants its own trees).
pub const GROUNDS_CAMPUS: u8 = 11;
pub const GROUNDS: u8 = 13;

fn grounds(m: &mut Mesh, k: u8) {
    let gravel = with(rgb(0.50, 0.47, 0.42), mat::BALLAST);
    match k {
        GROUNDS_FIELD => {
            // A playing field: running track round a pitch, goals at the ends.
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 14, 0.04, with(rgb(0.58, 0.34, 0.26), mat::DIRT));
            m.sheet(-0.40, -0.42, 0.40, 0.42, 0.014, 12, 0.01, LAWN);
            for z in [-0.42f32, 0.0, 0.41] {
                m.pad(-0.40, z - 0.004, 0.40, z + 0.004, 0.016, TRIM);
            }
            for z in [-0.36f32, 0.36] {
                m.block(v(-0.07, 0.014, z - 0.004), v(-0.064, 0.074, z + 0.004), TRIM);
                m.block(v(0.064, 0.014, z - 0.004), v(0.07, 0.074, z + 0.004), TRIM);
                m.block(v(-0.07, 0.068, z - 0.004), v(0.07, 0.074, z + 0.004), TRIM);
            }
            // Bleachers along one side, segmented so they follow terrain slopes.
            for k in 0..4 {
                let (za, zb) = (-0.25 + 0.125 * k as f32, -0.25 + 0.125 * (k + 1) as f32 - 0.006);
                for r in 0..3 {
                    let y = 0.02 * r as f32;
                    m.block(v(0.42, 0.0, za), v(0.48 - 0.018 * r as f32, 0.034 + y, zb), WOOD);
                }
            }
        }
        GROUNDS_GREEN => {
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 14, 0.04, LAWN);
            m.pad(-0.04, -0.49, 0.04, 0.49, 0.014, with(rgb(0.80, 0.74, 0.58), mat::PAVING));
            m.pad(-0.49, -0.04, 0.49, 0.04, 0.014, with(rgb(0.80, 0.74, 0.58), mat::PAVING));
            for (x, z, t) in [(-0.28, -0.28, 0u8), (0.28, -0.26, 1), (-0.26, 0.28, 2), (0.27, 0.3, 0), (-0.1, -0.3, 1)] {
                tree(m, t, x, z, 1.0);
            }
            m.cylinder(0.0, 0.0, 0.0, 0.035, 0.12, 8, STONE, STONE); // a statue on its plinth
        }
        GROUNDS_RESERVOIR => {
            let water = with(rgb(0.16, 0.30, 0.40), mat::WATER);
            m.block(v(-0.47, 0.0, -0.47), v(0.47, 0.05, 0.47), STONE);
            m.block(v(-0.42, 0.0, -0.42), v(0.42, 0.04, 0.42), water);
            m.block(v(-0.02, 0.0, -0.42), v(0.02, 0.06, 0.42), STONE); // the dividing wall
            m.block(v(0.30, 0.05, -0.47), v(0.47, 0.13, -0.36), with(rgb(0.62, 0.36, 0.26), mat::BRICK));
        }
        GROUNDS_FLOOD => {
            m.block(v(-0.5, 0.0, -0.5), v(0.5, 0.035, 0.5), with(rgb(0.30, 0.42, 0.50), mat::WATER));
        }
        GROUNDS_MALL_LOT => {
            let stripe = with([0.92, 0.92, 0.88, 1.0], mat::PAINT);
            let stop = with([0.78, 0.77, 0.74, 1.0], mat::CONCRETE);
            let lamp = with([1.0, 0.93, 0.72, 1.0], mat::LAMP);
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.006, 24, 0.03, LOT);
            for &z in &MALL_ROWS {
                let zm = z / 2.0;
                for k in 0..=MALL_BAYS {
                    let x = (MALL_BAY0 + MALL_BAY * (k as f32 - 0.5)) / 2.0;
                    m.block(v(x - 0.0018, 0.006, zm - 0.068), v(x + 0.0018, 0.0085, zm + 0.068), stripe);
                }
                for k in 0..MALL_BAYS {
                    let x = (MALL_BAY0 + MALL_BAY * k as f32) / 2.0;
                    m.block(v(x - 0.022, 0.006, zm - 0.060), v(x + 0.022, 0.015, zm - 0.052), stop);
                }
            }
            for (x, z) in [(-0.46f32, 0.27f32), (0.46, 0.27), (0.0, 0.27), (-0.45, 0.46), (0.45, 0.46)] {
                m.block(v(x - 0.005, 0.0, z - 0.005), v(x + 0.005, 0.28, z + 0.005), IRON);
                m.block(v(x - 0.028, 0.272, z - 0.010), v(x + 0.028, 0.286, z + 0.010), IRON);
                for sx in [-0.018f32, 0.018] {
                    m.block(v(x + sx - 0.008, 0.266, z - 0.007), v(x + sx + 0.008, 0.273, z + 0.007), lamp);
                }
            }
        }
        GROUNDS_PARKING | GROUNDS_DEAD_LOT => {
            let full = k == GROUNDS_PARKING;
            let stripe = with([0.92, 0.92, 0.88, 1.0], mat::PAINT);
            let curb = with([0.76, 0.75, 0.72, 1.0], mat::CONCRETE);
            let lamp = with([1.0, 0.93, 0.72, 1.0], mat::LAMP);
            // Draped over the ground (see freetown::DRAPE): a fine sheet
            // that bends with it, its edge carried a little down into it.
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.006, 24, 0.03, LOT);
            // Low perimeter concrete kerbs along back & sides, leaving the street entry open.
            m.block(v(-0.485, 0.006, -0.485), v(0.485, 0.022, -0.465), curb);
            m.block(v(-0.485, 0.006, -0.465), v(-0.465, 0.022, 0.465), curb);
            m.block(v(0.465, 0.006, -0.465), v(0.485, 0.022, 0.465), curb);
            // Two facing rows of 5 true-scale bays (0.180 pitch) across a 0.37 central driving aisle.
            for (row, (z, stop_z)) in [(-0.32f32, -0.445f32), (0.31, 0.435)].into_iter().enumerate() {
                for c in 0..=5 {
                    let sx = -0.45 + 0.18 * c as f32;
                    m.block(v(sx - 0.003, 0.006, z - 0.125), v(sx + 0.003, 0.009, z + 0.125), stripe);
                }
                for c in 0..5 {
                    let x = -0.36 + 0.18 * c as f32;
                    m.block(v(x - 0.048, 0.006, stop_z - 0.009), v(x + 0.048, 0.018, stop_z + 0.009), curb);
                    if full && (c * 2 + row * 3) % 5 < 3 {
                        let paint = LOT_CAR_PAINT[((c + row * 5) * 5 + 3) % LOT_CAR_PAINT.len()];
                        let style = ((c + row * 2) % 4) as u8;
                        let yaw = if (c + row) % 3 == 0 {
                            if row == 0 { 0.0 } else { std::f32::consts::PI }
                        } else if row == 0 {
                            std::f32::consts::PI
                        } else {
                            0.0
                        };
                        m.append(&motor::parked_car(style, paint), yaw, v(x, 0.010, z));
                    }
                }
            }
            // Twin-head parking-lot light standards flanking the central aisle.
            for x in [-0.455f32, 0.455] {
                m.block(v(x - 0.007, 0.0, -0.007), v(x + 0.007, 0.28, 0.007), IRON);
                m.block(v(x - 0.010, 0.272, -0.036), v(x + 0.010, 0.288, 0.036), IRON);
                for sz in [-0.024f32, 0.024] {
                    m.block(v(x - 0.009, 0.265, sz - 0.011), v(x + 0.009, 0.273, sz + 0.011), lamp);
                }
            }
            if !full {
                // Weeds through the cracks.
                for (x, z) in [(-0.2f32, 0.1f32), (0.25, -0.3), (0.05, 0.38), (-0.38, -0.15)] {
                    m.block(v(x - 0.05, 0.006, z - 0.03), v(x + 0.05, 0.012, z + 0.03), with(rgb(0.36, 0.44, 0.22), mat::GRASS));
                }
            }
        }
        GROUNDS_YARD => {
            // Ore and coke piles, a gantry over a siding.
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 14, 0.04, gravel);
            m.cone(-0.22, -0.18, 0.0, 0.16, 0.2, 10, with(rgb(0.45, 0.22, 0.14), mat::DIRT));
            m.cone(0.2, -0.22, 0.0, 0.13, 0.17, 10, with(rgb(0.14, 0.13, 0.13), mat::DIRT));
            m.cone(-0.05, 0.12, 0.0, 0.1, 0.13, 10, with(rgb(0.52, 0.30, 0.18), mat::DIRT));
            for x in [-0.36f32, 0.36] {
                m.block(v(x - 0.015, 0.0, 0.28), v(x + 0.015, 0.3, 0.31), IRON);
                m.block(v(x - 0.015, 0.0, 0.42), v(x + 0.015, 0.3, 0.45), IRON);
            }
            m.block(v(-0.40, 0.28, 0.27), v(0.40, 0.32, 0.46), IRON);
            m.pad(-0.49, 0.35, 0.49, 0.38, 0.015, IRON);
        }
        GROUNDS_CAMPUS => {
            let walk = with(rgb(0.80, 0.74, 0.58), mat::PAVING);
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 16, 0.04, LAWN);
            m.pad(-0.035, -0.3, 0.035, 0.5, 0.014, walk);
            m.pad(-0.31, -0.11, 0.31, -0.04, 0.014, walk);
            m.cylinder(0.0, -0.075, 0.014, 0.038, 0.05, 8, STONE, STONE);
            m.cylinder(0.0, -0.075, 0.038, 0.105, 0.012, 6, rgb(0.36, 0.40, 0.36), rgb(0.36, 0.40, 0.36));
        }
        GROUNDS_WORKS => {
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 14, 0.04, gravel);
            let post = with(rgb(0.42, 0.44, 0.45), mat::METAL);
            let (e, top) = (0.475f32, 0.07f32);
            let runs = [(v(-e, 0.0, 0.1), v(-e, 0.0, -e)), (v(-e, 0.0, -e), v(e, 0.0, -e)), (v(e, 0.0, -e), v(e, 0.0, 0.1))];
            for (a, b) in runs {
                let n = (((b[0] - a[0]).abs() + (b[2] - a[2]).abs()) / 0.08).round().max(1.0) as usize;
                for i in 0..=n {
                    let p = add(a, scale(sub(b, a), i as f32 / n as f32));
                    m.block(v(p[0] - 0.003, 0.0, p[2] - 0.003), v(p[0] + 0.003, top, p[2] + 0.003), post);
                }
                for y in [0.03f32, top - 0.004] {
                    m.beam(v(a[0], y, a[2]), v(b[0], y, b[2]), 0.002, post);
                }
            }
        }
        GROUNDS_QUAY => {
            let setts = with(rgb(0.56, 0.54, 0.50), mat::SETTS);
            let wall = with(rgb(0.50, 0.48, 0.44), mat::STONE);
            m.block(v(-0.5, 0.0, -0.5), v(0.5, 0.008, 0.5), setts);
            // The quay wall: dressed stone from the top down into the water.
            m.cuboid(v(-0.5, -0.6, 0.44), v(0.5, 0.012, 0.5), wall, darken(wall, 0.9));
            m.block(v(-0.5, 0.012, 0.43), v(0.5, 0.02, 0.5), darken(wall, 1.12)); // coping
            for x in [-0.3f32, 0.3] {
                m.cylinder(x, 0.4, 0.008, 0.05, 0.018, 8, IRON, IRON); // bollards
            }
            // Crane rails along the quay.
            for z in [-0.05f32, 0.25] {
                m.block(v(-0.5, 0.008, z - 0.006), v(0.5, 0.011, z + 0.006), IRON);
            }
            // Cargo waiting: crates and barrels.
            // (Clear of the ways to the piers, `crate::dock`.)
            m.cuboid(v(-0.14, 0.008, -0.3), v(-0.02, 0.09, -0.16), WOOD, darken(WOOD, 1.1));
            m.cuboid(v(-0.08, 0.09, -0.27), v(-0.01, 0.15, -0.19), WOOD, darken(WOOD, 1.1));
            for (x, z) in [(0.05f32, -0.25f32), (0.12, -0.25), (0.085, -0.19)] {
                m.cylinder(x, z, 0.008, 0.08, 0.03, 8, DARK_WOOD, DARK_WOOD);
            }
        }
        GROUNDS_PLAZA => {
            let paving = with(rgb(0.78, 0.72, 0.62), mat::PAVING);
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 14, 0.04, paving);
            m.cylinder(0.0, 0.0, 0.0, 0.035, 0.16, 12, STONE, with(rgb(0.30, 0.45, 0.55), mat::WATER)); // fountain
            m.cylinder(0.0, 0.0, 0.035, 0.125, 0.03, 8, STONE, STONE);
            for (x, z, t) in [(-0.34, -0.34, 1u8), (0.34, -0.34, 2), (-0.34, 0.34, 0), (0.34, 0.34, 1)] {
                m.block(v(x - 0.07, 0.010, z - 0.07), v(x + 0.07, 0.034, z + 0.07), LAWN);
                tree(m, t, x, z, 0.9);
            }
            for (x, z) in [(-0.2f32, 0.0f32), (0.2, 0.0)] {
                m.block(v(x - 0.012, 0.012, z - 0.05), v(x + 0.012, 0.034, z + 0.05), WOOD);
            }
            // Cafe umbrellas.
            for (x, z, c) in [(0.0f32, -0.3f32, 0usize), (0.12, 0.3, 1), (-0.12, 0.3, 2)] {
                let col = [rgb(0.80, 0.30, 0.25), rgb(0.25, 0.45, 0.65), rgb(0.85, 0.70, 0.25)][c];
                m.block(v(x - 0.004, 0.0, z - 0.004), v(x + 0.004, 0.1, z + 0.004), IRON);
                m.cone(x, z, 0.09, 0.13, 0.07, 8, col);
            }
        }
        _ => {
            // Fair: the lawn. (Its tents were here, built in the unit
            // square and drawn stretched 3 by 2 into flat umbrellas; the
            // fair's own model has its pavilions now, at true size.)
            m.sheet(-0.49, -0.49, 0.49, 0.49, 0.010, 14, 0.04, LAWN);
        }
    }
}

/// A building across two lots (x from -1 to 1), its front toward +Z. The
/// mill and factory keep their chimney where the one-lot ones have it
/// (`stack_top`), so the smoke rises from it.
fn wide(m: &mut Mesh, kind: u8, var: u8, lvl: u8) {
    let l = lvl.clamp(1, 3);
    let e = 0.008;
    match kind {
        // Emporium: a brick dry-goods palace, plate glass along the street,
        // a cornice and a pediment with the owner's name.
        0 => {
            let brick = BRICKS[(var as usize * 2 + 1) % 4];
            let floors = 2 + l as usize;
            let h = 0.19 * floors as f32;
            let (x0, z0, x1, z1) = (-0.92, -0.38, 0.92, 0.34);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
            m.windows(v(x0, 0.2, z0), v(x1, h, z1), floors - 1, 10, 4, WINDOW);
            for k in 0..4 {
                let cx = -0.69 + 0.46 * k as f32;
                m.quad_out(v(cx - 0.19, 0.03, z1 + e), v(cx + 0.19, 0.03, z1 + e), v(cx + 0.19, 0.17, z1 + e), v(cx - 0.19, 0.17, z1 + e), GLASS, v(cx, 0.1, 0.0));
                m.quad_out(v(cx - 0.2, 0.19, z1), v(cx + 0.2, 0.19, z1), v(cx + 0.2, 0.15, z1 + 0.1), v(cx - 0.2, 0.15, z1 + 0.1), AWNINGS[(var as usize + k) % 4], v(cx, 0.0, z1));
            }
            door(m, 0.0, z1 + 2.0 * e, 0.12, 0.17, DARK_WOOD);
            bracket_cornice(m, x0, x1, z1, h, TRIM);
            m.block(v(-0.3, h, z1 - 0.03), v(0.3, h + 0.12, z1 + 0.01), brick);
            m.gable(-0.32, z1 - 0.04, 0.32, z1 + 0.02, h + 0.12, 0.08, false, TRIM, TRIM);
            m.block(v(-0.22, h + 0.03, z1 + 0.01), v(0.22, h + 0.09, z1 + 0.016), RAIL_GREEN);
        }
        // Department store: a limestone block with display windows, a deco
        // band, a blade sign at the corner and a setback upper storey.
        1 => {
            let wall = if var == 0 { STONE } else { STUCCO[2] };
            let accent = if var == 0 { MOTOR_TEAL } else { TERRACOTTA };
            let h = [0.42, 0.6, 0.8][(l - 1) as usize];
            let (x0, z0, x1, z1) = (-0.94, -0.4, 0.94, 0.34);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, rgb(0.5, 0.5, 0.48));
            m.windows(v(x0, 0.24, z0), v(x1, h, z1), (l + 1) as usize, 12, 5, WINDOW);
            m.quad_out(v(x0 + 0.05, 0.03, z1 + e), v(x1 - 0.05, 0.03, z1 + e), v(x1 - 0.05, 0.19, z1 + e), v(x0 + 0.05, 0.19, z1 + e), GLASS, v(0.0, 0.1, 0.0));
            m.block(v(x0, 0.2, z1), v(x1, 0.24, z1 + 0.08), accent); // canopy
            door(m, 0.0, z1 + 2.0 * e, 0.18, 0.17, rgb(0.3, 0.3, 0.32));
            m.block(v(x0 - 0.01, h - 0.05, z0 - 0.01), v(x1 + 0.01, h, z1 + 0.01), accent);
            m.block(v(x1 - 0.1, 0.26, z1 + 0.02), v(x1 - 0.07, h + 0.22, z1 + 0.12), accent);
            m.cuboid(v(-0.5, h, -0.3), v(0.5, h + 0.14, 0.2), wall, rgb(0.5, 0.5, 0.48));
            m.windows(v(-0.5, h, -0.3), v(0.5, h + 0.14, 0.2), 1, 6, 3, WINDOW);
        }
        // Mill complex: a long brick mill with a stair tower and cupola, a
        // monitor roof and the tall chimney.
        2 => {
            let brick = BRICKS[[0, 2][var as usize % 2]];
            let floors = l as usize + 2;
            let h = 0.14 + 0.15 * floors as f32;
            let (x0, z0, x1, z1) = (-0.94, -0.42, 0.94, 0.3);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, brick);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 15, 5, WINDOW);
            sills(m, x0, x1, z1, 0.03, 15, STONE);
            m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.1, false, SLATE, brick);
            m.cuboid(v(x0 + 0.1, h + 0.06, -0.12), v(x1 - 0.1, h + 0.13, 0.0), GLASS, SLATE);
            // The stair tower, with the bell cupola.
            let tx = -0.35;
            m.cuboid(v(tx - 0.11, 0.0, z1 - 0.02), v(tx + 0.11, h + 0.24, z1 + 0.12), brick, brick);
            m.windows(v(tx - 0.11, 0.0, z1 - 0.02), v(tx + 0.11, h + 0.24, z1 + 0.12), floors + 1, 1, 1, WINDOW);
            m.cuboid(v(tx - 0.06, h + 0.24, z1 + 0.0), v(tx + 0.06, h + 0.34, z1 + 0.1), TRIM, TRIM);
            m.gable(tx - 0.08, z1 - 0.02, tx + 0.08, z1 + 0.12, h + 0.34, 0.08, true, SLATE, TRIM);
            door(m, tx, z1 + 0.12 + e, 0.08, 0.14, DARK_WOOD);
            let stack = if l == 1 { 0.85 } else { 1.2 };
            m.cylinder(0.32, -0.34, 0.0, stack, 0.06, 10, darken(brick, 0.9), IRON);
            m.cylinder(0.32, -0.34, stack - 0.08, stack, 0.07, 10, darken(brick, 0.7), IRON);
            m.smoke_at([0.32, stack, -0.34]);
        }
        // Factory works: a concrete daylight block on the street with a
        // long sawtooth shed behind, and the chimney.
        3 => {
            let wall = if var == 0 { CONCRETE } else { rgb(0.60, 0.36, 0.28) };
            let band = if var == 0 { MOTOR_TEAL } else { rgb(0.2, 0.3, 0.45) };
            let h = factory_height(l);
            let (x0, z0, x1, z1) = (-0.94, -0.44, 0.94, 0.34);
            m.cuboid(v(x0, 0.0, 0.0), v(x1, h, z1), wall, rgb(0.55, 0.55, 0.53));
            m.windows(v(x0, 0.0, 0.0), v(x1, h, z1), l as usize + 1, 14, 2, GLASS);
            m.block(v(x0 - 0.01, h - 0.04, -0.01), v(x1 + 0.01, h, z1 + 0.01), band);
            let shed = rgb(0.55, 0.56, 0.58);
            let sh = h * 0.65;
            m.cuboid(v(x0 + 0.03, 0.0, z0), v(x1 - 0.03, sh, 0.0), shed, shed);
            for k in 0..8 {
                let a = x0 + 0.03 + (x1 - x0 - 0.06) * k as f32 / 8.0;
                let b = a + (x1 - x0 - 0.06) / 8.0;
                m.quad_out(v(a, sh, z0), v(a, sh, 0.0), v(b, sh + 0.1, 0.0), v(b, sh + 0.1, z0), rgb(0.48, 0.5, 0.52), v(a, sh - 0.1, (z0) / 2.0));
                m.quad_out(v(b, sh, 0.0), v(b, sh, z0), v(b, sh + 0.1, z0), v(b, sh + 0.1, 0.0), GLASS, v(b - 0.1, sh, z0 / 2.0));
            }
            for dx in [-0.5f32, 0.0, 0.5] {
                door(m, dx, z1 + e, 0.14, 0.14, rgb(0.42, 0.42, 0.44));
            }
            let top = h + 0.38;
            m.cylinder(-0.35, -0.33, 0.0, top, 0.05, 10, rgb(0.5, 0.48, 0.45), IRON);
            m.smoke_at([-0.35, top, -0.33]);
        }
        // Mansion block: a brick apartment house of the better sort, two
        // stone entrances, bays up the front, a deep cornice.
        4 => {
            let brick = darken(BRICKS[(var as usize * 2 + 3) % 4], 0.95);
            let floors = 3 + l as usize;
            let h = 0.17 * floors as f32;
            let (x0, z0, x1, z1) = (-0.92, -0.4, 0.92, 0.32);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), brick, TAR);
            m.windows(v(x0, 0.0, z0), v(x1, h, z1), floors, 9, 4, WINDOW);
            m.block(v(x0 - 0.01, 0.0, z1 - 0.005), v(x1 + 0.01, 0.07, z1 + 0.012), STONE);
            for bx in [-0.62f32, 0.0, 0.62] {
                m.cuboid(v(bx - 0.12, 0.17, z1), v(bx + 0.12, h - 0.04, z1 + 0.07), brick, TRIM);
                m.windows(v(bx - 0.12, 0.17, z1), v(bx + 0.12, h - 0.04, z1 + 0.07), floors - 1, 2, 1, WINDOW);
            }
            for dx in [-0.31f32, 0.31] {
                m.block(v(dx - 0.09, 0.0, z1), v(dx + 0.09, 0.2, z1 + 0.06), STONE);
                door(m, dx, z1 + 0.06 + e, 0.08, 0.15, DARK_WOOD);
            }
            bracket_cornice(m, x0, x1, z1 + 0.07, h, TRIM);
            for x in [-0.8f32, -0.2, 0.4, 0.8] {
                chimney(m, x, -0.3, h, h + 0.12, brick);
            }
        }
        // Villa: a Queen Anne house on a double lot: a corner tower with a
        // candle-snuffer roof, a porch round the front, a carriage house at
        // the back, lawn and an iron fence.
        6 => {
            let wall = if var == 0 { CLAPBOARD[2] } else { BRICKS[1] };
            let trim = TRIM;
            let roof = SLATE;
            let h = 0.36 + 0.06 * l as f32;
            m.pad(-0.96, -0.46, 0.96, 0.42, 0.006, LAWN);
            m.cuboid(v(-0.42, 0.0, -0.3), v(0.32, h, 0.12), wall, wall);
            m.windows(v(-0.42, 0.0, -0.3), v(0.32, h, 0.12), 2, 4, 3, WINDOW);
            m.gable(-0.45, -0.33, 0.35, 0.15, h, 0.2, false, roof, wall);
            // A front gable over a bay.
            m.cuboid(v(-0.32, 0.0, 0.12), v(-0.08, h, 0.2), wall, wall);
            m.gable(-0.34, 0.1, -0.06, 0.22, h, 0.14, true, roof, wall);
            m.block(v(-0.28, h * 0.55, 0.2), v(-0.12, h * 0.8, 0.206), WINDOW);
            // The tower.
            m.cylinder(0.3, 0.1, 0.0, h + 0.14, 0.11, 12, wall, wall);
            m.cone(0.3, 0.1, h + 0.14, h + 0.36, 0.13, 12, roof);
            for y in [0.12f32, h * 0.6, h + 0.04] {
                m.block(v(0.26, y, 0.205), v(0.34, y + 0.07, 0.215), WINDOW);
            }
            // The porch, round the front and the tower.
            m.block(v(-0.06, 0.0, 0.12), v(0.44, 0.04, 0.32), WOOD);
            m.block(v(-0.08, 0.16, 0.12), v(0.46, 0.18, 0.34), darken(roof, 1.2));
            for x in [-0.04f32, 0.12, 0.28, 0.42] {
                m.block(v(x - 0.01, 0.04, 0.31), v(x + 0.01, 0.16, 0.33), trim);
            }
            door(m, 0.04, 0.12 + 0.008, 0.07, 0.13, DARK_WOOD);
            chimney(m, -0.3, -0.2, h + 0.05, h + 0.26, BRICKS[0]);
            // Carriage house behind, and a drive to it.
            m.cuboid(v(-0.9, 0.0, -0.42), v(-0.6, 0.2, -0.14), wall, wall);
            m.gable(-0.92, -0.44, -0.58, -0.12, 0.2, 0.1, true, roof, wall);
            m.block(v(-0.82, 0.0, -0.139), v(-0.68, 0.14, -0.134), DARK_WOOD);
            m.pad(-0.8, -0.14, -0.7, 0.42, 0.008, with(rgb(0.62, 0.58, 0.5), mat::BALLAST));
            // Iron railings along the street, gate at the path.
            let iron = with(rgb(0.12, 0.12, 0.13), mat::METAL);
            for (a, b) in [(-0.96f32, -0.82f32), (-0.68, -0.02), (0.1, 0.96)] {
                m.block(v(a, 0.05, 0.4), v(b, 0.06, 0.41), iron);
                let n = ((b - a) / 0.06) as usize;
                for k in 0..=n {
                    let x = a + (b - a) * k as f32 / n.max(1) as f32;
                    m.block(v(x - 0.004, 0.0, 0.4), v(x + 0.004, 0.08, 0.41), iron);
                }
            }
            m.pad(-0.02, 0.2, 0.1, 0.42, 0.008, STONE); // front path
            // Shade trees on the lawn.
            for (x, z) in [(0.7f32, -0.2f32), (0.78, 0.22), (-0.55, 0.22)] {
                m.cylinder(x, z, 0.0, 0.12, 0.02, 6, DARK_WOOD, DARK_WOOD);
                m.sphere([x, 0.24, z], [0.13, 0.12, 0.13], with(rgb(0.24, 0.46, 0.22), mat::LEAVES), 8, 5);
            }
        }
        // Estate house: a colonial-revival brick house with a columned
        // portico, two wings, a garage and a circular drive.
        7 if var >= 2 => estate_revival(m, var, l),
        7 => {
            let brick = if var == 0 { BRICKS[0] } else { with(rgb(0.9, 0.88, 0.82), mat::PLANKS) };
            let roof = SLATE;
            let h = 0.34 + 0.05 * l as f32;
            m.pad(-0.96, -0.46, 0.96, 0.42, 0.006, LAWN);
            m.cuboid(v(-0.36, 0.0, -0.3), v(0.36, h, 0.06), brick, brick);
            m.windows(v(-0.36, 0.0, -0.3), v(0.36, h, 0.06), 2, 5, 2, WINDOW);
            m.hip(-0.39, -0.33, 0.39, 0.09, h, 0.16, roof);
            for (a, b) in [(-0.7f32, -0.36f32), (0.36, 0.7)] {
                m.cuboid(v(a, 0.0, -0.24), v(b, h * 0.6, 0.02), brick, brick);
                m.windows(v(a, 0.0, -0.24), v(b, h * 0.6, 0.02), 1, 2, 1, WINDOW);
                m.hip(a - 0.02, -0.26, b + 0.02, 0.04, h * 0.6, 0.08, roof);
            }
            // Portico: four columns and a pediment.
            m.block(v(-0.16, 0.0, 0.06), v(0.16, 0.03, 0.2), STONE);
            for x in [-0.13f32, -0.05, 0.05, 0.13] {
                m.cylinder(x, 0.17, 0.03, h - 0.02, 0.014, 8, TRIM, TRIM);
            }
            m.block(v(-0.17, h - 0.03, 0.04), v(0.17, h, 0.21), TRIM);
            m.gable(-0.17, 0.04, 0.17, 0.21, h, 0.08, true, TRIM, TRIM);
            door(m, 0.0, 0.06 + 0.008, 0.07, 0.14, DARK_WOOD);
            for x in [-0.24f32, 0.24] {
                chimney(m, x, -0.12, h + 0.04, h + 0.2, BRICKS[0]);
            }
            // Garage wing and the circular drive.
            m.cuboid(v(0.72, 0.0, -0.3), v(0.95, 0.17, 0.02), brick, brick);
            m.hip(0.7, -0.32, 0.97, 0.04, 0.17, 0.07, roof);
            m.block(v(0.76, 0.0, 0.021), v(0.91, 0.13, 0.026), rgb(0.42, 0.42, 0.44));
            let gravel = with(rgb(0.66, 0.62, 0.54), mat::BALLAST);
            m.pad(-0.45, 0.24, 0.45, 0.32, 0.008, gravel);
            for x in [-0.45f32, 0.37] {
                m.pad(x, 0.24, x + 0.08, 0.42, 0.008, gravel);
            }
            m.pad(0.78, 0.02, 0.9, 0.42, 0.008, gravel);
            // Clipped hedges and a pair of trees.
            let hedge = with(rgb(0.2, 0.4, 0.18), mat::LEAVES);
            m.block(v(-0.96, 0.0, 0.38), v(-0.47, 0.06, 0.42), hedge);
            m.block(v(-0.35, 0.0, 0.38), v(0.35, 0.06, 0.42), hedge);
            m.block(v(0.47, 0.0, 0.38), v(0.76, 0.06, 0.42), hedge);
            for (x, z) in [(-0.82f32, -0.05f32), (-0.85, -0.35)] {
                m.cylinder(x, z, 0.0, 0.12, 0.02, 6, DARK_WOOD, DARK_WOOD);
                m.sphere([x, 0.25, z], [0.13, 0.12, 0.13], with(rgb(0.24, 0.46, 0.22), mat::LEAVES), 8, 5);
            }
        }
        // Apartment court: two wings out to the street round a garden
        // court, the back range joining them.
        _ => {
            let wall = STUCCO[(var as usize + 1) % 4];
            let accent = if var == 0 { TERRACOTTA } else { MOTOR_TEAL };
            let floors = 2 + l as usize;
            let h = 0.17 * floors as f32;
            let roof = rgb(0.5, 0.5, 0.48);
            let (z0, z1) = (-0.42, 0.34);
            m.cuboid(v(-0.94, 0.0, z0), v(0.94, h, -0.1), wall, roof);
            m.windows(v(-0.94, 0.0, z0), v(0.94, h, -0.1), floors, 12, 2, WINDOW);
            for (a, b) in [(-0.94f32, -0.5f32), (0.5, 0.94)] {
                m.cuboid(v(a, 0.0, -0.1), v(b, h, z1), wall, roof);
                m.windows(v(a, 0.0, -0.1), v(b, h, z1), floors, 3, 3, WINDOW);
                m.block(v(a - 0.01, h - 0.03, z1 - 0.01), v(b + 0.01, h + 0.02, z1 + 0.01), accent);
            }
            // The court: lawn, a path and a fountain.
            m.pad(-0.5, -0.1, 0.5, z1, 0.008, with(rgb(0.36, 0.58, 0.3), mat::GRASS));
            m.pad(-0.05, -0.1, 0.05, z1, 0.009, STONE);
            m.cylinder(0.0, 0.12, 0.0, 0.04, 0.07, 10, STONE, GLASS);
            m.block(v(-0.14, 0.17, -0.1), v(0.14, 0.2, -0.02), accent); // canopy
            door(m, 0.0, -0.1 + e, 0.1, 0.15, rgb(0.25, 0.25, 0.27));
            m.block(v(-0.5, 0.0, z1 - 0.02), v(0.5, 0.06, z1), wall); // low garden wall
        }
    }
}

/// Someone on foot, facing +Z, about a storey's height tall (0.1). Looks
/// 0..4 are the rail era (dark coats and bowlers, long skirts and big
/// hats, a workman in his cap, a girl in a pinafore); 4..8 the motor age
/// (suits and fedoras, knee-length dresses and cloches, shirtsleeves, a
/// boy). `frame` is one of two strides.
/// Pedestrian looks: four for each era (to 1914, 1915-44, 1945-69,
/// 1970-99, 2000 on), so `look / 4` is the era.
pub const PED_LOOKS: u8 = 20;
/// Those only met in the parks: a boy and a girl for each era, and ball
/// players of the home side and the visitors.
pub const KID_LOOKS: u8 = PED_LOOKS;
pub const HOME_SIDE: u8 = 30;
pub const VISITORS: u8 = 31;
pub const ALL_LOOKS: u8 = 32;
/// Frames in one walk cycle (two steps).
pub const PED_FRAMES: u8 = 8;

/// Does this look run rather than walk?
pub fn ped_runs(look: u8) -> bool {
    matches!(look, 15 | 19) || (KID_LOOKS..ALL_LOOKS).contains(&look)
}

/// How far someone of this look goes in one walk cycle (two steps), so the
/// feet keep pace with the ground.
pub fn ped_cycle(look: u8) -> f32 {
    let s = if ped_small(look) { 0.74 } else { 1.0 };
    if ped_runs(look) { 0.13 * s } else { 0.078 * s }
}

pub fn ped_small(look: u8) -> bool {
    look == 7 || (KID_LOOKS..HOME_SIDE).contains(&look)
}

#[derive(Clone, Copy, PartialEq)]
enum Hat {
    No,
    Top,
    Bowler,
    Flat,
    Fedora,
    Bonnet,
    Cloche,
    Boater,
    Cap,
}

#[derive(Clone, Copy, PartialEq)]
enum Lower {
    Trousers,
    LongSkirt,
    KneeSkirt,
    Shorts,
}

/// A small ball (eight sides, five bands): heads, hands, hats.
fn ball(m: &mut Mesh, c: V3, r: [f32; 3], color: Rgba) {
    const SEG: usize = 8;
    const BANDS: usize = 5;
    let pt = |a: usize, b: usize| -> V3 {
        let th = a as f32 / SEG as f32 * std::f32::consts::TAU;
        let ph = b as f32 / BANDS as f32 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
        [c[0] + r[0] * ph.cos() * th.cos(), c[1] + r[1] * ph.sin(), c[2] + r[2] * ph.cos() * th.sin()]
    };
    for b in 0..BANDS {
        for a in 0..SEG {
            let (p0, p1, p2, p3) = (pt(a, b), pt(a + 1, b), pt(a + 1, b + 1), pt(a, b + 1));
            if b == 0 {
                m.tri_out(p0, p2, p3, color, c);
            } else if b == BANDS - 1 {
                m.tri_out(p0, p1, p2, color, c);
            } else {
                m.quad_out(p0, p1, p2, p3, color, c);
            }
        }
    }
}

/// A box that narrows or widens from bottom to top (half sizes in x, z),
/// its bottom centre at `b`, its top centre at `t`.
fn taper(m: &mut Mesh, b: V3, bw: [f32; 2], t: V3, tw: [f32; 2], color: Rgba) {
    let c = scale(add(b, t), 0.5);
    let lo = |sx: f32, sz: f32| [b[0] + sx * bw[0], b[1], b[2] + sz * bw[1]];
    let hi = |sx: f32, sz: f32| [t[0] + sx * tw[0], t[1], t[2] + sz * tw[1]];
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for k in 0..4 {
        let (a, d) = (corners[k], corners[(k + 1) % 4]);
        m.quad_out(lo(a.0, a.1), lo(d.0, d.1), hi(d.0, d.1), hi(a.0, a.1), color, c);
    }
    m.quad_out(hi(-1.0, -1.0), hi(1.0, -1.0), hi(1.0, 1.0), hi(-1.0, 1.0), color, c);
    m.quad_out(lo(-1.0, -1.0), lo(1.0, -1.0), lo(1.0, 1.0), lo(-1.0, 1.0), color, c);
}

/// A skirt or coat tail: an eight-sided cone cut off at the top.
fn frustum(m: &mut Mesh, b: V3, rb: f32, t: V3, rt: f32, color: Rgba) {
    const SEG: usize = 8;
    let c = scale(add(b, t), 0.5);
    for k in 0..SEG {
        let a0 = k as f32 / SEG as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / SEG as f32 * std::f32::consts::TAU;
        let p = |o: V3, r: f32, a: f32| [o[0] + r * a.cos(), o[1], o[2] + r * a.sin()];
        m.quad_out(p(b, rb, a0), p(b, rb, a1), p(t, rt, a1), p(t, rt, a0), color, c);
    }
}

/// What someone of a look wears: top, lower colour, lower kind, hat, hat
/// colour, long coat, short sleeves, bag (colour, on the back), shoes.
type Dress = (Rgba, Rgba, Lower, Hat, Rgba, bool, bool, Option<(Rgba, bool)>, Rgba);

/// A look's skin, hair and clothes.
fn dress(look: u8) -> (Rgba, Rgba, Dress) {
    const SKINS: [Rgba; 4] = [[0.87, 0.70, 0.58, 1.0], [0.74, 0.55, 0.41, 1.0], [0.54, 0.37, 0.26, 1.0], [0.36, 0.25, 0.18, 1.0]];
    const HAIR: [Rgba; 5] = [[0.24, 0.16, 0.10, 1.0], [0.08, 0.07, 0.07, 1.0], [0.72, 0.58, 0.32, 1.0], [0.45, 0.20, 0.10, 1.0], [0.55, 0.53, 0.50, 1.0]];
    let skin = SKINS[(look as usize * 3 + 1) % 4];
    let hair = HAIR[(look as usize * 7 + 2) % 5];
    let c = |r: f32, g: f32, b: f32| rgb(r, g, b);
    let shoes_dark = c(0.10, 0.09, 0.09);
    let white = c(0.92, 0.92, 0.90);
    let worn: Dress = match look {
        // To 1914: frock coat and topper; a long dress and bonnet; a
        // clerk in a bowler; a blouse, long skirt and straw boater.
        0 => (c(0.12, 0.12, 0.14), c(0.30, 0.30, 0.32), Lower::Trousers, Hat::Top, c(0.08, 0.08, 0.09), true, false, None, shoes_dark),
        1 => (c(0.45, 0.16, 0.20), c(0.45, 0.16, 0.20), Lower::LongSkirt, Hat::Bonnet, c(0.86, 0.80, 0.68), false, false, None, shoes_dark),
        2 => (c(0.42, 0.32, 0.22), c(0.25, 0.24, 0.28), Lower::Trousers, Hat::Bowler, c(0.16, 0.14, 0.13), false, false, None, shoes_dark),
        3 => (c(0.90, 0.88, 0.84), c(0.18, 0.20, 0.32), Lower::LongSkirt, Hat::Boater, c(0.86, 0.76, 0.50), false, false, None, shoes_dark),
        // 1915-44: a suit and fedora; a coat to the knee and a cloche;
        // overalls; a boy in a jersey and shorts.
        4 => (c(0.38, 0.38, 0.40), c(0.36, 0.36, 0.38), Lower::Trousers, Hat::Fedora, c(0.25, 0.22, 0.20), false, false, None, shoes_dark),
        5 => (c(0.62, 0.20, 0.18), c(0.62, 0.20, 0.18), Lower::KneeSkirt, Hat::Cloche, c(0.20, 0.18, 0.22), true, false, Some((c(0.15, 0.12, 0.10), false)), shoes_dark),
        6 => (c(0.25, 0.35, 0.55), c(0.25, 0.35, 0.55), Lower::Trousers, Hat::Flat, c(0.28, 0.27, 0.26), false, false, None, c(0.30, 0.20, 0.12)),
        7 => (c(0.20, 0.25, 0.45), c(0.40, 0.40, 0.42), Lower::Shorts, Hat::No, hair, false, false, None, shoes_dark),
        // 1945-69: a navy suit and hat; a full-skirted dress with a white
        // bag; a teenager in T-shirt and jeans; a cardigan and skirt.
        8 => (c(0.20, 0.22, 0.30), c(0.20, 0.22, 0.30), Lower::Trousers, Hat::Fedora, c(0.35, 0.35, 0.36), false, false, None, shoes_dark),
        9 => (c(0.25, 0.60, 0.62), c(0.25, 0.60, 0.62), Lower::KneeSkirt, Hat::No, hair, false, true, Some((white, false)), c(0.85, 0.20, 0.20)),
        10 => (white, c(0.22, 0.30, 0.48), Lower::Trousers, Hat::No, hair, false, true, None, white),
        11 => (c(0.86, 0.56, 0.62), c(0.45, 0.45, 0.47), Lower::KneeSkirt, Hat::No, hair, false, false, Some((c(0.35, 0.22, 0.15), false)), shoes_dark),
        // 1970-99: an orange shirt and brown flares; a purple top and
        // cream trousers; double denim; a red tracksuit, jogging.
        12 => (c(0.85, 0.50, 0.20), c(0.45, 0.32, 0.20), Lower::Trousers, Hat::No, hair, false, false, None, c(0.30, 0.20, 0.12)),
        13 => (c(0.50, 0.30, 0.60), c(0.86, 0.80, 0.68), Lower::Trousers, Hat::No, hair, false, false, Some((c(0.20, 0.18, 0.16), false)), shoes_dark),
        14 => (c(0.32, 0.42, 0.62), c(0.25, 0.32, 0.50), Lower::Trousers, Hat::No, hair, false, false, None, white),
        15 => (c(0.75, 0.15, 0.15), c(0.75, 0.15, 0.15), Lower::Trousers, Hat::No, hair, false, false, None, white),
        // 2000 on: a hoodie with a backpack; a camel coat and leggings; a
        // dark suit; a runner in shorts and a cap.
        16 => (c(0.50, 0.50, 0.52), c(0.18, 0.22, 0.35), Lower::Trousers, Hat::No, hair, false, false, Some((c(0.10, 0.10, 0.12), true)), white),
        17 => (c(0.72, 0.58, 0.40), c(0.10, 0.10, 0.11), Lower::Trousers, Hat::No, hair, true, false, Some((c(0.25, 0.15, 0.10), false)), shoes_dark),
        18 => (c(0.20, 0.20, 0.22), c(0.20, 0.20, 0.22), Lower::Trousers, Hat::No, hair, false, false, None, shoes_dark),
        19 => (c(0.70, 0.85, 0.20), c(0.10, 0.10, 0.12), Lower::Shorts, Hat::Cap, white, false, true, None, white),
        // Children, a boy and a girl an era: knickers and a flat cap, a
        // pinafore; a jersey and shorts, a print frock; a tee shirt and
        // jeans; and so on.
        20 => (c(0.56, 0.46, 0.35), c(0.26, 0.23, 0.21), Lower::Shorts, Hat::Flat, c(0.30, 0.26, 0.22), false, false, None, shoes_dark),
        21 => (c(0.92, 0.90, 0.86), c(0.50, 0.58, 0.70), Lower::KneeSkirt, Hat::No, hair, false, false, None, shoes_dark),
        22 => (c(0.22, 0.42, 0.28), c(0.40, 0.36, 0.30), Lower::Shorts, Hat::Flat, c(0.36, 0.34, 0.32), false, false, None, shoes_dark),
        23 => (c(0.90, 0.76, 0.34), c(0.90, 0.76, 0.34), Lower::KneeSkirt, Hat::No, hair, false, true, None, shoes_dark),
        24 => (c(0.80, 0.20, 0.17), c(0.24, 0.32, 0.50), Lower::Trousers, Hat::No, hair, false, true, None, white),
        25 => (c(0.92, 0.55, 0.66), c(0.92, 0.55, 0.66), Lower::KneeSkirt, Hat::No, hair, false, true, None, white),
        26 => (c(0.93, 0.76, 0.18), c(0.20, 0.34, 0.66), Lower::Shorts, Hat::No, hair, false, true, None, white),
        27 => (c(0.20, 0.66, 0.68), c(0.70, 0.26, 0.48), Lower::Trousers, Hat::No, hair, false, true, None, white),
        28 => (c(0.20, 0.45, 0.80), c(0.45, 0.45, 0.47), Lower::Shorts, Hat::Cap, c(0.85, 0.25, 0.20), false, true, None, white),
        29 => (c(0.58, 0.32, 0.74), c(0.20, 0.20, 0.28), Lower::Trousers, Hat::No, hair, false, true, None, c(0.95, 0.60, 0.75)),
        // The home side's whites, and the visitors' greys.
        HOME_SIDE => (white, white, Lower::Trousers, Hat::Cap, c(0.75, 0.14, 0.14), false, true, None, shoes_dark),
        VISITORS => (c(0.58, 0.60, 0.63), c(0.58, 0.60, 0.63), Lower::Trousers, Hat::Cap, c(0.14, 0.18, 0.38), false, true, None, shoes_dark),
        // An ambulance's attendants (`bearers`): a white coat and cap; a
        // white tunic; a navy jacket.
        32 => (white, c(0.16, 0.16, 0.18), Lower::Trousers, Hat::Cap, white, true, false, None, shoes_dark),
        33 => (white, white, Lower::Trousers, Hat::No, hair, false, true, None, shoes_dark),
        _ => (c(0.13, 0.20, 0.38), c(0.11, 0.14, 0.24), Lower::Trousers, Hat::No, hair, false, false, None, shoes_dark),
    };
    (skin, hair, worn)
}

/// How someone holds themselves, facing +Z: where their hips are, their
/// knees and ankles, shoulders (the middle), elbows and wrists, the left
/// (-X) first; and whether they're on their feet (so a skirt or a coat
/// hangs).
pub(crate) struct Pose {
    pub hip: V3,
    pub legs: [(V3, V3); 2],
    pub shoulders: V3,
    pub arms: [(V3, V3); 2],
    pub stands: bool,
}

/// Hips and shoulders above the ground, standing straight; and how long
/// thighs, shins, upper arms and forearms are.
pub(crate) const HIP: f32 = 0.050;
pub(crate) const SHOULDER: f32 = 0.083;
pub(crate) const LIMBS: [f32; 4] = [0.024, 0.023, 0.016, 0.015];

/// Someone walking, facing +Z, feet on the ground at y = 0 and about 0.1
/// tall (a child less). `frame` is the point in the walk cycle: legs in
/// two parts with the knee bending on the forward swing, the body dropping
/// a little with the stride, arms swinging against the legs.
fn pedestrian(m: &mut Mesh, look: u8, frame: u8) {
    let pose = walking(look, frame);
    person(m, look, &pose);
}

/// How someone of a look holds themselves at a frame of their walk.
fn walking(look: u8, frame: u8) -> Pose {
    use std::f32::consts::{PI, TAU};
    let runs = ped_runs(look);
    let woman = is_woman(look);
    // The pose for this frame.
    let p = frame as f32 / PED_FRAMES as f32 * TAU;
    let (amp, knee_bend, arm_amp) = if runs { (0.62, 1.3, 0.7) } else { (0.42, 0.55, 0.38) };
    let hip_y = HIP;
    let [l1, l2, u1, u2] = LIMBS;
    let legs: Vec<(f32, V3, V3)> = [-1.0f32, 1.0]
        .iter()
        .map(|&side| {
            let q = p + if side > 0.0 { PI } else { 0.0 };
            let th = amp * q.sin();
            let ph = knee_bend * q.cos().max(0.0) + if runs { 0.25 } else { 0.05 };
            let knee = [side * 0.0055, hip_y - l1 * th.cos(), l1 * th.sin()];
            let ankle = add(knee, [0.0, -l2 * (th - ph).cos(), l2 * (th - ph).sin()]);
            (side, knee, ankle)
        })
        .collect();
    // Drop the body so the lower foot is on the ground (a runner is off it
    // for a moment mid-stride).
    let low_foot = legs.iter().map(|l| l.2[1]).fold(f32::MAX, f32::min);
    let drop = low_foot - 0.003 - if runs { 0.004 * (2.0 * p).cos().max(0.0) } else { 0.0 };
    let dn = |v: V3| [v[0], v[1] - drop, v[2]];
    let hip = hip_y - drop;
    let lean = if runs { 0.004 } else { 0.0 };

    let sh_y = SHOULDER - drop;
    let sw = shoulder_half(woman);
    // Arms swing against the legs; the elbow bends more going forward.
    let arms = [-1.0f32, 1.0].map(|side| {
        let qa = p + if side > 0.0 { 0.0 } else { PI };
        let al = arm_amp * qa.sin();
        let el = if runs { 1.4 } else { 0.2 + 0.35 * qa.sin().max(0.0) };
        let e = add([side * (sw + 0.0008), sh_y - 0.0025, lean], [side * 0.0012, -u1 * al.cos(), u1 * al.sin()]);
        (e, add(e, [side * 0.0004, -u2 * (al + el).cos(), u2 * (al + el).sin()]))
    });
    let legs = [0, 1].map(|k| (dn(legs[k].1), dn(legs[k].2)));
    Pose { hip: [0.0, hip, 0.0], legs, shoulders: [0.0, sh_y, lean], arms, stands: true }
}

/// The two who carry an ambulance's stretcher, one before the other, the
/// stretcher between them: `k` is their walk's frame, then whether there's
/// someone on it, then their dress.
fn bearers(m: &mut Mesh, k: u8) {
    let (frame, laden, dress) = (k % PED_FRAMES, k / PED_FRAMES % 2 == 1, k / PED_FRAMES / 2);
    const Y: f32 = 0.040;
    for (z, fore) in [(0.076f32, -1.0f32), (-0.076, 1.0)] {
        // (Out of step, so as not to swing it.)
        let mut pose = walking(32 + dress, (frame + if fore < 0.0 { 0 } else { PED_FRAMES / 2 }) % PED_FRAMES);
        let sh = pose.shoulders[1];
        pose.arms = [-1.0f32, 1.0].map(|s| ([s * 0.0140, 0.5 * (sh + Y) + 0.002, fore * 0.002], [s * 0.0135, Y, fore * 0.010]));
        let mut one = Mesh::new();
        person(&mut one, 32 + dress, &pose);
        m.append(&one, 0.0, v(0.0, 0.0, z));
    }
    let pole = if dress == 2 { with(rgb(0.86, 0.72, 0.16), mat::METAL) } else { with(rgb(0.52, 0.38, 0.22), mat::PLANKS) };
    for x in [-0.0135f32, 0.0135] {
        m.beam(v(x, Y, -0.068), v(x, Y, 0.068), 0.0016, pole);
    }
    m.block(v(-0.0130, Y - 0.001, -0.046), v(0.0130, Y + 0.001, 0.046), with(rgb(0.78, 0.76, 0.68), mat::PLAIN));
    if laden {
        // Under a blanket, their head on a pillow at the back.
        let blanket = with(if dress == 2 { rgb(0.62, 0.78, 0.86) } else { rgb(0.62, 0.20, 0.18) }, mat::PLAIN);
        ball(m, v(0.0, Y + 0.005, 0.008), [0.0118, 0.0070, 0.037], blanket);
        m.block(v(-0.009, Y + 0.001, -0.045), v(0.009, Y + 0.005, -0.030), rgb(0.94, 0.94, 0.92));
        ball(m, v(0.0, Y + 0.010, -0.036), [0.0064, 0.0068, 0.0074], rgb(0.80, 0.62, 0.50));
        ball(m, v(0.0, Y + 0.011, -0.0395), [0.0066, 0.0066, 0.0060], rgb(0.24, 0.16, 0.10));
    }
}

/// The first of the horse-drawn ambulance's frames among the ambulances.
pub const HORSE_AMBULANCE: u8 = 3;

/// A horse-drawn ambulance: a closed white van behind a bay, a red cross
/// on its side, its driver under the roof's peak with a gong at their foot.
fn horse_ambulance(m: &mut Mesh, frame: u8) {
    let white = with(rgb(0.93, 0.92, 0.88), mat::PAINT);
    let red = with(rgb(0.74, 0.12, 0.11), mat::PAINT);
    let dark = with(rgb(0.13, 0.17, 0.22), mat::PAINT);
    let brass = with(rgb(0.85, 0.68, 0.30), mat::METAL);
    horse(m, 0.0, 0.165, rgb(0.42, 0.24, 0.14), gait(frame));
    for s in [-1.0f32, 1.0] {
        m.beam(v(s * 0.030, 0.082, 0.045), v(s * 0.026, 0.090, 0.135), 0.004, DARK_WOOD); // shafts
    }
    m.cuboid(v(-0.050, 0.056, -0.170), v(0.050, 0.070, 0.055), dark, dark); // floor
    m.cuboid(v(-0.052, 0.070, -0.168), v(0.052, 0.168, 0.008), white, white);
    m.block(v(-0.0530, 0.070, -0.169), v(0.0530, 0.084, 0.009), dark);
    m.block(v(-0.057, 0.168, -0.174), v(0.057, 0.174, 0.052), dark); // roof, out over the driver
    for s in [-1.0f32, 1.0] {
        let x = s * 0.0530;
        m.block(v(x - 0.0008, 0.116, -0.104), v(x + 0.0008, 0.128, -0.056), red);
        m.block(v(x - 0.0008, 0.098, -0.086), v(x + 0.0008, 0.146, -0.074), red);
        m.block(v(x - 0.0006, 0.118, -0.036), v(x + 0.0006, 0.150, -0.006), WINDOW);
        m.block(v(x - 0.0006, 0.118, -0.154), v(x + 0.0006, 0.150, -0.124), WINDOW);
        m.beam(v(s * 0.050, 0.070, 0.050), v(s * 0.050, 0.170, 0.050), 0.0022, dark);
        m.cylinder(s * 0.058, 0.030, 0.112, 0.130, 0.006, 8, brass, LAMP_GLOW);
        spoked_wheel(m, s * 0.062, -0.110, 0.048, 12, red);
        spoked_wheel(m, s * 0.062, 0.030, 0.036, 10, red);
    }
    m.block(v(-0.044, 0.070, 0.010), v(0.044, 0.098, 0.030), dark); // seat
    m.block(v(-0.046, 0.070, 0.052), v(0.046, 0.094, 0.056), dark); // dash
    driver(m, -0.014, 0.098, 0.020, rgb(0.14, 0.17, 0.28));
    m.cylinder_x(-0.004, 0.004, 0.082, 0.060, 0.009, 10, brass, brass); // the gong
    // A step and handles behind.
    m.block(v(-0.034, 0.040, -0.188), v(0.034, 0.045, -0.166), dark);
    m.block(v(-0.0012, 0.074, -0.1695), v(0.0012, 0.164, -0.1680), dark);
}

fn is_woman(look: u8) -> bool {
    matches!(look, 1 | 3 | 5 | 9 | 11 | 13 | 17 | 21 | 23 | 25 | 27 | 29)
}

/// Half the shoulders' width.
fn shoulder_half(woman: bool) -> f32 {
    if woman { 0.0104 } else { 0.0117 }
}

/// Someone of a look, holding themselves so.
pub(crate) fn person(m: &mut Mesh, look: u8, pose: &Pose) {
    let start = m.positions.len();
    let (skin, hair, (top, low, lower, hat, hat_c, long_coat, short_sleeves, bag, shoes)) = dress(look);
    let c = |r: f32, g: f32, b: f32| rgb(r, g, b);
    let woman = is_woman(look);
    let hose = if matches!(look, 5 | 11) { c(0.78, 0.64, 0.54) } else { skin };
    let (hip, drop) = (pose.hip[1], HIP - pose.hip[1]);
    let [_, sh_y, lean] = pose.shoulders;
    let sh_x = pose.shoulders[0];
    let hip_z = pose.hip[2];
    // Legs, feet, skirts.
    for (side, &(k, a)) in [-1.0f32, 1.0].into_iter().zip(&pose.legs) {
        let h = [side * 0.0055, hip, hip_z];
        let (thigh_c, shin_c) = match lower {
            Lower::Trousers => (low, low),
            Lower::Shorts => (low, skin),
            Lower::KneeSkirt => (hose, hose),
            Lower::LongSkirt => (low, low),
        };
        if !pose.stands && matches!(lower, Lower::LongSkirt | Lower::KneeSkirt) {
            // Seated, a skirt lies over the knees.
            m.beam(h, k, 0.0062, low);
            if lower == Lower::LongSkirt {
                m.beam(k, a, 0.0060, low);
            } else {
                m.beam(k, a, 0.0036, shin_c);
            }
        } else if lower != Lower::LongSkirt {
            m.beam(h, k, 0.0043, thigh_c);
            m.beam(k, a, 0.0036, shin_c);
        }
        let fy = (a[1] - 0.003).max(0.0);
        m.block([a[0] - 0.0035, fy, a[2] - 0.003], [a[0] + 0.0035, fy + 0.0045, a[2] + 0.0075], shoes);
    }
    let mid_z = 0.5 * (pose.legs[0].1[2] + pose.legs[1].1[2]);
    match lower {
        Lower::LongSkirt | Lower::KneeSkirt if !pose.stands => {}
        Lower::LongSkirt => frustum(m, [0.0, 0.004, mid_z * 0.3], 0.017, [0.0, hip + 0.006, 0.0], 0.0105, low),
        Lower::KneeSkirt => frustum(m, [0.0, 0.026 - drop * 0.5, mid_z * 0.15], 0.0155, [0.0, hip + 0.006, 0.0], 0.0105, low),
        Lower::Shorts => {
            m.block([-0.0105, hip - if pose.stands { 0.009 } else { 0.004 }, hip_z - 0.0065], [0.0105, hip + 0.004, hip_z + 0.0065], low);
        }
        Lower::Trousers => {
            m.block([-0.0100, hip - 0.004, hip_z - 0.0062], [0.0100, hip + 0.004, hip_z + 0.0062], low);
        }
    }
    if long_coat && pose.stands {
        frustum(m, [0.0, if woman { 0.022 } else { 0.026 } - drop * 0.5, mid_z * 0.15], 0.0135, [0.0, hip + 0.006, 0.0], 0.0108, top);
    }

    // Body: narrower at the waist, out to the shoulders.
    let (sw, ww) = (shoulder_half(woman), if woman { 0.0080 } else { 0.0090 });
    taper(m, [0.0, hip - 0.002, hip_z], [ww, 0.0064], [sh_x, sh_y, lean], [sw, 0.0072], top);
    if let Some((bc, back)) = bag.filter(|_| pose.stands) {
        if back {
            m.block([-0.0085, sh_y - 0.025, -0.0135], [0.0085, sh_y - 0.003, -0.0068], bc);
        } else {
            m.block([0.0145, hip - 0.006, -0.004], [0.0185, hip + 0.006, 0.005], bc);
            m.beam([0.0165, hip + 0.006, 0.0], [0.0128, sh_y, lean], 0.0008, bc);
        }
    }
    for (side, &(e, w)) in [-1.0f32, 1.0].into_iter().zip(&pose.arms) {
        let s0 = [sh_x + side * (sw + 0.0008), sh_y - 0.0025, lean];
        m.beam(s0, e, 0.0033, top);
        m.beam(e, w, 0.0029, if short_sleeves { skin } else { top });
        ball(m, w, [0.0027, 0.0030, 0.0027], skin);
        ball(m, s0, [0.0036, 0.0036, 0.0036], top);
    }
    // Neck, head, hair, hat.
    let hz = lean * 1.3;
    m.beam([sh_x, sh_y - 0.001, lean], [sh_x, sh_y + 0.005, hz], 0.0027, skin);
    let head = [sh_x, sh_y + 0.0105, hz + 0.0004];
    ball(m, head, [0.0066, 0.0077, 0.0071], skin);
    let hair_on = !matches!(hat, Hat::Top | Hat::Bonnet | Hat::Cloche);
    if hair_on {
        ball(m, add(head, [0.0, 0.0022, -0.0024]), [0.0071, 0.0070, 0.0066], hair);
    }
    if woman && !matches!(hat, Hat::Bonnet | Hat::Cloche) {
        // Hair to the shoulders, or up in a bun before the 1920s.
        if look < 4 {
            ball(m, add(head, [0.0, 0.004, -0.007]), [0.0038, 0.0038, 0.0038], hair);
        } else {
            m.block(add(head, [-0.0068, -0.010, -0.0072]), add(head, [0.0068, 0.003, -0.0015]), hair);
        }
    }
    let crown = head[1] + 0.0066;
    let darker = darken(hat_c, 0.7);
    match hat {
        Hat::No => {}
        Hat::Top => {
            m.cylinder(head[0], head[2], crown - 0.0006, crown + 0.0005, 0.0105, 8, hat_c, hat_c);
            m.cylinder(head[0], head[2], crown, crown + 0.0125, 0.0066, 8, hat_c, hat_c);
        }
        Hat::Bowler => {
            m.cylinder(head[0], head[2], crown - 0.0006, crown + 0.0004, 0.0098, 8, hat_c, hat_c);
            ball(m, [head[0], crown, head[2]], [0.0068, 0.0058, 0.0068], hat_c);
        }
        Hat::Flat => {
            ball(m, [head[0], crown - 0.001, head[2] + 0.001], [0.0075, 0.0028, 0.0081], hat_c);
            m.block([head[0] - 0.0055, crown - 0.0022, head[2] + 0.005], [head[0] + 0.0055, crown - 0.001, head[2] + 0.0102], hat_c);
        }
        Hat::Fedora => {
            m.cylinder(head[0], head[2], crown - 0.0008, crown, 0.0112, 8, hat_c, hat_c);
            m.cylinder(head[0], head[2], crown, crown + 0.0016, 0.0067, 8, darker, darker);
            m.cylinder(head[0], head[2], crown + 0.0016, crown + 0.0058, 0.0064, 8, hat_c, hat_c);
        }
        Hat::Bonnet => {
            ball(m, add(head, [0.0, 0.0015, -0.0016]), [0.0084, 0.0086, 0.0076], hat_c);
        }
        Hat::Cloche => {
            ball(m, add(head, [0.0, 0.0025, -0.0004]), [0.0079, 0.0064, 0.0079], hat_c);
        }
        Hat::Boater => {
            m.cylinder(head[0], head[2], crown - 0.0005, crown + 0.0004, 0.0108, 8, hat_c, hat_c);
            m.cylinder(head[0], head[2], crown, crown + 0.0032, 0.0068, 8, darker, hat_c);
        }
        Hat::Cap => {
            ball(m, [head[0], crown - 0.0012, head[2]], [0.0072, 0.0045, 0.0072], hat_c);
            m.block([head[0] - 0.0045, crown - 0.0022, head[2] + 0.005], [head[0] + 0.0045, crown - 0.0012, head[2] + 0.0105], hat_c);
        }
    }
    if ped_small(look) {
        for v in &mut m.positions[start..] {
            *v = scale(*v, 0.74);
        }
    }
}

/// Townhouse styles: 0 motor age, then the four later decades; 5 the
/// 2000s' gabled townhomes over garages (beside 4's flat-roofed ones).
pub const TOWNHOUSE_STYLES: u8 = 6;
/// Tower and office styles: 0 1970s, 1 1980s-90s, 2 2000s on.
pub const HIGHRISE_STYLES: u8 = 3;

/// A terrace of three townhouses across the lot, front toward +Z.
fn townhouse(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let fh = 0.15;
    let floors = 1 + lvl.min(2) as usize;
    let h = fh * floors as f32;
    let (z0, z1) = (-0.3, 0.16);
    // Two, three or four houses to the terrace.
    let n = [3usize, 2, 4][var as usize % 3];
    let uw = 0.9 / n as f32;
    let units: Vec<(f32, f32)> = (0..n).map(|k| (-0.45 + uw * k as f32, -0.45 + uw * (k + 1) as f32)).collect();
    m.pad(-0.48, z1, 0.48, 0.48, 0.004, LAWN);
    match s {
        0 => {
            // Brick terrace under one long slate roof, a bay window each.
            let wall = BRICKS[var as usize % 4];
            m.cuboid(v(-0.45, 0.0, z0), v(0.45, h, z1), wall, wall);
            m.windows(v(-0.45, 0.0, z0), v(0.45, h, z1), floors, 2 * n, 2, WINDOW);
            m.gable(-0.45, z0, 0.45, z1, h, 0.12, false, SLATE, wall);
            for &(a, b) in &units {
                let c = 0.5 * (a + b);
                let bw = (0.4 * (b - a)).min(0.1);
                m.cuboid(v(c - bw, 0.0, z1), v(c - 0.01, fh * 0.85, z1 + 0.06), wall, SLATE);
                m.block(v(c - bw + 0.01, fh * 0.3, z1 + 0.06), v(c - 0.02, fh * 0.7, z1 + 0.062), WINDOW);
                door(m, c + 0.6 * bw, z1, 0.05, 0.11, TRIM);
                m.block(v(c + 0.2 * bw, 0.0, z1), v(c + bw, 0.025, z1 + 0.06), STONE);
            }
        }
        1 => {
            // Postwar: pale brick under a low hip roof, a car port at the end.
            let wall = PASTELS[var as usize % 4];
            m.cuboid(v(-0.45, 0.0, z0), v(0.33, h, z1), wall, wall);
            m.windows(v(-0.45, 0.0, z0), v(0.33, h, z1), floors, 6, 2, WINDOW);
            m.hip(-0.47, z0 - 0.02, 0.35, z1 + 0.02, h, 0.07, HOUSE_ROOFS[var as usize % 4]);
            for &(a, b) in &units {
                if 0.5 * (a + b) < 0.3 {
                    door(m, 0.5 * (a + b), z1, 0.05, 0.11, POP[var as usize % 4]);
                }
            }
            m.block(v(0.34, 0.0, z0 + 0.05), v(0.47, 0.1, z1), [0.55, 0.55, 0.55, 1.0]);
            later_car(m, 0.405, 0.32, true, var);
        }
        2 => {
            // Sixties-seventies: staggered units in wood siding, mono-pitch roofs.
            for (k, &(a, b)) in units.iter().enumerate() {
                let dz = if k % 2 == 0 { 0.0 } else { -0.06 };
                let wall = if (k as u8 + var) % 2 == 0 { DARK_WOOD } else { WOOD };
                m.cuboid(v(a, 0.0, z0 + dz), v(b, h, z1 + dz), wall, wall);
                m.windows(v(a, 0.0, z0 + dz), v(b, h, z1 + dz), floors, 2, 2, WINDOW);
                m.quad_out(v(a - 0.01, h + 0.1, z0 + dz - 0.02), v(b + 0.01, h + 0.1, z0 + dz - 0.02), v(b + 0.01, h, z1 + dz + 0.03), v(a - 0.01, h, z1 + dz + 0.03), TAR, v(0.5 * (a + b), 0.0, 0.0));
                door(m, a + 0.06, z1 + dz, 0.06, 0.11, SEVENTIES[k % 4]);
            }
        }
        3 => {
            // Eighties-nineties: stucco, a steep gable to the street per house.
            for (k, &(a, b)) in units.iter().enumerate() {
                let wall = STUCCO[(k + var as usize) % 4];
                m.cuboid(v(a, 0.0, z0), v(b, h, z1), wall, wall);
                m.windows(v(a, 0.0, z0), v(b, h, z1), floors, 2, 2, WINDOW);
                m.gable(a, z0, b, z1, h, 0.16, true, HOUSE_ROOFS[(k + 1) % 4], wall);
                door(m, 0.5 * (a + b), z1, 0.06, 0.12, TRIM);
                m.block(v(0.5 * (a + b) - 0.05, 0.0, z1), v(0.5 * (a + b) + 0.05, 0.02, z1 + 0.05), CONCRETE);
            }
        }
        5 => homes::townhomes(m, var, lvl),
        _ => {
            // 2000s on: flat-roofed in panels, roof terraces, big windows.
            let hh = h + fh;
            for (k, &(a, b)) in units.iter().enumerate() {
                let wall = PANELS[(k + var as usize) % 4];
                m.cuboid(v(a, 0.0, z0), v(b, hh, z1), wall, TAR);
                m.block(v(a + 0.03, fh * 0.15, z1), v(b - 0.03, hh - 0.04, z1 + 0.006), GLASS);
                m.block(v(a + 0.01, hh, z0 + 0.15), v(b - 0.01, hh + 0.03, z1), CONCRETE);
                m.block(v(a + 0.02, hh + 0.03, z1 - 0.005), v(b - 0.02, hh + 0.06, z1), IRON);
            }
            for x in [-0.3, 0.3] {
                tree(m, var.wrapping_add(x as u8), x, 0.38, 0.45);
            }
        }
    }
}

/// An apartment tower in its plaza, front toward +Z.
fn tower(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let fh = 0.15;
    let floors = 10 + 3 * lvl as usize;
    let h = fh * floors as f32;
    m.pad(-0.48, -0.48, 0.48, 0.48, 0.006, CONCRETE);
    match s {
        0 => {
            // Seventies slab: raw concrete, a band of balconies every floor
            // (odd variants: a square point block, taller).
            let (x0, z0, x1, z1) = if var % 2 == 1 { (-0.2, -0.22, 0.2, 0.16) } else { (-0.3, -0.18, 0.3, 0.12) };
            let floors = if var % 2 == 1 { floors + 3 } else { floors };
            let h = fh * floors as f32;
            let band = SEVENTIES[var as usize % 4];
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), CONCRETE, CONCRETE);
            m.windows(v(x0, fh, z0), v(x1, h, z1), floors - 1, 6, 3, WINDOW);
            for f in 1..floors {
                let y = fh * f as f32;
                m.block(v(x0, y, z1), v(x1, y + 0.025, z1 + 0.05), band);
            }
            m.block(v(x0, 0.0, z1), v(x1, fh * 0.9, z1 + 0.006), MIRROR);
            m.block(v(-0.08, h, -0.1), v(0.08, h + 0.1, 0.04), CONCRETE); // lift housing
            later_lot(m, -0.48, 0.48, 0.3, 4, var);
        }
        1 => {
            // Postmodern: brick or stone shaft with setbacks and a pyramid cap.
            let wall = if var >= 3 { [STONE, [0.78, 0.66, 0.56, 1.0], [0.70, 0.62, 0.50, 1.0]][var as usize % 3] } else { BRICKS[(var as usize + 1) % 4] };
            let tiers = if var >= 3 { [(0.28, 0.0, 0.4), (0.22, 0.4, 0.75), (0.16, 0.75, 1.0)] } else { [(0.3, 0.0, 0.55), (0.24, 0.55, 0.85), (0.18, 0.85, 1.0)] };
            for (r, a, b) in tiers {
                let (y0, y1) = (h * a, h * b);
                m.cuboid(v(-r, y0, -r * 0.8), v(r, y1, r * 0.8), wall, CONCRETE);
                let n = ((y1 - y0) / fh).round().max(1.0) as usize;
                m.windows(v(-r, y0, -r * 0.8), v(r, y1, r * 0.8), n, 4, 3, WINDOW);
                m.block(v(-r - 0.01, y1 - 0.03, -r * 0.8 - 0.01), v(r + 0.01, y1, r * 0.8 + 0.01), STONE);
            }
            let r = tiers[2].0;
            let cap = if var % 2 == 0 { [0.30, 0.45, 0.40, 1.0] } else { SLATE };
            m.hip(-r, -r * 0.8, r, r * 0.8, h, 0.22, cap);
            door(m, 0.0, 0.24, 0.1, 0.14, GLASS);
            for x in [-0.4, 0.4] {
                tree(m, var.wrapping_add(x as u8), x, 0.4, 0.5);
            }
        }
        _ => {
            // Glass tower: curtain wall with coloured spandrels and a crown
            // (variants 3 on: slimmer, the top stepped back).
            let (x0, z0, x1, z1) = if var >= 3 { (-0.18, -0.2, 0.18, 0.16) } else { (-0.24, -0.22, 0.24, 0.2) };
            if var >= 3 {
                m.cuboid(v(x0 - 0.08, 0.0, z0 - 0.06), v(x1 + 0.08, fh * 3.0, z1 + 0.06), MIRROR, CONCRETE);
            }
            let accent = POP[var as usize % 4];
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), MIRROR, CONCRETE);
            for f in (2..floors).step_by(3) {
                let y = fh * f as f32;
                m.block(v(x0 - 0.004, y, z0 - 0.004), v(x1 + 0.004, y + 0.02, z1 + 0.004), accent);
            }
            m.block(v(x0 + 0.02, h, z0 + 0.02), v(x1 - 0.02, h + 0.12, z1 - 0.02), [0.85, 0.87, 0.88, 1.0]);
            m.block(v(-0.008, h + 0.12, -0.008), v(0.008, h + 0.32, 0.008), IRON); // mast
            m.block(v(x0, 0.0, z1), v(x1, fh * 1.5, z1 + 0.006), GLASS);
            for x in [-0.38, 0.38] {
                tree(m, var.wrapping_add(x as u8), x, 0.38, 0.45);
            }
        }
    }
}

/// An office building, front toward +Z.
fn office(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let fh = 0.16;
    let floors = 6 + 3 * lvl as usize;
    let h = fh * floors as f32;
    m.pad(-0.48, -0.48, 0.48, 0.48, 0.006, CONCRETE);
    match s {
        0 => {
            if var >= 3 {
                // Brutalist: white concrete in deep horizontal bands, ribbon
                // windows set back between them.
                let (x0, z0, x1, z1) = (-0.36, -0.3, 0.36, 0.22);
                let conc = [CONCRETE, [0.86, 0.85, 0.80, 1.0], [0.66, 0.64, 0.60, 1.0]][var as usize % 3];
                m.cuboid(v(x0 + 0.03, 0.0, z0 + 0.03), v(x1 - 0.03, h, z1 - 0.03), WINDOW, TAR);
                for f in 0..floors {
                    let y = fh * f as f32 + fh * 0.45;
                    m.cuboid(v(x0, y, z0), v(x1, y + fh * 0.55, z1), conc, conc);
                }
                m.block(v(-0.1, h, -0.12), v(0.1, h + 0.1, 0.08), conc);
                return;
            }
            // International style: dark glass box on pilotis over a plaza.
            let (x0, z0, x1, z1) = (-0.34, -0.3, 0.34, 0.2);
            m.cuboid(v(x0 + 0.06, 0.0, z0 + 0.06), v(x1 - 0.06, fh, z1 - 0.06), GLASS, CONCRETE);
            for x in [x0 + 0.02, x1 - 0.04] {
                for z in [z0 + 0.02, z1 - 0.04] {
                    m.block(v(x, 0.0, z), v(x + 0.02, fh, z + 0.02), IRON);
                }
            }
            m.cuboid(v(x0, fh, z0), v(x1, h, z1), [0.10, 0.11, 0.13, 1.0], TAR);
            for f in 1..floors {
                m.block(v(x0 - 0.003, fh * f as f32, z0 - 0.003), v(x1 + 0.003, fh * f as f32 + 0.012, z1 + 0.003), IRON);
            }
            for k in 0..8 {
                let x = x0 + (x1 - x0) * k as f32 / 8.0;
                m.block(v(x, fh, z1), v(x + 0.006, h, z1 + 0.01), IRON);
            }
            m.block(v(-0.12, h, -0.1), v(0.12, h + 0.08, 0.06), CONCRETE);
        }
        1 => {
            // Postmodern: granite and banded windows, a broken-pediment top.
            let (x0, z0, x1, z1) = (-0.34, -0.28, 0.34, 0.2);
            let wall = [STONE, [0.62, 0.50, 0.46, 1.0], [0.78, 0.72, 0.62, 1.0]][var as usize % 3];
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
            for f in 1..floors {
                let y = fh * (f as f32 + 0.3);
                m.block(v(x0 - 0.004, y, z0 - 0.004), v(x1 + 0.004, y + fh * 0.4, z1 + 0.004), MIRROR);
            }
            m.cuboid(v(-0.12, 0.0, z1), v(0.12, fh * 1.6, z1 + 0.05), wall, wall);
            m.block(v(-0.08, 0.0, z1 + 0.05), v(0.08, fh * 1.3, z1 + 0.055), GLASS);
            m.gable(x0, z0, -0.04, z1, h, 0.14, true, wall, wall);
            m.gable(0.04, z0, x1, z1, h, 0.14, true, wall, wall);
        }
        _ => {
            // 2000s: blue curtain wall with vertical fins and a sloped crown
            // (variants 3 on: green-grey glass in three setbacks).
            let glass = if var >= 3 { with([0.40, 0.56, 0.54, 1.0], mat::GLASS) } else { with([0.36, 0.52, 0.66, 1.0], mat::GLASS) };
            if var >= 3 {
                for (k, r) in [0.36f32, 0.28, 0.2].into_iter().enumerate() {
                    let (y0, y1) = (h * k as f32 / 3.0, h * (k + 1) as f32 / 3.0);
                    m.cuboid(v(-r, y0, -r * 0.9), v(r, y1, r * 0.9), glass, CONCRETE);
                    m.block(v(-r - 0.004, y1 - 0.02, -r * 0.9 - 0.004), v(r + 0.004, y1, r * 0.9 + 0.004), [0.85, 0.86, 0.86, 1.0]);
                }
                m.block(v(-0.006, h, -0.006), v(0.006, h + 0.25, 0.006), IRON);
                return;
            }
            let (x0, z0, x1, z1) = (-0.3, -0.3, 0.3, 0.22);
            m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), glass, CONCRETE);
            for k in 0..=10 {
                let x = x0 + (x1 - x0) * k as f32 / 10.0;
                m.block(v(x - 0.004, fh, z1), v(x + 0.004, h, z1 + 0.025), [0.85, 0.86, 0.86, 1.0]);
            }
            m.quad_out(v(x0, h, z0), v(x1, h, z0), v(x1, h + 0.2, z1), v(x0, h + 0.2, z1), glass, v(0.0, 0.0, 0.0));
            m.block(v(x0, h, z1), v(x1, h + 0.2, z1 + 0.004), glass);
            m.block(v(x0 - 0.04, 0.0, z1), v(x1 + 0.04, 0.02, z1 + 0.14), [0.86, 0.86, 0.84, 1.0]);
            for x in [-0.42, 0.42] {
                tree(m, var.wrapping_add(x as u8), x, 0.4, 0.45);
            }
        }
    }
}


/// The second form of each later decade's house (variants 3-5).
fn later_house_alt(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let l = lvl as f32;
    match s {
        0 => {
            // Minimal traditional: a side-gabled box with a front-gabled
            // wing, a stoop under a little porch roof; a breezeway garage
            // on the bigger ones.
            let wall = [CLAPBOARD[var as usize % 4], BRICKS[(var as usize + 1) % 4]][(var + lvl) as usize % 2];
            let roof = HOUSE_ROOFS[var as usize % 4];
            let (x0, x1, z0, z1) = (-0.3, 0.08, -0.14, 0.08);
            m.cuboid(v(x0, 0.0, z0), v(x1, 0.16, z1), wall, wall);
            m.windows(v(x0, 0.0, z0), v(x1, 0.16, z1), 1, 3, 2, WINDOW);
            m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, 0.16, 0.11, false, roof, wall);
            m.cuboid(v(-0.04, 0.0, z1), v(0.08, 0.16, 0.16), wall, wall);
            m.gable(-0.05, z1 - 0.02, 0.09, 0.17, 0.16, 0.1, true, roof, wall);
            m.block(v(0.0, 0.05, 0.16), v(0.05, 0.11, 0.166), WINDOW);
            door(m, -0.13, z1, 0.045, 0.11, POP[(var + 2) as usize % 4]);
            m.block(v(-0.19, 0.12, z1), v(-0.07, 0.13, z1 + 0.06), roof);
            m.block(v(-0.18, 0.0, z1), v(-0.08, 0.02, z1 + 0.06), CONCRETE);
            if lvl >= 2 {
                m.block(v(x1, 0.0, -0.06), v(x1 + 0.08, 0.12, 0.04), TRIM); // breezeway
                m.cuboid(v(x1 + 0.08, 0.0, -0.1), v(x1 + 0.28, 0.14, 0.12), wall, wall);
                m.gable(x1 + 0.07, -0.11, x1 + 0.29, 0.13, 0.14, 0.07, true, roof, wall);
                m.block(v(x1 + 0.1, 0.0, 0.12), v(x1 + 0.26, 0.1, 0.126), TRIM);
                m.pad(x1 + 0.09, 0.12, x1 + 0.27, 0.48, 0.006, CONCRETE);
                later_car(m, x1 + 0.18, 0.32, true, var + lvl);
            }
            for x in [-0.28, -0.2] {
                m.block(v(x, 0.0, 0.18), v(x + 0.06, 0.05, 0.22), [0.24, 0.42, 0.22, 1.0]); // shrubs
            }
            tree(m, var.wrapping_add(1), 0.33, -0.34, 0.6);
        }
        1 => {
            if var == 5 {
                // A-frame: one steep roof to the ground, a glass gable end.
                let wood = WOOD;
                let roof = HOUSE_ROOFS[(var + lvl) as usize % 4];
                let (x0, x1, z0, z1) = (-0.2, 0.2, -0.28, 0.14);
                let h = 0.4 + 0.04 * l;
                m.gable(x0, z0, x1, z1, 0.0, h, true, roof, wood);
                m.quad_out(v(x0 + 0.04, 0.0, z1 + 0.004), v(x1 - 0.04, 0.0, z1 + 0.004), v(0.0, h - 0.06, z1 + 0.004), v(0.0, h - 0.06, z1 + 0.004), GLASS, v(0.0, 0.1, 0.0));
                m.block(v(x0, 0.0, z1), v(x1, 0.02, z1 + 0.14), DARK_WOOD); // deck
                m.pad(0.24, -0.1, 0.40, 0.48, 0.006, with([0.55, 0.50, 0.42, 1.0], mat::BALLAST)); // gravel
                later_car(m, 0.32, 0.32, true, var);
                tree(m, var, -0.33, -0.3, 0.6);
                tree(m, var.wrapping_add(2), 0.33, -0.34, 0.6);
            } else {
                // Contemporary: vertical boards under shed roofs at two
                // heights, a band of clerestory glass between them.
                let wall = [WOOD, DARK_WOOD, SEVENTIES[(var + lvl) as usize % 4]][(var + lvl) as usize % 3];
                let (x0, xm, x1) = (-0.34, -0.04, 0.2 + 0.03 * l);
                let (z0, z1) = (-0.16, 0.12);
                m.cuboid(v(x0, 0.0, z0), v(xm, 0.17, z1), wall, wall);
                m.quad_out(v(x0 - 0.02, 0.17, z1 + 0.03), v(xm, 0.17, z1 + 0.03), v(xm, 0.24, z0 - 0.02), v(x0 - 0.02, 0.24, z0 - 0.02), TAR, v(-0.2, 0.0, 0.0));
                m.cuboid(v(xm, 0.0, z0), v(x1, 0.22, z1), wall, wall);
                m.block(v(xm, 0.22, z0), v(x1, 0.27, z1), GLASS);
                m.quad_out(v(xm - 0.02, 0.32, z0 - 0.02), v(x1 + 0.02, 0.32, z0 - 0.02), v(x1 + 0.02, 0.26, z1 + 0.03), v(xm - 0.02, 0.26, z1 + 0.03), TAR, v(0.05, 0.0, 0.0));
                m.block(v(x0 + 0.04, 0.04, z1), v(x0 + 0.24, 0.14, z1 + 0.006), WINDOW);
                door(m, xm + 0.06, z1, 0.05, 0.13, POP[var as usize % 4]);
                m.pad(xm + 0.12, z1, (x1 + 0.03).min(0.46), 0.48, 0.006, CONCRETE);
                later_car(m, xm + 0.2, 0.32, true, var + 1);
                tree(m, var, -0.33, -0.34, 0.6);
            }
        }
        2 => {
            let roof = HOUSE_ROOFS[(var as usize + 1) % 4];
            if var == 3 {
                // Neo-colonial: brick, two storeys, symmetrical, a portico on
                // columns, shutters, a side garage.
                let wall = BRICKS[(var + lvl) as usize % 4];
                let (x0, x1, z0, z1) = (-0.3, 0.12, -0.18, 0.1);
                let h = 0.3 + 0.03 * l;
                m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
                m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 4, 2, WINDOW);
                m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.12, false, roof, wall);
                let cx = 0.5 * (x0 + x1);
                m.gable(cx - 0.08, z1, cx + 0.08, z1 + 0.09, h * 0.62, 0.05, true, TRIM, TRIM);
                for x in [cx - 0.07, cx + 0.06] {
                    m.block(v(x, 0.0, z1 + 0.07), v(x + 0.012, h * 0.62, z1 + 0.082), TRIM);
                }
                door(m, cx, z1, 0.05, 0.12, DARK_WOOD);
                for x in [x0 + 0.03, x1 - 0.05] {
                    m.block(v(x, 0.05, z1), v(x + 0.015, 0.12, z1 + 0.008), IRON); // shutters
                    m.block(v(x, 0.2, z1), v(x + 0.015, 0.27, z1 + 0.008), IRON);
                }
                m.cuboid(v(x1, 0.0, -0.12), v(x1 + 0.26, 0.15, 0.1), wall, wall);
                m.hip(x1 - 0.01, -0.13, x1 + 0.27, 0.11, 0.15, 0.06, roof);
                m.block(v(x1 + 0.03, 0.0, 0.1), v(x1 + 0.23, 0.1, 0.106), TRIM);
                m.pad(x1 + 0.02, 0.1, x1 + 0.24, 0.48, 0.006, CONCRETE);
                later_car(m, x1 + 0.13, 0.32, true, var + lvl);
                tree(m, var, -0.33, 0.34, 0.55);
            } else {
                // Neo-Victorian: painted siding, a corner turret, a porch
                // round two sides.
                let wall = [PASTELS[(var + lvl) as usize % 4], VINYL[var as usize % 4]][var as usize % 2];
                let (x0, x1, z0, z1) = (-0.22, 0.18, -0.2, 0.08);
                let h = 0.32;
                m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
                m.windows(v(x0, 0.0, z0), v(x1, h, z1), 2, 3, 2, WINDOW);
                m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.14, true, roof, wall);
                let (tx, tz) = (x0 - 0.02, z1 - 0.02);
                m.cuboid(v(tx - 0.07, 0.0, tz - 0.07), v(tx + 0.07, h + 0.06, tz + 0.07), wall, wall);
                m.windows(v(tx - 0.07, 0.0, tz - 0.07), v(tx + 0.07, h + 0.06, tz + 0.07), 2, 1, 1, WINDOW);
                m.hip(tx - 0.08, tz - 0.08, tx + 0.08, tz + 0.08, h + 0.06, 0.16, roof);
                m.block(v(x0, 0.09, z1), v(x1 + 0.02, 0.1, z1 + 0.08), TRIM); // porch roof
                m.block(v(x1, 0.09, z0 + 0.06), v(x1 + 0.08, 0.1, z1 + 0.08), TRIM);
                for x in [x0 + 0.04, 0.0, x1 - 0.01] {
                    m.block(v(x, 0.0, z1 + 0.07), v(x + 0.01, 0.09, z1 + 0.08), TRIM);
                }
                door(m, -0.02, z1, 0.045, 0.11, POP[var as usize % 4]);
                m.pad(0.25, -0.06, 0.41, 0.48, 0.006, CONCRETE);
                later_car(m, 0.33, 0.32, true, var + lvl);
                tree(m, var.wrapping_add(1), 0.33, -0.34, 0.6);
            }
        }
        _ => {
            let black = IRON;
            if var == 5 && lvl >= 2 {
                // A big house of the 2000s: stone and stucco under several
                // hip roofs, a two-storey entry, a three-car garage.
                let wall = STUCCO[(var + lvl) as usize % 4];
                let roof = HOUSE_ROOFS[(var as usize + 3) % 4];
                let h = 0.32;
                m.cuboid(v(-0.4, 0.0, -0.22), v(0.0, h, 0.06), wall, wall);
                m.windows(v(-0.4, 0.0, -0.22), v(0.0, h, 0.06), 2, 3, 2, WINDOW);
                m.hip(-0.42, -0.24, 0.02, 0.08, h, 0.12, roof);
                m.cuboid(v(-0.26, 0.0, 0.06), v(-0.12, h + 0.04, 0.12), STONE, STONE);
                m.gable(-0.27, 0.05, -0.11, 0.13, h + 0.04, 0.08, true, roof, STONE);
                m.block(v(-0.22, 0.16, 0.12), v(-0.16, 0.3, 0.126), WINDOW);
                door(m, -0.19, 0.12, 0.05, 0.14, DARK_WOOD);
                m.cuboid(v(0.0, 0.0, -0.14), v(0.42, 0.17, 0.12), wall, wall);
                m.hip(-0.01, -0.15, 0.43, 0.13, 0.17, 0.08, roof);
                for k in 0..3 {
                    let x = 0.03 + 0.13 * k as f32;
                    m.block(v(x, 0.0, 0.12), v(x + 0.11, 0.11, 0.126), TRIM);
                }
                m.pad(0.0, 0.12, 0.42, 0.48, 0.006, CONCRETE);
                later_car(m, 0.1, 0.3, true, var);
                later_car(m, 0.3, 0.34, true, var + 2);
                m.block(v(-0.46, 0.0, 0.18), v(-0.3, 0.04, 0.22), [0.24, 0.42, 0.22, 1.0]);
            } else {
                // Modern farmhouse: white board-and-batten, a steep black
                // metal roof, black window frames, a deep front porch.
                let wall = [PANELS[0], [0.86, 0.84, 0.78, 1.0], [0.30, 0.32, 0.34, 1.0]][(var + lvl) as usize % 3];
                let (x0, x1, z0, z1) = (-0.28, 0.12, -0.2, 0.06);
                let h = if lvl >= 2 { 0.3 } else { 0.18 };
                m.cuboid(v(x0, 0.0, z0), v(x1, h, z1), wall, wall);
                m.windows(v(x0, 0.0, z0), v(x1, h, z1), if lvl >= 2 { 2 } else { 1 }, 3, 2, black);
                m.gable(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02, h, 0.17, false, black, wall);
                m.cuboid(v(-0.06, 0.0, z1), v(0.08, h, z1 + 0.04), wall, wall);
                m.gable(-0.07, z1 - 0.02, 0.09, z1 + 0.05, h, 0.12, true, black, wall);
                m.block(v(x0, 0.1, z1), v(x1, 0.11, z1 + 0.1), black); // porch roof
                for x in [x0 + 0.02, x1 - 0.03] {
                    m.block(v(x, 0.0, z1 + 0.08), v(x + 0.012, 0.1, z1 + 0.092), DARK_WOOD);
                }
                door(m, 0.01, z1 + 0.04, 0.05, 0.12, DARK_WOOD);
                m.cuboid(v(x1 + 0.04, 0.0, -0.12), v(x1 + 0.28, 0.16, 0.1), wall, wall);
                m.gable(x1 + 0.03, -0.13, x1 + 0.29, 0.11, 0.16, 0.08, true, black, wall);
                m.block(v(x1 + 0.07, 0.0, 0.1), v(x1 + 0.25, 0.11, 0.106), DARK_WOOD);
                m.pad(x1 + 0.06, 0.1, x1 + 0.26, 0.48, 0.006, CONCRETE);
                later_car(m, x1 + 0.16, 0.32, true, var + lvl);
                tree(m, var, -0.33, 0.34, 0.55);
            }
        }
    }
}


/// Estate houses of the revival styles (merged detached lots, variants 2
/// and 3): Tudor, and Spanish colonial.
fn estate_revival(m: &mut Mesh, var: u8, l: u8) {
    let h = 0.32 + 0.05 * l as f32;
    m.pad(-0.96, -0.46, 0.96, 0.42, 0.006, LAWN);
    let hedge = with(rgb(0.2, 0.4, 0.18), mat::LEAVES);
    if var == 2 {
        // Tudor revival: stucco and dark half-timber under steep slate
        // gables, a big stone chimney, leaded windows.
        let wall = with(rgb(0.90, 0.86, 0.76), mat::STUCCO);
        let beam_c = DARK_WOOD;
        let roof = SLATE;
        m.cuboid(v(-0.6, 0.0, -0.3), v(0.3, h, 0.02), wall, wall);
        m.windows(v(-0.6, 0.0, -0.3), v(0.3, h, 0.02), 2, 6, 2, WINDOW);
        m.gable(-0.62, -0.32, 0.32, 0.04, h, 0.2, false, roof, wall);
        for (a, b) in [(-0.52f32, -0.28f32), (0.02, 0.3)] {
            m.cuboid(v(a, 0.0, 0.02), v(b, h, 0.14), wall, wall);
            m.gable(a - 0.02, 0.0, b + 0.02, 0.16, h, 0.24, true, roof, wall);
            // Half-timbering on the gable fronts.
            for k in 0..4 {
                let x = a + (b - a) * (k as f32 + 0.5) / 4.0;
                m.block(v(x - 0.006, 0.02, 0.14), v(x + 0.006, h, 0.146), beam_c);
            }
            m.block(v(a, h * 0.5, 0.14), v(b, h * 0.5 + 0.015, 0.146), beam_c);
        }
        m.cuboid(v(-0.2, 0.0, 0.02), v(-0.08, h + 0.3, 0.12), STONE, STONE); // chimney
        door(m, -0.14, 0.12, 0.06, 0.13, beam_c);
        m.cuboid(v(0.42, 0.0, -0.26), v(0.92, 0.18, 0.0), wall, wall);
        m.gable(0.4, -0.28, 0.94, 0.02, 0.18, 0.1, false, roof, wall);
        for k in 0..2 {
            let x = 0.5 + 0.2 * k as f32;
            m.block(v(x, 0.0, 0.001), v(x + 0.16, 0.13, 0.006), beam_c);
        }
        m.block(v(0.46, 0.0, 0.0), v(0.88, 0.008, 0.42), rgb(0.66, 0.62, 0.54));
        m.block(v(-0.96, 0.0, 0.38), v(0.4, 0.06, 0.42), hedge);
    } else {
        // Spanish colonial revival: white stucco, low terracotta roofs, an
        // arcaded loggia, a tower with a tiled cap.
        let wall = with(rgb(0.95, 0.93, 0.88), mat::STUCCO);
        let roof = TERRACOTTA;
        m.cuboid(v(-0.62, 0.0, -0.3), v(0.4, h * 0.8, 0.0), wall, wall);
        m.windows(v(-0.62, 0.0, -0.3), v(0.4, h * 0.8, 0.0), 2, 6, 2, WINDOW);
        m.hip(-0.64, -0.32, 0.42, 0.02, h * 0.8, 0.08, roof);
        // Loggia: arches (piers) under a tiled lean-to.
        m.block(v(-0.5, h * 0.42, 0.0), v(0.2, h * 0.46, 0.14), roof);
        for k in 0..6 {
            let x = -0.48 + 0.13 * k as f32;
            m.block(v(x, 0.0, 0.12), v(x + 0.03, h * 0.42, 0.14), wall);
        }
        m.block(v(-0.5, h * 0.34, 0.12), v(0.2, h * 0.42, 0.14), wall);
        door(m, -0.14, 0.0, 0.07, 0.14, DARK_WOOD);
        m.cuboid(v(0.4, 0.0, -0.22), v(0.58, h * 1.3, -0.04), wall, wall);
        m.windows(v(0.4, h * 0.7, -0.22), v(0.58, h * 1.3, -0.04), 1, 1, 1, WINDOW);
        m.hip(0.38, -0.24, 0.6, -0.02, h * 1.3, 0.1, roof);
        m.cuboid(v(0.62, 0.0, -0.26), v(0.94, 0.16, 0.0), wall, wall);
        m.hip(0.6, -0.28, 0.96, 0.02, 0.16, 0.05, roof);
        m.block(v(0.66, 0.0, 0.0), v(0.9, 0.008, 0.42), rgb(0.80, 0.72, 0.58));
        m.block(v(-0.3, 0.0, 0.2), v(0.0, 0.01, 0.34), STONE); // courtyard
        m.cylinder(-0.15, 0.27, 0.0, 0.04, 0.05, 10, STONE, GLASS);
        for (x, z) in [(-0.8f32, 0.25f32), (0.3, 0.3)] {
            m.cylinder(x, z, 0.0, 0.3, 0.015, 6, DARK_WOOD, DARK_WOOD); // palms
            m.sphere([x, 0.32, z], [0.1, 0.05, 0.1], with(rgb(0.30, 0.50, 0.22), mat::LEAVES), 8, 4);
        }
    }
}

/// Something in a post-war back yard (behind the house, -z): a pool from
/// the 1960s in better-off yards, a swing set, or a shed. Skipped where the
/// house or a tree already stands.
fn back_yard(m: &mut Mesh, s: u8, var: u8, lvl: u8) {
    let (x0, x1, z0, z1) = (-0.17, 0.09, -0.46, -0.29);
    let taken = m.positions.iter().any(|p| p[1] > 0.02 && p[0] > x0 - 0.03 && p[0] < x1 + 0.03 && p[2] > z0 - 0.02 && p[2] < z1 + 0.03);
    if taken {
        return;
    }
    let pick = (var as usize * 5 + lvl as usize * 3 + s as usize) % 4;
    if s >= 1 && lvl >= 2 && pick < 2 {
        // Pool: concrete surround, blue water, a ladder rail.
        m.pad(x0, z0, x1, z1, 0.008, CONCRETE);
        let water = with(rgb(0.22, 0.58, 0.74), mat::WATER);
        m.pad(x0 + 0.025, z0 + 0.025, x1 - 0.025, z1 - 0.025, 0.009, water);
        m.beam(v(x1 - 0.05, 0.010, z1 - 0.03), v(x1 - 0.05, 0.035, z1 - 0.03), 0.003, [0.8, 0.8, 0.82, 1.0]);
        // a lounger
        m.block(v(x0 + 0.03, 0.010, z1 + 0.01), v(x0 + 0.1, 0.016, z1 + 0.04), [0.92, 0.92, 0.9, 1.0]);
    } else if pick % 2 == 0 {
        // Swing set: two A-frames and a top bar, two seats.
        let c = POP[var as usize % 4];
        let (xa, xb, zc, h) = (x0 + 0.03, x0 + 0.17, -0.38, 0.09);
        for x in [xa, xb] {
            m.beam(v(x, 0.0, zc - 0.04), v(x, h, zc), 0.004, c);
            m.beam(v(x, 0.0, zc + 0.04), v(x, h, zc), 0.004, c);
        }
        m.beam(v(xa, h, zc), v(xb, h, zc), 0.004, c);
        for x in [xa + 0.045, xb - 0.045] {
            m.beam(v(x, h, zc), v(x, 0.03, zc), 0.0015, [0.3, 0.3, 0.3, 1.0]);
            m.block(v(x - 0.012, 0.027, zc - 0.008), v(x + 0.012, 0.032, zc + 0.008), [0.2, 0.2, 0.2, 1.0]);
        }
    } else {
        // A garden shed with a little gable roof.
        let wall = PASTELS[(var as usize + 1) % 4];
        let roof = HOUSE_ROOFS[var as usize % 4];
        let (a, b, c, d) = (x0 + 0.02, x0 + 0.12, z0 + 0.02, z0 + 0.1);
        m.cuboid(v(a, 0.0, c), v(b, 0.06, d), wall, wall);
        m.gable(a - 0.01, c - 0.01, b + 0.01, d + 0.01, 0.06, 0.035, false, roof, wall);
        m.block(v(a + 0.03, 0.0, d), v(a + 0.065, 0.045, d + 0.004), darken(wall, 0.6));
    }
}

/// A shop sign by the street, origin at the post's foot, face toward +Z.
/// The lettering is drawn by the engine at `crate::shops::sign_face`.
/// Trade emblems, hung from a hook at the origin (the barber's pole is
/// fixed to the wall at its origin and stands out along +X).
fn emblem_mesh(m: &mut Mesh, k: u8) {
    let gilt = [0.80, 0.66, 0.32, 1.0];
    let iron = [0.12, 0.12, 0.13, 1.0];
    if k == 0 {
        // Barber's pole: two brackets, brass caps, red, white and blue bands.
        for y in [-0.02, -0.15] {
            m.block(v(0.0, y - 0.004, -0.003), v(0.04, y + 0.004, 0.003), iron);
        }
        let bands = [[0.80, 0.10, 0.10, 1.0], [0.95, 0.95, 0.93, 1.0], [0.12, 0.22, 0.60, 1.0], [0.95, 0.95, 0.93, 1.0]];
        let n = 10;
        for b in 0..n {
            let (ya, yb) = (-0.16 + 0.15 * b as f32 / n as f32, -0.16 + 0.15 * (b + 1) as f32 / n as f32);
            let c = bands[b % 4];
            m.cylinder(0.045, 0.0, ya, yb, 0.011, 10, c, c);
        }
        m.cylinder(0.045, 0.0, -0.01, 0.0, 0.013, 10, gilt, gilt);
        m.sphere(v(0.045, 0.006, 0.0), [0.009, 0.009, 0.009], gilt, 8, 5);
        m.cylinder(0.045, 0.0, -0.17, -0.16, 0.013, 10, gilt, gilt);
        return;
    }
    // A short chain, then the symbol.
    m.beam(v(0.0, 0.0, 0.0), v(0.0, -0.016, 0.0), 0.0015, iron);
    match k {
        1 => {
            // A gilt boot.
            m.block(v(-0.012, -0.07, -0.006), v(0.008, -0.016, 0.006), gilt);
            m.block(v(-0.012, -0.08, -0.007), v(0.03, -0.066, 0.007), gilt);
            m.block(v(-0.016, -0.084, -0.007), v(-0.004, -0.08, 0.007), darken(gilt, 0.6));
        }
        2 => {
            // Mortar and pestle.
            m.cylinder(0.0, 0.0, -0.07, -0.04, 0.022, 10, gilt, darken(gilt, 0.5));
            m.cylinder(0.0, 0.0, -0.075, -0.07, 0.014, 10, gilt, gilt);
            m.beam(v(-0.006, -0.05, 0.0), v(0.02, -0.018, 0.0), 0.004, gilt);
        }
        3 => {
            // A pretzel: a loop of dough with its twist.
            let dough = [0.62, 0.38, 0.16, 1.0];
            let n = 14;
            for i in 0..n {
                let (a0, a1) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
                let p = |a: f32| v(0.03 * a.sin(), -0.05 + 0.028 * a.cos() * (1.0 - 0.3 * (2.0 * a).cos()), 0.0);
                m.beam(p(a0), p(a1), 0.005, dough);
            }
            m.beam(v(-0.012, -0.022, 0.0), v(0.012, -0.06, 0.0), 0.005, dough);
            m.beam(v(0.012, -0.022, 0.0), v(-0.012, -0.06, 0.0), 0.005, dough);
        }
        4 => {
            // A big key.
            let n = 10;
            for i in 0..n {
                let (a0, a1) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
                m.beam(v(0.014 * a0.sin(), -0.032 + 0.014 * a0.cos(), 0.0), v(0.014 * a1.sin(), -0.032 + 0.014 * a1.cos(), 0.0), 0.003, gilt);
            }
            m.beam(v(0.0, -0.046, 0.0), v(0.0, -0.10, 0.0), 0.004, gilt);
            m.block(v(0.0, -0.10, -0.003), v(0.018, -0.092, 0.003), gilt);
            m.block(v(0.0, -0.086, -0.003), v(0.013, -0.079, 0.003), gilt);
        }
        5 => {
            // A pewter tankard.
            let pewter = with([0.62, 0.63, 0.66, 1.0], mat::METAL);
            m.cylinder(0.0, 0.0, -0.075, -0.025, 0.017, 10, pewter, pewter);
            m.beam(v(0.017, -0.032, 0.0), v(0.03, -0.04, 0.0), 0.003, pewter);
            m.beam(v(0.03, -0.04, 0.0), v(0.03, -0.06, 0.0), 0.003, pewter);
            m.beam(v(0.03, -0.06, 0.0), v(0.017, -0.068, 0.0), 0.003, pewter);
            m.cylinder(0.0, 0.0, -0.025, -0.017, 0.019, 10, [0.95, 0.93, 0.85, 1.0], [0.95, 0.93, 0.85, 1.0]);
        }
        6 => {
            // A top hat.
            let felt = [0.08, 0.08, 0.09, 1.0];
            m.cylinder(0.0, 0.0, -0.075, -0.07, 0.03, 12, felt, felt);
            m.cylinder(0.0, 0.0, -0.07, -0.022, 0.019, 12, felt, felt);
            m.cylinder(0.0, 0.0, -0.06, -0.052, 0.0195, 12, [0.55, 0.12, 0.12, 1.0], [0.55, 0.12, 0.12, 1.0]);
        }
        _ => {
            // A coffee cup and saucer.
            let china = [0.95, 0.95, 0.92, 1.0];
            m.cylinder(0.0, 0.0, -0.07, -0.066, 0.028, 12, china, china);
            m.cylinder(0.0, 0.0, -0.066, -0.035, 0.017, 12, china, [0.30, 0.18, 0.10, 1.0]);
            m.beam(v(0.017, -0.042, 0.0), v(0.028, -0.048, 0.0), 0.003, china);
            m.beam(v(0.028, -0.048, 0.0), v(0.018, -0.058, 0.0), 0.003, china);
            m.beam(v(-0.008, -0.03, 0.0), v(-0.004, -0.018, 0.0), 0.0015, [0.85, 0.85, 0.85, 1.0]);
        }
    }
}

fn shop_sign_mesh(m: &mut Mesh, style: u8, colour: u8) {
    let board = crate::shops::board_colour(style, colour);
    let (c, w, h) = crate::shops::sign_face(style);
    let (x0, x1, y0, y1) = (c[0] - w / 2.0, c[0] + w / 2.0, c[1] - h / 2.0, c[1] + h / 2.0);
    let iron = [0.12, 0.12, 0.13, 1.0];
    match style {
        0 => {
            // A wrought-iron bracket off the shopfront: a bar with a scroll
            // and a curled brace below, a ball at the tip, and a painted
            // board in a gilt frame hung from two rings, a gilt crest on top.
            let gilt = [0.80, 0.66, 0.32, 1.0];
            m.block(v(-0.004, -0.10, -0.012), v(0.004, 0.02, 0.012), iron);
            m.beam(v(0.0, 0.0, 0.0), v(0.29, 0.0, 0.0), 0.0035, iron);
            m.beam(v(0.0, -0.09, 0.0), v(0.16, 0.0, 0.0), 0.003, iron);
            // Scrolls: a curl in the angle and one at the bar's end.
            for (cx, cy, r) in [(0.055, -0.022, 0.018), (0.255, 0.014, 0.012)] {
                let n = 9;
                for k in 0..n {
                    let a0 = k as f32 / n as f32 * 5.5 + 1.2;
                    let a1 = (k + 1) as f32 / n as f32 * 5.5 + 1.2;
                    let (r0, r1) = (r * (1.0 - 0.07 * k as f32), r * (1.0 - 0.07 * (k + 1) as f32));
                    m.beam(v(cx + r0 * a0.cos(), cy + r0 * a0.sin(), 0.0), v(cx + r1 * a1.cos(), cy + r1 * a1.sin(), 0.0), 0.0022, iron);
                }
            }
            m.sphere(v(0.293, 0.0, 0.0), [0.008, 0.008, 0.008], iron, 8, 5);
            for x in [x0 + 0.025, x1 - 0.025] {
                m.beam(v(x, y1 + 0.012, 0.0), v(x, 0.0, 0.0), 0.0016, iron);
            }
            m.block(v(x0, y0, -0.006), v(x1, y1, 0.006), board);
            // Frame and crest.
            let f = 0.006;
            m.block(v(x0 - f, y0 - f, -0.008), v(x1 + f, y0, 0.008), gilt);
            m.block(v(x0 - f, y1, -0.008), v(x1 + f, y1 + f, 0.008), gilt);
            m.block(v(x0 - f, y0, -0.008), v(x0, y1, 0.008), gilt);
            m.block(v(x1, y0, -0.008), v(x1 + f, y1, 0.008), gilt);
            let mid = 0.5 * (x0 + x1);
            m.block(v(mid - 0.035, y1 + f, -0.005), v(mid + 0.035, y1 + 0.014, 0.005), gilt);
            m.block(v(mid - 0.018, y1 + 0.014, -0.005), v(mid + 0.018, y1 + 0.022, 0.005), gilt);
            m.sphere(v(mid, y1 + 0.027, 0.0), [0.006, 0.006, 0.006], gilt, 8, 5);
        }
        1 => {
            // A flat steel bracket held by two tie rods, an enamel board
            // with a dark rim and a contrasting stripe, and a gooseneck
            // lamp over it.
            let steel = [0.20, 0.21, 0.23, 1.0];
            m.block(v(-0.004, -0.02, -0.014), v(0.004, 0.10, 0.014), steel);
            m.block(v(0.0, -0.004, -0.004), v(0.29, 0.004, 0.004), steel);
            for z in [-0.003, 0.003] {
                m.beam(v(0.0, 0.085, z), v(0.22, 0.004, z), 0.0018, steel);
            }
            for x in [x0 + 0.02, x1 - 0.02] {
                m.beam(v(x, y1, 0.0), v(x, 0.0, 0.0), 0.002, steel);
            }
            m.block(v(x0 - 0.006, y0 - 0.006, -0.008), v(x1 + 0.006, y1 + 0.006, 0.008), iron);
            m.block(v(x0, y0, -0.009), v(x1, y1, 0.009), board);
            let stripe = crate::shops::ink(style, colour);
            m.block(v(x0, y0 + 0.006, -0.0095), v(x1, y0 + 0.014, 0.0095), stripe);
            m.block(v(x0, y1 - 0.014, -0.0095), v(x1, y1 - 0.006, 0.0095), stripe);
            // Gooseneck lamp: up the wall, over and down to a shade.
            m.beam(v(0.006, 0.10, 0.0), v(0.006, 0.15, 0.0), 0.003, steel);
            m.beam(v(0.006, 0.15, 0.0), v(0.06, 0.165, 0.0), 0.003, steel);
            m.beam(v(0.06, 0.165, 0.0), v(0.09, 0.15, 0.0), 0.003, steel);
            m.cylinder(0.095, 0.0, 0.125, 0.15, 0.022, 10, [0.15, 0.32, 0.22, 1.0], [0.15, 0.32, 0.22, 1.0]);
            m.cylinder(0.095, 0.0, 0.118, 0.126, 0.012, 8, with([1.0, 0.92, 0.7, 1.0], mat::LAMP), with([1.0, 0.92, 0.7, 1.0], mat::LAMP));
        }
        2 => {
            // A tall pole and a board edged in neon tube, with a star on top.
            let tube = with(crate::shops::ink(style, colour), mat::NEON);
            m.beam(v(0.0, 0.0, 0.0), v(0.0, y0, 0.0), 0.009, [0.75, 0.75, 0.78, 1.0]);
            m.block(v(x0, y0, -0.01), v(x1, y1, 0.01), board);
            let t = 0.006;
            // Tubes round both faces, just inside the edge.
            let i = 0.006;
            for z in [-0.013, 0.013] {
                for (a, b) in [((x0 + i, y0 + i), (x1 - i, y0 + i)), ((x0 + i, y1 - i), (x1 - i, y1 - i)), ((x0 + i, y0 + i), (x0 + i, y1 - i)), ((x1 - i, y0 + i), (x1 - i, y1 - i))] {
                    m.beam(v(a.0, a.1, z), v(b.0, b.1, z), t * 0.6, tube);
                }
            }
            m.beam(v(0.0, y1, 0.0), v(0.0, y1 + 0.05, 0.0), 0.003, [0.75, 0.75, 0.78, 1.0]);
            m.block(v(-0.02, y1 + 0.05, -0.006), v(0.02, y1 + 0.09, 0.006), with([1.0, 0.8, 0.25, 1.0], mat::NEON));
        }
        3 => {
            // Pylon: two legs and a lit plastic box with coloured bands.
            for x in [-0.09, 0.09] {
                m.block(v(x - 0.012, 0.0, -0.012), v(x + 0.012, y0, 0.012), [0.55, 0.55, 0.57, 1.0]);
            }
            m.block(v(x0, y0, -0.022), v(x1, y1, 0.022), board);
            let face = with([0.97, 0.96, 0.92, 1.0], mat::BACKLIT);
            m.block(v(x0 + 0.01, y0 + 0.018, -0.024), v(x1 - 0.01, y1 - 0.018, 0.024), face);
        }
        _ => {
            // Monument: a stone base and a slim panel.
            m.block(v(x0 - 0.01, 0.0, -0.03), v(x1 + 0.01, y0, 0.03), STONE);
            m.block(v(x0, y0, -0.015), v(x1, y1, 0.015), board);
            m.block(v(x0, y1, -0.017), v(x1, y1 + 0.006, 0.017), [0.7, 0.7, 0.72, 1.0]);
        }
    }
}
