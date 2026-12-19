//! Services the town builds: police and fire stations, schools, parks,
//! hospitals, a college and a port, each on a footprint of its own (a
//! rectangle a unit or two deep and one or two wide) fronting a road,
//! placed anywhere along it. What they do for the town comes with the sim;
//! here they're placed, paid for and kept up.

use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Net};
use crate::plots::{centroid, inside, shared, MAX_SLOPE};
use crate::water::wet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Service {
    Police,
    Fire,
    School,
    Park,
    Hospital,
    /// A passenger railway depot: a way into town for newcomers and commuters,
    /// lifting nearby shops and land value. (Existing saves' `Depot` becomes a
    /// passenger station.)
    Depot,
    /// A freight railway depot: mills and farms ship goods through it; noisy
    /// for homes right beside it.
    FreightDepot,
    Waterworks,
    SewageWorks,
    /// Stores farms' grain by the railway to sell when prices are better.
    GrainElevator,
    /// The shopping mall (1956), and the town centre a dead one becomes.
    Mall,
    TownCentre,
    /// Landmarks that come only by offer.
    SteelWorks,
    RailYard,
    Asylum,
    Fairground,
    /// Endowed by a benefactor once the town has earned it: it draws
    /// newcomers and lifts the streets around it.
    College,
    /// On the waterfront: ships carry the mills' goods, and it is a way
    /// into town.
    Port,
    /// A power plant (1895), its kind in `Site::tech` (`power::PLANTS`).
    Power,
    /// The commercial airport (1928) and the recreational airfield (1975)
    /// (`air`).
    Airport,
    Airfield,
    /// Landmarks the town may build (`civic`): the grand station (a depot
    /// too), the courthouse, the water tower, the opera house, the museum,
    /// the movie palace, the county fairground, the sanatorium (the
    /// hospital from 1950), the drive-in theater, the stadium and the
    /// lighthouse.
    GrandStation,
    Courthouse,
    WaterTower,
    OperaHouse,
    Museum,
    MoviePalace,
    CountyFair,
    Sanatorium,
    DriveIn,
    Stadium,
    Lighthouse,
    HistoricDistrict,
    /// A parking garage (1918), for the tall buildings near it (`needs`).
    Garage,
    /// A city park dragged out over an area, as big as the player makes
    /// it (`parks`).
    CityPark,
    /// Everyday parks, dragged out as the city park is (`parks`): a paved
    /// square, a playground, ball fields.
    Plaza,
    Playground,
    BallFields,
    /// Demand-driven facility growth annexes (`annex.rs`, issue #13):
    /// added piece-by-piece via event offers beside busy depots, ports, and airports.
    RailPlatform,
    FreightSiding,
    DockBerth,
    DockWarehouse,
    AirportWing,
    AirportRunway,
}

impl Service {
    pub const ALL: [Service; 17] = [
        Service::Police,
        Service::Fire,
        Service::School,
        Service::College,
        Service::Park,
        Service::Hospital,
        Service::Depot,
        Service::FreightDepot,
        Service::Port,
        Service::Airport,
        Service::Airfield,
        Service::Waterworks,
        Service::SewageWorks,
        Service::Power,
        Service::GrainElevator,
        Service::Mall,
        Service::Garage,
    ];

    /// Whether this service is a passenger railway station.
    pub fn is_passenger_station(self) -> bool {
        matches!(self, Service::Depot | Service::GrandStation)
    }

    /// Whether this service is a freight railway station.
    pub fn is_freight_station(self) -> bool {
        matches!(self, Service::FreightDepot | Service::RailYard)
    }

    /// Whether this service is any railway station (passenger or freight).
    pub fn is_rail_station(self) -> bool {
        self.is_passenger_station() || self.is_freight_station()
    }

    /// Whether this service is a demand-driven growth annex (`annex.rs`).
    pub fn is_annex(self) -> bool {
        matches!(
            self,
            Service::RailPlatform
                | Service::FreightSiding
                | Service::DockBerth
                | Service::DockWarehouse
                | Service::AirportWing
                | Service::AirportRunway
        )
    }
    /// The town's public services and utilities: they hire before
    /// anyone else each week (Kyle: "Services hire first"), so one out
    /// past the town's other jobs isn't left with whoever's over. Shops,
    /// the mall, the works that come by offer, the port and airports and
    /// the landmarks hire as other jobs do.
    pub fn hires_first(self) -> bool {
        matches!(
            self,
            Service::Police
                | Service::Fire
                | Service::School
                | Service::College
                | Service::Park
                | Service::CityPark
                | Service::Plaza
                | Service::Playground
                | Service::BallFields
                | Service::Hospital
                | Service::Sanatorium
                | Service::Waterworks
                | Service::SewageWorks
                | Service::Power
                | Service::Courthouse
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Service::Police => "Police station",
            Service::Fire => "Fire station",
            Service::School => "School",
            Service::Park => "Park",
            Service::CityPark => "City park",
            Service::Plaza => "Plaza",
            Service::Playground => "Playground",
            Service::BallFields => "Ball fields",
            Service::Hospital => "Hospital",
            Service::Depot => "Passenger depot",
            Service::FreightDepot => "Freight depot",
            Service::Waterworks => "Waterworks",
            Service::SewageWorks => "Sewage works",
            Service::GrainElevator => "Grain elevator",
            Service::Mall => "Shopping mall",
            Service::TownCentre => "Town centre",
            Service::SteelWorks => "Steel works",
            Service::RailYard => "Rail yard",
            Service::Asylum => "State asylum",
            Service::Fairground => "Fairground",
            Service::College => "College",
            Service::Port => "Port",
            Service::Power => "Power plant",
            Service::Airport => "Airport",
            Service::Airfield => "Airfield",
            Service::GrandStation => "Grand station",
            Service::Courthouse => "Courthouse",
            Service::WaterTower => "Water tower",
            Service::OperaHouse => "Opera house",
            Service::Museum => "Museum",
            Service::MoviePalace => "Movie palace",
            Service::CountyFair => "County fairground",
            Service::Sanatorium => "Sanatorium",
            Service::DriveIn => "Drive-in theater",
            Service::Stadium => "Stadium",
            Service::Lighthouse => "Lighthouse",
            Service::HistoricDistrict => "Historic district",
            Service::Garage => "Parking garage",
            Service::RailPlatform => "Passenger platform",
            Service::FreightSiding => "Freight siding",
            Service::DockBerth => "Dock berth",
            Service::DockWarehouse => "Port warehouse",
            Service::AirportWing => "Terminal wing",
            Service::AirportRunway => "Second runway",
        }
    }
    /// Price in 1885 dollars (as in the tile game).
    pub fn cost(self) -> f64 {
        match self {
            Service::Police => 600.0,
            Service::Fire => 900.0,
            Service::School => 700.0,
            Service::Park => 250.0,
            Service::Hospital => 2200.0,
            Service::Depot => 500.0,
            Service::FreightDepot => 600.0,
            Service::Waterworks => 1600.0,
            Service::SewageWorks => 1800.0,
            Service::GrainElevator => 1100.0,
            Service::Mall => 6000.0,
            Service::TownCentre => crate::malls::REDEVELOP_COST,
            Service::College => 3500.0,
            Service::Port => 1500.0,
            Service::Power => crate::power::PLANTS[0].cost,
            Service::Airport => 5000.0,
            Service::Airfield => 1200.0,
            Service::GrandStation => 4000.0,
            Service::Courthouse => 2500.0,
            Service::WaterTower => 300.0,
            Service::OperaHouse => 3000.0,
            Service::Museum => 2500.0,
            Service::MoviePalace => 1800.0,
            Service::CountyFair => 2000.0,
            Service::Sanatorium => 2000.0,
            Service::DriveIn => 1500.0,
            Service::Stadium => 9000.0,
            Service::Lighthouse => 800.0,
            Service::HistoricDistrict => crate::civic::HISTORIC_COST,
            Service::Garage => 2500.0,
            // Each unit of room (`parks::AREA_ROOM`): two fifths of plot
            // parks' rate for the ground.
            // (Paved; the swings and slides; the fields seeded.)
            Service::CityPark => 0.4 * crate::plots::GREEN_COST * crate::parks::AREA_ROOM as f64,
            Service::Plaza => 0.6 * crate::plots::GREEN_COST * crate::parks::AREA_ROOM as f64,
            Service::Playground => 0.8 * crate::plots::GREEN_COST * crate::parks::AREA_ROOM as f64,
            Service::BallFields => 0.25 * crate::plots::GREEN_COST * crate::parks::AREA_ROOM as f64,
            Service::RailPlatform => 550.0,
            Service::FreightSiding => 650.0,
            Service::DockBerth => 900.0,
            Service::DockWarehouse => 700.0,
            Service::AirportWing => 1800.0,
            Service::AirportRunway => 2600.0,
            Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground => 0.0,
        }
    }
    pub fn upkeep(self) -> f64 {
        match self {
            Service::Police => 18.0,
            Service::Fire => 22.0,
            Service::School => 16.0,
            Service::Park => 4.0,
            Service::Hospital => 35.0,
            Service::Depot => 12.0,
            Service::FreightDepot => 15.0,
            Service::Waterworks => 20.0,
            Service::SewageWorks => 18.0,
            Service::GrainElevator => 6.0,
            Service::Mall => 30.0,
            Service::TownCentre => 20.0,
            Service::College => 50.0,
            Service::Port => 15.0,
            // A plant's upkeep and fuel go by its kind and output (`power`).
            Service::Power => 0.0,
            Service::Airport => 50.0,
            Service::Airfield => 6.0,
            // A landmark's upkeep rises and falls with its draw (`civic`).
            Service::GrandStation => 30.0,
            Service::Courthouse => 15.0,
            Service::WaterTower => 2.0,
            Service::OperaHouse => 25.0,
            Service::Museum => 20.0,
            Service::MoviePalace => 12.0,
            Service::CountyFair => 10.0,
            Service::Sanatorium => 20.0,
            Service::DriveIn => 6.0,
            Service::Stadium => 40.0,
            Service::Lighthouse => 4.0,
            Service::HistoricDistrict => 0.0,
            // Less what its fees pay (`Game::garage_keep`).
            Service::Garage => 15.0,
            Service::CityPark => 0.4 * crate::plots::GREEN_UPKEEP * crate::parks::AREA_ROOM as f64,
            Service::Plaza | Service::BallFields => 0.32 * crate::plots::GREEN_UPKEEP * crate::parks::AREA_ROOM as f64,
            Service::Playground => 0.6 * crate::plots::GREEN_UPKEEP * crate::parks::AREA_ROOM as f64,
            Service::RailPlatform => 10.0,
            Service::FreightSiding => 12.0,
            Service::DockBerth => 12.0,
            Service::DockWarehouse => 10.0,
            Service::AirportWing => 20.0,
            Service::AirportRunway => 28.0,
            Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground => 0.0,
        }
    }
    /// Units along the front.
    pub fn width(self) -> f32 {
        match self {
            Service::School | Service::Hospital | Service::College | Service::Power | Service::Courthouse | Service::OperaHouse | Service::Museum => 2.0,
            Service::Mall | Service::TownCentre | Service::SteelWorks | Service::RailYard | Service::Fairground | Service::GrandStation | Service::Port => 3.0,
            Service::CountyFair | Service::DriveIn | Service::Stadium => 3.0,
            Service::Sanatorium | Service::Garage => 2.0,
            Service::RailPlatform | Service::FreightSiding | Service::DockWarehouse => 2.0,
            Service::DockBerth | Service::AirportWing => 3.0,
            Service::AirportRunway => 5.0,
            Service::Asylum => 2.0,
            Service::Airport => 8.0,
            Service::Airfield => 4.0,
            _ => 1.0,
        }
    }
    /// Units back from the front.
    pub fn depth(self) -> f32 {
        match self {
            // A port reaches back from its street over the bank.
            Service::Mall | Service::TownCentre | Service::SteelWorks | Service::Fairground | Service::Asylum | Service::College | Service::Port | Service::Power | Service::Airport => 2.0,
            Service::GrandStation | Service::OperaHouse | Service::MoviePalace => 2.0,
            Service::CountyFair | Service::DriveIn | Service::Stadium | Service::Garage => 2.0,
            Service::DockBerth => 2.0,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Site {
    pub kind: Service,
    /// Front left, front right, back right, back left; the front lies on
    /// the road's edge.
    pub corners: [P; 4],
    /// Toward the road (unit).
    pub face: P,
    /// Staff who came to work last week.
    #[serde(default)]
    pub staff: u16,
    /// A waterworks' technology (0..2), and months it stays foul after a
    /// flood.
    #[serde(default)]
    pub tech: u8,
    /// Small, middle or large (`sizes`).
    #[serde(default)]
    pub size: u8,
    #[serde(default)]
    pub fouled: u8,
    /// Wear, 0 (sound) to 1.
    #[serde(default)]
    pub wear: f32,
    /// A power plant the electric company built and runs (it keeps the
    /// rates).
    #[serde(default)]
    pub private: bool,
    /// The electric company's crew, kept on when the town bought it out.
    #[serde(default)]
    pub crew_kept: bool,
    /// A hospital that was the sanatorium (and still looks it).
    #[serde(default)]
    pub sanatorium: bool,
    /// A stadium's game-day crowd that the roads can bring (0..1), worked
    /// out each week.
    #[serde(skip)]
    pub access: f32,
}

impl Service {
    /// Staff it needs (as in the tile game); it works as well as it's
    /// staffed.
    pub fn staff(self) -> u16 {
        match self {
            Service::Police => 8,
            Service::Fire => 12,
            Service::School => 10,
            Service::Park => 2,
            Service::Hospital => 25,
            Service::Depot | Service::FreightDepot => 0,
            Service::Waterworks => 10,
            Service::SewageWorks => 8,
            Service::GrainElevator => 4,
            Service::Mall => 80,
            Service::TownCentre => 40,
            Service::SteelWorks => 160,
            Service::RailYard => 60,
            Service::Fairground => 30,
            Service::Asylum => 50,
            Service::College => 40,
            Service::Port => 20,
            Service::Power => crate::power::PLANTS[0].staff,
            Service::Airport => 30,
            Service::Airfield => 3,
            Service::GrandStation => 20,
            Service::Courthouse => 12,
            Service::WaterTower => 0,
            Service::OperaHouse => 15,
            Service::Museum => 10,
            Service::MoviePalace => 12,
            Service::CountyFair => 6,
            Service::Sanatorium => 15,
            Service::DriveIn => 6,
            Service::Stadium => 30,
            Service::Lighthouse => 2,
            Service::HistoricDistrict | Service::Garage => 0,
            Service::CityPark | Service::Plaza | Service::Playground | Service::BallFields => 1,
            Service::RailPlatform => 4,
            Service::FreightSiding => 12,
            Service::DockBerth => 15,
            Service::DockWarehouse => 18,
            Service::AirportWing => 20,
            Service::AirportRunway => 25,
        }
    }
    /// How far its crews or pupils go by car, in units (about 16 m; 0: it
    /// serves by distance). About Cities: Skylines' range (Kyle, choosing
    /// it for real speeds: "Go with 1"): police and fire 1.2 km, schools
    /// 800 m, hospitals 2 km. Before, at a tenth of real speeds, they went
    /// 27, 20, 33 and 40 units.
    pub fn reach_units(self) -> f32 {
        match self {
            Service::Police | Service::Fire => 75.0,
            Service::School => 50.0,
            Service::Hospital | Service::Sanatorium => 125.0,
            _ => 0.0,
        }
    }

    /// Minutes its crews or pupils travel (0: it serves by distance): its
    /// reach at a car's speed. Horse-drawn, before the motor age, they go
    /// half as far in the time (`route::HORSE_MIN`).
    pub fn reach(self) -> f32 {
        self.reach_units() * crate::route::CAR_MIN
    }
}

/// Dockworkers a port needs before ships call.
pub const PORT_MIN_STAFF: u16 = 5;
/// How far behind its back a port looks for open water.
pub const PORT_WATER: f32 = 1.0;
/// College endowment: the town must keep this many residents...
pub const COLLEGE_POP: u32 = 500;
/// ...with crime below this...
pub const COLLEGE_MAX_CRIME: f32 = 0.06;
/// ...for this many months running.
pub const COLLEGE_WEEKS: u32 = 24;
/// How far (units) a college lifts the streets around it.
pub const COLLEGE_RADIUS: f32 = 7.0;
/// Staff a college needs at each technology. The campus grows at each
/// refit, and from the postwar boom so do its jobs: dormitories, then
/// research labs, a computer centre and a tech incubator (the town's jobs
/// when the mills go).
pub const COLLEGE_STAFF: [u16; 7] = [40, 40, 40, 60, 80, 100, 120];

impl Site {
    pub fn centre(&self) -> P {
        centroid(&self.corners)
    }
    pub fn yaw(&self) -> f32 {
        self.face[0].atan2(self.face[1])
    }
    /// Where the main building's unit square stands, and (two wide) the
    /// grounds' square beside it.
    pub fn squares(&self) -> Vec<P> {
        let [f0, f1, b1, b0] = self.corners;
        let n = self.kind.footprint(self.size).0.round().max(1.0) as usize;
        (0..n)
            .map(|k| {
                let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                centroid(&[lerp(f0, f1, t0), lerp(f0, f1, t1), lerp(b0, b1, t1), lerp(b0, b1, t0)])
            })
            .collect()
    }
}

/// How far from the railway's middle a station's back (its platform)
/// stands: just clear of the track's bed.
pub const STATION_OFF: f32 = crate::net::Way::Rail.half() + 0.02;

/// Whether a service is a station, placed by the railway rather than a
/// road (Kyle: "the train station should be placed on the train tracks
/// or connect to them in some way, not by roads").
pub fn by_rail(kind: Service) -> bool {
    matches!(kind, Service::Depot | Service::FreightDepot | Service::GrandStation)
}

/// The footprint a service would have fronting the road nearest p (a
/// station: backing onto the railway nearest p, see `by_rail`), and the
/// way into it (from the road, or the track), whether or not it can be
/// built there.
pub fn site_at(net: &Net, kind: Service, p: P) -> Result<(Site, P), String> {
    site_at_in(net, kind, p, None)
}

/// `site_at`, finding the road by the index when given.
pub fn site_at_in(net: &Net, kind: Service, p: P, ways: Option<&crate::near::Ways>) -> Result<(Site, P), String> {
    site_sized(net, kind, 0, p, ways)
}

/// `site_at_in`, in `size`.
pub fn site_sized(net: &Net, kind: Service, size: u8, p: P, ways: Option<&crate::near::Ways>) -> Result<(Site, P), String> {
    let (wide, deep) = kind.footprint(size);
    if by_rail(kind) {
        return station_at(net, kind, size, p);
    }
    let road = |sg: &crate::net::Seg| sg.way.is_road();
    let near = match ways {
        Some(w) => w.nearest_on(net, p, 3.0, road),
        None => net.nearest_on(p, 3.0, road),
    };
    let Some((s, t, q, d)) = near else { return Err("Put it beside a road".into()) };
    if !net.fronted(s) {
        return Err("Not beside an expressway or a raised road".into());
    }
    let half = net.segs[s].way.half();
    if d < half {
        return Err("Beside the road, not on it".into());
    }
    let bz = net.bez(s);
    let dir = norm(tangent(&bz, t));
    let mut n = left(dir);
    if dot(sub(p, q), n) < 0.0 {
        n = mul(n, -1.0);
    }
    let w = wide;
    let dp = deep;
    let make_corners = |base_front: P| {
        let f0 = add(base_front, mul(dir, -0.5 * w));
        let f1 = add(base_front, mul(dir, 0.5 * w));
        let mut corners = [f0, f1, add(f1, mul(n, dp)), add(f0, mul(n, dp))];
        if crate::plots::area(&corners) < 0.0 {
            corners = [f1, f0, add(f0, mul(n, dp)), add(f1, mul(n, dp))];
        }
        corners
    };
    let way_hit = |x: P| -> Option<f32> {
        let hit = match ways {
            Some(ix) => ix.nearest_on(net, x, 1.5, |_| true),
            None => net.nearest_on(x, 1.5, |_| true),
        };
        hit.and_then(|(s, _, _, d)| {
            let need = net.segs[s].way.half() + 0.02;
            (d < need).then_some(need - d)
        })
    };
    // On the inside of a curved road or inside corner, the straight tangent front edge
    // [f0, f1] bows into the road surface by the curve's sagitta. Set the site cleanly
    // back along `n` (and nudge sideways if an inside corner cross-street clips one side)
    // so buildings can be placed naturally on the inside of curves and corners!
    let base_front = add(q, mul(n, half));
    let mut best_front = base_front;
    let mut found_clear = false;
    let max_back = (1.6f32).min(dp * 0.75 + 0.8);
    'search: for step_back in 0..=16 {
        let back_off = step_back as f32 * (max_back / 16.0);
        for &side_off in &[0.0f32, 0.25, -0.25, 0.55, -0.55, 0.90, -0.90] {
            if step_back == 0 && side_off != 0.0 {
                continue;
            }
            let cand_front = add(add(base_front, mul(n, back_off)), mul(dir, side_off));
            let c = make_corners(cand_front);
            let mut clear = true;
            // Check front edge and interior rows for any way overlap.
            let cols = (4.0 * w).ceil().max(2.0) as usize;
            let rows = (4.0 * dp.max(1.0)).ceil().max(2.0) as usize;
            'pts: for i in 0..=rows {
                let v = 0.06 + 0.88 * i as f32 / rows as f32;
                for j in 0..=cols {
                    let u = 0.06 + 0.88 * j as f32 / cols as f32;
                    let x = lerp(lerp(c[0], c[1], u), lerp(c[3], c[2], u), v);
                    if way_hit(x).is_some() {
                        clear = false;
                        break 'pts;
                    }
                }
            }
            if clear {
                best_front = cand_front;
                found_clear = true;
                break 'search;
            }
        }
    }
    let corners = make_corners(if found_clear { best_front } else { base_front });
    Ok((Site { kind, corners, face: mul(n, -1.0), staff: 0, tech: 0, size, fouled: 0, wear: 0.0, private: false, crew_kept: false, sanatorium: false, access: 0.0 }, n))
}

/// A station's footprint beside the railway nearest p, on p's side of it:
/// its back (the platform) along the track, its front (the street side)
/// away from it.
fn station_at(net: &Net, kind: Service, size: u8, p: P) -> Result<(Site, P), String> {
    let rail = |sg: &crate::net::Seg| sg.way == crate::net::Way::Rail;
    let Some((s, t, q, d)) = net.nearest_on(p, crate::rail::DEPOT_TRACK, rail) else { return Err("Put it beside the railway".into()) };
    if net.raised(s) {
        return Err("Beside the railway on the ground, not up on a bridge".into());
    }
    if d < STATION_OFF {
        return Err("Beside the railway, not on it".into());
    }
    let dir = norm(tangent(&net.bez(s), t));
    let mut n = left(dir);
    if dot(sub(p, q), n) < 0.0 {
        n = mul(n, -1.0);
    }
    let (w, dp) = kind.footprint(size);
    let back = add(q, mul(n, STATION_OFF));
    let (b0, b1) = (add(back, mul(dir, -0.5 * w)), add(back, mul(dir, 0.5 * w)));
    let mut corners = [add(b0, mul(n, dp)), add(b1, mul(n, dp)), b1, b0];
    if crate::plots::area(&corners) < 0.0 {
        corners = [add(b1, mul(n, dp)), add(b0, mul(n, dp)), b0, b1];
    }
    // Its platform runs along the track: a straight enough stretch.
    let steps = (4.0 * w.max(1.0)) as usize;
    for k in 0..=steps {
        let x = lerp(b0, b1, k as f32 / steps as f32);
        let off = net.nearest_on(x, 1.0, rail).map_or(f32::MAX, |r| r.3);
        if !(STATION_OFF - 0.05..=STATION_OFF + 0.25).contains(&off) {
            return Err("Beside a straight stretch of the railway".into());
        }
    }
    Ok((Site { kind, corners, face: n, staff: 0, tech: 0, size, fouled: 0, wear: 0.0, private: false, crew_kept: false, sanatorium: false, access: 0.0 }, n))
}

/// Where a service would stand, fronting the road nearest p: (site,
/// cost) or why not.
pub fn place(g: &Game, kind: Service, p: P) -> Result<(Site, f64), String> {
    place_as(g, kind, g.tech_for(kind), p)
}

/// As `place`, with the technology it gets (a power plant's kind).
pub fn place_as(g: &Game, kind: Service, tech: u8, p: P) -> Result<(Site, f64), String> {
    place_in(g, kind, tech, p, None)
}

/// The way nearest p within r that passes `ok`: by the index when there is
/// one (the same answer).
fn nearest_way(g: &Game, idx: Option<&crate::near::Tick>, p: P, r: f32, ok: impl Fn(&crate::net::Seg) -> bool) -> Option<(usize, f32, P, f32)> {
    match idx {
        Some(i) => i.ways.nearest_on(&g.net, p, r, ok),
        None => g.net.nearest_on(p, r, ok),
    }
}

/// Whether a building stands over enough of a footprint to be in the way.
/// Whether a site would stand over a building: over the ground a building
/// stands on, or over a built plot's yard that it can't be cut back from
/// with its building whole (`plots::cut_clear`).
pub(crate) fn built_over(g: &Game, corners: &[P; 4], idx: Option<&crate::near::Tick>) -> bool {
    let built_on = |pl: &crate::plots::Plot| {
        pl.building_land().is_some_and(|f| shared(&f, corners) > 0.05 || (shared(&pl.poly, corners) > 0.05 && crate::plots::cut_clear(pl, corners).is_none()))
    };
    match idx {
        Some(i) => {
            let c = centroid(corners);
            let mut near = Vec::new();
            let r = corners.iter().map(|&q| dist(q, c)).fold(0.0f32, f32::max) + i.plot_reach;
            i.built.around(c, r, &mut near);
            near.iter().any(|&j| built_on(&g.plots[j]))
        }
        None => g.plots.iter().any(built_on),
    }
}

/// `place_as`, finding ways and buildings by `idx` when given (searches
/// that try many sites build one index for all of them): the same answer.
pub fn place_in(g: &Game, kind: Service, tech: u8, p: P, idx: Option<&crate::near::Tick>) -> Result<(Site, f64), String> {
    place_sized(g, kind, tech, 0, p, idx)
}

/// `place_in`, in `size`.
pub fn place_sized(g: &Game, kind: Service, tech: u8, size: u8, p: P, idx: Option<&crate::near::Tick>) -> Result<(Site, f64), String> {
    if let Some(why) = g.service_locked(kind) {
        return Err(why);
    }
    if kind == Service::Power && !g.plant_kinds().contains(&tech) {
        let k = crate::power::PLANTS[(tech as usize).min(crate::power::PLANTS.len() - 1)];
        return Err(format!("{} can be built from {}", k.name, k.year));
    }
    let hydro = kind == Service::Power && tech == crate::power::HYDRO;
    let (mut site, _) = site_sized(&g.net, kind, if kind.sized() { size.min(crate::sizes::SIZES - 1) } else { 0 }, p, idx.map(|i| &i.ways.ways))?;
    site.tech = tech;
    let (corners, (w, d)) = (site.corners, kind.footprint(site.size));
    let rows = (4.0 * d.max(1.0)) as usize;
    let c = site.centre();
    // Points over the footprint, a little in from its edges; the half
    // toward the road.
    let (mut pts, mut street_half) = (Vec::new(), Vec::new());
    for i in 0..=rows {
        for j in 0..=(4.0 * w) as usize {
            let (u, v) = (0.06 + 0.88 * j as f32 / (4.0 * w), 0.06 + 0.88 * i as f32 / rows as f32);
            let x = lerp(lerp(corners[0], corners[1], u), lerp(corners[3], corners[2], u), v);
            pts.push(x);
            if v <= 0.5 {
                street_half.push(x);
            }
        }
    }
    if pts.iter().any(|&x| !g.map.ground.inside(x)) {
        return Err("That runs off the map".into());
    }
    // A port's quay and pier may stand over the bank and the water; its
    // warehouses stand on dry, level ground by the street.
    let (dry, level_at) = if matches!(kind, Service::Port | Service::Lighthouse) || hydro { (&street_half, centroid(&street_half)) } else { (&pts, c) };
    if dry.iter().any(|&x| wet(&g.map.ground, x)) {
        return Err("Not in the water".into());
    }
    if g.map.ground.slope(level_at) > MAX_SLOPE {
        return Err("Too steep there".into());
    }
    // An airport's field is levelled, within reason.
    if matches!(kind, Service::Airport | Service::Airfield) {
        let hs: Vec<f32> = pts.iter().map(|&x| g.map.height(x)).collect();
        let (lo, hi) = hs.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        if hi - lo > crate::air::FIELD_RELIEF {
            return Err("Too hilly to level for a runway: find flatter ground".into());
        }
    }
    let on_way = |x: P| nearest_way(g, idx, x, 1.5, |_| true).is_some_and(|(s, _, _, d)| d < g.net.segs[s].way.half() - 0.02);
    if pts.iter().any(|&x| on_way(x)) {
        return Err("A way runs there".into());
    }
    if !g.owns(c) || !pts.iter().all(|&x| g.owns(x)) {
        return Err("The town doesn't own all that land (buy it with the Land tool)".into());
    }
    if kind == Service::GrainElevator && nearest_way(g, idx, c, crate::rail::DEPOT_TRACK, |s| s.way == crate::net::Way::Rail).is_none() {
        return Err("A grain elevator backs onto the railway".into());
    }
    if kind == Service::RailYard && nearest_way(g, idx, c, crate::rail::DEPOT_TRACK, |s| s.way == crate::net::Way::Rail).is_none() {
        return Err("A rail yard lies along the railway".into());
    }
    if by_rail(kind) && nearest_way(g, idx, c, crate::rail::DEPOT_TRACK, |s| s.way == crate::net::Way::Rail).is_none() {
        return Err("A station stands beside the railway".into());
    }
    if kind == Service::Port && !backs_on_water(g, &site) {
        return Err("A port backs onto the water: put it on a street along the shore".into());
    }
    if kind == Service::Lighthouse && !backs_on_water(g, &site) {
        return Err("A lighthouse stands on the shore: put it on a street along the sea or a lake".into());
    }
    if hydro && !(backs_on_water(g, &site) && matches!(crate::utilities::body_near(g, c, 3.0), Some((crate::utilities::Body::River(_), _)))) {
        return Err("A hydro plant backs onto a river: put it on a street along the bank".into());
    }
    if g.services.iter().any(|o| shared(&o.corners, &corners) > 0.02) {
        return Err("Another service stands there".into());
    }
    if built_over(g, &corners, idx) {
        return Err("A building stands there (bulldoze it first)".into());
    }
    let mut cost = (site.cost() * price_index(g.year())).round();
    if kind == Service::Airport && g.town.air_grant {
        cost = (cost / 2.0).round(); // the federal grant pays half
    }
    if cost > g.money {
        return Err(format!("Not enough money (${cost:.0} needed)"));
    }
    Ok((site, cost))
}

/// Whether open water lies just behind a site (where a port's pier goes).
/// How far a port's quay stands above the water at the least.
pub const QUAY_ABOVE: f32 = 0.08;
/// Over how far past a port's quay the ground eases back to its own slope.
const QUAY_BANK: f32 = 0.5;

pub fn backs_on_water(g: &Game, site: &Site) -> bool {
    let out = mul(site.face, -1.0);
    let (b0, b1) = (site.corners[3], site.corners[2]);
    [0.25f32, 0.75].iter().any(|&t| {
        let q = lerp(b0, b1, t);
        [0.3f32, 0.6, PORT_WATER].iter().any(|&d| {
            let x = add(q, mul(out, d));
            g.map.ground.inside(x) && wet(&g.map.ground, x)
        })
    })
}

impl Game {
    /// Working ports and dock annexes: those with the dockworkers for ships
    /// and cargo to move.
    pub fn ports(&self) -> Vec<P> {
        self.services
            .iter()
            .filter(|s| {
                (s.kind == Service::Port && s.staff >= PORT_MIN_STAFF)
                    || (matches!(s.kind, Service::DockBerth | Service::DockWarehouse) && s.staff > 0)
            })
            .map(|s| s.centre())
            .collect()
    }

    /// Colleges with anyone teaching in them.
    pub fn colleges(&self) -> usize {
        self.services.iter().filter(|s| s.kind == Service::College && s.staff > 0).count()
    }

    /// Track the college endowment, with each week's numbers.
    pub(crate) fn college_progress(&mut self) {
        if self.town.college_unlocked {
            return;
        }
        let st = &self.town.stats;
        if st.pop >= COLLEGE_POP && st.crime < COLLEGE_MAX_CRIME {
            self.town.college_streak += 1;
        } else {
            self.town.college_streak = 0;
        }
        if self.town.college_streak >= COLLEGE_WEEKS {
            self.town.college_unlocked = true;
            self.say("A wealthy benefactor, impressed by this orderly, prosperous town, offers to endow a college. College unlocked (V).");
        }
    }

    /// Build a service fronting the road nearest p; empty plots under it
    /// give way.
    pub fn build_service(&mut self, kind: Service, p: P) -> Result<f64, String> {
        self.build_sized(kind, 0, p)
    }

    /// `build_service`, in `size`.
    pub fn build_sized(&mut self, kind: Service, size: u8, p: P) -> Result<f64, String> {
        if kind == Service::HistoricDistrict {
            return Err("Historic districts are painted over plots".into());
        }
        let (site, cost) = place_sized(self, kind, self.tech_for(kind), size, p, None)?;
        self.money -= cost;
        self.put_site(site);
        Ok(cost)
    }

    /// Gently terrace a service's footprint to match the street's height along
    /// its front edge, easing smoothly back into surrounding terrain so the
    /// building and its grounds never cut steeply or float on a hillside.
    pub(crate) fn lay_terrace(&mut self, site: &Site) {
        let c = site.corners;
        let along = sub(c[1], c[0]);
        let wide = len(along).max(1e-3);
        let e = mul(along, 1.0 / wide);
        let back = mul(site.face, -0.15);
        let (l, r) = (mul(e, -0.15), mul(e, 0.15));
        let poly = [add(c[0], l), add(c[1], r), add(add(c[2], r), back), add(add(c[3], l), back)];

        const NS: usize = 8;
        let front_y: Vec<f32> = (0..=NS)
            .map(|k| {
                let q = lerp(c[0], c[1], k as f32 / NS as f32);
                self.street_y(q).unwrap_or_else(|| self.map.height(q))
            })
            .collect();
        let target = |p: P| {
            let u = (dot(sub(p, c[0]), along) / (wide * wide)).clamp(0.0, 1.0);
            let x = u * NS as f32;
            let i = (x.floor() as usize).min(NS - 1);
            front_y[i] + (front_y[i + 1] - front_y[i]) * (x - i as f32)
        };

        let f = &self.map.ground.height;
        let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), q| {
            ([a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])])
        });
        let cell = |x: f32, n: usize| ((x / f.step).floor().max(0.0) as usize).min(n - 1);
        let mut most = 0.0f32;
        for j in cell(lo[1], f.ny)..=cell(hi[1] + f.step, f.ny) {
            for i in cell(lo[0], f.nx)..=cell(hi[0] + f.step, f.nx) {
                let p = f.pos(i, j);
                if crate::ground::poly_distance(&poly, p) <= 0.0 {
                    most = most.max((f.at(i, j) - target(p)).abs());
                }
            }
        }
        let bank = (most / 0.35).clamp(0.55, 1.6);
        let i0 = ((lo[0] - bank) / f.step).floor().max(0.0) as usize;
        let j0 = ((lo[1] - bank) / f.step).floor().max(0.0) as usize;
        let i1 = (((hi[0] + bank) / f.step).ceil() as usize).min(f.nx - 1);
        let j1 = (((hi[1] + bank) / f.step).ceil() as usize).min(f.ny - 1);
        let mut set = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = f.pos(i, j);
                let d = crate::ground::poly_distance(&poly, p);
                if d >= bank
                    || f.at(i, j) < crate::water::WATER_LEVEL
                    || self.on_way(p, crate::game::VERGE)
                    || self.services.iter().any(|o| inside(&o.corners, p))
                    || self.plots.iter().any(|pl| pl.building.is_some() && inside(&pl.poly, p))
                {
                    continue;
                }
                let t = if d <= 0.0 { 1.0 } else { 1.0 - d / bank };
                set.push((j * f.nx + i, target(p), t * t * (3.0 - 2.0 * t)));
            }
        }
        let f = &mut self.map.ground.height;
        for (k, y, t) in set {
            f.v[k] = (f.v[k] + (y - f.v[k]) * t).max(crate::water::WATER_LEVEL + 0.01);
        }
    }

    /// A port's quay: the ground over its site, and on back to the water's
    /// edge, made flat at the street's height: cut down where the bank
    /// rises behind the street, made up where it falls away to the water
    /// (but never in the water itself), and easing back to the land either
    /// side. The street and the water are left as they are. (Kyle: "the
    /// docks should have more of a flat place (it should carve the ground
    /// if it has to)".)
    pub(crate) fn lay_quay(&mut self, site: &Site) {
        let away = mul(site.face, -1.0);
        let front = lerp(site.corners[0], site.corners[1], 0.5);
        let y = self.map.height(front).max(crate::water::WATER_LEVEL + QUAY_ABOVE);
        let back = |c: P| add(c, mul(away, PORT_WATER));
        let poly = [site.corners[0], site.corners[1], back(site.corners[2]), back(site.corners[3])];
        let f = &self.map.ground.height;
        let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
        let i0 = ((lo[0] - QUAY_BANK) / f.step).floor().max(0.0) as usize;
        let j0 = ((lo[1] - QUAY_BANK) / f.step).floor().max(0.0) as usize;
        let i1 = (((hi[0] + QUAY_BANK) / f.step).ceil() as usize).min(f.nx - 1);
        let j1 = (((hi[1] + QUAY_BANK) / f.step).ceil() as usize).min(f.ny - 1);
        let mut set = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = f.pos(i, j);
                let d = crate::ground::poly_distance(&poly, p);
                if d >= QUAY_BANK || f.at(i, j) < crate::water::WATER_LEVEL || self.on_way(p, crate::game::VERGE) {
                    continue;
                }
                let t = if d <= 0.0 { 1.0 } else { 1.0 - d / QUAY_BANK };
                set.push((j * f.nx + i, t * t * (3.0 - 2.0 * t)));
            }
        }
        let f = &mut self.map.ground.height;
        for (k, t) in set {
            // Never below the water line: what's dry stays dry.
            f.v[k] = (f.v[k] + (y - f.v[k]) * t).max(crate::water::WATER_LEVEL + 0.01);
        }
    }

    /// The service standing at p.
    pub fn service_at(&self, p: P) -> Option<usize> {
        self.services.iter().position(|s| inside(&s.corners, p))
    }

    /// Whether a footprint polygon is clear of every service.
    pub fn clear_of_services(&self, poly: &[P]) -> bool {
        // (Only those whose box meets its box can share ground with it: a
        // city has hundreds, and every plot is looked at whenever a street
        // is laid.)
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for q in poly {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        let near = |c: &[P]| (0..2).all(|i| c.iter().any(|q| q[i] <= hi[i]) && c.iter().any(|q| q[i] >= lo[i]));
        self.services.iter().all(|s| !near(&s.corners) || shared(&s.corners, poly) <= 0.05)
            && self.sheds.iter().all(|s| {
                let o = s.outline();
                !near(&o) || shared(&o, poly) <= 0.05
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    #[test]
    fn a_school_fronts_its_road_and_plots_give_way() {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.build_way(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false);
        let before = g.plots.len();
        g.year_set(1900);
        g.build_service(Service::School, [25.0, 21.2]).unwrap();
        let s = g.services[0].clone();
        assert!((s.centre()[1] - 21.0).abs() < 0.01 && (s.centre()[0] - 25.0).abs() < 0.01, "{:?}", s.centre());
        assert!((s.face[1] + 1.0).abs() < 1e-4, "faces the road: {:?}", s.face);
        // It took two plots (or parts of three) and nothing overlaps it.
        assert!(g.plots.len() <= before - 2 && g.plots.len() >= before - 3, "{before} -> {}", g.plots.len());
        assert!(g.plots.iter().all(|p| shared(&p.poly, &s.corners) < 0.05));
        // Not on the road, not on another service, not on a building.
        assert!(g.build_service(Service::Police, [25.0, 20.1]).is_err());
        assert!(g.build_service(Service::Police, [25.6, 21.2]).is_err());
        let k = g.plot_at([22.5, 18.9]).unwrap();
        g.plots[k].building = Some(crate::plots::Building::new(crate::plots::BKind::Cottage, 0));
        assert!(g.build_service(Service::Park, [22.5, 18.9]).is_err());
        // A road can't be built through it; it can be bulldozed.
        assert!(g.plan_way(&straight([25.0, 20.0], [25.0, 26.0]), Way::Street, false).0.problem.is_some());
        g.bulldoze_at(s.centre());
        assert!(g.services.is_empty());
        assert!(g.plots.len() >= before - 1);
    }

    #[test]
    fn service_terrace_levels_site_to_street_without_disturbing_road() {
        let mut g = Game::open(4);
        g.money = 1e6;
        g.own_all();
        g.town.fire_unlocked = true;
        g.year_set(1925);
        let a = [g.map.valley().0[0] + 14.0, g.map.valley().0[1] + 18.0];
        let b = [g.map.valley().0[0] + 28.0, g.map.valley().0[1] + 18.0];
        g.build_way(&straight(a, b), Way::Street, false);
        // (Off the bank where the street cuts into the hill at 15.5 to 16.)
        let road_mid_before = g.map.height([g.map.valley().0[0] + 15.0, g.map.valley().0[1] + 18.0]);
        g.build_service(Service::Fire, [g.map.valley().0[0] + 15.0, g.map.valley().0[1] + 17.0]).unwrap();
        let s = g.services.iter().find(|s| s.kind == Service::Fire).unwrap();
        let road_mid_after = g.map.height([g.map.valley().0[0] + 15.0, g.map.valley().0[1] + 18.0]);
        assert!((road_mid_before - road_mid_after).abs() < 1e-4, "road height changed on terracing");
        let front_mid = lerp(s.corners[0], s.corners[1], 0.5);
        let back_mid = lerp(s.corners[3], s.corners[2], 0.5);
        let y_front = g.street_y(front_mid).unwrap_or_else(|| g.map.height(front_mid));
        let y_site_back = g.map.height(lerp(s.centre(), back_mid, 0.5));
        assert!((y_front - y_site_back).abs() < 0.08, "site was not terraced near street level: front={y_front:.3}, back={y_site_back:.3}");
    }

    #[test]
    fn buildings_and_plots_place_on_inside_of_curves_and_corners() {
        let mut g = Game::flat(77, [64.0, 64.0]);
        g.money = 1e6;
        g.own_all();
        g.year_set(1920);
        g.town.fire_unlocked = true;

        // 1. A tight curved 90-degree street bending toward the inside pocket around (26, 26).
        let curve = [[20.0, 20.0], [20.0, 27.0], [23.0, 30.0], [30.0, 30.0]];
        assert_eq!(g.build_way(&curve, Way::Street, false).problem, None);

        // Plots must be generated on the INSIDE of the curve (x > 21, y < 29)!
        let inside_plots = g
            .plots
            .iter()
            .filter(|p| p.centre[0] > 20.5 && p.centre[0] < 29.0 && p.centre[1] > 20.5 && p.centre[1] < 29.5)
            .count();
        assert!(inside_plots >= 2, "expected plots on the inside of the curved street, got {inside_plots}");

        // Place a 2×1 School AND a 1×1 Fire station right on the INSIDE of the curved street!
        g.build_service(Service::School, [24.2, 26.8]).expect("place 2x1 school on inside of curved road");
        g.build_service(Service::Fire, [21.8, 22.8]).expect("place 1x1 fire station on inside of curved road");

        // 2. A sharp 90-degree L-corner street intersection: place Police right inside the corner!
        assert_eq!(g.build_way(&straight([40.0, 20.0], [52.0, 20.0]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([40.0, 20.0], [40.0, 32.0]), Way::Street, false).problem, None);
        g.build_service(Service::Police, [41.1, 21.1]).expect("place police on inside of 90-deg corner");
    }
}
